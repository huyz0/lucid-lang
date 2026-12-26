//! Expressions, patterns, assignment targets, channel references and events.

use super::{Bind, BindKind, Compiler, Cx, G};
use crate::infer;
use crate::ir::*;
use crate::ty::Ty;
use crate::value::{Sym, Value};
use qedo_core::ast::{self, BinaryOp, ExprKind, ItemKind, QuantKind, UnaryOp};
use qedo_core::Span;

pub(super) const BUILTINS: &[(&str, Builtin, usize, usize)] = &[
    ("len", Builtin::Len, 1, 1),
    ("min", Builtin::Min, 1, 2),
    ("max", Builtin::Max, 1, 2),
    ("abs", Builtin::Abs, 1, 1),
    ("first", Builtin::First, 1, 1),
    ("last", Builtin::Last, 1, 1),
    ("rest", Builtin::Rest, 1, 1),
    ("append", Builtin::Append, 2, 2),
    ("with", Builtin::With, 2, 2),
    ("without", Builtin::Without, 2, 2),
    ("keys", Builtin::Keys, 1, 1),
    ("values", Builtin::Values, 1, 1),
    ("range", Builtin::Range, 2, 2),
    ("powerset", Builtin::Powerset, 1, 1),
    ("closure", Builtin::Closure, 1, 1),
    ("reachable", Builtin::Reachable, 3, 3),
];
fn builtin(name: &str) -> Option<(Builtin, usize, usize)> {
    BUILTINS
        .iter()
        .find(|entry| entry.0 == name)
        .map(|&(_, b, min, max)| (b, min, max))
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
                let actor = self.static_actor(cx, base);
                if let Some(msg) = actor.and_then(|a| self.no_such_field(a, &field.name)) {
                    return self.bad(e, msg);
                }
                let base = self.expr(cx, base);
                K::Field(b(base), self.syms.intern(&field.name))
            }
            ExprKind::Index { base, index } => {
                if let Some(queue) = self.queue(cx, e, true) {
                    return queue;
                }
                if let ExprKind::Name(n) = &base.kind {
                    if let Some(a) = self.actor_named(cx, &n.name) {
                        self.size_actor(a);
                        let i = self.expr(cx, index);
                        return E::new(K::ActorIndex(a, b(i)), span);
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
                UnaryOp::Enabled => {
                    if !cx.property || !cx.state {
                        return self.bad(e, "`enabled` is only allowed in properties and definitions");
                    }
                    let pattern = std::mem::replace(&mut cx.pattern, false);
                    let asks = std::mem::replace(&mut cx.asks, true);
                    let ev = self.event(cx, operand);
                    cx.asks = asks;
                    cx.pattern = pattern;
                    K::Enabled(Box::new(ev))
                }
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
                    let errors = self.diags.len();
                    let l = self.expr(cx, lhs);
                    let r = match op {
                        BinaryOp::In | BinaryOp::NotIn => self.members(cx, rhs),
                        _ => self.expr(cx, rhs),
                    };
                    // A side with a mistake has no value to compare.
                    let sound = self.diags.len() == errors;
                    // A rule that `refines` made may compare a constant that
                    // is chosen so, as above, by its value.
                    if sound
                        && matches!(op, BinaryOp::Eq | BinaryOp::Ne | BinaryOp::In | BinaryOp::NotIn)
                        && !self.m.refined.contains(&e.span)
                        && !self.m.looks_at(e.span)
                        && !self.m.settles(e.span)
                    {
                        self.comparable(cx, *op, (lhs, &l), (rhs, &r));
                    }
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
                let domain = match kind {
                    ast::CollectionKind::Set => self.members(cx, domain),
                    // In a map, the last of several values for a key counts.
                    ast::CollectionKind::List | ast::CollectionKind::Map => self.expr(cx, domain),
                };
                cx.push();
                let binds: Vec<Local> = names
                    .iter()
                    .map(|n| cx.local(&n.name, BindKind::Scoped))
                    .collect();
                cx.go_through(&binds, self.ty_of(cx, &domain));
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
                let domain = match kind {
                    // The order decides what is chosen.
                    QuantKind::Choose | QuantKind::Map => self.expr(cx, domain),
                    _ => self.members(cx, domain),
                };
                cx.push();
                let binds: Vec<Local> = names
                    .iter()
                    .map(|n| cx.local(&n.name, BindKind::Scoped))
                    .collect();
                cx.go_through(&binds, self.ty_of(cx, &domain));
                let filter = filter.as_ref().map(|f| b(self.expr(cx, f)));
                let body = self.expr(cx, body);
                cx.pop();
                K::Quant { kind: *kind, binds, domain: b(domain), filter, body: b(body) }
            }
            ExprKind::Fold { result, first, names, domain, filter, body } => {
                let first = self.expr(cx, first);
                let domain = self.expr(cx, domain);
                cx.push();
                let result = cx.local(&result.name, BindKind::Scoped);
                let binds: Vec<Local> = names
                    .iter()
                    .map(|n| cx.local(&n.name, BindKind::Scoped))
                    .collect();
                cx.go_through(&binds, self.ty_of(cx, &domain));
                let filter = filter.as_ref().map(|f| b(self.expr(cx, f)));
                let body = self.expr(cx, body);
                cx.pop();
                K::Fold { result, first: b(first), binds, domain: b(domain), filter, body: b(body) }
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
                if let (true, Some(a)) = (self.all_labels.contains(&step.name), self.actor_of(cx, &s)) {
                    self.has_step(a, step, false);
                }
                K::IsAt(b(s), self.syms.intern(&step.name))
            }
            ExprKind::IsDone(s) => K::IsDone(b(self.expr(cx, s))),
            ExprKind::Expired(t) => K::Expired(b(self.expr(cx, t))),
            ExprKind::Message { subject, .. } if is_enabled(subject) => {
                return self.bad(e, ENABLED_MESSAGE)
            }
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
            Some(Bind::Local(_, BindKind::OtherEvent)) => {
                // A module's names have its own name in front.
                let name = n.name.rsplit('.').next().unwrap_or(&n.name);
                let what = format!(
                    "`{name}` was set in another event of this pattern and has no value here"
                );
                return self.bad(
                    e,
                    match self.globals.contains_key(&n.name) {
                        true => format!(
                            "{what}; if you mean the other `{name}`, change the name in that event"
                        ),
                        false => format!(
                            "{what}; a `never` rule can compare the two with `for each {name} in …`"
                        ),
                    },
                );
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
                self.size_actor(a);
                let actor = &self.m.actors[a as usize];
                if actor.single {
                    self.lit(Value::Actor(a, 0), e)
                } else {
                    let all = (0..actor.copies).map(|c| Value::Actor(a, c));
                    self.lit(Value::set(all), e)
                }
            }
            Some(G::Channel(_)) => self
                .queue(cx, e, true)
                .unwrap_or_else(|| self.lit(Value::None, e)),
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

    /// An expression whose value is only used as a collection without an order.
    pub(super) fn members(&mut self, cx: &mut Cx, e: &ast::Expr) -> E {
        if let ExprKind::Unary {
            op: UnaryOp::Was,
            operand,
        } = &e.kind
        {
            if cx.state {
                return E::new(K::Was(Box::new(self.members(cx, operand))), e.span);
            }
        }
        match self.queue(cx, e, false) {
            Some(queue) => queue,
            None => self.expr(cx, e),
        }
    }

    /// Whether a name here is a local one, or one of the actor or monitor, so
    /// that it hides one of the model.
    fn is_own(&self, cx: &Cx, name: &str) -> bool {
        let of_actor = |a: u32| {
            let scope = &self.actor_scopes[a as usize];
            scope.vars.contains_key(name) || scope.defs.contains_key(name)
        };
        cx.lookup(name).is_some()
            || cx.actor.is_some_and(of_actor)
            || cx
                .monitor
                .is_some_and(|m| self.monitor_vars[m].contains_key(name))
    }

    /// The messages that wait in `net` or `inbox[s]`, if `e` names a channel.
    /// `ordered`: whether the value shows their order.
    fn queue(&mut self, cx: &mut Cx, e: &ast::Expr, ordered: bool) -> Option<E> {
        let name = match &e.kind {
            ExprKind::Index { base, .. } => base,
            _ => e,
        };
        let ExprKind::Name(n) = &name.kind else {
            return None;
        };
        if self.is_own(cx, &n.name) {
            return None;
        }
        let Some(G::Channel(c)) = self.globals.get(&n.name).cloned() else {
            return None;
        };
        let ch = &self.m.channels[c as usize];
        if !cx.property {
            let msg = format!(
                "`{}` is a channel; use it with `send … on` or `from`",
                n.name
            );
            return Some(self.bad(e, msg));
        }
        if ordered && ch.delivery == Delivery::Reorder {
            let msg = format!(
                "the messages in `{}` have no order, because the channel is `reorder`; use it with `in`, `len`, `all`, `some` or `count`",
                n.name
            );
            return Some(self.bad(e, msg));
        }
        // An item of a channel without copies.
        if ch.per.is_none() && matches!(e.kind, ExprKind::Index { .. }) {
            return None;
        }
        let queue = self.chan_ref(cx, e)?;
        if self.queue_per_copy(&queue) {
            return Some(self.bad(
                e,
                format!(
                    "`{}` has one queue per actor copy; say which, like `{}[p]`",
                    n.name, n.name
                ),
            ));
        }
        let index = queue.index.map(Box::new);
        Some(E::new(K::Queue(queue.chan, index), e.span))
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
                let vals = args
                    .iter()
                    .map(|a| match b {
                        Builtin::Len => self.members(cx, &a.value),
                        _ => self.expr(cx, &a.value),
                    })
                    .collect();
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
            ExprKind::Name(n) if cx.asks && self.hides(cx, &n.name) => Pat::Eq(self.expr(cx, e)),
            // `for each v`, `all v`, a parameter of a `def`, `A[v] receives`: a
            // message with `v` is one with this value.
            ExprKind::Name(n)
                if cx.message
                    && match cx.lookup(&n.name) {
                        Some(Bind::Value(_) | Bind::Local(_, BindKind::Scoped)) => true,
                        _ => cx.copy.as_ref() == Some(&n.name),
                    } =>
            {
                Pat::Eq(self.expr(cx, e))
            }
            ExprKind::Name(n) => match self.globals.get(&n.name).cloned() {
                Some(G::EnumConst(s)) | Some(G::Variant(s, _)) => Pat::Variant(s, vec![]),
                Some(G::Const(_)) => Pat::Eq(self.expr(cx, e)),
                _ if cx.asks => Pat::Eq(self.expr(cx, e)),
                // Two events with one name read as if the values were the same.
                _ if cx.event
                    && matches!(
                        cx.lookup(&n.name),
                        Some(Bind::Local(_, BindKind::OtherEvent))
                    ) =>
                {
                    Pat::Eq(self.expr(cx, e))
                }
                _ if cx.event && cx.lookup(&n.name).is_some() => {
                    let name = n.name.rsplit('.').next().unwrap_or(&n.name);
                    self.error(n.span, format!("`{name}` is set twice in this event, which does not compare the two; a `never` rule can do that with `for each {name} in …`"));
                    Pat::Any
                }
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
                    if let (true, ExprKind::Name(n), Pat::Eq(v)) = (cx.message, &a.value.kind, &p) {
                        let field = format!("`{}`", self.syms.name(fields[idx].0));
                        self.copy_or_number(cx, n, v, &field, &[fields[idx].1.clone()]);
                    }
                    out.push((idx, p));
                }
                Pat::Variant(sym, out)
            }
            _ => Pat::Eq(self.expr(cx, e)),
        }
    }

    /// Whether `c` names a channel with a queue per actor copy, but no copy.
    pub fn queue_per_copy(&self, c: &ChanRef) -> bool {
        c.index.is_none() && self.m.channels[c.chan as usize].per.is_some()
    }

    /// Reports a pattern that matches no message of channel `chan`.
    pub fn message_fits(&mut self, chan: u32, pat: &Pat, span: Span) {
        let ch = &self.m.channels[chan as usize];
        if !infer::may_match(&self.m, &ch.msg_ty, pat) {
            let (name, ty) = (ch.name.clone(), ch.msg_ty.clone());
            let ty = ty.show(self.synced());
            self.error(
                span,
                format!("`{name}` never carries this message; its type is {ty}"),
            );
        }
    }

    /// The type of `e`, where it is plain to see.
    pub fn ty_of(&self, cx: &Cx, e: &E) -> Option<Ty> {
        infer::ty_of(&self.m, e, &|l| cx.local_tys.get(&l).cloned())
    }

    /// The same, also from the types of parameters and of names of a `for` or
    /// `pick`, see [`Cx::loose_tys`].
    pub fn loose_ty_of(&self, cx: &Cx, e: &E) -> Option<Ty> {
        infer::ty_of(&self.m, e, &|l| {
            let ty = cx.local_tys.get(&l).or_else(|| cx.loose_tys.get(&l));
            ty.cloned()
        })
    }

    /// The same, but nothing for a type that may differ between the checked sizes.
    fn sure_ty_of(&self, cx: &Cx, e: &E) -> Option<Ty> {
        let same = |t: &Ty| match e.k {
            K::Lit(_) => true,
            // One of its values may be a constant.
            K::Cond(..) => false,
            _ => !may_vary(t),
        };
        self.loose_ty_of(cx, e).filter(same)
    }

    /// What is wrong with reading `field` of a copy of actor `a`, if anything.
    fn no_such_field(&self, a: u32, field: &str) -> Option<String> {
        let scope = &self.actor_scopes[a as usize];
        if field == "id" || scope.vars.contains_key(field) {
            return None;
        }
        let ItemKind::Actor(act) = &self.ast.items[scope.item].kind else {
            unreachable!("actor scope of a non-actor item")
        };
        Some(match scope.defs.contains_key(field) {
            true => format!(
                "`{field}` is a definition inside `{}`; it can only be used inside the actor",
                act.name.name
            ),
            false => format!("`{}` has no variable `{field}`", act.name.name),
        })
    }

    /// The actor whose copy `e` is, where it is plain to see.
    fn actor_of(&self, cx: &Cx, e: &E) -> Option<u32> {
        copies_of(self.ty_of(cx, e).or_else(|| self.sure_ty_of(cx, e))?)
    }

    /// Reports a message, or its `field`, that is compared with the value `v` of
    /// the local `name` when one is a copy of an actor and the other a number.
    fn copy_or_number(&mut self, cx: &Cx, name: &ast::Ident, v: &E, field: &str, types: &[Ty]) {
        let each = match cx.lookup(&name.name) {
            Some(Bind::Value(_)) => true,
            Some(Bind::Local(..)) => false,
            // A constant may differ between the checked sizes.
            None => return,
        };
        let plain = self.ty_of(cx, v);
        let loose = plain.is_none();
        let Some(value) = plain.or_else(|| self.sure_ty_of(cx, v)) else {
            return;
        };
        if types.iter().any(|t| infer::may_equal(&self.m, t, &value)) {
            return;
        }
        let value = infer::present(value);
        let n = name.name.rsplit('.').next().unwrap_or(&name.name);
        let copy = |a: u32| &self.m.actors[a as usize].name;
        let one = |a: u32| match self.m.actors[a as usize].single {
            true => copy(a).clone(),
            false => format!("{}[{n}]", copy(a)),
        };
        let mut types = types.iter().filter(|t| !(loose && may_vary(t)));
        let what = types.find_map(|t| {
            let t = infer::present(t.clone());
            match (copies_of(t.clone()), copies_of(value.clone())) {
                (Some(a), None) if is_number(&value) => Some(format!(
                    "{field} is a copy of `{}`, and `{n}` is a number; did you mean `{}`?",
                    copy(a),
                    one(a)
                )),
                (None, Some(a)) if is_number(&t) => Some(format!(
                    "{field} is a number, and `{n}` is a copy of `{}`; did you mean `{n}.id`?",
                    copy(a)
                )),
                _ => None,
            }
        });
        let Some(what) = what else {
            return;
        };
        if each {
            // Other values of the rule may fit.
            let line = self.line_of(name.span);
            let note = format!("These are never equal on {line}: {what}");
            if !self.m.notes.contains(&note) {
                self.m.note(name.span, note);
            }
        } else {
            self.error(name.span, format!("these can never be equal: {what}"));
        }
    }

    /// Reports `l == r`, `l != r`, `l in r` or `l not in r` when the two sides
    /// can never be equal, whatever the state.
    fn comparable(&mut self, cx: &Cx, op: BinaryOp, l: (&ast::Expr, &E), r: (&ast::Expr, &E)) {
        // A named constant may well be chosen so that a comparison is always
        // false (`const Limit = none`), and `for each` goes through values
        // that differ from each other.
        if self.is_const(cx, l.0) || self.is_const(cx, r.0) {
            return;
        }
        let items = self.item_ty(cx, r.0, r.1).filter(|t| !may_vary(t));
        let differ = |a: &Ty, b: &Ty| !infer::may_equal(&self.m, a, b);
        // Through a parameter or a name of a `for` or `pick`, only a number is
        // compared with a copy by mistake for sure.
        let mixed = |a: &Ty, b: &Ty| {
            let (l, r) = (infer::present(a.clone()), infer::present(b.clone()));
            let one = |a: &Ty, b: &Ty| copies_of(a.clone()).is_some() && is_number(b);
            differ(a, b) && (one(&l, &r) || one(&r, &l))
        };
        let known = |e: &E, item: bool| {
            let ty = self.ty_of(cx, e)?;
            if item {
                infer::element_ty(ty)
            } else {
                Some(ty)
            }
        };
        let loose = |e: &E, item: bool| match item {
            true => items.clone(),
            false => self.sure_ty_of(cx, e),
        };
        let never =
            sides(op, l.1, r.1, &known, &differ).or_else(|| sides(op, l.1, r.1, &loose, &mixed));
        if let Some((lt, rt)) = never {
            let m = self.synced();
            let side = |t: &Ty| infer::only(t).map_or_else(|| t.show(m), |v| m.show(&v));
            let msg = format!(
                "these can never be equal: the left side is {}, the right side is {}",
                side(&lt),
                side(&rt)
            );
            self.error(l.1.span.to(r.1.span), msg);
        }
    }

    /// Whether `e` is, or lists, a declared constant or a `for each` value.
    fn is_const(&self, cx: &Cx, e: &ast::Expr) -> bool {
        match &e.kind {
            ExprKind::Name(n) => match cx.lookup(&n.name) {
                Some(b) => matches!(b, Bind::Value(_)),
                None => matches!(self.globals.get(&n.name), Some(G::Const(_))),
            },
            ExprKind::Set(items) | ExprKind::List(items) | ExprKind::Tuple(items) => {
                items.iter().any(|i| self.is_const(cx, i))
            }
            _ => false,
        }
    }

    /// The type of the items of `domain`, compiled as `d`, for a `for`, `pick` or `in`.
    pub fn item_ty(&mut self, cx: &Cx, domain: &ast::Expr, d: &E) -> Option<Ty> {
        let written = match &domain.kind {
            // Not a variable or definition of an actor that hides the name.
            ExprKind::Name(n) if cx.lookup(&n.name).is_none() && matches!(d.k, K::Lit(_)) => {
                match self.globals.get(&n.name) {
                    Some(G::Type(i)) => return self.type_item(*i, n.span),
                    Some(G::Actor(a)) => {
                        let copies = self.m.actors[*a as usize].copies;
                        return Some(Ty::Actor { actor: *a, copies });
                    }
                    _ => false,
                }
            }
            ExprKind::Set(_) | ExprKind::List(_) => {
                let sure = |e: &E| self.sure_ty_of(cx, e).is_some();
                !self.is_const(cx, domain)
                    && match &d.k {
                        K::Set(items) | K::List(items) => items.iter().all(sure),
                        _ => true,
                    }
            }
            _ => false,
        };
        let ty = self.loose_ty_of(cx, d).and_then(infer::element_ty)?;
        // The same for every checked size, unlike in [`may_vary`].
        Some(if written && is_number(&ty) {
            Ty::Int
        } else {
            ty
        })
    }

    /// Reports a step or action `name` that the actor of `who` does not have.
    fn has_step(&mut self, a: u32, name: &ast::Ident, actions: bool) {
        let scope = &self.actor_scopes[a as usize];
        if scope.labels.contains(&name.name) || actions && scope.actions.contains(&name.name) {
            return;
        }
        let actor = &self.m.actors[a as usize].name;
        let what = if actions { "action or step" } else { "step" };
        let msg = format!("`{actor}` has no {what} named `{}`", name.name);
        self.error(name.span, msg);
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

    /// The variable `field` of `copy`, which is one of actor `actor`.
    fn copy_var(
        &mut self,
        cx: &Cx,
        copy: E,
        field: &ast::Ident,
        actor: Option<u32>,
        span: Span,
    ) -> Option<LVal> {
        if cx.monitor.is_some() && actor.is_some() {
            self.error(
                span,
                "a monitor may read the model's variables but not change them",
            );
            return None;
        }
        let scope = actor.map(|a| &self.actor_scopes[a as usize]);
        if let Some(scope) = scope.filter(|s| !s.vars.contains_key(&field.name)) {
            let ItemKind::Actor(act) = &self.ast.items[scope.item].kind else {
                unreachable!("actor scope of a non-actor item")
            };
            self.error(
                field.span,
                format!("`{}` has no variable `{}`", act.name.name, field.name),
            );
            return None;
        }
        let sym = self.syms.intern(&field.name);
        Some(LVal {
            root: Root::ActorVar(copy, sym),
            path: vec![],
            open: false,
            span,
        })
    }

    /// Whether `field` of a target may be a variable of a copy, or the path
    /// to it may lead through one.
    fn may_reach_copy(&self, cx: &Cx, lv: &LVal, field: Sym) -> bool {
        let start = LVal {
            path: vec![],
            ..lv.clone()
        };
        let mut path = lv.path.clone();
        path.push(PathStep::Field(field));
        let ty = self.ty_of(cx, &read_back(&start));
        ty.is_none_or(|t| self.reaches_copy(&t, &path))
    }

    /// Whether a path into a value of type `t` may lead to a variable of a copy.
    fn reaches_copy(&self, t: &Ty, path: &[PathStep]) -> bool {
        let Some((step, rest)) = path.split_first() else {
            return false;
        };
        let has = |a: u32, f: &Sym| {
            let vars = &self.actor_scopes[a as usize].vars;
            vars.contains_key(self.syms.name(*f))
        };
        let part = |fs: &[(Sym, Ty)], f: &Sym| {
            fs.iter().any(|(n, t)| n == f && self.reaches_copy(t, rest))
        };
        match (t, step) {
            (Ty::Optional(t), _) => self.reaches_copy(t, path),
            (Ty::Actor { actor, .. }, PathStep::Field(f)) => has(*actor, f),
            // Any copy inside these values may be the one.
            (Ty::OneOf(s), _) => {
                let mut actors = std::collections::HashSet::new();
                s.iter()
                    .for_each(|v| crate::symmetry::actors_in(v, &mut actors));
                path.iter().any(|step| match step {
                    PathStep::Field(f) => actors.iter().any(|a| has(*a, f)),
                    PathStep::Index(_) => false,
                })
            }
            (Ty::Map(_, t) | Ty::List(t, _), PathStep::Index(_)) => self.reaches_copy(t, rest),
            (Ty::Tuple(ts), PathStep::Index(i)) => match &i.k {
                K::Lit(Value::Int(i)) => ts
                    .get(*i as usize)
                    .is_some_and(|t| self.reaches_copy(t, rest)),
                _ => ts.iter().any(|t| self.reaches_copy(t, rest)),
            },
            (Ty::Record(fs), PathStep::Field(f)) => part(fs, f),
            (Ty::Union(vs), PathStep::Field(f)) => vs.iter().any(|(_, fs)| part(fs, f)),
            _ => false,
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
                            open: false,
                            span: e.span,
                        });
                    }
                }
                if let Some(m) = cx.monitor {
                    if let Some(&slot) = self.monitor_vars[m].get(&n.name) {
                        return Some(LVal {
                            root: Root::Global(slot),
                            path: vec![],
                            open: false,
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
                            open: false,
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
                    // A place that holds a copy: this is the copy's variable.
                    let held = read_back(&lv);
                    let ty = self.ty_of(cx, &held).map(infer::present);
                    if ty.clone().and_then(copies_of).is_some() {
                        return Some(LVal {
                            root: Root::ActorVar(held, sym),
                            path: vec![],
                            open: false,
                            span: e.span,
                        });
                    }
                    lv.open |= match ty {
                        Some(Ty::OneOf(_)) | None => self.may_reach_copy(cx, &lv, sym),
                        Some(_) => false,
                    };
                    lv.path.push(PathStep::Field(sym));
                    lv.span = e.span;
                    Some(lv)
                } else {
                    let actor = self.static_actor(cx, base);
                    let copy = self.expr(cx, base);
                    self.copy_var(cx, copy, field, actor, e.span)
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
            ExprKind::List(items) if items.len() == 1 && !cx.asks => {
                EventPat::State(self.expr(cx, &items[0]))
            }
            ExprKind::Message {
                subject,
                direction,
                message,
            } => {
                let who = self.who(cx, subject);
                let copy = self.copy_of(cx, subject).map(|(_, i)| i.name.clone());
                let copy = std::mem::replace(&mut cx.copy, copy);
                let was = (cx.pattern, cx.message);
                (cx.pattern, cx.message) = (true, true);
                let pat = self.pattern(cx, message);
                (cx.pattern, cx.message) = was;
                cx.copy = copy;
                if let (ExprKind::Name(n), Pat::Eq(v)) = (&message.kind, &pat) {
                    let carried = self.m.channels.iter().map(|c| c.msg_ty.clone());
                    let carried: Vec<Ty> = carried.collect();
                    self.copy_or_number(cx, n, v, "the message", &carried);
                }
                match direction {
                    ast::Direction::Sends => EventPat::Send { who, pat },
                    ast::Direction::Receives => EventPat::Receive { who, pat },
                }
            }
            ExprKind::Field { base, field } => {
                let known =
                    self.all_actions.contains(&field.name) || self.all_labels.contains(&field.name);
                if !known {
                    self.error(
                        field.span,
                        format!("`{}` is not an action or a process step", field.name),
                    );
                }
                let who = self.who(cx, base);
                let actor = match &who {
                    Who::AnyCopy(a) | Who::Bind(a, _) => Some(*a),
                    Who::Expr(e) => self.actor_of(cx, e),
                    _ => None,
                };
                if let (true, Some(a)) = (known, actor) {
                    self.has_step(a, field, true);
                }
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
                    let what = expected_event(cx);
                    self.error(
                        e.span,
                        format!("`{}` is not an event; expected {what}", n.name),
                    );
                    EventPat::State(E::new(K::Lit(Value::Bool(false)), e.span))
                }
            },
            _ => {
                let what = expected_event(cx);
                self.error(e.span, format!("expected an event: {what}"));
                EventPat::State(E::new(K::Lit(Value::Bool(false)), e.span))
            }
        }
    }

    /// The actor and the name in `A[p]`.
    fn copy_of<'e>(&self, cx: &Cx, e: &'e ast::Expr) -> Option<(u32, &'e ast::Ident)> {
        let ExprKind::Index { base, index } = &e.kind else {
            return None;
        };
        match (&base.kind, &index.kind) {
            (ExprKind::Name(b), ExprKind::Name(i)) => Some((self.actor_named(cx, &b.name)?, i)),
            _ => None,
        }
    }

    fn who(&mut self, cx: &mut Cx, e: &ast::Expr) -> Who {
        if let ExprKind::Name(n) = &e.kind {
            if let Some(a) = self.actor_named(cx, &n.name) {
                return if self.m.actors[a as usize].single {
                    Who::Expr(E::new(K::Lit(Value::Actor(a, 0)), e.span))
                } else {
                    Who::AnyCopy(a)
                };
            }
        }
        if let Some((a, i)) = self.copy_of(cx, e) {
            let unbound = match cx.lookup(&i.name) {
                // A condition may set the name again for itself.
                Some(Bind::Local(_, BindKind::OtherEvent)) => !cx.event,
                Some(_) => false,
                None => !self.globals.contains_key(&i.name),
            };
            if cx.pattern && unbound {
                let l = cx.local(&i.name, BindKind::Step);
                if self.m.actors[a as usize].keys.is_none() {
                    cx.local_tys.insert(l, Ty::Int);
                }
                return Who::Bind(a, l);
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
        self.actor_named(cx, &name.name)
    }

    /// Whether something here has `name`, so that it is not the global one: a
    /// local name, or a variable or definition of the actor or monitor.
    fn hides(&self, cx: &Cx, name: &str) -> bool {
        let own = cx.actor.is_some_and(|a| {
            let scope = &self.actor_scopes[a as usize];
            scope.vars.contains_key(name) || scope.defs.contains_key(name)
        });
        let watched = |m: usize| {
            self.monitor_vars
                .get(m)
                .is_some_and(|v| v.contains_key(name))
        };
        let me = name == "me" && cx.actor.is_some();
        me || own || cx.monitor.is_some_and(watched) || cx.lookup(name).is_some()
    }

    /// The actor that `name` means here, unless it is a local name or a
    /// variable or definition of the actor or monitor around.
    fn actor_named(&self, cx: &Cx, name: &str) -> Option<u32> {
        if self.hides(cx, name) {
            return None;
        }
        match self.globals.get(name) {
            Some(G::Actor(a)) => Some(*a),
            _ => None,
        }
    }
}

/// The value that `lv` names now.
fn read_back(lv: &LVal) -> E {
    let span = lv.span;
    let root = match &lv.root {
        Root::Global(s) => K::Global(*s),
        Root::Own { actor, var } => K::Own {
            actor: *actor,
            var: *var,
        },
        Root::Local(l) => K::Local(*l),
        Root::ActorVar(copy, f) => K::Field(Box::new(copy.clone()), *f),
    };
    lv.path.iter().fold(E::new(root, span), |x, step| {
        let x = Box::new(x);
        let k = match step {
            PathStep::Index(i) => K::Index(x, Box::new(i.clone())),
            PathStep::Field(f) => K::Field(x, *f),
        };
        E::new(k, span)
    })
}

/// The events that a place takes.
fn expected_event(cx: &Cx) -> &'static str {
    if cx.asks {
        return "an action like `Go`, a step like `A[1].Send`, or a message like `(A sends M)`";
    }
    "an action like `Go`, a step like `A[1].Send`, a message like `A sends M`, or `[condition]`"
}

