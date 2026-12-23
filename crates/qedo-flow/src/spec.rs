//! Reads one action and the invariants of a Qedo model as SMT terms.
//!
//! A constant that the `check` block sweeps stands for any whole number the
//! `assume` lines allow, so a proof covers every size of the model.
use crate::program::number;
use qedo_core::ast::{
    ActorItem, AssignOp, BinaryOp as B, CheckItem, DefDecl, Expr, ExprKind as E, Init, ItemKind,
    Param, Stmt, StmtKind, TypeExpr, TypeKind, UnaryOp as U, VarDecl,
};
use qedo_core::diagnostic::Severity;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Int,
    Bool,
}

type Terms = BTreeMap<String, String>;

#[derive(Clone, Debug)]
pub struct Slot {
    pub name: String,
    pub kind: Kind,
    bounds: Option<(Expr, Expr)>,
    init: Option<Expr>,
}

pub struct Spec {
    pub vars: Vec<Slot>,
    pub params: Vec<Slot>,
    /// Constants that stand for any whole number.
    pub swept: Vec<String>,
    /// Names of properties the proof does not use.
    pub skipped: Vec<String>,
    consts: BTreeMap<String, Expr>,
    defs: BTreeMap<String, DefDecl>,
    assumes: Vec<Expr>,
    invariants: Vec<Expr>,
    body: Vec<Stmt>,
}

/// The effect of the action on one state.
#[derive(Clone, Debug)]
pub struct Step {
    pub guard: String,
    pub post: Terms,
    /// The ranges and invariants the action must keep.
    pub valid: Vec<String>,
}

struct Scope<'a> {
    spec: &'a Spec,
    state: &'a Terms,
    locals: Vec<(String, (Kind, String))>,
    depth: usize,
}

fn and(a: &str, b: &str) -> String {
    format!("(and {a} {b})")
}

impl Spec {
    pub fn read(text: &str, action: &str) -> Result<Self, String> {
        let parsed = qedo_core::parse(text);
        if let Some(d) = parsed
            .diagnostics
            .iter()
            .find(|d| d.severity == Severity::Error)
        {
            return Err(format!("invalid model: {}", d.message));
        }
        let mut spec = Spec {
            vars: vec![],
            params: vec![],
            swept: vec![],
            skipped: vec![],
            consts: BTreeMap::new(),
            defs: BTreeMap::new(),
            assumes: vec![],
            invariants: vec![],
            body: vec![],
        };
        let mut found = false;
        let mut take = |spec: &mut Spec, key: String, params: &[Param], body: &[Stmt]| {
            if key == action {
                found = true;
                spec.params = params
                    .iter()
                    .map(|p| Slot::read(&p.name.name, &p.ty, None))
                    .collect::<Result<_, _>>()?;
                spec.body = body.to_vec();
            }
            Ok::<_, String>(())
        };
        let mut expects = vec![];
        for item in &parsed.model.items {
            match &item.kind {
                ItemKind::Const { name, value } => {
                    spec.consts.insert(name.name.clone(), value.clone());
                }
                ItemKind::Var(v) => spec.vars.push(Slot::var(v)?),
                ItemKind::Def(d) => {
                    spec.defs.insert(d.name.name.clone(), d.clone());
                }
                ItemKind::Action(a) => take(&mut spec, a.name.name.clone(), &a.params, &a.body)?,
                ItemKind::Actor(actor) => {
                    for member in &actor.items {
                        match member {
                            ActorItem::Action(a) => {
                                let key = format!("{}.{}", actor.name.name, a.name.name);
                                take(&mut spec, key, &a.params, &a.body)?;
                            }
                            ActorItem::Var(v) => {
                                return Err(format!(
                                    "{}.{} belongs to one actor copy",
                                    actor.name.name, v.name.name
                                ))
                            }
                            _ => {}
                        }
                    }
                }
                ItemKind::Assume(e) => spec.assumes.push(e.clone()),
                ItemKind::Expect { name, formula, .. } => expects.push((name, formula)),
                ItemKind::Check(items) => {
                    for item in items {
                        // `int in a..b` bounds the checker, not the model.
                        match item {
                            CheckItem::Sweep { name, .. } if name.name != "int" => {
                                spec.swept.push(name.name.clone())
                            }
                            _ => {}
                        }
                    }
                }
                ItemKind::Use { path, .. } => {
                    return Err(format!("cannot prove a model that uses {} yet", path.value))
                }
                ItemKind::Refines { path, .. } => {
                    spec.skipped.push(format!("refines {}", path.value));
                }
                _ => {}
            }
        }
        if !found {
            return Err(format!("the model has no action {action}"));
        }
        let state = spec.state("pre_");
        for (name, formula) in expects {
            let invariant = match &formula.kind {
                E::Unary {
                    op: U::Always,
                    operand,
                } => Some(operand),
                // Reachability is about the model alone.
                E::Unary {
                    op: U::Possible, ..
                } => continue,
                _ => None,
            };
            match invariant {
                Some(p) if spec.scope(&state, false).truth(p).is_ok() => {
                    spec.invariants.push((**p).clone())
                }
                _ => spec.skipped.push(name.value.clone()),
            }
        }
        Ok(spec)
    }

