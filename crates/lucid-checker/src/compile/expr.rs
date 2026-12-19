//! Expressions, patterns, assignment targets, channel references and events.

use super::{Bind, BindKind, Compiler, Cx, G};
use crate::ir::*;
use crate::ty::Ty;
use crate::value::Value;
use lucid_core::ast::{self, BinaryOp, ExprKind, ItemKind, QuantKind, UnaryOp};

fn builtin(name: &str) -> Option<(Builtin, usize, usize)> {
    use Builtin::*;
    Some(match name {
        "len" => (Len, 1, 1),
        "min" => (Min, 1, 2),
        "max" => (Max, 1, 2),
        "abs" => (Abs, 1, 1),
        "first" => (First, 1, 1),
        "last" => (Last, 1, 1),
        "rest" => (Rest, 1, 1),
        "append" => (Append, 2, 2),
        "with" => (With, 2, 2),
        "without" => (Without, 2, 2),
        "keys" => (Keys, 1, 1),
        "values" => (Values, 1, 1),
        "range" => (Range, 2, 2),
        "powerset" => (Powerset, 1, 1),
        "closure" => (Closure, 1, 1),
        "reachable" => (Reachable, 3, 3),
        _ => return None,
    })
}

impl Compiler<'_> {
    fn lit(&self, v: Value, e: &ast::Expr) -> E {
        E::new(K::Lit(v), e.span)
    }

    fn bad(&mut self, e: &ast::Expr, msg: impl Into<String>) -> E {
        self.error(e.span, msg);
        E::new(K::Lit(Value::None), e.span)
    }

    pub fn expr(&mut self, cx: &mut Cx, e: &ast::Expr) -> E {
        let span = e.span;
        let b = |x: E| Box::new(x);
        let k = match &e.kind {
            ExprKind::Int(i) => K::Lit(Value::Int(*i)),
            ExprKind::Bool(v) => K::Lit(Value::Bool(*v)),
            ExprKind::None => K::Lit(Value::None),
            ExprKind::Str(_) => {
                return self.bad(e, "text in quotes is only used for names of models and properties")
            }
            ExprKind::Name(n) => return self.name(cx, n, e),
            ExprKind::Field { base, field } => {
                if let Some(a) = self.static_actor(cx, base) {
                    let scope = &self.actor_scopes[a as usize];
                    if field.name != "id" && !scope.vars.contains_key(&field.name) {
                        let ItemKind::Actor(act) = &self.ast.items[scope.item].kind else {
                            unreachable!("actor scope of a non-actor item")
                        };
                        let msg = if scope.defs.contains_key(&field.name) {
                            format!(
                                "`{}` is a definition inside `{}`; it can only be used inside the actor",
                                field.name, act.name.name
                            )
                        } else {
                            format!("`{}` has no variable `{}`", act.name.name, field.name)
                        };
                        return self.bad(e, msg);
                    }
                }
                let base = self.expr(cx, base);
                K::Field(b(base), self.syms.intern(&field.name))
            }
            ExprKind::Index { base, index } => {
                if let ExprKind::Name(n) = &base.kind {
                    if cx.lookup(&n.name).is_none() {
                        match self.globals.get(&n.name).cloned() {
                            Some(G::Actor(a)) => {
                                let i = self.expr(cx, index);
                                return E::new(K::ActorIndex(a, b(i)), span);
                            }
                            Some(G::Channel(_)) => {
                                return self.bad(e, format!("`{}` is a channel; use it with `send … on` or `from`", n.name))
                            }
                            _ => {}
                        }
                    }
                }
                let base = self.expr(cx, base);
                let index = self.expr(cx, index);
                K::Index(b(base), b(index))
            }
            ExprKind::Call { callee, args } => return self.call(cx, callee, args, e),
            ExprKind::Record { name, fields } => {
                let ty = match self.globals.get(&name.name).cloned() {
                    Some(G::Type(i)) => self.type_item(i, name.span),
                    _ => None,
                };
                let Some(Ty::Record(decl)) = ty else {
                    return self.bad(e, format!("`{}` is not a record type", name.name));
                };
                let mut out = Vec::new();
                for (f, v) in fields {
                    let sym = self.syms.intern(&f.name);
                    let Some((_, t)) = decl.iter().find(|(s, _)| *s == sym) else {
                        self.error(f.span, format!("`{}` has no field `{}`", name.name, f.name));
                        continue;
                    };
                    let t = t.clone();
                    let v = self.expr(cx, v);
                    out.push((sym, v, t));
                }
                for (s, _) in decl.iter() {
                    if !out.iter().any(|(o, _, _)| o == s) {
                        let fname = self.syms.name(*s).to_string();
                        self.error(e.span, format!("missing field `{fname}` of `{}`", name.name));
                    }
                }
                out.sort_by_key(|(s, _, _)| *s);
                K::Record(out)
            }
            ExprKind::Unary { op, operand } => match op {
                UnaryOp::Neg => K::Neg(b(self.expr(cx, operand))),
                UnaryOp::Not => K::Not(b(self.expr(cx, operand))),
                UnaryOp::Was => {
                    if !cx.state {
                        return self.bad(e, "`was` needs a step, so it cannot be used here");
                    }
                    K::Was(b(self.expr(cx, operand)))
                }
                UnaryOp::Enabled => return self.bad(e, "`enabled` is not supported by the checker yet"),
                UnaryOp::Conserved => {
                    return self.bad(e, "`conserved` must be the whole property: `expect \"…\": conserved e`")
                }
                UnaryOp::Always | UnaryOp::Eventually | UnaryOp::Never | UnaryOp::Possible | UnaryOp::Next => {
                    return self.bad(e, "temporal operators (always, eventually, never, possible, next) are only allowed in `expect`, outside other expressions")
                }
            },
            ExprKind::Binary { op, lhs, rhs } => match op {
                BinaryOp::Until | BinaryOp::LeadsTo => {
                    return self.bad(e, "`until` and `leads to` are only allowed in `expect`")
                }
                _ => {
                    let l = self.expr(cx, lhs);
                    let r = self.expr(cx, rhs);
                    K::Binary(*op, b(l), b(r))
                }
            },
            ExprKind::Cond { then, cond, otherwise } => {
                let c = self.expr(cx, cond);
                let t = self.expr(cx, then);
                let o = self.expr(cx, otherwise);
                K::Cond(b(c), b(t), b(o))
            }
            ExprKind::Tuple(items) => K::Tuple(items.iter().map(|x| self.expr(cx, x)).collect()),
            ExprKind::List(items) => K::List(items.iter().map(|x| self.expr(cx, x)).collect()),
            ExprKind::Set(items) => K::Set(items.iter().map(|x| self.expr(cx, x)).collect()),
            ExprKind::MapLit(kvs) => K::MapLit(
                kvs.iter()
                    .map(|(k, v)| (self.expr(cx, k), self.expr(cx, v)))
                    .collect(),
            ),
            ExprKind::EmptyBraces => K::Lit(Value::empty_set()),
            ExprKind::Comprehension { kind, element, value, names, domain, filter } => {
                let domain = self.expr(cx, domain);
                cx.push();
                let binds: Vec<Local> = names
                    .iter()
                    .map(|n| cx.local(&n.name, BindKind::Scoped))
                    .collect();
                let filter = filter.as_ref().map(|f| b(self.expr(cx, f)));
                let element = self.expr(cx, element);
                let value = value.as_ref().map(|v| b(self.expr(cx, v)));
                cx.pop();
                let kind = match kind {
                    ast::CollectionKind::List => Comp::List,
                    ast::CollectionKind::Set => Comp::Set,
                    ast::CollectionKind::Map => Comp::Map,
                };
                K::Comprehension { kind, element: b(element), value, binds, domain: b(domain), filter }
            }
            ExprKind::Quantifier { kind, names, domain, filter, body } => {
                if *kind == QuantKind::ForEach {
                    return self.bad(e, "`for each` is only allowed at the start of a property");
                }
                let domain = self.expr(cx, domain);
                cx.push();
                let binds: Vec<Local> = names
                    .iter()
                    .map(|n| cx.local(&n.name, BindKind::Scoped))
                    .collect();
                let filter = filter.as_ref().map(|f| b(self.expr(cx, f)));
                let body = self.expr(cx, body);
                cx.pop();
                K::Quant { kind: *kind, binds, domain: b(domain), filter, body: b(body) }
            }
            ExprKind::IsAt { subject, step } => {
                if !self.all_labels.contains(&step.name) {
                    let mut labels: Vec<&String> = self.all_labels.iter().collect();
                    labels.sort();
                    let help = labels
                        .iter()
                        .map(|l| (super::edit_distance(&step.name, l), l))
                        .filter(|(d, _)| *d <= 2)
                        .min()
                        .map(|(_, l)| format!("did you mean `{l}`?"))
                        .unwrap_or_else(|| "name a step with `then name` in a process".into());
                    self.error_help(step.span, format!("no process has a step named `{}`", step.name), help);
                }
                let s = self.expr(cx, subject);
                K::IsAt(b(s), self.syms.intern(&step.name))
            }
            ExprKind::IsDone(s) => K::IsDone(b(self.expr(cx, s))),
            ExprKind::Expired(t) => K::Expired(b(self.expr(cx, t))),
            ExprKind::Message { .. } | ExprKind::Seq { .. } => {
                return self.bad(e, "event patterns (`sends`, `receives`, `then`) are only allowed in `never (…)`, `scenario`, `last step is` and monitors")
            }
            ExprKind::LastStep(ev) => {
                if !cx.property {
                    return self.bad(e, "`last step is` is only allowed in properties");
                }
                let ev = self.event(cx, ev);
                K::LastStep(Box::new(ev))
            }
        };
        E::new(k, span)
    }

    fn name(&mut self, cx: &mut Cx, n: &ast::Ident, e: &ast::Expr) -> E {
        match cx.lookup(&n.name) {
            Some(Bind::Local(_, BindKind::Expired)) => {
                return self.bad(e, format!("`{}` was set in an earlier step; a `let` or `pick` lasts only until the next `then`", n.name));
            }
            Some(Bind::Local(l, _)) => return E::new(K::Local(*l), e.span),
            Some(Bind::Value(v)) => return self.lit(v.clone(), e),
            None => {}
        }
        if n.name == "me" {
            return match cx.actor {
                Some(_) => E::new(K::Me, e.span),
                None => self.bad(e, "`me` is only meaningful inside an actor"),
            };
        }
        if let Some(a) = cx.actor {
            let scope = &self.actor_scopes[a as usize];
            if let Some(&var) = scope.vars.get(&n.name) {
                if !cx.state {
                    return self.bad(
                        e,
                        format!("`{}` is a variable, so it cannot be used here", n.name),
                    );
                }
                return E::new(K::Own { actor: a, var }, e.span);
            }
            if let Some(&id) = scope.defs.get(&n.name) {
                return self.def_ref(id, e);
            }
        }
        if let Some(m) = cx.monitor {
            if let Some(&slot) = self.monitor_vars[m].get(&n.name) {
                return E::new(K::Global(slot), e.span);
            }
        }
        match self.globals.get(&n.name).cloned() {
            Some(G::Const(i)) => match self.const_value(i, n.span) {
                Some(v) => self.lit(v, e),
                None => self.lit(Value::None, e),
            },
            Some(G::Type(i)) => {
                let Some(t) = self.type_item(i, n.span) else {
                    return self.lit(Value::None, e);
                };
                match t.values() {
                    Ok(vals) => self.lit(Value::set(vals), e),
                    Err(why) => self.bad(
                        e,
                        format!("the type `{}` {why}, so it cannot be used as a set", n.name),
                    ),
                }
            }
            Some(G::EnumConst(s)) => self.lit(Value::Sym(s), e),
            Some(G::Variant(..)) => self.bad(
                e,
                format!("`{}` needs its fields, like `{}(…)`", n.name, n.name),
            ),
            Some(G::Var(slot)) => {
                if !cx.state {
                    return self.bad(
                        e,
                        format!("`{}` is a variable, so it cannot be used here", n.name),
                    );
                }
                E::new(K::Global(slot), e.span)
            }
            Some(G::Def(id)) => self.def_ref(id, e),
            Some(G::Action) => self.bad(
                e,
                format!(
                    "`{}` is an action; use it in an event pattern such as `last step is {}`",
                    n.name, n.name
                ),
            ),
            Some(G::Actor(a)) => {
                let actor = &self.m.actors[a as usize];
                if actor.single {
                    self.lit(Value::Actor(a, 0), e)
                } else {
                    let all = (0..actor.copies).map(|c| Value::Actor(a, c));
                    self.lit(Value::set(all), e)
                }
            }
            Some(G::Channel(_)) => self.bad(
                e,
                format!(
                    "`{}` is a channel; use it with `send … on` or `from`",
                    n.name
                ),
            ),
            None => {
                if n.name == "_" {
                    return self.bad(e, "`_` only matches anything in a `case` pattern");
                }
                let help = self
                    .suggest(&n.name)
                    .unwrap_or_else(|| "declare it with `var`, `const`, `def` or `type`".into());
                self.error_help(n.span, format!("`{}` is not defined", n.name), help);
                self.lit(Value::None, e)
            }
        }
    }

    fn def_ref(&mut self, id: u32, e: &ast::Expr) -> E {
        let def = &self.m.defs[id as usize];
        if def.params > 0 {
            let msg = format!(
                "`{}` takes {} argument(s); call it like `{}(…)`",
                def.name, def.params, def.name
            );
            return self.bad(e, msg);
        }
        E::new(K::Call(id, vec![]), e.span)
    }

    fn call(&mut self, cx: &mut Cx, callee: &ast::Expr, args: &[ast::Arg], e: &ast::Expr) -> E {
        let ExprKind::Name(n) = &callee.kind else {
            return self.bad(
                e,
                "only definitions, built-ins and message constructors can be called",
            );
        };
        let def = cx
            .actor
            .and_then(|a| self.actor_scopes[a as usize].defs.get(&n.name).copied())
            .or(match self.globals.get(&n.name) {
                Some(G::Def(id)) => Some(*id),
                _ => None,
            });
        if cx.lookup(&n.name).is_none() {
            if let Some(id) = def {
                let params = self.m.defs[id as usize].params;
                if args.len() != params {
                    return self.bad(
                        e,
                        format!(
                            "`{}` takes {params} argument(s), not {}",
                            n.name,
                            args.len()
                        ),
                    );
                }
                if let Some(a) = args.iter().find(|a| a.name.is_some()) {
                    self.error(a.value.span, "arguments of a definition are not named");
                }
                let vals = args.iter().map(|a| self.expr(cx, &a.value)).collect();
                return E::new(K::Call(id, vals), e.span);
            }
            match self.globals.get(&n.name).cloned() {
                Some(G::Variant(sym, item)) => {
                    let Some(fields) = self.variant_fields(sym, item, n.span) else {
                        return self.lit(Value::None, e);
                    };
                    let mut vals: Vec<Option<E>> = vec![None; fields.len()];
                    for (i, a) in args.iter().enumerate() {
                        let idx = match &a.name {
                            Some(an) => {
                                let s = self.syms.intern(&an.name);
                                match fields.iter().position(|(f, _)| *f == s) {
                                    Some(p) => p,
                                    None => {
                                        self.error(
                                            an.span,
                                            format!("`{}` has no field `{}`", n.name, an.name),
                                        );
                                        continue;
                                    }
                                }
                            }
                            None => i,
                        };
                        if idx >= fields.len() {
                            self.error(
                                a.value.span,
                                format!("`{}` has only {} field(s)", n.name, fields.len()),
                            );
                            continue;
                        }
                        vals[idx] = Some(self.expr(cx, &a.value));
                    }
                    let mut out = Vec::new();
                    for (i, v) in vals.into_iter().enumerate() {
                        match v {
                            Some(v) => out.push((v, fields[i].1.clone())),
                            None => {
                                let f = self.syms.name(fields[i].0).to_string();
                                return self.bad(e, format!("missing field `{f}` of `{}`", n.name));
                            }
                        }
                    }
                    return E::new(K::Variant(sym, out), e.span);
                }
                Some(G::EnumConst(_)) => {
                    return self.bad(
                        e,
                        format!("`{}` has no fields; write it without parentheses", n.name),
                    )
                }
                _ => {}
            }
            if let Some((b, lo, hi)) = builtin(&n.name) {
                if args.len() < lo || args.len() > hi {
                    let want = if lo == hi {
                        lo.to_string()
                    } else {
                        format!("{lo} or {hi}")
                    };
                    return self.bad(
                        e,
                        format!("`{}` takes {want} argument(s), not {}", n.name, args.len()),
                    );
                }
                let vals = args.iter().map(|a| self.expr(cx, &a.value)).collect();
                return E::new(K::Builtin(b, vals), e.span);
            }
        }
        self.bad(e, format!("`{}` cannot be called", n.name))
    }

    /// A pattern in `case`, a handler or `receive`. Plain names that are not
    /// constants bind the matched value.
    pub fn pattern(&mut self, cx: &mut Cx, e: &ast::Expr) -> Pat {
        match &e.kind {
            ExprKind::Name(n) if n.name == "_" => Pat::Any,
            ExprKind::Name(n) => match self.globals.get(&n.name).cloned() {
                Some(G::EnumConst(s)) | Some(G::Variant(s, _)) => Pat::Variant(s, vec![]),
                Some(G::Const(_)) => Pat::Eq(self.expr(cx, e)),
                _ => Pat::Bind(cx.local(&n.name, BindKind::Step)),
            },
            ExprKind::Call { callee, args } => {
                let ExprKind::Name(n) = &callee.kind else {
                    self.error(e.span, "expected a message pattern like `Data(n: x)`");
                    return Pat::Any;
                };
                let Some(G::Variant(sym, item)) = self.globals.get(&n.name).cloned() else {
                    self.error(
                        n.span,
                        format!("`{}` is not a message or variant with fields", n.name),
                    );
                    return Pat::Any;
                };
                let Some(fields) = self.variant_fields(sym, item, n.span) else {
                    return Pat::Any;
                };
                let mut out = Vec::new();
                for (i, a) in args.iter().enumerate() {
                    let idx = match &a.name {
                        Some(an) => {
                            let s = self.syms.intern(&an.name);
                            match fields.iter().position(|(f, _)| *f == s) {
                                Some(p) => p,
                                None => {
                                    self.error(
                                        an.span,
                                        format!("`{}` has no field `{}`", n.name, an.name),
                                    );
                                    continue;
                                }
                            }
                        }
                        None => i,
                    };
                    if idx >= fields.len() {
                        self.error(
                            a.value.span,
                            format!("`{}` has only {} field(s)", n.name, fields.len()),
                        );
                        continue;
                    }
                    let p = self.pattern(cx, &a.value);
                    out.push((idx, p));
                }
                Pat::Variant(sym, out)
            }
            _ => Pat::Eq(self.expr(cx, e)),
        }
    }

    /// `net` or `inbox[s]`.
    pub fn chan_ref(&mut self, cx: &mut Cx, e: &ast::Expr) -> Option<ChanRef> {
        let (name, index) = match &e.kind {
            ExprKind::Name(n) => (n, None),
            ExprKind::Index { base, index } => match &base.kind {
                ExprKind::Name(n) => (n, Some(index)),
                _ => {
                    self.error(e.span, "expected a channel, like `net` or `inbox[s]`");
                    return None;
                }
            },
            _ => {
                self.error(e.span, "expected a channel, like `net` or `inbox[s]`");
                return None;
            }
        };
        let Some(G::Channel(c)) = self.globals.get(&name.name).cloned() else {
            self.error(name.span, format!("`{}` is not a channel", name.name));
            return None;
        };
        let per = self.m.channels[c as usize].per.is_some();
        match (per, index) {
            (true, None) => None.or({
                Some(ChanRef {
                    chan: c,
                    index: None,
                })
            }),
            (false, Some(_)) => {
                self.error(
                    e.span,
                    format!("`{}` is one channel, not one per actor copy", name.name),
                );
                None
            }
            (_, index) => Some(ChanRef {
                chan: c,
                index: index.map(|i| self.expr(cx, i)),
            }),
        }
    }

    /// The target of an assignment.
    pub fn lval(&mut self, cx: &mut Cx, e: &ast::Expr) -> Option<LVal> {
        match &e.kind {
            ExprKind::Name(n) => {
                if let Some(b) = cx.lookup(&n.name) {
                    if matches!(b, Bind::Local(..) | Bind::Value(_)) {
                        self.error(
                            e.span,
                            format!(
                                "`{}` is a name for a value, not a variable; it cannot be assigned",
                                n.name
                            ),
                        );
                        return None;
                    }
                }
                if let Some(a) = cx.actor {
                    if let Some(&var) = self.actor_scopes[a as usize].vars.get(&n.name) {
                        return Some(LVal {
                            root: Root::Own { actor: a, var },
                            path: vec![],
                            span: e.span,
                        });
                    }
                }
                if let Some(m) = cx.monitor {
                    if let Some(&slot) = self.monitor_vars[m].get(&n.name) {
                        return Some(LVal {
                            root: Root::Global(slot),
                            path: vec![],
                            span: e.span,
                        });
                    }
                }
                match self.globals.get(&n.name) {
                    Some(G::Var(slot)) => {
                        if cx.monitor.is_some() {
                            self.error(
                                e.span,
                                "a monitor may read the model's variables but not change them",
                            );
                            return None;
                        }
                        Some(LVal {
                            root: Root::Global(*slot),
                            path: vec![],
                            span: e.span,
                        })
                    }
                    Some(_) => {
                        self.error(
                            e.span,
                            format!("`{}` is not a variable, so it cannot be assigned", n.name),
                        );
                        None
                    }
                    None => {
                        let help = self
                            .suggest(&n.name)
                            .unwrap_or_else(|| "declare it with `var`".into());
                        self.error_help(n.span, format!("`{}` is not defined", n.name), help);
                        None
                    }
                }
            }
            ExprKind::Index { base, index } => {
                let mut lv = self.lval(cx, base)?;
                let i = self.expr(cx, index);
                lv.path.push(PathStep::Index(i));
                lv.span = e.span;
                Some(lv)
            }
            ExprKind::Field { base, field } => {
                let sym = self.syms.intern(&field.name);
                if is_place(cx, base, self) {
                    let mut lv = self.lval(cx, base)?;
                    lv.path.push(PathStep::Field(sym));
                    lv.span = e.span;
                    Some(lv)
                } else {
                    if let Some(a) = self.static_actor(cx, base) {
                        if !self.actor_scopes[a as usize].vars.contains_key(&field.name) {
                            let ItemKind::Actor(act) =
                                &self.ast.items[self.actor_scopes[a as usize].item].kind
                            else {
                                unreachable!("actor scope of a non-actor item")
                            };
                            self.error(
                                field.span,
                                format!("`{}` has no variable `{}`", act.name.name, field.name),
                            );
                            return None;
                        }
                    }
                    let b = self.expr(cx, base);
                    Some(LVal {
                        root: Root::ActorVar(b, sym),
                        path: vec![],
                        span: e.span,
                    })
                }
            }
            _ => {
                self.error(
                    e.span,
                    "this cannot be assigned; expected a variable like `x`, `m[k]` or `r.f`",
                );
                None
            }
        }
    }

    /// An event: `A.Step`, `A sends M`, `A receives M`, `[condition]`.
    pub fn event(&mut self, cx: &mut Cx, e: &ast::Expr) -> EventPat {
        match &e.kind {
            ExprKind::List(items) if items.len() == 1 => EventPat::State(self.expr(cx, &items[0])),
            ExprKind::Message {
                subject,
                direction,
                message,
            } => {
                let who = self.who(cx, subject);
                let was = cx.pattern;
                cx.pattern = true;
                let pat = self.pattern(cx, message);
                cx.pattern = was;
                match direction {
                    ast::Direction::Sends => EventPat::Send { who, pat },
                    ast::Direction::Receives => EventPat::Receive { who, pat },
                }
            }
            ExprKind::Field { base, field } => {
                if !self.all_actions.contains(&field.name) && !self.all_labels.contains(&field.name)
                {
                    self.error(
                        field.span,
                        format!("`{}` is not an action or a process step", field.name),
                    );
                }
                let who = self.who(cx, base);
                EventPat::Step {
                    who,
                    name: self.syms.intern(&field.name),
                }
            }
            ExprKind::Name(n) => match self.globals.get(&n.name) {
                Some(G::Action) => EventPat::Step {
                    who: Who::Top,
                    name: self.syms.intern(&n.name),
                },
                _ => {
                    self.error(e.span, format!("`{}` is not an event; expected an action like `Go`, a step like `A[1].Send`, a message like `A sends M`, or `[condition]`", n.name));
                    EventPat::State(E::new(K::Lit(Value::Bool(false)), e.span))
                }
            },
            _ => {
                self.error(e.span, "expected an event: an action like `Go`, a step like `A[1].Send`, a message like `A sends M`, or `[condition]`");
                EventPat::State(E::new(K::Lit(Value::Bool(false)), e.span))
            }
        }
    }

    fn who(&mut self, cx: &mut Cx, e: &ast::Expr) -> Who {
        if let ExprKind::Name(n) = &e.kind {
            if cx.lookup(&n.name).is_none() {
                if let Some(G::Actor(a)) = self.globals.get(&n.name).cloned() {
                    return if self.m.actors[a as usize].single {
                        Who::Expr(E::new(K::Lit(Value::Actor(a, 0)), e.span))
                    } else {
                        Who::AnyCopy(a)
                    };
                }
            }
        }
        if let ExprKind::Index { base, index } = &e.kind {
            if let (ExprKind::Name(b), ExprKind::Name(i)) = (&base.kind, &index.kind) {
                if let Some(G::Actor(a)) = self.globals.get(&b.name).cloned() {
                    let unbound =
                        cx.lookup(&i.name).is_none() && !self.globals.contains_key(&i.name);
                    if cx.pattern && unbound {
                        let l = cx.local(&i.name, BindKind::Scoped);
                        return Who::Bind(a, l);
                    }
                }
            }
        }
        Who::Expr(self.expr(cx, e))
    }
}

