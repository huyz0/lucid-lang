//! Extract deterministic, finite models from standalone host-language comments.
//! All post-state expressions are evaluated before the first assignment.
use super::bind::ident;
use qedo_core::ast::{BinaryOp as B, Expr, ExprKind as E, UnaryOp as U};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Type {
    Int,
    Bool,
}
type Vars = BTreeMap<String, Type>;

fn expression(src: &str, vars: &Vars, post: bool, expected: Type) -> Result<String, String> {
    let (expr, diags) = qedo_core::parse_expr(src);
    if let Some(d) = diags.first() {
        return Err(d.message.clone());
    }
    let expr = expr.ok_or("missing expression")?;
    let mut edits = Vec::new();
    let ty = infer(&expr, vars, post, &mut edits)?;
    if ty != expected {
        return Err(format!("expected {expected:?}, found {ty:?}"));
    }
    // Spans are byte offsets in this one expression. Preserve precedence and spelling.
    let mut text = src.to_owned();
    for (span, name) in edits.into_iter().rev() {
        text.replace_range(span.range(), &name)
    }
    Ok(text)
}

fn infer(
    expr: &Expr,
    vars: &Vars,
    post: bool,
    edits: &mut Vec<(qedo_core::Span, String)>,
) -> Result<Type, String> {
    use Type::*;
    let lookup = |name: &str| {
        vars.get(name)
            .copied()
            .ok_or_else(|| format!("unknown variable {name}"))
    };
    match &expr.kind {
        E::Int(_) => Ok(Int),
        E::Bool(_) => Ok(Bool),
        E::Name(n) if !post => lookup(&n.name),
        E::Name(n) => Err(format!("use old({}) to read the pre-state", n.name)),
        E::Call { callee, args }
            if post && matches!(&callee.kind, E::Name(n) if n.name == "old") =>
        {
            if let [arg] = args.as_slice() {
                if let (None, E::Name(n)) = (&arg.name, &arg.value.kind) {
                    edits.push((expr.span, n.name.clone()));
                    return lookup(&n.name);
                }
            }
            Err("old expects one variable".into())
        }
        E::Unary { op, operand } => {
            let t = infer(operand, vars, post, edits)?;
            match (op, t) {
                (U::Neg, Int) | (U::Not, Bool) => Ok(t),
                _ => Err("invalid unary operator or operand".into()),
            }
        }
        E::Binary { op, lhs, rhs } => {
            let a = infer(lhs, vars, post, edits)?;
            let b = infer(rhs, vars, post, edits)?;
            match (op, a, b) {
                (B::Add | B::Sub | B::Mul | B::Div | B::Mod, Int, Int) => Ok(Int),
                (B::Eq | B::Ne, _, _) if a == b => Ok(Bool),
                (B::Lt | B::Le | B::Gt | B::Ge, Int, Int)
                | (B::And | B::Or | B::Implies, Bool, Bool) => Ok(Bool),
                _ => Err(format!("invalid {op:?} operands {a:?} and {b:?}")),
            }
        }
        E::Cond {
            then,
            cond,
            otherwise,
        } => {
            let t = infer(then, vars, post, edits)?;
            if infer(cond, vars, post, edits)? != Bool || infer(otherwise, vars, post, edits)? != t
            {
                return Err("invalid conditional expression".into());
            }
            Ok(t)
        }
        _ => Err("unsupported contract expression".into()),
    }
}

fn integer(s: &str) -> Result<i32, String> {
    s.trim()
        .parse()
        .map_err(|_| format!("expected a signed 32-bit integer, found {s}"))
}

#[derive(Default)]
struct Action {
    location: String,
    owner: String,
    name: String,
    guard: Option<String>,
    writes: Vec<(String, String)>,
    covered: BTreeSet<String>,
}

#[derive(Default)]
struct Contract {
    name: String,
    vars: Vars,
    declarations: Vec<String>,
    actors: Vec<(String, String)>,
    actions: Vec<Action>,
    done: Option<String>,
    properties: Vec<String>,
    labels: BTreeSet<String>,
}