    /// Each variable as a symbol with this prefix.
    pub fn state(&self, prefix: &str) -> Terms {
        self.vars
            .iter()
            .map(|v| (v.name.clone(), format!("{prefix}{}", v.name)))
            .collect()
    }

    fn scope<'a>(&'a self, state: &'a Terms, params: bool) -> Scope<'a> {
        let locals = self
            .params
            .iter()
            .filter(|_| params)
            .map(|p| (p.name.clone(), (p.kind, format!("arg_{}", p.name))))
            .collect();
        Scope {
            spec: self,
            state,
            locals,
            depth: 0,
        }
    }

    pub fn initial(&self) -> Result<Terms, String> {
        let empty = Terms::new();
        self.vars
            .iter()
            .map(|v| {
                let init = v
                    .init
                    .as_ref()
                    .ok_or_else(|| format!("{} needs one initial value", v.name))?;
                let (_, term) = self.scope(&empty, false).term(init)?;
                Ok((v.name.clone(), term))
            })
            .collect()
    }

    pub fn constants(&self) -> Result<Vec<String>, String> {
        let empty = Terms::new();
        let mut scope = self.scope(&empty, false);
        self.assumes.iter().map(|e| scope.truth(e)).collect()
    }

    /// What holds in every state the proof considers.
    pub fn domain(&self, state: &Terms) -> Result<Vec<String>, String> {
        let mut terms = self.constants()?;
        terms.extend(self.valid(state)?);
        Ok(terms)
    }

    fn valid(&self, state: &Terms) -> Result<Vec<String>, String> {
        let mut scope = self.scope(state, false);
        let mut terms = vec![];
        for v in &self.vars {
            terms.extend(scope.range(v, &state[&v.name])?);
        }
        for e in &self.invariants {
            terms.push(scope.truth(e)?);
        }
        Ok(terms)
    }

    pub fn param_ranges(&self) -> Result<Vec<String>, String> {
        let empty = Terms::new();
        let mut scope = self.scope(&empty, false);
        let mut terms = vec![];
        for p in &self.params {
            terms.extend(scope.range(p, &format!("arg_{}", p.name))?);
        }
        Ok(terms)
    }

    pub fn step(&self, state: &Terms) -> Result<Step, String> {
        let mut post = state.clone();
        let mut guard = "true".to_owned();
        let mut valid = vec![];
        let mut locals = self.scope(state, true).locals;
        self.block(
            &self.body,
            "true",
            &mut post,
            &mut locals,
            &mut guard,
            &mut valid,
        )?;
        valid.extend(self.valid(&post)?);
        Ok(Step { guard, post, valid })
    }