impl Compiler<'_> {
    /// The actor that `e` names a copy of, when that is known before running:
    /// `A[i]`, a single actor `A`, or `me`.
    fn static_actor(&self, cx: &Cx, e: &ast::Expr) -> Option<u32> {
        let name = match &e.kind {
            ExprKind::Name(n) => n,
            ExprKind::Index { base, .. } => match &base.kind {
                ExprKind::Name(n) => n,
                _ => return None,
            },
            _ => return None,
        };
        if name.name == "me" {
            return cx.actor;
        }
        if cx.lookup(&name.name).is_some() {
            return None;
        }
        match self.globals.get(&name.name) {
            Some(G::Actor(a)) => Some(*a),
            _ => None,
        }
    }
}

/// Whether `e` names a variable (so `e.f = …` updates a record field) rather
/// than an actor copy (so `e.f = …` sets that copy's variable).
fn is_place(cx: &Cx, e: &ast::Expr, c: &Compiler) -> bool {
    match &e.kind {
        ExprKind::Name(n) => {
            if n.name == "me" || cx.lookup(&n.name).is_some() {
                return false;
            }
            if let Some(a) = cx.actor {
                if c.actor_scopes[a as usize].vars.contains_key(&n.name) {
                    return true;
                }
            }
            if let Some(m) = cx.monitor {
                if c.monitor_vars[m].contains_key(&n.name) {
                    return true;
                }
            }
            matches!(c.globals.get(&n.name), Some(G::Var(_)))
        }
        ExprKind::Index { base, .. } => {
            if let ExprKind::Name(n) = &base.kind {
                if matches!(c.globals.get(&n.name), Some(G::Actor(_)))
                    && cx.lookup(&n.name).is_none()
                {
                    return false;
                }
            }
            is_place(cx, base, c)
        }
        // `x.f.g` and `A[1].v.g`: a field of a field is part of a value.
        ExprKind::Field { .. } => true,
        _ => false,
    }
}