impl Contract {
    fn variable(&mut self, body: &str) -> Result<(), String> {
        let (name, rest) = body
            .split_once(':')
            .ok_or("expected name: type = initial")?;
        let name = name.trim();
        let (ty, init) = rest.split_once('=').ok_or("missing initial value")?;
        let (ty, init) = (ty.trim(), init.trim());
        let (kind, decl) = if ty == "bool" && matches!(init, "true" | "false") {
            (Type::Bool, format!("bool = {init}"))
        } else {
            let (lo, hi) = ty
                .split_once("..")
                .ok_or("expected a finite integer range or bool with true/false")?;
            let (lo, hi, n) = (integer(lo)?, integer(hi)?, integer(init)?);
            if !(lo..=hi).contains(&n) {
                return Err("initial value outside range".into());
            }
            (Type::Int, format!("{lo}..{hi} = {n}"))
        };
        if !ident(name) || self.vars.insert(name.into(), kind).is_some() {
            return Err(format!("invalid or duplicate variable {name}"));
        }
        self.declarations.push(format!("var {name}: {decl}"));
        Ok(())
    }

    fn directive(&mut self, location: &str, src: &str) -> Result<(), String> {
        let (tag, body) = src
            .split_once(char::is_whitespace)
            .ok_or("missing directive arguments")?;
        let body = body.trim();
        let words: Vec<_> = body.split_whitespace().collect();
        if words.is_empty() {
            return Err(format!("missing arguments for {tag}"));
        }
        match tag {
            "package" | "reset" | "observe" | "state" | "field" | "ignore" | "commit" | "yield" => {
                return Ok(())
            }
            "model"
                if self.name.is_empty() && words.len() <= 2 && words.iter().all(|x| ident(x)) =>
            {
                self.name = words[0].into()
            }
            "var" => self.variable(body)?,
            "actor" => {
                let (name, count) = match words.as_slice() {
                    [name] => (*name, String::new()),
                    [name, "count", n] if integer(n)? > 0 => {
                        (*name, format!(" count {}", integer(n)?))
                    }
                    _ => return Err("expected actor Name [count N]".into()),
                };
                if !ident(name) || self.actors.iter().any(|(a, _)| a == name) {
                    return Err(format!("invalid or duplicate actor {name}"));
                }
                self.actors.push((name.into(), count));
            }
            "action" if words.len() == 1 || (words.len() == 2 && ident(words[1])) => {
                let (owner, name) = words[0].split_once('.').unwrap_or(("", words[0]));
                if !ident(name)
                    || words[0].starts_with('.')
                    || (!owner.is_empty() && !self.actors.iter().any(|(a, _)| a == owner))
                    || self
                        .actions
                        .iter()
                        .any(|a| a.owner == owner && a.name == name)
                {
                    return Err(format!(
                        "invalid or duplicate action {} (declare actors first)",
                        words[0]
                    ));
                }
                self.actions.push(Action {
                    location: location.to_owned(),
                    owner: owner.into(),
                    name: name.into(),
                    ..Action::default()
                });
            }
            "enabled" | "ensures" | "unchanged" => {
                let a = self.actions.last_mut().ok_or("declare an action first")?;
                if tag == "enabled" {
                    if a.guard.is_some() {
                        return Err("duplicate enabled guard".into());
                    }
                    a.guard = Some(expression(body, &self.vars, false, Type::Bool)?);
                } else if tag == "ensures" {
                    let (name, value) = body
                        .split_once("==")
                        .ok_or("expected variable == expression")?;
                    let name = name.trim();
                    let ty = *self
                        .vars
                        .get(name)
                        .ok_or_else(|| format!("unknown variable {name}"))?;
                    if !a.covered.insert(name.into()) {
                        return Err(format!("duplicate effect for {name}"));
                    }
                    a.writes
                        .push((name.into(), expression(value.trim(), &self.vars, true, ty)?));
                } else {
                    for name in words {
                        if !self.vars.contains_key(name) || !a.covered.insert(name.into()) {
                            return Err(format!("unknown or duplicate effect for {name}"));
                        }
                    }
                }
            }
            "done" if self.done.is_none() => {
                self.done = Some(expression(body, &self.vars, false, Type::Bool)?)
            }
            "invariant" | "possible" => {
                let (label, expr) = body
                    .split_once(':')
                    .ok_or("expected \"property name\": predicate")?;
                let label = label
                    .trim()
                    .strip_prefix('"')
                    .and_then(|s| s.strip_suffix('"'))
                    .ok_or("expected quoted property name")?;
                if label.is_empty()
                    || label.contains(['"', '\\'])
                    || !self.labels.insert(label.into())
                {
                    return Err("invalid or duplicate property label".into());
                }
                let pred = expression(expr.trim(), &self.vars, false, Type::Bool)?;
                let op = if tag == "invariant" {
                    "always"
                } else {
                    "possible"
                };
                self.properties
                    .push(format!("expect \"{label}\": {op} {pred}"));
            }
            _ => return Err(format!("unknown, malformed or duplicate directive {tag}")),
        }
        Ok(())
    }