    fn block(
        &self,
        body: &[Stmt],
        when: &str,
        state: &mut Terms,
        locals: &mut Vec<(String, (Kind, String))>,
        guard: &mut String,
        valid: &mut Vec<String>,
    ) -> Result<(), String> {
        let implied = |term: String| format!("(=> {when} {term})");
        for stmt in body {
            let mut scope = Scope {
                spec: self,
                state,
                locals: locals.clone(),
                depth: 0,
            };
            match &stmt.kind {
                StmtKind::When(e) => *guard = and(guard, &implied(scope.truth(e)?)),
                StmtKind::Let { names, value } if names.len() == 1 => {
                    let value = scope.term(value)?;
                    locals.push((names[0].name.clone(), value));
                }
                StmtKind::Assign { target, op, value } => {
                    let E::Name(name) = &target.kind else {
                        return Err("the action assigns to part of a variable".into());
                    };
                    let var = self
                        .vars
                        .iter()
                        .find(|v| v.name == name.name)
                        .ok_or_else(|| format!("{} is not a variable", name.name))?;
                    let (kind, value) = scope.term(value)?;
                    if kind != var.kind {
                        return Err(format!("{} gets a value of another type", var.name));
                    }
                    let old = &scope.state[&var.name];
                    let value = match op {
                        AssignOp::Set => value,
                        AssignOp::Add => format!("(+ {old} {value})"),
                        AssignOp::Sub => format!("(- {old} {value})"),
                    };
                    if let Some(range) = scope.range(var, &value)? {
                        valid.push(implied(range));
                    }
                    state.insert(var.name.clone(), value);
                }
                StmtKind::If {
                    branches,
                    otherwise,
                } => {
                    let mut tests = vec![];
                    for (test, _) in branches {
                        tests.push(scope.truth(test)?);
                    }
                    let empty = vec![];
                    let mut rest = when.to_owned();
                    let mut ends = vec![];
                    let bodies = branches.iter().map(|(_, b)| b);
                    let last = otherwise.as_ref().unwrap_or(&empty);
                    for (i, body) in bodies.chain([last]).enumerate() {
                        let when = match tests.get(i) {
                            Some(test) => and(&rest, test),
                            None => rest.clone(),
                        };
                        let mut end = state.clone();
                        let mut inner = locals.clone();
                        self.block(body, &when, &mut end, &mut inner, guard, valid)?;
                        ends.push(end);
                        if let Some(test) = tests.get(i) {
                            rest = and(&rest, &format!("(not {test})"));
                        }
                    }
                    let mut merged = ends.pop().unwrap_or_else(|| state.clone());
                    for (test, end) in tests.iter().zip(ends).rev() {
                        for (name, value) in end {
                            if merged[&name] != value {
                                let old = &merged[&name];
                                let value = format!("(ite {test} {value} {old})");
                                merged.insert(name, value);
                            }
                        }
                    }
                    *state = merged;
                }
                _ => return Err("the action uses a statement proofs do not support".into()),
            }
        }
        Ok(())
    }
}

impl Slot {
    fn read(name: &str, ty: &TypeExpr, init: Option<Expr>) -> Result<Self, String> {
        let (kind, bounds) = match &ty.kind {
            TypeKind::Named(n) if n.name == "bool" => (Kind::Bool, None),
            TypeKind::Named(n) if n.name == "int" => (Kind::Int, None),
            TypeKind::Range { lo, hi } => (Kind::Int, Some(((**lo).clone(), (**hi).clone()))),
            _ => return Err(format!("{name} must be a whole number or a truth value")),
        };
        Ok(Slot {
            name: name.into(),
            kind,
            bounds,
            init,
        })
    }

    fn var(v: &VarDecl) -> Result<Self, String> {
        let init = match &v.init {
            Some(Init::Value(e)) => Some(e.clone()),
            _ => None,
        };
        Self::read(&v.name.name, &v.ty, init)
    }
}

