//! Recognize a straight-line critical section. Each input to the recognizer
//! is a complete syntax-tree statement, never a substring search for writes.
#[path = "accounts_map.rs"]
mod accounts_map;
#[path = "dispatch.rs"]
mod dispatch;
#[path = "dynamic.rs"]
pub(super) mod dynamic;
#[path = "heap.rs"]
mod heap;
#[path = "lifecycle.rs"]
pub(super) mod lifecycle;
use super::{number, State};
use crate::{
    conform::{bind::Contract, instrument},
    ir::Model,
};
use tree_sitter::Node;

pub(super) struct Method {
    pub sites: Vec<super::Site>,
    pub snapshot: bool,
    pub returns_success: bool,
    pub partial: bool,
    pub delegate: Option<String>,
    gates: Vec<(String, i64)>,
    intermediate: Vec<(Option<usize>, usize, i64)>,
    names: [String; 2],
    comparison: String,
    threshold: i64,
    deltas: [i64; 2],
    pub aliased: [bool; 2],
    pub branches: Option<[dispatch::Writes; 2]>,
}
impl Method {
    pub fn compose(mut self, mut inner: Self) -> Result<Self, String> {
        self.gates.push((self.comparison, self.threshold));
        self.gates.append(&mut inner.gates);
        inner.gates = self.gates;
        self.sites.append(&mut inner.sites);
        inner.sites = self.sites;
        Ok(inner)
    }
    pub fn entry_guard(&self, old: &State) -> Option<String> {
        if self.gates.is_empty() {
            return None;
        }
        let terms = self
            .gates
            .iter()
            .map(|(op, n)| format!("({op} {} {n})", old[&self.names[0]]))
            .collect::<Vec<_>>();
        Some(format!("(and {})", terms.join(" ")))
    }
    pub fn intermediate_bounds(&self, x: &State) -> Vec<String> {
        self.intermediate
            .iter()
            .map(|(branch, field, d)| {
                let value = format!("(+ {} {})", x[&self.names[*field]], number(*d));
                let bound = format!("(and (<= (- 2147483648) {value}) (<= {value} 2147483647))");
                if let Some(id) = branch {
                    format!("(=> (= dispatch_teller {id}) {bound})")
                } else {
                    bound
                }
            })
            .collect()
    }
    pub fn step(&self, old: &State, current: &State) -> (String, State) {
        let input = if self.snapshot { old } else { current };
        let guard = format!(
            "({} {} {})",
            self.comparison, input[&self.names[0]], self.threshold
        );
        // The wrapper runs before the delegate reaches its checkpoint.
        let guard = if let Some(gate) = self.entry_guard(old) {
            format!("(and {gate} {guard})")
        } else {
            guard
        };
        let mut post = current.clone();
        for (i, (name, d)) in self.names.iter().zip(self.deltas).enumerate() {
            let add = |delta| format!("(+ {} {})", input[name], number(delta));
            let expr = if let Some(branches) = &self.branches {
                let val = |branch: &dispatch::Writes| {
                    branch[i]
                        .map(|(source, delta)| {
                            format!("(+ {} {})", input[&self.names[source]], number(delta))
                        })
                        .unwrap_or_else(|| current[name].clone())
                };
                format!(
                    "(ite (= dispatch_teller 1) {} {})",
                    val(&branches[0]),
                    val(&branches[1])
                )
            } else {
                add(d)
            };
            post.insert(name.clone(), expr);
        }
        (guard, post)
    }
}

pub(super) fn compact(s: &str) -> String {
    // Preserve word boundaries: e.g. a TS expression named "returnfalse"
    // must never be accepted as a return statement.
    let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$');
    let mut out = String::new();
    for token in s
        .replace("// lucid:begin", "")
        .replace("// lucid:generated", "")
        .split_whitespace()
    {
        if out.ends_with(word) && token.starts_with(word) {
            out.push(' ')
        }
        out.push_str(token);
    }
    out.trim_end_matches(';').to_owned()
}