    fn render(&self) -> Result<String, String> {
        if self.name.is_empty() || self.vars.is_empty() || self.actions.is_empty() {
            return Err("inline model requires model, var and action directives".into());
        }
        let mut out = format!(
            "model \"{}\"\n\n{}\n",
            self.name,
            self.declarations.join("\n")
        );
        let mut prefix = String::from("qedoNext");
        while self.vars.keys().any(|s| s.starts_with(&prefix))
            || self.actors.iter().any(|(s, _)| s.starts_with(&prefix))
            || self.actions.iter().any(|a| a.name.starts_with(&prefix))
        {
            prefix.push('X')
        }
        let top = (String::new(), String::new());
        for (owner, count) in std::iter::once(&top).chain(&self.actors) {
            let indent = if owner.is_empty() {
                ""
            } else {
                if !self.actions.iter().any(|a| &a.owner == owner) {
                    return Err(format!("actor {owner} has no actions"));
                }
                out.push_str(&format!("\nactor {owner}{count}:\n"));
                "    "
            };
            for a in self.actions.iter().filter(|a| &a.owner == owner) {
                let guard = a.guard.as_ref().ok_or_else(|| {
                    format!(
                        "{}: {} needs enabled (use true if unconditional)",
                        a.location, a.name
                    )
                })?;
                for name in self.vars.keys() {
                    if !a.covered.contains(name) {
                        return Err(format!(
                            "{}: {} must specify ensures or unchanged for {name}",
                            a.location, a.name
                        ));
                    }
                }
                out.push_str(&format!(
                    "{indent}action {}:\n{indent}    when {guard}\n",
                    a.name
                ));
                // Qedo assignment is sequential. Evaluate all right sides first, including swaps.
                for (i, (_, value)) in a.writes.iter().enumerate() {
                    out.push_str(&format!("{indent}    let {prefix}{i} = {value}\n"));
                }
                for (i, (name, _)) in a.writes.iter().enumerate() {
                    out.push_str(&format!("{indent}    {name} = {prefix}{i}\n"));
                }
            }
        }
        if let Some(done) = &self.done {
            out.push_str(&format!("\ndone when {done}\n"))
        }
        if !self.properties.is_empty() {
            out.push_str(&format!("\n{}\n", self.properties.join("\n")))
        }
        Ok(out)
    }
}

/// Extract and compile the model before returning any source to the caller.
pub fn extract(source: &str) -> Result<String, String> {
    extract_directives(source.lines().enumerate().filter_map(|(i, line)| {
        Some((
            format!("line {}", i + 1),
            line.trim().strip_prefix("// @qedo.")?,
        ))
    }))
}

/// Keep original file locations through ordering and delayed frame checks.
pub(super) fn extract_directives<'a>(
    lines: impl IntoIterator<Item = (String, &'a str)>,
) -> Result<String, String> {
    let mut contract = Contract::default();
    for (location, body) in lines {
        contract
            .directive(&location, body)
            .map_err(|e| format!("{location}: {e}"))?;
    }
    let out = contract.render()?;
    let parsed = qedo_core::parse(&out);
    let diagnostics = if parsed.has_errors() {
        parsed.diagnostics
    } else {
        match crate::compile::compile(&out, &parsed.model) {
            Ok(_) => return Ok(out),
            Err(ds) => ds,
        }
    };
    Err(format!(
        "generated model:\n{}",
        diagnostics
            .iter()
            .map(|d| d.render(&out))
            .collect::<Vec<_>>()
            .join("\n")
    ))
}