impl Scope<'_> {
    fn range(&mut self, slot: &Slot, value: &str) -> Result<Option<String>, String> {
        let Some((lo, hi)) = &slot.bounds else {
            return Ok(None);
        };
        Ok(Some(format!(
            "(<= {} {value} {})",
            self.int(lo)?,
            self.int(hi)?
        )))
    }

    fn int(&mut self, e: &Expr) -> Result<String, String> {
        match self.term(e)? {
            (Kind::Int, s) => Ok(s),
            _ => Err("expected a whole number".into()),
        }
    }

    fn truth(&mut self, e: &Expr) -> Result<String, String> {
        match self.term(e)? {
            (Kind::Bool, s) => Ok(s),
            _ => Err("expected a truth value".into()),
        }
    }

    fn name(&mut self, name: &str) -> Result<(Kind, String), String> {
        if let Some((_, value)) = self.locals.iter().rev().find(|(n, _)| n == name) {
            return Ok(value.clone());
        }
        if let Some(value) = self.state.get(name) {
            let var = self.spec.vars.iter().find(|v| v.name == name);
            let kind = var.map_or(Kind::Int, |v| v.kind);
            return Ok((kind, value.clone()));
        }
        if self.spec.swept.iter().any(|n| n == name) {
            return Ok((Kind::Int, format!("const_{name}")));
        }
        if let Some(value) = self.spec.consts.get(name) {
            return self.term(value);
        }
        self.call(name, &[])
    }

    fn call(&mut self, name: &str, args: &[&Expr]) -> Result<(Kind, String), String> {
        if let ("min" | "max", [a, b]) = (name, args) {
            let (a, b) = (self.int(a)?, self.int(b)?);
            let op = if name == "min" { "<=" } else { ">=" };
            return Ok((Kind::Int, format!("(ite ({op} {a} {b}) {a} {b})")));
        }
        let def = self
            .spec
            .defs
            .get(name)
            .filter(|d| d.params.len() == args.len())
            .ok_or_else(|| format!("proofs do not support {name}"))?;
        if self.depth > 32 {
            return Err(format!("{name} is recursive"));
        }
        let mut locals = vec![];
        for (p, arg) in def.params.iter().zip(args) {
            locals.push((p.name.name.clone(), self.term(arg)?));
        }
        let mut inner = Scope {
            spec: self.spec,
            state: self.state,
            locals,
            depth: self.depth + 1,
        };
        inner.term(&def.body)
    }

    fn term(&mut self, e: &Expr) -> Result<(Kind, String), String> {
        match &e.kind {
            E::Int(n) => Ok((Kind::Int, number(i128::from(*n)))),
            E::Bool(b) => Ok((Kind::Bool, b.to_string())),
            E::Name(n) => self.name(&n.name),
            E::Call { callee, args } => {
                let E::Name(name) = &callee.kind else {
                    return Err("proofs support calls by name only".into());
                };
                let args: Vec<_> = args.iter().map(|a| &a.value).collect();
                self.call(&name.name, &args)
            }
            E::Unary {
                op: U::Not,
                operand,
            } => Ok((Kind::Bool, format!("(not {})", self.truth(operand)?))),
            E::Unary {
                op: U::Neg,
                operand,
            } => Ok((Kind::Int, format!("(- {})", self.int(operand)?))),
            E::Cond {
                then,
                cond,
                otherwise,
            } => {
                let test = self.truth(cond)?;
                let (kind, a) = self.term(then)?;
                let (other, b) = self.term(otherwise)?;
                if kind != other {
                    return Err("both sides of a condition need one type".into());
                }
                Ok((kind, format!("(ite {test} {a} {b})")))
            }
            E::Binary { op, lhs, rhs } => self.binary(*op, lhs, rhs),
            _ => Err("proofs support whole numbers and truth values only".into()),
        }
    }

    fn binary(&mut self, op: B, lhs: &Expr, rhs: &Expr) -> Result<(Kind, String), String> {
        if let (
            B::In | B::NotIn,
            E::Binary {
                op: B::Range,
                lhs: lo,
                rhs: hi,
            },
        ) = (op, &rhs.kind)
        {
            let term = format!(
                "(<= {} {} {})",
                self.int(lo)?,
                self.int(lhs)?,
                self.int(hi)?
            );
            let term = if op == B::In {
                term
            } else {
                format!("(not {term})")
            };
            return Ok((Kind::Bool, term));
        }
        let (from, to, symbol) = match op {
            B::Add => (Kind::Int, Kind::Int, "+"),
            B::Sub => (Kind::Int, Kind::Int, "-"),
            B::Mul => (Kind::Int, Kind::Int, "*"),
            B::Lt => (Kind::Int, Kind::Bool, "<"),
            B::Le => (Kind::Int, Kind::Bool, "<="),
            B::Gt => (Kind::Int, Kind::Bool, ">"),
            B::Ge => (Kind::Int, Kind::Bool, ">="),
            B::And => (Kind::Bool, Kind::Bool, "and"),
            B::Or => (Kind::Bool, Kind::Bool, "or"),
            B::Implies => (Kind::Bool, Kind::Bool, "=>"),
            B::Eq | B::Ne => {
                let ((left, a), (right, b)) = (self.term(lhs)?, self.term(rhs)?);
                if left != right {
                    return Err("compares two types".into());
                }
                let symbol = if op == B::Eq { "=" } else { "distinct" };
                return Ok((Kind::Bool, format!("({symbol} {a} {b})")));
            }
            _ => return Err(format!("proofs do not support the operator {op:?}")),
        };
        let (a, b) = if from == Kind::Int {
            (self.int(lhs)?, self.int(rhs)?)
        } else {
            (self.truth(lhs)?, self.truth(rhs)?)
        };
        Ok((to, format!("({symbol} {a} {b})")))
    }
}