pub(super) const ENABLED_MESSAGE: &str =
    "`enabled` takes a message in parentheses, like `enabled (A sends M)`";

/// Whether `e` is `enabled A`, as at the start of `enabled A sends M`.
pub(super) fn is_enabled(e: &ast::Expr) -> bool {
    let op = UnaryOp::Enabled;
    matches!(&e.kind, ExprKind::Unary { op: o, .. } if *o == op)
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
                if c.actor_named(cx, &n.name).is_some() {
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

/// The types of the two sides of a comparison, if they are `wrong` together.
/// `ty_of` gives the type of an expression, or of the items of one.
fn sides(
    op: BinaryOp,
    l: &E,
    r: &E,
    ty_of: &dyn Fn(&E, bool) -> Option<Ty>,
    wrong: &dyn Fn(&Ty, &Ty) -> bool,
) -> Option<(Ty, Ty)> {
    let lt = ty_of(l, false)?;
    let rt = match (op, &r.k) {
        (BinaryOp::Eq | BinaryOp::Ne, _) => ty_of(r, false),
        // Each item written out must make sense.
        (_, K::Set(items) | K::List(items)) => {
            let mut types = items.iter().filter_map(|i| ty_of(i, false));
            types.find(|t| wrong(&lt, t))
        }
        _ => ty_of(r, true),
    }?;
    wrong(&lt, &rt).then_some((lt, rt))
}

/// Whether all values of a type are numbers.
fn is_number(t: &Ty) -> bool {
    match t {
        Ty::Int | Ty::Range(..) => true,
        Ty::OneOf(s) => s.iter().all(|v| matches!(v, Value::Int(_))),
        _ => false,
    }
}

/// Whether a type is a constant set with numbers or copies. For another of the
/// checked sizes it may have others.
fn may_vary(t: &Ty) -> bool {
    let mixes = |v: &Value| matches!(v, Value::Int(_) | Value::Actor(..));
    matches!(infer::present(t.clone()), Ty::OneOf(s) if s.iter().any(mixes))
}

/// The actor of which all values of a type are copies.
pub(super) fn copies_of(t: Ty) -> Option<u32> {
    match t {
        Ty::Actor { actor, .. } => Some(actor),
        Ty::OneOf(s) => {
            let mut copies = s.iter().map(|v| match v {
                Value::Actor(a, _) => Some(*a),
                _ => None,
            });
            let first = copies.next()??;
            copies.all(|a| a == Some(first)).then_some(first)
        }
        _ => None,
    }
}

#[test]
fn modules_know_the_functions() {
    let names: Vec<_> = BUILTINS.iter().map(|entry| entry.0).collect();
    assert_eq!(names, qedo_core::modules::FUNCTIONS);
}