pub(crate) fn owner(n: Node, src: &str, lang: &str, ty: &str) -> bool {
    if lang == "go" {
        return n.child_by_field_name("receiver").is_some_and(|r| {
            r.named_child(0)
                .and_then(|param| param.child_by_field_name("type"))
                .is_some_and(|kind| src[kind.byte_range()].trim_start_matches('*').trim() == ty)
        });
    }
    let Some(parent) = n.parent().and_then(|x| x.parent()) else {
        return false;
    };
    let field = match parent.kind() {
        "impl_item" => "type",
        "class_declaration" | "abstract_class_declaration" => "name",
        _ => return false,
    };
    parent
        .child_by_field_name(field)
        .is_some_and(|x| &src[x.byte_range()] == ty)
}

struct Statement {
    text: String,
    range: std::ops::Range<usize>,
}
fn statements(n: Node, src: &str, out: &mut Vec<Statement>) -> Result<(), String> {
    let mut cursor = n.walk();
    for s in n.named_children(&mut cursor) {
        let text = compact(&src[s.byte_range()]);
        let statement = |text| Statement {
            text,
            range: s.byte_range(),
        };
        match s.kind() {
            "line_comment" | "block_comment" | "comment" => continue,
            "statement_list" | "block"
                if n.kind() == "function_body" || s.kind() == "statement_list" =>
            {
                statements(s, src, out)?
            }
            "synchronized_statement" | "call_expression"
                if text.starts_with("synchronized(this){") =>
            {
                let block = s
                    .child_by_field_name("body")
                    .or_else(|| s.named_child(1)?.named_child(0))
                    .ok_or("missing synchronized body")?;
                // A chained Kotlin call can have its own trailing lambda. Only
                // unwrap the literal that belongs directly to synchronized(this).
                if !matches!(block.kind(), "block" | "lambda_literal") {
                    return Err("unsupported synchronized body".into());
                }
                if text != format!("synchronized(this){}", compact(&src[block.byte_range()])) {
                    return Err("unsupported lock".into());
                }
                out.push(statement("lock".into()));
                statements(block, src, out)?;
                out.push(statement("unlock".into()));
            }
            _ => out.push(statement(text)),
        }
    }
    Ok(())
}

fn literal(s: &str) -> Result<i64, String> {
    let n = s
        .parse::<i32>()
        .map_err(|_| format!("expected decimal integer, got {s}"))?;
    if n < 0 || n.to_string() != s {
        return Err("expected unsigned decimal literal".into());
    }
    Ok(n.into())
}

fn comparison(s: &str, negate: bool) -> Result<(String, i64), String> {
    for (op, yes, no) in [
        ("<=", "<=", ">"),
        (">=", ">=", "<"),
        ("<", "<", ">="),
        (">", ">", "<="),
        ("==", "=", "distinct"),
        ("!=", "distinct", "="),
    ] {
        if let Some(rhs) = s.strip_prefix(op) {
            return Ok(((if negate { no } else { yes }).into(), literal(rhs)?));
        }
    }
    Err("unsupported comparison".into())
}

pub(super) fn delta(s: &str, compound: bool) -> Result<i64, String> {
    let sign = match s.as_bytes().first() {
        Some(b'+') => 1,
        Some(b'-') => -1,
        _ => return Err("expected addition or subtraction".into()),
    };
    let rhs = if compound {
        s[1..]
            .strip_prefix('=')
            .ok_or("expected compound assignment")?
    } else {
        &s[1..]
    };
    Ok(sign * literal(rhs)?)
}

struct Body<'a>(&'a [Statement]);
impl<'a> Body<'a> {
    fn pop(&mut self) -> Result<&'a str, String> {
        let (s, tail) = self.0.split_first().ok_or("incomplete method")?;
        self.0 = tail;
        Ok(&s.text)
    }
    fn expect(&mut self, s: &str) -> Result<(), String> {
        let got = self.pop()?;
        if got != s {
            return Err(format!("expected {s}, got {got}"));
        }
        Ok(())
    }
}

