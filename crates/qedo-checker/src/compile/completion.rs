//! Complete against a temporary AST with a single cursor identifier. The
//! actual document is never compiled to a state graph for this query.
use super::*;
use qedo_core::{
    lexer::{lex, TokenKind as T},
    LineIndex,
};

#[derive(Default)]
pub(super) struct Probe {
    pos: u32,
    seen: bool,
    owner: String,
    receiver: Ty,
    expected: Ty,
    locals: HashMap<String, Option<Id>>,
}

impl Index {
    pub(super) fn capture(&mut self, cx: &Cx, n: &Ident, receiver: Ty) {
        let Some(p) = self.probe.as_mut().filter(|p| p.pos == n.span.start) else {
            return;
        };
        p.seen = true;
        p.receiver = receiver;
        p.owner = self.owner.clone();
        for scope in &cx.scopes {
            for (name, binding) in scope {
                if let Bind::Local(slot, k) = binding {
                    p.locals.insert(
                        name.clone(),
                        (*k != BindKind::Expired).then_some(self.locals[*slot as usize]),
                    );
                }
            }
        }
    }
    pub(super) fn expect_at(&mut self, e: &Expr, t: Ty) {
        if let Some(p) = self.probe.as_mut().filter(|p| p.pos == e.span.start) {
            p.expected = t;
        }
    }
    fn canonical<'a>(&'a self, mut t: &'a str) -> &'a str {
        for _ in 0..self.aliases.len() {
            let Some(next) = self.aliases.get(t) else {
                break;
            };
            t = next;
        }
        t
    }
}

pub struct Candidate {
    pub name: String,
    pub kind: &'static str,
    pub ty: Ty,
    pub line: usize,
    pub preferred: bool,
}
pub struct Completions {
    pub context: &'static str,
    pub keywords: Vec<&'static str>,
    pub symbols: Vec<Candidate>,
    pub expected: Ty,
}

