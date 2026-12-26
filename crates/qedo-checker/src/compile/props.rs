//! Properties (`expect`, `scenario`) and monitors.

use super::expr::{copies_of, is_enabled, ENABLED_MESSAGE};
use super::{BindKind, Compiler, Cx, G};
use crate::infer;
use crate::ir::*;
use crate::value::{Sym, Value};
use qedo_core::ast::{self, BinaryOp, ExprKind, ItemKind, QuantKind, SeqKind, UnaryOp};
use qedo_core::Span;

const FAIR_TAKES: &str = "`fair` takes actions, like `fair: Take or Give` or \
                          `fair for each p in Phil: p.Take`";

/// Whether an expression uses temporal operators (so it is not a plain
/// condition on one state).
fn temporal(e: &ast::Expr) -> bool {
    match &e.kind {
        // What a step does, asked of one state.
        ExprKind::Unary {
            op: UnaryOp::Enabled,
            ..
        } => false,
        ExprKind::Unary { op, operand } => {
            matches!(
                op,
                UnaryOp::Always
                    | UnaryOp::Eventually
                    | UnaryOp::Never
                    | UnaryOp::Possible
                    | UnaryOp::Next
            ) || temporal(operand)
        }
        ExprKind::Binary { op, lhs, rhs } => {
            matches!(op, BinaryOp::Until | BinaryOp::LeadsTo) || temporal(lhs) || temporal(rhs)
        }
        ExprKind::Seq { .. } | ExprKind::Message { .. } => true,
        _ => false,
    }
}

/// Whether `never (…)` holds an event pattern: a sequence, or one message
/// event such as `A sends M`.
fn has_seq(e: &ast::Expr) -> bool {
    matches!(e.kind, ExprKind::Seq { .. } | ExprKind::Message { .. })
}