/// The attachment subset has no trace markers or assumed synchronization.
/// Require explicit receivers so locals cannot shadow the mapped fields.
fn direct(
    mut result: Method,
    lang: &str,
    lines: &[Statement],
    p: &crate::conform::project::Project,
) -> Result<Method, String> {
    let [guard, debit, credit, ret] = lines else {
        return Err("expected a refusal guard, two field updates and a Boolean return".into());
    };
    let (receiver, start, end) = match lang {
        "rs" => ("self.", "if ", "{return false;}"),
        "go" => ("b.", "if ", "{return false}"),
        _ => ("this.", "if(", ")return false"),
    };
    let test = guard
        .text
        .strip_prefix(start)
        .and_then(|s| s.strip_prefix(receiver))
        .and_then(|s| s.strip_prefix(p.field(&result.names[0])))
        .and_then(|s| s.strip_suffix(end))
        .ok_or("expected early rejection on the first mapped field")?;
    (result.comparison, result.threshold) = comparison(test, true)?;
    result.sites = vec![super::Site::new("guard", guard.range.clone())];
    for (i, write) in [debit, credit].iter().enumerate() {
        let rhs = write
            .text
            .strip_prefix(receiver)
            .and_then(|s| s.strip_prefix(p.field(&result.names[i])))
            .ok_or("expected explicit field writes in state order")?;
        result.deltas[i] = delta(rhs, true)?;
        result
            .sites
            .push(super::Site::new("write", write.range.clone()));
    }
    let tail = if lang == "rs" {
        ret.text.as_str()
    } else {
        ret.text.strip_prefix("return ").ok_or("expected return")?
    };
    result.returns_success = tail.parse().map_err(|_| "expected Boolean literal")?;
    result
        .sites
        .push(super::Site::new("return", ret.range.clone()));
    Ok(result)
}

fn generated(m: &Model, lang: &str, src: &str, marker: &str) -> Result<String, String> {
    let line = src
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with(marker))
        .ok_or_else(|| format!("missing {marker}"))?;
    let code = instrument::generate(m, lang, &format!("{line}\n"))?;
    Ok(compact(code.strip_prefix(line).unwrap()))
}