fn context(parents: &[T], line: &[T]) -> (&'static str, &'static [&'static str]) {
    let first = line.first().copied();
    let last = line.last().copied();
    let parent = parents.last().copied();
    if last == Some(T::Dot) {
        return ("member", &[]);
    }
    if line.is_empty() {
        return match parent {
            None => (
                "top",
                &[
                    "model",
                    "const",
                    "type",
                    "var",
                    "def",
                    "action",
                    "actor",
                    "channel",
                    "expect",
                    "scenario",
                    "monitor",
                    "assume",
                    "done when",
                    "fair",
                    "strongly fair",
                    "view",
                    "check",
                    "use",
                ],
            ),
            Some(T::Actor) => (
                "actor",
                &[
                    "var", "def", "action", "process", "on", "timer", "ignore", "defer",
                ],
            ),
            Some(T::Monitor) => ("monitor", &["var", "on", "assert", "pending when"]),
            Some(T::View) => ("view", &["show", "group", "state when"]),
            Some(T::Check) => (
                "check",
                &[
                    "max depth",
                    "max states",
                    "symmetry",
                    "skip orders",
                    "explore only where",
                ],
            ),
            Some(T::Match) => ("case", &["case"]),
            _ if parents.contains(&T::Process) => (
                "process",
                &[
                    "when",
                    "let",
                    "pick",
                    "if",
                    "for",
                    "match",
                    "loop",
                    "then",
                    "assert",
                    "send",
                    "receive",
                    "broadcast",
                    "stop",
                    "fail",
                    "spawn",
                ],
            ),
            _ => (
                "statement",
                &[
                    "when",
                    "let",
                    "pick",
                    "if",
                    "for",
                    "match",
                    "assert",
                    "send",
                    "receive",
                    "broadcast",
                    "fail",
                    "spawn",
                ],
            ),
        };
    }
    if matches!(first, Some(T::Var | T::Channel | T::Action | T::Def))
        && last == Some(T::Colon)
        && !line.contains(&T::Assign)
    {
        return ("type", &["bool", "int", "map", "list", "set"]);
    }
    if first == Some(T::Type) && last == Some(T::Assign) {
        return ("type", &["bool", "int", "map", "list", "set"]);
    }
    if last == Some(T::On) && matches!(first, Some(T::Send | T::Broadcast))
        || last == Some(T::From) && matches!(first, Some(T::Receive | T::On))
    {
        return ("channel", &[]);
    }
    if last == Some(T::As) && parent == Some(T::View) {
        return (
            "widget",
            &[
                "colours",
                "state colours",
                "chip colours",
                "transition",
                "bars",
                "card",
                "queue",
                "colour",
            ],
        );
    }
    if line.len() == 1 {
        match first {
            Some(
                T::Var
                | T::Type
                | T::Def
                | T::Const
                | T::Action
                | T::Actor
                | T::Channel
                | T::Then
                | T::Let
                | T::Pick
                | T::Model
                | T::Expect
                | T::Scenario
                | T::For
                | T::Monitor,
            ) => return ("name", &[]),
            Some(T::Send | T::Broadcast | T::Receive | T::On | T::Case) => return ("message", &[]),
            _ => {}
        }
    }
    if first == Some(T::Actor) && line.len() == 2 {
        return ("modifier", &["count", "in", "pool", "is"]);
    }
    if first == Some(T::Expect) && last == Some(T::Colon) {
        return (
            "property",
            &[
                "always",
                "possible",
                "eventually",
                "never",
                "conserved",
                "for each",
                "all",
                "some",
                "not",
            ],
        );
    }
    if matches!(
        last,
        Some(T::Ident | T::RParen | T::RBracket | T::True | T::False | T::Int)
    ) {
        return match first {
            Some(T::Send | T::Broadcast) if !line.contains(&T::On) => ("operator", &["on"]),
            Some(T::Receive | T::On) if !line.contains(&T::From) => ("operator", &["from"]),
            Some(T::For | T::All | T::KwSome) if !line.contains(&T::In) => ("operator", &["in"]),
            Some(T::Pick) if !line.contains(&T::From) => ("operator", &["from"]),
            Some(T::Channel) if line.contains(&T::Colon) => ("operator", &["max"]),
            _ if parent == Some(T::View) => ("operator", &["as"]),
            _ => ("operator", &["and", "or", "implies", "in", "is", "mod"]),
        };
    }
    (
        "expression",
        &[
            "true", "false", "not", "none", "all", "some", "map", "fold", "choose", "enabled",
        ],
    )
}

/// The part of a `fair` line from its last `for each` on, if the cursor comes
/// before the `:` of that `for each`.
fn for_each(line: &[T]) -> Option<&[T]> {
    let mut start = None;
    // `all x in S:` in a `where` has a `:` of its own.
    let mut inner = 0;
    for (i, t) in line.iter().enumerate() {
        match t {
            T::For if start.is_none() => start = Some(i),
            T::All | T::KwSome | T::Map if start.is_some() => inner += 1,
            T::Colon if inner > 0 => inner -= 1,
            T::Colon => start = None,
            _ => {}
        }
    }
    start.map(|i| &line[i..])
}

/// The same as [`context`] in a line that starts with `fair`.
fn fair_context(line: &[T]) -> (&'static str, &'static [&'static str]) {
    if let Some(part) = for_each(line) {
        return match part {
            [_] | [_, _] => ("name", &[]),
            [.., T::Comma] if !part.contains(&T::In) => ("name", &[]),
            _ => context(&[], part),
        };
    }
    match line {
        [] => ("operator", &["fair"]),
        [_] => ("operator", &["for each"]),
        [.., T::Dot] => ("member", &[]),
        [.., T::Colon | T::Or] | [.., T::Colon | T::Or, T::LParen] => ("fair", &[]),
        [.., T::Ident | T::RParen | T::RBracket] => ("operator", &["or"]),
        _ => context(&[], line),
    }
}

// The lexer supplies logical lines (including multiline parentheses) and
// indentation. A marker swallowed by a string or comment has no token.
pub fn complete(src: &str, from: usize, to: usize) -> Option<Completions> {
    const HOLE: &str = "__qedo_cursor";
    let before = src.get(..from)?;
    let after = src.get(to..)?;
    if to < from {
        return None;
    }
    let (tokens, _) = lex(&format!("{before}{HOLE}"));
    let mut parents = Vec::new();
    let mut line = Vec::new();
    let mut prior = T::Eof;
    let mut closes = Vec::new();
    let mut branch = false;
    let mut found = false;
    let mut head = from;
    for token in tokens {
        if token.span.start as usize == from && token.kind == T::Ident {
            found = true;
            break;
        }
        match token.kind {
            T::Indent => parents.push(prior),
            T::Dedent => {
                branch = matches!(parents.pop(), Some(T::If | T::Elif));
            }
            T::Newline => {
                prior = line.first().copied().unwrap_or(T::Eof);
                line.clear();
            }
            t => {
                if line.is_empty() {
                    head = token.span.start as usize;
                }
                match t {
                    T::LParen => closes.push(')'),
                    T::LBracket => closes.push(']'),
                    T::LBrace => closes.push('}'),
                    T::RParen | T::RBracket | T::RBrace => {
                        closes.pop();
                    }
                    _ => {}
                }
                line.push(t);
            }
        }
    }
    if !found {
        return None;
    }
    let top = before[head..].split(|c: char| !(c.is_alphanumeric() || c == '_'));
    let mut top = top.filter(|word| !word.is_empty());
    let word = top.next();
    let strongly = word == Some("strongly");
    let fair = parents.is_empty() && !line.is_empty() && (strongly || word == Some("fair"));
    let words_of_fair = &line[usize::from(strongly).min(line.len())..];
    // Where the actions are, and not the values of `for each`.
    let steps = fair && for_each(words_of_fair).is_none();
    let (mode, words) = match fair {
        true => fair_context(words_of_fair),
        false => context(&parents, &line),
    };
    let mut result = Completions {
        context: mode,
        keywords: words.to_vec(),
        symbols: vec![],
        expected: None,
    };
    if branch && matches!(mode, "statement" | "process") {
        result.keywords.extend(["elif", "else"]);
    }
    if matches!(
        mode,
        "name" | "operator" | "modifier" | "widget" | "actor" | "monitor" | "top"
    ) {
        return Some(result);
    }
    let statement = matches!(mode, "process" | "statement");
    let replacement = if statement {
        "assert "
    } else if mode == "view" {
        "show placeholder = "
    } else {
        ""
    };
    let insert_at = if mode == "member"
        && !fair
        && line.first() == Some(&T::Ident)
        && !line.contains(&T::Assign)
    {
        head
    } else {
        from
    };
    let prefix = if insert_at != from {
        if parents.is_empty() {
            "def __probe = "
        } else {
            "assert "
        }
    } else {
        replacement
    };
    let start = format!(
        "{}{}{}{HOLE}",
        &before[..insert_at],
        prefix,
        &before[insert_at..]
    );
    let pos = (from + prefix.len()) as u32;
    let parse_at = |s: &str| {
        let parsed = qedo_core::parse(s);
        index(
            s,
            &parsed.model,
            Some(Probe {
                pos,
                ..Probe::default()
            }),
        )
    };
    let mut text = format!("{start}{after}");
    let mut r = parse_at(&text);
    if !r.probe.as_ref()?.seen {
        // Complete a dangling expression or header, retaining later
        // declarations and the original line numbers.
        let suffix = after.find('\n').map_or("", |n| &after[n..]);
        let closing: String = closes.iter().rev().collect();
        let tail = match line.first() {
            _ if fair && !steps => ": __action",
            Some(T::If | T::Elif | T::For) => ": assert true",
            Some(T::Send | T::Broadcast) if !line.contains(&T::On) => " on __channel",
            Some(T::Receive) if !line.contains(&T::From) => " from __channel",
            _ => "",
        };
        text = format!("{start}{closing}{tail}{suffix}");
        r = parse_at(&text);
    }
    let p = r.probe.take()?;
    let lines = LineIndex::new(&text);
    let mut visible: HashMap<&str, Option<Id>> = HashMap::new();
    if mode == "member" {
        let Some(t) = p.receiver.as_deref() else {
            return Some(result);
        };
        let owner = r.canonical(t);
        if let Some(fields) = r.fields.get(owner) {
            for (name, t) in fields {
                result.symbols.push(Candidate {
                    name: name.to_owned(),
                    kind: "field",
                    ty: t.clone(),
                    line: r.names.get("").and_then(|g| g.get(owner)).map_or(0, |id| {
                        lines.line_col(&text, r.symbols[*id].declaration.start).0
                    }),
                    preferred: true,
                });
            }
        }
        if let Some(table) = r.names.get(owner) {
            for (name, &id) in table {
                visible.insert(name, Some(id));
            }
            if !steps {
                result.keywords.push("id");
            }
        }
    } else {
        for scope in ["", p.owner.as_str()] {
            if let Some(table) = r.names.get(scope) {
                for (name, &id) in table {
                    visible.insert(name, Some(id));
                }
            }
        }
        if !p.owner.is_empty()
            && !p.owner.starts_with('#')
            && matches!(mode, "expression" | "property")
        {
            result.keywords.push("me");
        }
        for (name, id) in &p.locals {
            visible.insert(name, *id);
        }
    }
    result.expected = p.expected.map(|t| r.canonical(&t).to_owned());
    if mode == "expression" && result.expected.is_none() {
        for &(name, _, _, _) in super::super::expr::BUILTINS {
            if !visible.contains_key(name) {
                result.symbols.push(Candidate {
                    name: name.into(),
                    kind: "builtin",
                    ty: None,
                    line: 0,
                    preferred: false,
                });
            }
        }
    }
    for (name, id) in visible {
        let Some(id) = id else { continue };
        let s = &r.symbols[id];
        // The probe lives in an expression or a private receiver context.
        // User declarations with the same spelling are still valid candidates.
        if s.ambiguous {
            continue;
        }
        let keep = match mode {
            "type" => matches!(s.kind, "type" | "actor" | "const"),
            "channel" => s.kind == "channel",
            "message" | "case" => s.kind == "state",
            "member" if steps => s.kind == "action",
            "fair" => matches!(s.kind, "action" | "actor" | "local"),
            "member" => matches!(s.kind, "var" | "action" | "then" | "timer"),
            "process" | "statement" => s.kind == "var",
            "check" => s.kind == "const",
            "view" => true,
            _ => !matches!(s.kind, "action" | "then" | "type"),
        };
        if !keep {
            continue;
        }
        let preferred =
            s.ty.as_ref()
                .is_some_and(|t| Some(r.canonical(t)) == result.expected.as_deref());
        if s.kind == "state" && result.expected.is_some() && !preferred {
            continue;
        }
        result.symbols.push(Candidate {
            name: name.to_owned(),
            kind: s.kind,
            ty: s.ty.clone(),
            line: lines.line_col(&text, s.declaration.start).0,
            preferred,
        });
    }
    if result.expected.as_deref() == Some("bool") {
        result.keywords = vec!["true", "false", "not"];
    }
    if result.expected.is_some() && result.expected.as_deref() != Some("bool") {
        result.keywords.clear();
    }
    result.symbols.sort_by(|a, b| {
        b.preferred
            .cmp(&a.preferred)
            .then_with(|| a.name.cmp(&b.name))
    });
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn query(src: &str) -> Completions {
        complete(src, src.len(), src.len()).expect("completion context")
    }
    fn has(q: &Completions, key: &str) -> bool {
        q.symbols.iter().any(|s| s.name == key)
    }
    #[test]
    fn scope_and_expiration() {
        let q=query("var total: 0..2 = 0\nactor A:\n    var hidden: bool = false\nactor B:\n    var own: bool = true\n    process:\n        for i in 1..2:\n            let temp = i\n            then doneReading\n            if true:\n                let inner = i\n                assert ");
        for name in ["i", "inner", "total", "own", "len"] {
            assert!(has(&q, name), "{name}");
        }
        assert!(!has(&q, "hidden") && !has(&q, "temp"));
    }
    #[test]
    fn incomplete_members_and_expected_type() {
        let base="type Phase = ready | waiting\ntype Msg = Ping | Pong\nactor Client count 2:\n    var state: Phase = ready\n";
        for expr in ["Client[1].", "(all c in Client: c."] {
            let q = query(&format!("{base}expect \"test\": always {expr}"));
            assert_eq!(q.context, "member");
            assert!(has(&q, "state") && !has(&q, "Client"));
        }
        let q = query(&format!(
            "{base}expect \"test\": always Client[1].state == "
        ));
        assert_eq!(q.expected.as_deref(), Some("Phase"));
        assert!(has(&q, "ready") && has(&q, "waiting") && !has(&q, "Ping"));
        let q = query("type Phase = idle | busy\nvar state: Phase = ");
        assert!(q.symbols.iter().any(|s| s.name == "idle" && s.preferred));
    }
    #[test]
    fn fair_lines() {
        let base =
            "var x: 0..1 = 0\naction Go:\n    x = 1\nactor Kid count 2:\n    var n: 0..1 = 0\n    \
            action Up:\n        n = 1\n    process:\n        n = 0\n        then wait\n";
        let at = |line: &str| query(&format!("{base}{line}"));
        let names =
            |line: &str| -> Vec<String> { at(line).symbols.into_iter().map(|s| s.name).collect() };
        for strongly in ["", "strongly "] {
            let line = |text: &str| format!("{strongly}{text}");
            assert_eq!(names(&line("fair: ")), ["Go", "Kid"]);
            assert_eq!(names(&line("fair: Go or ")), ["Go", "Kid"]);
            assert_eq!(names(&line("fair: Kid[1].")), ["Up"]);
            assert_eq!(names(&line("fair:Go or ")), ["Go", "Kid"]);
            assert_eq!(names(&line("fair: (")), ["Go", "Kid"]);
            assert_eq!(names(&line("fair for each k in Kid: ")), ["Go", "Kid", "k"]);
            assert_eq!(names(&line("fair for each k in Kid: k.")), ["Up"]);
            assert!(names(&line("fair for each k in ")).contains(&"Kid".to_owned()));
            assert_eq!(at(&line("fair ")).keywords, ["for each"]);
            assert_eq!(at(&line("fair for each k ")).keywords, ["in"]);
            assert_eq!(at(&line("fair for each ")).context, "name");
            assert_eq!(at(&line("fair: Go ")).keywords, ["or"]);
            assert_eq!(at(&line("fair: Kid[1] ")).keywords, ["or"]);
            assert!(at(&line("fair: Kid[1].")).keywords.is_empty());
        }
        assert_eq!(at("strongly ").keywords, ["fair"]);
        // A `where` is a condition, up to its own `:`.
        let each = "fair for each k in Kid where ";
        for part in [
            "",
            "k == Kid[1] or ",
            "all j in Kid: ",
            "k == Kid[1] or (k.n == 0 or ",
        ] {
            let q = at(&format!("{each}{part}"));
            assert_eq!(q.context, "expression", "{part}");
            assert!(has(&q, "k") && has(&q, "Kid"), "{part}");
        }
        assert!(names(&format!("{each}k.")).contains(&"n".to_owned()));
        let all = "all j in Kid: j == k: ";
        assert_eq!(names(&format!("{each}{all}")), ["Go", "Kid", "k"]);
        // Each `for each` is the same.
        let two = "fair for each k in Kid: for each ";
        assert_eq!(at(two).context, "name");
        assert_eq!(at(&format!("{two}j ")).keywords, ["in"]);
        assert_eq!(at(&format!("{two}j, ")).context, "name");
        assert_eq!(at(&format!("{two}i, j ")).keywords, ["in"]);
        assert_eq!(names(&format!("{two}j in Kid: j.")), ["Up"]);
        // These lines come before what they name, too.
        let first = "fair: ";
        let q = complete(&format!("{first}\n{base}"), first.len(), first.len()).unwrap();
        assert!(has(&q, "Go") && !has(&q, "x"));
        // Elsewhere it is a name.
        let q = query("var fair: 0..1 = 0\naction Go:\n    fair ");
        assert!(q.keywords.contains(&"or"), "{:?}", q.keywords);
    }
    #[test]
    fn context_and_suppression() {
        assert!(query("actor A:\n    ").keywords.contains(&"process"));
        assert!(query("actor A:\n    process:\n        ")
            .keywords
            .contains(&"then"));
        assert!(!query("action Go:\n    ").keywords.contains(&"then"));
        assert!(query("action Go:\n    if true:\n        assert true\n    ")
            .keywords
            .contains(&"else"));
        for s in ["# no suggestions", "expect \"description ", "model \"#"] {
            assert!(complete(s, s.len(), s.len()).is_none());
        }
    }
}