impl Compiler<'_> {
    pub fn monitors(&mut self) {
        let ast = self.ast;
        let mut idx = 0;
        for item in &ast.items {
            let ItemKind::Monitor(mon) = &item.kind else {
                continue;
            };
            let mut handlers = Vec::new();
            for mi in &mon.items {
                match mi {
                    ast::MonitorItem::Var(_) => {}
                    ast::MonitorItem::Handler(h) => {
                        let mut cx = Cx::new(None);
                        cx.monitor = Some(idx);
                        cx.property = true;
                        if h.channel.is_some() {
                            self.error(
                                h.span,
                                "a monitor watches events (`on A receives M:`), not channels",
                            );
                        }
                        cx.pattern = true;
                        let event = self.event(&mut cx, &h.event);
                        cx.pattern = false;
                        let mut code = Vec::new();
                        self.block(&mut cx, &h.body, &mut code);
                        code.push(Ins {
                            i: I::End,
                            span: h.span,
                        });
                        let prog = self.m.programs.len() as u32;
                        self.m.programs.push(Program {
                            spans: vec![],
                            code,
                            frame: cx.frame as usize,
                            names: cx.names,
                            params: 0,
                        });
                        handlers.push(MonitorHandler { event, prog });
                    }
                    ast::MonitorItem::Pending(p) => {
                        let mut cx = Cx::new(None);
                        cx.monitor = Some(idx);
                        cx.property = true;
                        let c = self.expr(&mut cx, p);
                        let f = Formula::Always(Box::new(Formula::Eventually(Box::new(
                            Formula::Not(Box::new(Formula::Atom(c))),
                        ))));
                        self.m.properties.push(Property {
                            name: format!("{} (not pending forever)", mon.name.value),
                            span: p.span,
                            instances: vec![Instance {
                                binding: String::new(),
                                check: Check::Ltl(f),
                                frame: cx.frame as usize,
                                names: cx.names,
                            }],
                        });
                    }
                    ast::MonitorItem::Assert {
                        cond,
                        message,
                        span,
                    } => {
                        let mut cx = Cx::new(None);
                        cx.monitor = Some(idx);
                        cx.property = true;
                        let c = self.expr(&mut cx, cond);
                        let msg = message
                            .as_ref()
                            .map(|m| m.value.clone())
                            .unwrap_or_else(|| "assertion".into());
                        self.m.properties.push(Property {
                            name: format!("{}: {msg}", mon.name.value),
                            span: *span,
                            instances: vec![Instance {
                                binding: String::new(),
                                check: Check::Invariant(c),
                                frame: cx.frame as usize,
                                names: cx.names,
                            }],
                        });
                    }
                }
            }
            self.m.monitors.push(Monitor {
                name: mon.name.value.clone(),
                handlers,
            });
            idx += 1;
        }
    }

    pub fn properties(&mut self) {
        let ast = self.ast;
        for item in &ast.items {
            match &item.kind {
                ItemKind::Expect { name, formula } => {
                    if qedo_core::refine::made(name.span, formula.span) {
                        self.m.refined.push(name.span);
                    }
                    let instances =
                        self.instances(formula, &mut |c, cx, body| c.classify(cx, body));
                    self.m.properties.push(Property {
                        name: name.value.clone(),
                        span: item.span,
                        instances,
                    });
                }
                ItemKind::Scenario {
                    name,
                    modifiers,
                    pattern,
                } => {
                    let mut impossible = false;
                    for m in modifiers {
                        match m.text().as_str() {
                            "impossible" => impossible = true,
                            other => self.error(
                                m.span,
                                format!("unknown scenario option `{other}`; expected impossible"),
                            ),
                        }
                    }
                    let instances = self.instances(pattern, &mut |c, cx, body| {
                        let p = c.seq(cx, body);
                        Some(if impossible {
                            Check::Never(p)
                        } else {
                            Check::Witness(p)
                        })
                    });
                    self.m.properties.push(Property {
                        name: format!("scenario: {}", name.value),
                        span: item.span,
                        instances,
                    });
                }
                _ => {}
            }
        }
    }

    /// Expands `for each` at the start of a property into one instance per
    /// combination of values.
    fn instances(
        &mut self,
        formula: &ast::Expr,
        make: &mut dyn FnMut(&mut Self, &mut Cx, &ast::Expr) -> Option<Check>,
    ) -> Vec<Instance> {
        let Some((bindings, body)) = self.bindings(formula) else {
            return vec![];
        };
        let mut out = Vec::new();
        for b in bindings {
            let mut cx = Cx::new(None);
            cx.property = true;
            for (n, v) in &b {
                cx.bind_value(n, v.clone());
            }
            let binding = b
                .iter()
                .map(|(n, v)| {
                    // In a module the name is `Lock.n`.
                    let n = n.rsplit('.').next().unwrap_or(n);
                    // `refines` puts a number after its own: `me'3`.
                    let n = n.split('\'').next().unwrap_or(n);
                    format!("{n} = {}", self.show(v))
                })
                .collect::<Vec<_>>()
                .join(", ");
            if let Some(check) = make(self, &mut cx, body) {
                out.push(Instance {
                    binding,
                    check,
                    frame: cx.frame as usize,
                    names: cx.names,
                });
            }
        }
        out
    }

    /// Every choice of the values of `for each` at the start of `formula`, and
    /// what comes after it. `None` after an error.
    #[allow(clippy::type_complexity)]
    fn bindings<'e>(
        &mut self,
        formula: &'e ast::Expr,
    ) -> Option<(Vec<Vec<(String, Value)>>, &'e ast::Expr)> {
        let mut bindings: Vec<Vec<(String, Value)>> = vec![vec![]];
        let mut body = formula;
        while let ExprKind::Quantifier {
            kind: QuantKind::ForEach,
            names,
            domain,
            filter,
            body: inner,
        } = &body.kind
        {
            let dom = self.const_expr_value(domain)?;
            let values: Vec<Value> = match dom {
                Value::Set(s) => s.iter().cloned().collect(),
                Value::List(l) => l.iter().cloned().collect(),
                Value::Map(m) => m.keys().cloned().collect(),
                other => {
                    let shown = self.show(&other);
                    self.error(
                        domain.span,
                        format!("`for each` needs a fixed collection, not {shown}"),
                    );
                    return None;
                }
            };
            let mut next = Vec::new();
            for b in &bindings {
                let mut combos: Vec<Vec<(String, Value)>> = vec![b.clone()];
                for n in names {
                    let mut grown = Vec::new();
                    for c in &combos {
                        for v in &values {
                            let mut c2 = c.clone();
                            c2.push((n.name.clone(), v.clone()));
                            grown.push(c2);
                        }
                    }
                    combos = grown;
                }
                for c in combos {
                    if let Some(f) = filter {
                        let mut cx = Cx::constant();
                        for (n, v) in &c {
                            cx.bind_value(n, v.clone());
                        }
                        let e = self.expr(&mut cx, f);
                        match self.eval_const(&e, cx.frame as usize) {
                            Some(Value::Bool(true)) => next.push(c),
                            Some(Value::Bool(false)) => {}
                            Some(_) => {
                                self.error(f.span, "a `where` condition must be true or false");
                                return None;
                            }
                            None => return None,
                        }
                    } else {
                        next.push(c);
                    }
                }
            }
            bindings = next;
            body = inner;
        }
        Some((bindings, body))
    }

    /// The `fair` lines. The actions in them owe nothing by themselves.
    pub fn promises(&mut self) {
        let ast = self.ast;
        let mut named: Vec<(PromisedStep, Span)> = vec![];
        let lines = ast.items.iter().filter_map(|item| match &item.kind {
            ItemKind::Fair { strongly, steps } => Some((*strongly, steps)),
            _ => None,
        });
        for (line, (strongly, steps)) in lines.enumerate() {
            let place = self.line_of(steps.span);
            let errors = self.diags.len();
            let Some((bindings, body)) = self.bindings(steps) else {
                continue;
            };
            let mut parts = vec![body];
            let mut actions = vec![];
            while let Some(part) = parts.pop() {
                match &part.kind {
                    ExprKind::Binary {
                        op: BinaryOp::Or,
                        lhs,
                        rhs,
                    } => parts.extend([&**rhs, lhs]),
                    ExprKind::Name(name) | ExprKind::Field { field: name, .. } => {
                        actions.push((part, name));
                    }
                    _ => self.error(part.span, FAIR_TAKES),
                }
            }
            for binding in &bindings {
                if self.diags.len() > errors {
                    break;
                }
                let mut steps = vec![];
                for (action, name) in &actions {
                    let mut cx = Cx::constant();
                    cx.asks = true;
                    for (n, v) in binding {
                        cx.bind_value(n, v.clone());
                    }
                    if let Some(step) = self.promised_step(&mut cx, action, name, true) {
                        named.push((step, action.span));
                        steps.push(step);
                    }
                }
                let fairness = match strongly {
                    true => Fairness::Strong,
                    false => Fairness::Weak,
                };
                self.m.promises.push(Promise {
                    line,
                    place: place.clone(),
                    fairness,
                    steps,
                });
            }
            if bindings.is_empty() && self.diags.len() == errors {
                self.promise_nothing(steps, &actions, &mut named);
                let why = "its `for each` has no values to go through";
                let note = format!("`fair` in {place} promises nothing, because {why}.");
                self.m.note(steps.span, note);
            }
        }
        let mut whole: Vec<PromisedStep> = vec![];
        for (step, span) in named {
            let step = step.of_any_copy();
            if !whole.contains(&step) {
                self.owes_elsewhere(step, span);
                whole.push(step);
            }
        }
        for unit in &mut self.m.units {
            if whole.iter().any(|step| step.is(unit)) {
                unit.fairness = Fairness::Unfair;
            }
        }
        self.m.in_promises = whole;
    }

    /// A `fair` line whose `for each` has no values, as can happen at the
    /// smallest of the checked sizes. It still names its actions, and the kinds
    /// of the values say whose they are.
    fn promise_nothing(
        &mut self,
        steps: &ast::Expr,
        actions: &[(&ast::Expr, &ast::Ident)],
        named: &mut Vec<(PromisedStep, Span)>,
    ) {
        let mut cx = Cx::constant();
        cx.asks = true;
        let mut inner = steps;
        while let ExprKind::Quantifier {
            names,
            domain,
            body,
            ..
        } = &inner.kind
        {
            let domain = self.members(&mut cx, domain);
            let names = names.iter();
            let names: Vec<Local> = names.map(|n| cx.local(&n.name, BindKind::Scoped)).collect();
            cx.go_through(&names, self.ty_of(&cx, &domain));
            inner = body;
        }
        for (action, name) in actions {
            let step = self.promised_step(&mut cx, action, name, false);
            named.extend(step.map(|step| (step, action.span)));
        }
    }

    /// The action that a `fair` line names. Which copy it is of is only known
    /// if the names of `for each` have `values`.
    fn promised_step(
        &mut self,
        cx: &mut Cx,
        action: &ast::Expr,
        name: &ast::Ident,
        values: bool,
    ) -> Option<PromisedStep> {
        let is_name = matches!(action.kind, ExprKind::Name(_));
        if is_name && !matches!(self.globals.get(&name.name), Some(G::Action)) {
            self.error(
                name.span,
                format!("`{}` is not an action; {FAIR_TAKES}", name.name),
            );
            return None;
        }
        let errors = self.diags.len();
        let EventPat::Step { who, name: event } = self.event(cx, action) else {
            return None;
        };
        if self.diags.len() > errors {
            return None;
        }
        let who = match who {
            Who::Top => None,
            Who::AnyCopy(actor) | Who::Bind(actor, _) => Some((actor, None)),
            Who::Expr(e) if !values => {
                let ty = infer::wide_ty_of(&self.m, &e, &|l| cx.local_tys.get(&l).cloned());
                let actor = ty.and_then(copies_of);
                let actor = actor.or_else(|| self.only_actor_with(event));
                let Some(actor) = actor else {
                    let action = &name.name;
                    let why = "`for each` has no values here";
                    self.error_help(
                        e.span,
                        format!("{why}, so it is not clear whose `{action}` this is"),
                        "name the actor, like `for each p in Phil where p in hungry`",
                    );
                    return None;
                };
                Some((actor, None))
            }
            Who::Expr(e) => match self.eval_const(&e, cx.frame as usize)? {
                Value::Actor(actor, copy) => Some((actor, Some(copy))),
                other => {
                    let shown = self.show(&other);
                    self.error(e.span, format!("{shown} is not a copy of an actor"));
                    return None;
                }
            },
        };
        let step = PromisedStep { who, name: event };
        if !self.m.units.iter().any(|unit| step.is(unit)) {
            self.error_help(
                name.span,
                format!(
                    "`{}` is a step of a process, and `fair` takes actions",
                    name.name
                ),
                "a whole process can be fair: `process (strongly fair):`",
            );
            return None;
        }
        Some(step)
    }

    /// The actor that has an action called `name`, if there is only one.
    fn only_actor_with(&self, name: Sym) -> Option<u32> {
        let mut actors = (0..self.m.actors.len() as u32).filter(|&actor| {
            let who = Some((actor, None));
            let step = PromisedStep { who, name };
            self.m.units.iter().any(|unit| step.is(unit))
        });
        actors.next().filter(|_| actors.next().is_none())
    }

    /// Reports an action in a `fair` line whose own fairness is written too.
    fn owes_elsewhere(&mut self, step: PromisedStep, span: Span) {
        let name = self.syms.name(step.name).to_owned();
        let mut top = self.ast.items.iter();
        let action = match step.who {
            None => top.find_map(|item| match &item.kind {
                ItemKind::Action(a) if a.name.name == name => Some(a),
                _ => None,
            }),
            Some((actor, _)) => {
                let info = &self.m.actors[actor as usize];
                if info.pauses {
                    let who = info.name.clone();
                    let what = "so nothing can be promised about its actions";
                    self.error(span, format!("`{who}` `may pause`, {what}"));
                    return;
                }
                let item = &self.ast.items[self.actor_scopes[actor as usize].item];
                let ItemKind::Actor(decl) = &item.kind else {
                    return;
                };
                decl.items.iter().find_map(|item| match item {
                    ast::ActorItem::Action(a) if a.name.name == name => Some(a),
                    _ => None,
                })
            }
        };
        let mut own = action.into_iter().flat_map(|a| &a.modifiers);
        let own = own.find(|m| m.text().ends_with("fair"));
        if let Some(own) = own {
            let (place, text) = (self.line_of(own.span), own.text());
            self.error_help(
                span,
                format!("`{name}` is `({text})` in {place}, so it cannot be in a `fair` line"),
                "the `fair` lines say all that is promised about an action that they name",
            );
        }
    }

    /// Decides how a property is checked.
    fn classify(&mut self, cx: &mut Cx, f: &ast::Expr) -> Option<Check> {
        match &f.kind {
            ExprKind::Unary {
                op: UnaryOp::Possible,
                operand,
            } => {
                if temporal(operand) {
                    self.error(operand.span, "`possible` takes a condition on one state");
                    return None;
                }
                Some(Check::Possible(self.expr(cx, operand)))
            }
            ExprKind::Unary {
                op: UnaryOp::Always,
                operand,
            } if matches!(
                operand.kind,
                ExprKind::Unary {
                    op: UnaryOp::Possible,
                    ..
                }
            ) =>
            {
                let ExprKind::Unary { operand: inner, .. } = &operand.kind else {
                    unreachable!()
                };
                if temporal(inner) {
                    self.error(
                        inner.span,
                        "`always possible` takes a condition on one state",
                    );
                    return None;
                }
                let c = self.expr(cx, inner);
                self.state_only(&c, "`always possible`");
                Some(Check::AlwaysPossible(c))
            }
            ExprKind::Unary {
                op: UnaryOp::Conserved,
                operand,
            } => {
                let e = self.expr(cx, operand);
                self.state_only(&e, "`conserved`");
                Some(Check::Conserved(e))
            }
            ExprKind::Unary {
                op: UnaryOp::Never,
                operand,
            } if has_seq(operand) => Some(Check::Never(self.seq(cx, operand))),
            ExprKind::Unary {
                op: UnaryOp::Always,
                operand,
            } if !temporal(operand) => Some(Check::Invariant(self.expr(cx, operand))),
            ExprKind::Unary {
                op: UnaryOp::Never,
                operand,
            } if !temporal(operand) => {
                let c = self.expr(cx, operand);
                let span = c.span;
                Some(Check::Invariant(E::new(K::Not(Box::new(c)), span)))
            }
            _ if !temporal(f) => Some(Check::Start(self.expr(cx, f))),
            _ => self.formula(cx, f).map(Check::Ltl),
        }
    }

    fn formula(&mut self, cx: &mut Cx, f: &ast::Expr) -> Option<Formula> {
        let b = Box::new;
        if !temporal(f) {
            return Some(Formula::Atom(self.expr(cx, f)));
        }
        Some(match &f.kind {
            ExprKind::Unary { op, operand } => {
                let inner = self.formula(cx, operand)?;
                match op {
                    UnaryOp::Not => Formula::Not(b(inner)),
                    UnaryOp::Always => Formula::Always(b(inner)),
                    UnaryOp::Eventually => Formula::Eventually(b(inner)),
                    UnaryOp::Never => Formula::Always(b(Formula::Not(b(inner)))),
                    UnaryOp::Next => Formula::Next(b(inner)),
                    UnaryOp::Possible => {
                        self.error(f.span, "`possible` must be the whole property (it is about some run, not every run)");
                        return None;
                    }
                    _ => {
                        self.error(
                            f.span,
                            "this operator cannot be applied to a temporal formula",
                        );
                        return None;
                    }
                }
            }
            ExprKind::Binary { op, lhs, rhs } => {
                let l = self.formula(cx, lhs)?;
                let r = self.formula(cx, rhs)?;
                match op {
                    BinaryOp::And => Formula::And(b(l), b(r)),
                    BinaryOp::Or => Formula::Or(b(l), b(r)),
                    BinaryOp::Implies => Formula::Or(b(Formula::Not(b(l))), b(r)),
                    BinaryOp::Until => Formula::Until(b(l), b(r)),
                    BinaryOp::LeadsTo => Formula::Always(b(Formula::Or(
                        b(Formula::Not(b(l))),
                        b(Formula::Eventually(b(r))),
                    ))),
                    _ => {
                        self.error(
                            f.span,
                            "this operator cannot be applied to a temporal formula",
                        );
                        return None;
                    }
                }
            }
            ExprKind::Message { subject, .. } if is_enabled(subject) => {
                self.error(f.span, ENABLED_MESSAGE);
                return None;
            }
            ExprKind::Seq { .. } | ExprKind::Message { .. } => {
                self.error(
                    f.span,
                    "an event pattern must be used as `never (pattern)` or in a `scenario`",
                );
                return None;
            }
            _ => {
                self.error(f.span, "this cannot be used in a temporal formula");
                return None;
            }
        })
    }

    /// An event sequence: `A then B then, without C, D`.
    pub fn seq(&mut self, cx: &mut Cx, e: &ast::Expr) -> Pattern {
        let mut parts: Vec<&ast::Expr> = Vec::new();
        let mut links_ast: Vec<&SeqKind> = Vec::new();
        fn flatten<'e>(
            e: &'e ast::Expr,
            parts: &mut Vec<&'e ast::Expr>,
            links: &mut Vec<&'e SeqKind>,
        ) {
            match &e.kind {
                ExprKind::Seq { kind, lhs, rhs } => {
                    flatten(lhs, parts, links);
                    links.push(kind);
                    flatten(rhs, parts, links);
                }
                _ => parts.push(e),
            }
        }
        flatten(e, &mut parts, &mut links_ast);
        if parts.len() > 63 {
            self.error(e.span, "a pattern can have at most 63 events");
            parts.truncate(63);
            links_ast.truncate(62);
        }
        cx.pattern = true;
        let mut event = |e: &ast::Expr| {
            // Names in a condition, as in `[last step is A receives Hi(n: k)
            // and x > k]`, are only for that condition.
            let condition = matches!(e.kind, ExprKind::List(_));
            if condition {
                cx.push();
            }
            cx.event = !condition;
            let out = self.event(cx, e);
            cx.event = false;
            if condition {
                cx.pop();
            }
            cx.end_event();
            out
        };
        let events = parts.iter().map(|p| event(p)).collect();
        let links = links_ast
            .iter()
            .map(|k| match k {
                SeqKind::Then => Link::Then,
                SeqKind::Immediately => Link::Immediately,
                SeqKind::Without(w) => Link::Without(event(w), w.span),
            })
            .collect();
        cx.pattern = false;
        Pattern {
            events,
            spans: parts.iter().map(|p| p.span).collect(),
            links,
            frame: cx.frame as usize,
        }
    }
}