pub(super) fn lower(
    m: &Model,
    c: &Contract,
    lang: &str,
    src: &str,
    ty: &str,
    key: &str,
    project: Option<(
        &crate::conform::project::Project,
        &crate::conform::symbols::Target,
    )>,
) -> Result<Method, String> {
    let method = c.actions.get(key).ok_or("unbound action")?;
    let [first, second] = c.state.as_slice() else {
        return Err("expected two state variables".into());
    };
    let tree = crate::conform::project::parse(lang, src)?;
    if tree.root_node().has_error() {
        return Err("host syntax errors".into());
    }
    let mut stack = vec![tree.root_node()];
    let mut body = None;
    while let Some(n) = stack.pop() {
        if matches!(
            n.kind(),
            "method_declaration" | "method_definition" | "function_declaration" | "function_item"
        ) && n
            .child_by_field_name("name")
            .is_some_and(|id| &src[id.byte_range()] == *method)
            && project.is_none_or(|(_, t)| t.range.start == n.start_byte())
            && owner(n, src, lang, ty)
        {
            if body.is_some() {
                return Err("ambiguous method".into());
            }
            body = n.child_by_field_name("body").or_else(|| {
                n.named_children(&mut n.walk())
                    .find(|x| x.kind() == "function_body")
            });
        }
        stack.extend(n.named_children(&mut n.walk()));
    }
    let node = body.ok_or_else(|| format!("missing method {ty}.{method}"))?;
    let method_node = node.parent().ok_or("missing declaration")?;
    let header = &src[method_node.start_byte()..node.start_byte()];
    if header.contains('=') || (lang == "ts" && header.contains('*')) {
        return Err("default arguments and generators are unsupported".into());
    }
    if lang == "go"
        && !method_node
            .child_by_field_name("receiver")
            .is_some_and(|r| src[r.byte_range()].split_whitespace().next() == Some("(b"))
    {
        return Err("proof lowering requires receiver b".into());
    }
    let by_value = method_node
        .child_by_field_name("receiver")
        .is_some_and(|r| !src[r.byte_range()].contains('*'));
    let mut lines = vec![];
    statements(node, src, &mut lines)?;
    let mut b = Body(&lines);
    let mut result = Method {
        sites: super::sites(src, key, Some(method_node.byte_range())),
        names: [first.to_string(), second.to_string()],
        snapshot: false,
        returns_success: true,
        partial: false,
        delegate: None,
        intermediate: vec![],
        gates: vec![],
        comparison: String::new(),
        threshold: 0,
        deltas: [0; 2],
        branches: None,
        aliased: [false; 2],
    };
    if let Some((p, _)) = project.filter(|(p, _)| p.attached) {
        if lang == "rs" {
            let receiver = method_node
                .child_by_field_name("parameters")
                .and_then(|p| p.named_child(0))
                .ok_or("expected &mut self")?;
            if compact(&src[receiver.byte_range()]) != "&mut self" {
                return Err("attached Rust writes require &mut self".into());
            }
        }
        if by_value {
            return Err("expected pointer receiver".into());
        }
        return direct(result, lang, &lines, p);
    }
    let obs = c.observe;
    // First lower the short-circuit gate. Project proofs then compose the
    // selected delegate. Standalone snippets only support a refusal witness.
    if lines.len() == 1 || (lang == "go" && lines.len() == 2) {
        let (prefix, end) = match lang {
            "rs" => (
                format!("self.0.{obs}().0"),
                format!("&&self.0.{method}(teller)"),
            ),
            "go" => (format!("if a,_:=b.{obs}();a"), "{return false}".into()),
            "kt" => (
                format!("{obs}().first"),
                format!("&&super.{method}(teller)"),
            ),
            "java" => (
                format!("return {obs}().getFirst()"),
                format!("&&super.{method}(teller)"),
            ),
            _ => (
                format!("return this.{obs}()[0]"),
                format!("&&super.{method}(teller)"),
            ),
        };
        result
            .sites
            .push(super::Site::new("guard", lines[0].range.clone()));
        let gate = b
            .pop()?
            .strip_prefix(&prefix)
            .and_then(|s| s.strip_suffix(&end))
            .ok_or("unsupported delegation")?;
        if let Some((_, t)) = project {
            result.delegate = Some(super::calls::delegate(method_node, src, lang, ty)?);
            for site in &mut result.sites {
                site.file = t.file
            }
            result.sites.push(super::Site {
                file: t.file,
                branch: None,
                role: "delegate",
                field: None,
                range: lines.last().unwrap().range.clone(),
            });
        }
        if lang == "go" {
            let base = result.delegate.as_deref().unwrap_or("Locked");
            b.expect(&format!("return b.{base}.{method}(teller)"))?;
        }
        (result.comparison, result.threshold) = comparison(gate, lang == "go")?;
        result.partial = true;
        return Ok(result);
    }
    if by_value {
        return Err("expected pointer receiver".into());
    }
    let src = &src[node.byte_range()];
    let checkpoint = generated(m, lang, src, "// @lucid.yield ")?;
    let marker = format!("// @lucid.commit {key} ");
    let emit = generated(m, lang, src, &marker)?;
    let mapping = src
        .lines()
        .find_map(|l| l.trim().strip_prefix(&marker))
        .unwrap();
    let field = |name: &str| {
        mapping
            .split_whitespace()
            .find_map(|w| w.strip_prefix(&format!("{name}=")))
            .unwrap_or(name)
            .to_owned()
    };
    let (x, y) = (field(first), field(second));
    let cells = lang == "rs" && x == "after.0" && y == "after.1";
    result.snapshot = lines.first().is_some_and(|s| s.text != checkpoint);
    let mapped = (cells
        && lines
            .iter()
            .any(|l| l.text.starts_with("let after=(b.accounts[")))
        || (lang != "rs" && x == "afterAlice" && y == "afterBob");
    let (x, y) = if mapped {
        accounts_map::balances(lang, result.snapshot)
    } else if cells {
        (
            "b.alice.balance.get()".to_owned(),
            "b.bob.balance.get()".to_owned(),
        )
    } else {
        (x, y)
    };
    if x == y {
        return Err("aliased state".into());
    }
    if result.snapshot {
        let read = lines
            .get(usize::from(lang == "go"))
            .ok_or("missing snapshot")?;
        result
            .sites
            .push(super::Site::new("read", read.range.clone()));
    }
    let (a, d) = if result.snapshot {
        match lang {
            "rs" => {
                b.expect(&format!("let({first},{second})=self.{obs}()"))?;
                (*first, *second)
            }
            "go" => {
                b.expect("b.mu.Lock()")?;
                b.expect(&format!("a,c:={x},{y}"))?;
                b.expect("b.mu.Unlock()")?;
                ("a", "c")
            }
            "kt" => {
                b.expect(&format!("val(a,b)={x} to {y}"))?;
                ("a", "b")
            }
            "java" => {
                b.expect(&format!("var before={obs}()"))?;
                ("before.getFirst()", "before.getSecond()")
            }
            _ => {
                b.expect(&format!("const[a,b]=[{x},{y}]"))?;
                ("a", "b")
            }
        }
    } else {
        (x.as_str(), y.as_str())
    };
    let lock = |b: &mut Body| -> Result<(), String> {
        b.expect(&checkpoint)?;
        match lang {
            "rs" if cells => b.expect("let b=self.b.lock().unwrap()"),
            "rs" => b.expect("let mut b=self.b.lock().unwrap()"),
            "go" => {
                b.expect("b.mu.Lock()")?;
                b.expect("defer b.mu.Unlock()")
            }
            "java" | "kt" => b.expect("lock"),
            _ => Ok(()),
        }
    };
    if !result.snapshot {
        lock(&mut b)?;
    }
    let (start, end) = match lang {
        "rs" => ("if ", "{return false;}"),
        "go" => ("if ", "{return false}"),
        _ => ("if(", ")return false"),
    };
    if let Some(g) = b.0.first() {
        result
            .sites
            .push(super::Site::new("guard", g.range.clone()));
    }
    let guard = b
        .pop()?
        .strip_prefix(start)
        .and_then(|s| s.strip_suffix(end))
        .and_then(|s| s.strip_prefix(a))
        .ok_or("expected early rejection guard")?;
    (result.comparison, result.threshold) = comparison(guard, true)?;
    if result.snapshot {
        lock(&mut b)?;
    }
    let start_writes = b.0;
    let mut helpers = super::calls::Effects::default();
    let dynamic = b.0.first().is_some_and(|s| s.text.contains("writer"));
    if dynamic {
        let (p, t) = project.ok_or("dispatch requires a project")?;
        let posting = dispatch::lower(p, t, &mut b, (&x, &y), (a, d), result.snapshot)?;
        if mapped {
            accounts_map::observe(lang, &mut b, &x, &y)?;
        } else if cells {
            b.expect("let after=(b.alice.balance.get(),b.bob.balance.get())")?;
        }
        result.aliased = posting.aliased;
        result.branches = Some(posting.branches);
        helpers.sites = posting.sites;
        result.intermediate = posting.intermediate;
    } else if result.snapshot && matches!(lang, "go" | "rs" | "ts") {
        let (prefix, end) = match lang {
            "rs" if x == "b.0" && y == "b.1" => ("*b=(".into(), ")"),
            "go" => (format!("{x},{y}="), ""),
            "ts" => (format!("[{x},{y}]=["), "]"),
            _ => return Err("expected tuple slots".into()),
        };
        let (left, right) = b
            .pop()?
            .strip_prefix(&prefix)
            .and_then(|s| s.strip_suffix(end))
            .and_then(|s| s.split_once(','))
            .ok_or("expected parallel update")?;
        result.deltas = [
            super::calls::update(project, left, a, 0, &mut helpers)?,
            super::calls::update(project, right, d, 1, &mut helpers)?,
        ];
    } else {
        for (i, (dst, from)) in [(&x, a), (&y, d)].iter().enumerate() {
            let rhs = b
                .pop()?
                .strip_prefix(dst.as_str())
                .ok_or("unexpected assignment")?;
            result.deltas[i] = if let Some(expr) = rhs.strip_prefix('=') {
                super::calls::update(project, expr, from, i, &mut helpers)?
            } else if !result.snapshot {
                delta(rhs, true)?
            } else {
                return Err("expected snapshot assignment".into());
            };
        }
    }
    if !dynamic {
        for write in &start_writes[..start_writes.len() - b.0.len()] {
            result
                .sites
                .push(super::Site::new("write", write.range.clone()));
        }
    }
    b.expect(&emit)?;
    if matches!(lang, "java" | "kt") && result.snapshot {
        b.expect("unlock")?;
    }
    if let Some(r) = b.0.first() {
        result
            .sites
            .push(super::Site::new("return", r.range.clone()));
    }
    result.returns_success = match (lang, b.pop()?) {
        ("rs", "true") => true,
        ("rs", "false") => false,
        ("rs", _) => return Err("expected Boolean tail expression".into()),
        (_, "return true") => true,
        (_, "return false") => false,
        _ => return Err("expected Boolean return".into()),
    };
    if matches!(lang, "java" | "kt") && !result.snapshot {
        b.expect("unlock")?;
    }
    if !b.0.is_empty() {
        return Err("unexpected trailing statements".into());
    }
    if let Some((_, t)) = project {
        for s in &mut result.sites {
            s.file = t.file
        }
    }
    result.sites.extend(helpers.sites);
    result
        .intermediate
        .extend(helpers.intermediate.into_iter().map(|(i, d)| (None, i, d)));
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn portable_comparisons_and_offsets() {
        for (op, positive, negative) in [
            ("<", "<", ">="),
            (">", ">", "<="),
            ("<=", "<=", ">"),
            (">=", ">=", "<"),
            ("==", "=", "distinct"),
            ("!=", "distinct", "="),
        ] {
            let guard = format!("{op}17");
            assert_eq!(comparison(&guard, false).unwrap(), (positive.into(), 17));
            assert_eq!(comparison(&guard, true).unwrap(), (negative.into(), 17));
        }
        assert_eq!(literal("0").unwrap(), 0);
        assert_eq!(literal("2147483647").unwrap(), 2147483647);
        for bad in ["2147483648", "-1", "-0", "+1", "01", "1.0", "0x10", "x", ""] {
            assert!(literal(bad).is_err(), "{bad}");
        }
        assert!(comparison("=2", false).is_err());
        assert_eq!(delta("-=9", true).unwrap(), -9);
        assert_eq!(delta("+7", false).unwrap(), 7);
        assert!(delta("-9", true).is_err());
        assert!(delta("+=1", false).is_err());
    }

    #[test]
    fn account_keys_are_checked_for_each_dispatch() {
        for (lang, expr) in [
            ("go", "m[3-teller]"),
            ("ts", "m.get(3-teller)!"),
            ("rs", "&m[&3-teller]"),
            ("kt", "m.getValue(3-teller)"),
            ("java", "m.get(3-teller)"),
        ] {
            assert_eq!(accounts_map::lookup(lang, "m", expr, 1).unwrap(), 1);
            assert_eq!(accounts_map::lookup(lang, "m", expr, 2).unwrap(), 0);
        }
        for key in [
            "01",
            "+1",
            "teller+-1",
            "2147483647+1",
            "0",
            "3",
            "teller+1+0",
        ] {
            assert!(
                accounts_map::lookup("go", "m", &format!("m[{key}]"), 2).is_err(),
                "{key}"
            );
        }
        assert_eq!(
            accounts_map::lookup("go", "m", "m[(teller+0)]", 1).unwrap(),
            0
        );
    }

    #[test]
    fn conditional_requires_one_complete_block() {
        let src = "function f() { if (teller === 1) { x = y; } else { x = z; } }";
        let start = src.find("if").unwrap();
        let end = src.find('}').unwrap() + 1;
        let read = |end| {
            accounts_map::conditional(
                "ts",
                src,
                &Statement {
                    text: compact(&src[start..end]),
                    range: start..end,
                },
            )
        };
        let (branch, body) = read(end).unwrap();
        assert_eq!(branch, 1);
        assert_eq!(body[0].text, "x=y");
        for invalid in [end - 1, end + 1, src.rfind('}').unwrap() - 1] {
            assert!(matches!(read(invalid),Err(e) if e.contains("unsupported reference block")));
        }
    }

    #[test]
    fn synchronized_lambda_must_cover_the_entire_call() {
        for (suffix, valid) in [
            ("", true),
            ("()", false),
            ("(other)", false),
            (".also { other() }", false),
        ] {
            let src = format!("fun f() {{\n synchronized(this) {{ work() }}{suffix}\n}}");
            let tree = crate::conform::project::parse("kt", &src).unwrap();
            let start = src.find("synchronized").unwrap();
            let end = src.rfind('\n').unwrap();
            let call = tree
                .root_node()
                .named_descendant_for_byte_range(start, end)
                .unwrap();
            let mut lines = vec![];
            let result = statements(call.parent().unwrap(), &src, &mut lines);
            if valid {
                result.unwrap();
                assert_eq!(
                    lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(),
                    ["lock", "work()", "unlock"]
                );
            } else {
                assert!(result.is_err(), "{suffix}: {}", tree.root_node().to_sexp());
            }
        }
    }
}
