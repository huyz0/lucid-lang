//! Statements and processes, compiled to step programs.

use super::{BindKind, Compiler, Cx, ProcBuild, G};
use crate::ir::*;
use crate::sorted::{SortedMap, SortedSet};
use crate::ty::Ty;
use crate::value::Value;
use crate::{eval, explore, infer, visit};
use qedo_core::ast::{self, ExprKind, StmtKind};
use qedo_core::Span;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

impl Compiler<'_> {
    pub fn block(&mut self, cx: &mut Cx, stmts: &[ast::Stmt], code: &mut Vec<Ins>) {
        cx.push();
        for s in stmts {
            self.stmt(cx, s, code);
        }
        cx.pop();
    }

    fn emit(code: &mut Vec<Ins>, i: I, span: Span) -> usize {
        code.push(Ins { i, span });
        code.len() - 1
    }

    /// Ends the current step of a process.
    fn then(
        &mut self,
        cx: &mut Cx,
        code: &mut Vec<Ins>,
        label: Option<u32>,
        progress: bool,
        span: Span,
    ) {
        let at = Self::emit(
            code,
            I::Then {
                next: 0,
                clear: vec![],
            },
            span,
        );
        let keep = cx.for_locals.clone();
        if let Some(p) = cx.proc.as_mut() {
            p.thens.push((at, label, progress, keep));
        }
        cx.expire_step_locals();
        cx.effect = false;
        cx.fresh = true;
    }

    /// Whether an expression surely has something to go through, in any state.
    fn never_empty(&mut self, e: &E) -> bool {
        match &e.k {
            K::List(items) | K::Set(items) => return !items.is_empty(),
            K::Comprehension {
                domain,
                filter: None,
                ..
            } => return self.never_empty(domain),
            K::Binary(ast::BinaryOp::Add | ast::BinaryOp::Union, a, b) => {
                return self.never_empty(a) || self.never_empty(b)
            }
            K::Cond(_, a, b) => return self.never_empty(a) && self.never_empty(b),
            _ => {}
        }
        match self.constant(e) {
            Some(Ok(Value::Set(s))) => !s.is_empty(),
            Some(Ok(Value::List(l))) => !l.is_empty(),
            Some(Ok(Value::Map(m))) => !m.is_empty(),
            _ => false,
        }
    }

    /// The value of an expression that is the same in every state and step, or
    /// why it has none. `None` if it reads a variable or a name of the step.
    fn constant(&mut self, e: &E) -> Option<Result<Value, eval::EvalError>> {
        // The names from outside of the expression have no value here.
        let (mut used, mut bound) = (vec![], vec![]);
        visit::walk(e, &mut |e| match &e.k {
            K::Local(l) => used.push(*l),
            K::Comprehension { binds, .. } | K::Quant { binds, .. } => bound.extend(binds),
            K::Fold { result, binds, .. } => {
                bound.push(*result);
                bound.extend(binds);
            }
            _ => {}
        });
        if used.iter().any(|l| !bound.contains(l)) || !explore::state_free(&self.m.defs, e) {
            return None;
        }
        self.synced();
        Some(eval::eval_const(&self.m, e, &mut vec![]))
    }

    /// The weights of `pick … from domain weighted e`, as a literal map from
    /// values to numbers from 1. `item` is the type of what is picked, where
    /// known.
    fn weights(&mut self, cx: &mut Cx, e: &ast::Expr, domain: &E, item: Option<&Ty>) -> Option<E> {
        const LIKE: &str = "write a map from values to whole numbers, like `{a: 9, b: 1}`";
        let errors = self.diags.len();
        let compiled = self.expr(cx, e);
        if self.diags.len() > errors {
            return None;
        }
        let map = match self.constant(&compiled) {
            Some(Ok(Value::Map(map))) => map,
            // A constant with a mistake, which is reported already.
            Some(Ok(Value::None)) if errors > 0 => return None,
            Some(Ok(v)) => {
                let shown = self.show(&v);
                self.error_help(e.span, format!("the weights are {shown}, not a map"), LIKE);
                return None;
            }
            Some(Err(why)) => {
                self.error(why.span, why.message);
                return None;
            }
            None => {
                self.error_help(
                    e.span,
                    "weights are the same in every step, so they cannot use a variable or a name of the step",
                    LIKE,
                );
                return None;
            }
        };
        let light = map.iter().find(|(_, w)| !matches!(w, Value::Int(1..)));
        if let Some((v, w)) = light {
            let (v, w) = (self.show(v), self.show(w));
            self.error(
                e.span,
                format!("the weight of {v} is {w}; a weight is a whole number from 1"),
            );
            return None;
        }
        // A copy of an `actor A in S` is the same as its element of `S`.
        let plain = |m: &Model, v: &Value| match v {
            Value::Actor(a, c) => eval::Env::new(m, &[]).key(*a, *c),
            _ => None,
        };
        let plain = |m: &Model, v: &Value| plain(m, v).unwrap_or_else(|| v.clone());
        let map: SortedMap<Value, Value> = map
            .iter()
            .map(|(v, w)| (plain(&self.m, v), w.clone()))
            .collect();
        // A weight for a value that is never picked is likely a mistake. Only
        // a note, since a constant may have the value for another size.
        let all: Option<SortedSet<Value>> = match self.constant(domain) {
            Some(Ok(v)) => {
                let all = eval::elements(&eval::Env::new(&self.m, &[]), &v, domain.span);
                let all = all.unwrap_or_default();
                Some(all.iter().map(|v| plain(&self.m, v)).collect())
            }
            _ => None,
        };
        let picked = |v: &Value| match (&all, item) {
            (Some(all), _) => all.contains(v),
            (None, Some(ty)) => {
                let one = Ty::OneOf(Arc::new(std::iter::once(v.clone()).collect()));
                infer::may_equal(&self.m, ty, &one)
            }
            (None, None) => true,
        };
        let never: Vec<String> = map
            .keys()
            .filter(|v| !picked(v))
            .map(|v| self.m.show(v))
            .collect();
        if !never.is_empty() {
            let line = self.line_of(e.span);
            let note = format!(
                "The `weighted` on {line} has a weight for {}, which this `pick` never takes.",
                never.join(", ")
            );
            self.m.note(e.span, note);
        }
        Some(E::new(K::Lit(Value::Map(Arc::new(map))), e.span))
    }

    fn stmt(&mut self, cx: &mut Cx, s: &ast::Stmt, code: &mut Vec<Ins>) {
        let changes = match &s.kind {
            StmtKind::Send { .. } => Some("send"),
            StmtKind::Broadcast { .. } => Some("broadcast"),
            StmtKind::Spawn(_) => Some("spawn"),
            _ => None,
        };
        if let (Some(word), Some(_)) = (changes, cx.monitor) {
            self.error(
                s.span,
                format!("a monitor watches the model without changing it, so it cannot `{word}`"),
            );
            return;
        }
        let span = s.span;
        let fresh_before = cx.fresh;
        cx.fresh = false;
        match &s.kind {
            StmtKind::Assign { target, op, value } => {
                let v = self.expr(cx, value);
                if let Some(t) = self.lval(cx, target) {
                    Self::emit(
                        code,
                        I::Assign {
                            target: t,
                            op: *op,
                            value: v,
                        },
                        span,
                    );
                }
                cx.effect = true;
            }
            StmtKind::Let { names, value } => {
                let v = self.expr(cx, value);
                if names.len() == 1 {
                    let l = cx.local(&names[0].name, BindKind::Step);
                    Self::emit(code, I::Let(l, v), span);
                } else {
                    let ls = names
                        .iter()
                        .map(|n| cx.local(&n.name, BindKind::Step))
                        .collect();
                    Self::emit(code, I::LetTuple(ls, v), span);
                }
            }
            StmtKind::When(c) => {
                if cx.effect {
                    self.error_help(
                        span,
                        "`when` must come before any change in a step",
                        "move this `when` above the assignments, or start a new step with `then`",
                    );
                }
                let c = self.expr(cx, c);
                Self::emit(code, I::When(c), span);
            }
            StmtKind::Pick {
                name,
                domain,
                weights,
            } => {
                let d = self.expr(cx, domain);
                let item = self.item_ty(cx, domain, &d);
                let weights = weights
                    .as_ref()
                    .and_then(|w| self.weights(cx, w, &d, item.as_ref()));
                let l = cx.local(&name.name, BindKind::Step);
                cx.know(&[l], item);
                Self::emit(code, I::Pick(l, d, weights), span);
            }
            StmtKind::If {
                branches,
                otherwise,
            } => {
                let mut ends = Vec::new();
                let before = cx.effect;
                // Without `else`, there is a way around the branches.
                let mut after = before && otherwise.is_none();
                let mut all_fresh = fresh_before || otherwise.is_some();
                // A `then` in one branch does not end the names of another.
                let names = cx.scopes.clone();
                for (cond, body) in branches {
                    cx.scopes.clone_from(&names);
                    let c = self.expr(cx, cond);
                    let jump = Self::emit(code, I::JumpIfNot(c, 0), cond.span);
                    cx.effect = before;
                    cx.fresh = false;
                    self.block(cx, body, code);
                    all_fresh &= cx.fresh;
                    after |= cx.effect;
                    ends.push(Self::emit(code, I::Jump(0), span));
                    let here = code.len();
                    if let I::JumpIfNot(_, t) = &mut code[jump].i {
                        *t = here;
                    }
                }
                if let Some(body) = otherwise {
                    cx.scopes.clone_from(&names);
                    cx.effect = before;
                    cx.fresh = false;
                    self.block(cx, body, code);
                    all_fresh &= cx.fresh;
                    after |= cx.effect;
                }
                if ends_step(std::slice::from_ref(s)) {
                    cx.expire_step_locals();
                }
                cx.effect = after;
                cx.fresh = all_fresh;
                let end = code.len();
                for j in ends {
                    code[j].i = I::Jump(end);
                }
            }
            StmtKind::Match { scrutinee, cases } => {
                let v = self.expr(cx, scrutinee);
                let ty = self.ty_of(cx, &v);
                let mut ends = Vec::new();
                let before = cx.effect;
                let mut after = false;
                let (mut all_fresh, mut pats) = (true, vec![]);
                let names = cx.scopes.clone();
                for case in cases {
                    cx.scopes.clone_from(&names);
                    cx.push();
                    let pat = self.pattern(cx, &case.pattern);
                    if let Some(t) = &ty {
                        if !infer::may_match(&self.m, t, &pat) {
                            let t = t.show(self.synced());
                            self.error(
                                case.pattern.span,
                                format!(
                                    "this case can never match: the value is always one of {t}"
                                ),
                            );
                        }
                    }
                    pats.push(pat.clone());
                    let test = Self::emit(
                        code,
                        I::Match {
                            value: v.clone(),
                            pat,
                            otherwise: 0,
                        },
                        case.pattern.span,
                    );
                    cx.effect = before;
                    cx.fresh = false;
                    self.block(cx, &case.body, code);
                    all_fresh &= cx.fresh;
                    after |= cx.effect;
                    cx.pop();
                    ends.push(Self::emit(code, I::Jump(0), span));
                    let here = code.len();
                    if let I::Match { otherwise, .. } = &mut code[test].i {
                        *otherwise = here;
                    }
                }
                if ends_step(std::slice::from_ref(s)) {
                    cx.expire_step_locals();
                }
                let always = infer::always_match(&self.m, self.loose_ty_of(cx, &v).as_ref(), &pats);
                cx.effect = after || (before && !always);
                cx.fresh = all_fresh && (fresh_before || always);
                let end = code.len();
                for j in ends {
                    code[j].i = I::Jump(end);
                }
            }
            StmtKind::For {
                names,
                domain,
                body,
            } => {
                let d = self.expr(cx, domain);
                let runs = self.never_empty(&d);
                let before = cx.effect;
                if ends_step(body) {
                    cx.expire_step_locals();
                }
                cx.push();
                let iter = cx.local("<loop>", BindKind::Scoped);
                let vars: Vec<Local> = names
                    .iter()
                    .map(|n| cx.local(&n.name, BindKind::Scoped))
                    .collect();
                let item = self.item_ty(cx, domain, &d);
                let types = match vars.len() {
                    1 => item.map(|t| vec![t]),
                    _ => item.and_then(infer::part_types),
                };
                cx.know(&vars, types.unwrap_or_default());
                Self::emit(code, I::ForInit(iter, d), span);
                let head = Self::emit(
                    code,
                    I::ForNext {
                        iter,
                        vars: vars.clone(),
                        exit: 0,
                    },
                    span,
                );
                let saved = cx.for_locals.len();
                cx.for_locals.push(iter);
                cx.for_locals.extend(vars.iter().copied());
                self.block(cx, body, code);
                cx.for_locals.truncate(saved);
                Self::emit(code, I::Jump(head), span);
                let exit = code.len();
                if let I::ForNext { exit: e, .. } = &mut code[head].i {
                    *e = exit;
                }
                cx.pop();
                // Without items, the body does not end the step.
                cx.fresh &= fresh_before || runs;
                cx.effect |= before && !runs;
            }
            StmtKind::Loop(body) => {
                if cx.proc.is_none() {
                    self.error(
                        span,
                        "`loop` is only allowed in a process; an action is one step and must end",
                    );
                    return;
                }
                // A later pass does not have the names from before the loop.
                cx.expire_step_locals();
                let head = code.len();
                self.block(cx, body, code);
                // Each pass through a loop ends a step, as if the body ended
                // with `then`, unless it already does.
                if !cx.fresh {
                    self.then(cx, code, None, false, span);
                }
                Self::emit(code, I::Jump(head), span);
            }
            StmtKind::Then { label, modifiers } => {
                if cx.proc.is_none() {
                    self.error_help(span, "`then` is only allowed in a process", "an action is one atomic step; use an actor `process` to split work into steps");
                    return;
                }
                let mut progress = false;
                for m in modifiers {
                    match m.text().as_str() {
                        "progress" => progress = true,
                        other => self.error(
                            m.span,
                            format!("unknown step option `{other}`; expected progress"),
                        ),
                    }
                }
                let label = label.as_ref().map(|l| self.syms.intern(&l.name));
                self.then(cx, code, label, progress, span);
            }
            StmtKind::Stop => {
                Self::emit(code, I::Stop, span);
                cx.effect = false;
            }
            StmtKind::Fail(msg) => {
                Self::emit(code, I::Fail(msg.value.clone()), span);
                cx.effect = false;
            }
            StmtKind::Assert { cond, message } => {
                let c = self.expr(cx, cond);
                let msg = message
                    .as_ref()
                    .map(|m| m.value.clone())
                    .unwrap_or_else(|| format!("assertion on {} failed", self.line_of(span)));
                Self::emit(code, I::Assert(c, msg), span);
            }
            StmtKind::Send { message, channel } | StmtKind::Broadcast { message, channel } => {
                let broadcast = matches!(s.kind, StmtKind::Broadcast { .. });
                let m = self.expr(cx, message);
                if let Some(c) = self.chan_ref(cx, channel) {
                    let per = self.m.channels[c.chan as usize].per.is_some();
                    if broadcast && (!per || c.index.is_some()) {
                        self.error(channel.span, "`broadcast` needs a channel with one queue per actor copy, without `[…]`");
                    } else if !broadcast && per && c.index.is_none() {
                        self.error(
                            channel.span,
                            "this channel has one queue per actor copy; say which, like `inbox[s]`",
                        );
                    } else {
                        Self::emit(
                            code,
                            I::Send {
                                chan: c,
                                msg: m,
                                broadcast,
                            },
                            span,
                        );
                    }
                }
                cx.effect = true;
            }
            StmtKind::Receive { pattern, channel } => {
                if cx.proc.is_none() {
                    self.error_help(
                        span,
                        "`receive` is only allowed in a process",
                        "in an actor, handle messages with `on Message from channel:`",
                    );
                    return;
                }
                if let Some(c) = self.chan_ref(cx, channel) {
                    if c.index.is_none() && self.queue_per_copy(&c) {
                        self.error(channel.span, "this channel has one queue per actor copy; say which, like `inbox[me]`");
                    }
                    let was = cx.pattern;
                    cx.pattern = true;
                    let pat = self.pattern(cx, pattern);
                    cx.pattern = was;
                    self.message_fits(c.chan, &pat, pattern.span);
                    Self::emit(code, I::Receive { chan: c, pat }, span);
                }
            }
            StmtKind::Spawn(call) => {
                let (name, args) = match &call.kind {
                    ExprKind::Call { callee, args } => match &callee.kind {
                        ExprKind::Name(n) => (n, args.as_slice()),
                        _ => {
                            self.error(call.span, "expected `spawn Actor(var: value, …)`");
                            return;
                        }
                    },
                    ExprKind::Name(n) => (n, &[][..]),
                    _ => {
                        self.error(call.span, "expected `spawn Actor(var: value, …)`");
                        return;
                    }
                };
                let Some(G::Actor(a)) = self.globals.get(&name.name).cloned() else {
                    self.error(name.span, format!("`{}` is not an actor", name.name));
                    return;
                };
                if !self.m.actors[a as usize].pool {
                    self.error(
                        name.span,
                        format!(
                            "`{}` is not declared with `pool`, so it cannot be spawned",
                            name.name
                        ),
                    );
                    return;
                }
                let mut out = Vec::new();
                for arg in args {
                    let Some(n) = &arg.name else {
                        self.error(
                            arg.value.span,
                            format!(
                                "name the variable to set, like `spawn {}(var: value)`",
                                name.name
                            ),
                        );
                        continue;
                    };
                    let Some(&var) = self.actor_scopes[a as usize].vars.get(&n.name) else {
                        self.error(
                            n.span,
                            format!("`{}` has no variable `{}`", name.name, n.name),
                        );
                        continue;
                    };
                    let v = self.expr(cx, &arg.value);
                    out.push((var, v));
                }
                Self::emit(
                    code,
                    I::Spawn {
                        actor: a,
                        args: out,
                    },
                    span,
                );
                cx.effect = true;
            }
            StmtKind::StartTimer { timer, duration } => {
                let d = self.expr(cx, duration);
                let is_timer = match (&timer.kind, cx.actor) {
                    (ExprKind::Name(n), Some(a)) => {
                        let actor = &self.m.actors[a as usize];
                        self.actor_scopes[a as usize]
                            .vars
                            .get(&n.name)
                            .is_some_and(|v| actor.timers.contains(v))
                    }
                    _ => false,
                };
                if !is_timer {
                    self.error(timer.span, "`start` needs one of this actor's timers");
                    return;
                }
                if let Some(t) = self.lval(cx, timer) {
                    Self::emit(
                        code,
                        I::StartTimer {
                            target: t,
                            duration: d,
                        },
                        span,
                    );
                }
                cx.effect = true;
            }
        }
    }

    /// Compiles actor `a`'s process into a program whose steps end at `then`.
    pub fn process(&mut self, a: u32, modifiers: &[ast::Modifier], body: &[ast::Stmt], span: Span) {
        if self.m.actors[a as usize].process.is_some() {
            self.error(span, "an actor may have only one process");
            return;
        }
        let (fairness, progress_first) = self.unit_modifiers(modifiers);
        let mut cx = Cx::new(Some(a));
        cx.proc = Some(ProcBuild::default());
        let mut code = Vec::new();
        self.block(&mut cx, body, &mut code);
        code.push(Ins { i: I::End, span });
        let build = cx.proc.take().unwrap_or_default();
        let frame = cx.frame;
        // A step starts where a `then` leads, after skipping plain jumps.
        let canon = |mut pc: usize, code: &[Ins]| -> Option<usize> {
            for _ in 0..=code.len() {
                match code[pc].i {
                    I::Jump(t) => pc = t,
                    _ => return Some(pc),
                }
            }
            None
        };
        let Some(entry) = canon(0, &code) else {
            self.error(span, "this process loops forever without a `then`");
            return;
        };
        let mut labels: HashMap<u32, Vec<usize>> = HashMap::new();
        let mut label_at: HashMap<usize, u32> = HashMap::new();
        let mut progress = Vec::new();
        let start = self.syms.intern("start");
        labels.entry(start).or_default().push(entry);
        label_at.insert(entry, start);
        if progress_first {
            progress.push(entry);
        }
        let all: Vec<Local> = (0..frame).collect();
        // Different labels may lead to the same code, as when both branches
        // of an `if` end with one. Each has a position of its own then, right
        // after its `then`: at the jump to that code, or at the code itself.
        // So has a `then` without a label there. The start keeps its own.
        let leads: Vec<_> = build
            .thens
            .iter()
            .map(|(at, ..)| canon(at + 1, &code))
            .collect();
        let mut label_of: HashMap<usize, u32> = HashMap::new();
        let mut shared: HashSet<usize> = HashSet::new();
        for ((_, label, ..), next) in build.thens.iter().zip(&leads) {
            if let (Some(l), Some(next)) = (label, next) {
                if label_of.entry(*next).or_insert(*l) != l {
                    shared.insert(*next);
                }
            }
        }
        let mut places: HashMap<(usize, Option<u32>), usize> = HashMap::new();
        for ((at, label, prog, keep), next) in build.thens.iter().zip(leads) {
            let Some(next) = next else {
                self.error(
                    code[*at].span,
                    "the code after this `then` loops forever without another `then`",
                );
                continue;
            };
            let clear = all.iter().copied().filter(|l| !keep.contains(l)).collect();
            // A pass counts as progress whatever name it ends with.
            let back = progress_first && next == entry;
            let to_start = next == entry && label.is_none_or(|l| l == start);
            let next = match shared.contains(&next) && !to_start {
                true => *places.entry((next, *label)).or_insert(at + 1),
                false => next,
            };
            code[*at].i = I::Then { next, clear };
            if let Some(l) = label {
                let ps = labels.entry(*l).or_default();
                if !ps.contains(&next) {
                    ps.push(next);
                }
                label_at.insert(next, *l);
            }
            if *prog || back {
                progress.push(next);
            }
        }
        // Unlabelled steps are named after their first line.
        let mut positions: Vec<usize> = build
            .thens
            .iter()
            .filter_map(|(at, ..)| match code[*at].i {
                I::Then { next, .. } => Some(next),
                _ => None,
            })
            .collect();
        positions.push(entry);
        let named = labels.clone();
        for p in positions {
            if let std::collections::hash_map::Entry::Vacant(e) = label_at.entry(p) {
                let first = &code[crate::ir::lands(&code, p)];
                let name = if matches!(first.i, I::End) {
                    "end".to_string()
                } else {
                    self.line_of(first.span)
                };
                let sym = self.syms.intern(&name);
                e.insert(sym);
                // `is at end` is about a label `end` of the model.
                if !named.contains_key(&sym) {
                    labels.entry(sym).or_default().push(p);
                }
            }
        }
        let prog = self.m.programs.len() as u32;
        self.m.programs.push(Program {
            code,
            frame: frame as usize,
            names: cx.names,
            params: 0,
        });
        let mut names: Vec<u32> = labels.keys().copied().collect();
        names.sort();
        self.m.actors[a as usize].step_names.extend(names);
        self.m.actors[a as usize].process = Some(Process {
            prog,
            entry,
            labels,
            label_at,
            progress,
            fairness,
        });
        self.add_frame_slots(a, frame);
        // The process starts at its entry step.
        let actor = self.m.actors[a as usize].clone();
        if let Some(pc) = actor.pc {
            for copy in 0..actor.copies {
                let slot = actor.slot(copy, pc);
                self.m.slots[slot].init = SlotInit::Fixed(crate::value::Value::Int(entry as i64));
            }
        }
    }
}

/// Whether a body can end the step it starts in.
pub(super) fn ends_step(body: &[ast::Stmt]) -> bool {
    body.iter().any(|s| match &s.kind {
        StmtKind::Then { .. } | StmtKind::Loop(_) => true,
        StmtKind::If {
            branches,
            otherwise,
        } => {
            let mut bodies = branches.iter().map(|(_, b)| b).chain(otherwise);
            bodies.any(|b| ends_step(b))
        }
        StmtKind::Match { cases, .. } => cases.iter().any(|c| ends_step(&c.body)),
        StmtKind::For { body, .. } => ends_step(body),
        _ => false,
    })
}
