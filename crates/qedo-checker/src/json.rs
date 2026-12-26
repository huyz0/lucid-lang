//! Qedo View JSON: a model's structure and check results for drawing.
//!
//! The browser renderer (`web/qedo-react`) and the `qedo-render` image tool
//! read this document. It holds, per checked model (one per swept constant
//! combination): the variables, actors with their process step graphs,
//! channels with who sends and receives on them, properties, `view` hints,
//! and every result with its trace, each state split into globals, actor
//! copies and channel queues. Values are tagged (`{"k": "int", "v": 3}`) so a
//! reader can choose a widget for each kind. The format is described in
//! `web/qedo-react/src/types.ts`; `version` changes when it breaks.

use crate::explore::{State, Trace, Verdict};
use crate::ir::*;
use crate::report::{describe_step, Report};
use crate::value::{Names, Value};
use qedo_core::ast::{Expr, ExprKind, ItemKind, ViewItem};
use qedo_core::LineIndex;
use std::fmt::Write as _;

/// The format version written in every document.
pub const VERSION: u32 = 1;

/// The whole document for the reports of one source file.
pub fn document(src: &str, reports: &[Report]) -> String {
    render_document(src, reports, false)
}

/// Browser editor variant with source ranges, leaving the versioned export unchanged.
pub fn editor_document(src: &str, reports: &[Report]) -> String {
    render_document(src, reports, true)
}

fn render_document(src: &str, reports: &[Report], positions: bool) -> String {
    let lines = LineIndex::new(src);
    let view = view_hints(src);
    let mut w = W::default();
    w.open('{');
    w.key("version");
    w.raw(&VERSION.to_string());
    w.key("models");
    w.open('[');
    for r in reports {
        w.item();
        model(&mut w, src, &lines, r, &view, positions);
    }
    w.close(']');
    w.close('}');
    w.out.push('\n');
    w.out
}

/// The document for a model that did not compile: its diagnostics.
pub fn errors(src: &str, diags: &[qedo_core::Diagnostic]) -> String {
    render_errors(src, diags, false)
}

/// Include severity and a one-based, end-exclusive Unicode character range.
pub fn editor_errors(src: &str, diags: &[qedo_core::Diagnostic]) -> String {
    render_errors(src, diags, true)
}

fn position(w: &mut W, src: &str, lines: &LineIndex, span: qedo_core::Span) {
    let (line, column) = lines.line_col(src, span.start);
    let (end_line, end_column) = lines.line_col(src, span.end);
    for (name, value) in [
        ("line", line),
        ("column", column),
        ("endLine", end_line),
        ("endColumn", end_column),
    ] {
        w.key(name);
        w.num(value);
    }
}

fn render_errors(src: &str, diags: &[qedo_core::Diagnostic], positions: bool) -> String {
    let lines = LineIndex::new(src);
    let mut w = W::default();
    w.open('{');
    w.key("version");
    w.raw(&VERSION.to_string());
    w.key("models");
    w.raw("[]");
    w.key("errors");
    w.open('[');
    for d in diags {
        w.item();
        w.open('{');
        w.key("message");
        w.str(&d.message);
        if positions {
            position(&mut w, src, &lines, d.span);
            w.key("severity");
            w.str(match d.severity {
                qedo_core::Severity::Error => "error",
                qedo_core::Severity::Warning => "warning",
            });
            if let Some(help) = &d.help {
                w.key("help");
                w.str(help);
            }
        } else {
            w.key("line");
            w.num(lines.line_col(src, d.span.start).0);
        }
        w.key("text");
        w.str(&d.render(src));
        w.close('}');
    }
    w.close(']');
    w.close('}');
    w.out.push('\n');
    w.out
}

/// A tiny JSON writer that tracks where commas go.
#[derive(Default)]
struct W {
    out: String,
    /// Whether the innermost open object or array has an entry yet.
    first: Vec<bool>,
}

impl W {
    fn open(&mut self, c: char) {
        self.out.push(c);
        self.first.push(true);
    }

    fn close(&mut self, c: char) {
        self.first.pop();
        self.out.push(c);
    }

    fn sep(&mut self) {
        let f = self
            .first
            .last_mut()
            .expect("entries are written inside a container");
        if !*f {
            self.out.push(',');
        }
        *f = false;
    }

    /// Starts an array element.
    fn item(&mut self) {
        self.sep();
    }

    fn key(&mut self, k: &str) {
        self.sep();
        self.str(k);
        self.out.push(':');
    }

    fn raw(&mut self, s: &str) {
        self.out.push_str(s);
    }

    fn num(&mut self, n: impl std::fmt::Display) {
        let _ = write!(self.out, "{n}");
    }

    fn bool(&mut self, b: bool) {
        self.raw(if b { "true" } else { "false" });
    }

    fn str(&mut self, s: &str) {
        self.out.push('"');
        for c in s.chars() {
            match c {
                '"' => self.out.push_str("\\\""),
                '\\' => self.out.push_str("\\\\"),
                '\n' => self.out.push_str("\\n"),
                '\t' => self.out.push_str("\\t"),
                '\r' => self.out.push_str("\\r"),
                c if (c as u32) < 0x20 => {
                    let _ = write!(self.out, "\\u{:04x}", c as u32);
                }
                c => self.out.push(c),
            }
        }
        self.out.push('"');
    }

    fn opt_str(&mut self, s: Option<&str>) {
        match s {
            Some(s) => self.str(s),
            None => self.raw("null"),
        }
    }

    fn strs<'a>(&mut self, items: impl IntoIterator<Item = &'a str>) {
        self.open('[');
        for s in items {
            self.item();
            self.str(s);
        }
        self.close(']');
    }
}

/// A `view` block line: what it lays out and how.
struct Hint {
    targets: Vec<String>,
    widget: Vec<String>,
    /// `colours {red: "#d33"}`: name and colour pairs.
    options: Vec<(String, String)>,
    show: Option<String>,
}

fn view_hints(src: &str) -> Vec<Hint> {
    let parsed = qedo_core::parse(src);
    let text = |e: &Expr| src[e.span.range()].to_string();
    let mut out = Vec::new();
    for item in &parsed.model.items {
        let ItemKind::View(items) = &item.kind else {
            continue;
        };
        for v in items {
            out.push(match v {
                ViewItem::Group { name, levels, .. } => Hint {
                    targets: vec![name.name.clone()],
                    widget: vec!["group".into()],
                    options: levels
                        .iter()
                        .enumerate()
                        .map(|(i, e)| (i.to_string(), text(e)))
                        .collect(),
                    show: Some(levels.iter().map(text).collect::<Vec<_>>().join(", ")),
                },
                ViewItem::StateColour {
                    condition, colour, ..
                } => Hint {
                    targets: vec!["state".into()],
                    widget: vec!["colour".into()],
                    options: vec![("colour".into(), colour.value.clone())],
                    show: Some(text(condition)),
                },
                ViewItem::Show { name, value, .. } => Hint {
                    targets: vec![name.name.clone()],
                    widget: vec![],
                    options: vec![],
                    show: Some(text(value)),
                },
                ViewItem::Layout {
                    targets,
                    widget,
                    options,
                    ..
                } => Hint {
                    targets: targets.iter().map(text).collect(),
                    widget: widget.iter().map(|w| w.name.clone()).collect(),
                    options: options.as_ref().map(map_options).unwrap_or_default(),
                    show: None,
                },
            });
        }
    }
    out
}

/// `Lock.busy` as one name.
fn dotted(e: &Expr) -> Option<String> {
    match &e.kind {
        ExprKind::Name(n) => Some(n.name.clone()),
        ExprKind::Field { base, field } => Some(format!("{}.{}", dotted(base)?, field.name)),
        _ => None,
    }
}

/// `{red: "#d33", 1: "#eee"}` as pairs of key text and string value.
fn map_options(e: &Expr) -> Vec<(String, String)> {
    let ExprKind::MapLit(entries) = &e.kind else {
        return vec![];
    };
    entries
        .iter()
        .filter_map(|(k, v)| {
            let key = match &k.kind {
                ExprKind::Name(n) => n.name.clone(),
                // A value of a module: `Lock.busy`.
                ExprKind::Field { .. } => dotted(k)?,
                // The parser already folds negative integer literals.
                ExprKind::Int(i) => i.to_string(),
                ExprKind::Bool(b) => b.to_string(),
                ExprKind::Str(s) => s.clone(),
                _ => return None,
            };
            match &v.kind {
                ExprKind::Str(s) => Some((key, s.clone())),
                _ => None,
            }
        })
        .collect()
}

fn line(src: &str, lines: &LineIndex, offset: u32) -> usize {
    lines.line_col(src, offset).0
}

fn model(w: &mut W, src: &str, lines: &LineIndex, r: &Report, view: &[Hint], positions: bool) {
    let m = &r.model;
    w.open('{');
    w.key("name");
    w.str(&m.name);
    if positions {
        w.key("warnings");
        w.open('[');
        for (message, span) in m.notes.iter().zip(&m.note_spans) {
            w.item();
            w.open('{');
            w.key("message");
            w.str(message);
            w.key("severity");
            w.str("warning");
            position(w, src, lines, *span);
            w.close('}');
        }
        w.close(']');
    }
    w.key("sweep");
    w.open('[');
    for (n, v) in &m.sweep {
        w.item();
        w.open('{');
        w.key("name");
        w.str(n);
        w.key("value");
        value(w, m, v);
        w.close('}');
    }
    w.close(']');

    let roles = roles(m);
    w.key("globals");
    w.open('[');
    for (slot, info) in m.slots.iter().enumerate() {
        if role(&roles, slot) == Role::Global {
            w.item();
            w.open('{');
            w.key("name");
            w.str(&info.name);
            w.key("type");
            w.str(&info.ty.show(m));
            w.close('}');
        }
    }
    w.close(']');
    w.key("monitors");
    w.strs(m.monitors.iter().map(|x| x.name.as_str()));

    w.key("actors");
    w.open('[');
    for (ai, a) in m.actors.iter().enumerate() {
        w.item();
        actor(w, src, lines, m, ai as u32, a);
    }
    w.close(']');

    w.key("channels");
    w.open('[');
    for (ci, c) in m.channels.iter().enumerate() {
        w.item();
        channel(w, m, ci as u32, c);
    }
    w.close(']');

    w.key("units");
    w.open('[');
    for u in &m.units {
        w.item();
        unit(w, m, u);
    }
    w.close(']');

    w.key("properties");
    w.open('[');
    for p in &m.properties {
        w.item();
        w.open('{');
        w.key("name");
        w.str(&p.name);
        if positions {
            position(w, src, lines, p.span);
        } else {
            w.key("line");
            w.num(line(src, lines, p.span.start));
        }
        w.close('}');
    }
    w.close(']');

    w.key("view");
    w.open('[');
    for h in view {
        w.item();
        w.open('{');
        w.key("targets");
        w.strs(h.targets.iter().map(String::as_str));
        w.key("widget");
        w.strs(h.widget.iter().map(String::as_str));
        w.key("options");
        w.open('{');
        for (k, v) in &h.options {
            w.key(k);
            w.str(v);
        }
        w.close('}');
        w.key("show");
        w.opt_str(h.show.as_deref());
        // The type of a shown value, or the enum types that the line colours.
        if h.show.is_some() {
            let shown = m.view_shows.iter().find(|s| h.targets == [s.name.as_str()]);
            if let Some(ty) = shown.and_then(|s| s.ty.as_ref()) {
                w.key("type");
                w.str(&ty.show(m));
            }
        } else {
            let named = |t: &String| m.view_types.iter().find(|(n, _)| n == t);
            let types: Vec<_> = h.targets.iter().filter_map(named).collect();
            if !types.is_empty() {
                w.key("types");
                let types: Vec<_> = types.iter().map(|(_, ty)| ty.show(m)).collect();
                w.strs(types.iter().map(String::as_str));
            }
        }
        w.close('}');
    }
    w.close(']');

    w.key("check");
    check(w, src, lines, m, &roles, r);
    w.close('}');
}

fn actor(w: &mut W, src: &str, lines: &LineIndex, m: &Model, ai: u32, a: &Actor) {
    w.open('{');
    w.key("name");
    w.str(&a.name);
    w.key("copies");
    w.open('[');
    for c in 0..a.copies {
        w.item();
        w.str(&m.actor_copy_name(ai, c));
    }
    w.close(']');
    w.key("pool");
    w.bool(a.pool);
    w.key("may_crash");
    w.bool(a.crashed.is_some());
    w.key("vars");
    w.open('[');
    for (vi, v) in a.vars.iter().enumerate() {
        w.item();
        w.open('{');
        w.key("name");
        w.str(m.syms.name(v.name));
        w.key("type");
        w.str(&v.ty.show(m));
        w.key("timer");
        w.bool(a.timers.contains(&(vi as u32)));
        w.close('}');
    }
    w.close(']');
    w.key("process");
    match &a.process {
        None => w.raw("null"),
        Some(p) => process(w, src, lines, m, p),
    }
    w.close('}');
}

/// The steps of a process and which steps can follow each one.
fn process(w: &mut W, src: &str, lines: &LineIndex, m: &Model, p: &Process) {
    let code = &m.programs[p.prog as usize].code;
    let mut starts: Vec<usize> = p.label_at.keys().copied().collect();
    starts.sort_unstable();
    w.open('{');
    w.key("entry");
    w.num(p.entry);
    w.key("steps");
    w.open('[');
    for &at in &starts {
        let (next, done) = step_exits(code, at);
        w.item();
        w.open('{');
        w.key("at");
        w.num(at);
        w.key("label");
        w.str(m.syms.name(p.label_at[&at]));
        w.key("line");
        w.num(line(src, lines, code[lands(code, at)].span.start));
        w.key("next");
        w.open('[');
        for n in next {
            w.item();
            w.num(n);
        }
        w.close(']');
        w.key("done");
        w.bool(done);
        w.key("progress");
        w.bool(p.progress.contains(&at));
        w.close('}');
    }
    w.close(']');
    w.close('}');
}

/// Where a process step starting at `at` can go: the steps after its `then`s,
/// and whether it can finish the process.
pub fn step_exits(code: &[Ins], at: usize) -> (Vec<usize>, bool) {
    let mut next = Vec::new();
    let mut done = false;
    for pc in step_code(code, at) {
        match &code[pc].i {
            I::Then { next: n, .. } => next.push(*n),
            I::Stop | I::End => done = true,
            _ => {}
        }
    }
    next.sort_unstable();
    next.dedup();
    (next, done)
}

/// The positions that a process step starting at `at` can reach.
pub(crate) fn step_code(code: &[Ins], at: usize) -> Vec<usize> {
    let mut seen = vec![false; code.len()];
    let mut todo = vec![at];
    let mut out = Vec::new();
    while let Some(pc) = todo.pop() {
        if pc >= code.len() || seen[pc] {
            continue;
        }
        seen[pc] = true;
        out.push(pc);
        match &code[pc].i {
            I::Then { .. } | I::Stop | I::End | I::Fail(_) => {}
            I::Jump(t) => todo.push(*t),
            I::JumpIfNot(_, t) | I::Match { otherwise: t, .. } | I::ForNext { exit: t, .. } => {
                todo.push(*t);
                todo.push(pc + 1);
            }
            _ => todo.push(pc + 1),
        }
    }
    out
}

/// The actors (or `None` for top-level actions) that send and receive on each
/// channel, found by reading every step program.
fn endpoints(m: &Model, chan: u32) -> (Vec<Option<u32>>, Vec<Option<u32>>) {
    let mut senders = Vec::new();
    let mut receivers = Vec::new();
    let add = |list: &mut Vec<Option<u32>>, who: Option<u32>| {
        if !list.contains(&who) {
            list.push(who);
        }
    };
    for u in &m.units {
        let prog = match &u.kind {
            UnitKind::Program { prog, .. } => Some(*prog),
            UnitKind::Process => u
                .owner
                .and_then(|(a, _)| m.actors[a as usize].process.as_ref())
                .map(|p| p.prog),
            _ => None,
        };
        let Some(prog) = prog else { continue };
        let who = u.owner.map(|(a, _)| a);
        for ins in &m.programs[prog as usize].code {
            match &ins.i {
                I::Send { chan: c, .. } if c.chan == chan => add(&mut senders, who),
                I::Receive { chan: c, .. } if c.chan == chan => add(&mut receivers, who),
                _ => {}
            }
        }
    }
    (senders, receivers)
}

fn channel(w: &mut W, m: &Model, ci: u32, c: &Channel) {
    let (senders, receivers) = endpoints(m, ci);
    let names = |list: Vec<Option<u32>>| -> Vec<String> {
        list.into_iter()
            .map(|a| a.map_or(String::new(), |a| m.actors[a as usize].name.clone()))
            .collect()
    };
    w.open('{');
    w.key("name");
    w.str(&c.name);
    w.key("message");
    w.str(&c.msg_ty.show(m));
    w.key("capacity");
    w.num(c.capacity);
    w.key("instances");
    w.open('[');
    for i in 0..c.instances {
        w.item();
        w.str(&m.slots[(c.base + i) as usize].name);
    }
    w.close(']');
    w.key("per_actor");
    w.opt_str(c.per.map(|a| m.actors[a as usize].name.as_str()));
    w.key("delivery");
    w.str(match c.delivery {
        Delivery::Fifo => "fifo",
        Delivery::Reorder => "reorder",
    });
    w.key("lossy");
    w.bool(c.lossy);
    w.key("duplicate");
    w.bool(c.duplicate);
    w.key("senders");
    w.strs(names(senders).iter().map(String::as_str));
    w.key("receivers");
    w.strs(names(receivers).iter().map(String::as_str));
    w.close('}');
}

fn unit(w: &mut W, m: &Model, u: &Unit) {
    w.open('{');
    w.key("name");
    w.str(&u.name);
    w.key("kind");
    w.str(match &u.kind {
        // Actions name their own step; a handler's event is what it receives.
        UnitKind::Program { event: Some(_), .. } => "action",
        UnitKind::Program { .. } => "handler",
        UnitKind::Process => "process",
        UnitKind::Ignore { .. } => "ignore",
        UnitKind::Lose { .. } => "lose",
        UnitKind::Duplicate { .. } => "duplicate",
        UnitKind::Crash => "crash",
        UnitKind::Restart { .. } => "restart",
        UnitKind::Tick => "tick",
    });
    w.key("owner");
    let owner = u.owner.map(|(a, c)| m.actor_copy_name(a, c));
    w.opt_str(owner.as_deref());
    w.key("fairness");
    w.str(match u.fairness {
        Fairness::Unfair => "unfair",
        Fairness::Weak => "weak",
        Fairness::Strong => "strong",
    });
    w.close('}');
}

/// What each slot of the state holds, for the slots written by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Global,
    Monitor,
    /// Actor variables, positions, channel queues and process locals, which
    /// are written per actor copy and per channel instead.
    Other,
}

fn roles(m: &Model) -> Vec<Role> {
    m.slots
        .iter()
        .map(|s| match s.init {
            SlotInit::Var(_, None) if s.name.ends_with(" (monitor)") => Role::Monitor,
            SlotInit::Var(_, None) => Role::Global,
            _ => Role::Other,
        })
        .collect()
}

fn role(roles: &[Role], slot: usize) -> Role {
    roles[slot]
}

fn check(w: &mut W, src: &str, lines: &LineIndex, m: &Model, roles: &[Role], r: &Report) {
    w.open('{');
    w.key("states");
    w.num(r.states);
    w.key("steps");
    w.num(r.steps);
    w.key("depth");
    w.num(r.depth);
    if r.skipped_orders {
        w.key("skipped_orders");
        w.raw("true");
    }
    w.key("incomplete");
    let mut why = Vec::new();
    if r.limits.depth {
        why.push("depth");
    }
    if r.limits.constraint {
        why.push("constraint");
    }
    if r.limits.int_bound {
        why.push("int");
    }
    if r.limits.max_states {
        why.push("max states");
    }
    if r.limits.time {
        why.push("time");
    }
    if r.limits.runs.is_some() {
        why.push("simulation");
    }
    w.strs(why);
    w.key("error");
    w.opt_str(r.error.as_deref());
    w.key("notes");
    w.strs(m.notes.iter().map(String::as_str));
    w.key("all_hold");
    w.bool(r.all_hold());
    w.key("fired");
    w.open('[');
    for (name, n) in &r.fired {
        w.item();
        w.open('{');
        w.key("unit");
        w.str(name);
        w.key("count");
        w.num(n);
        w.close('}');
    }
    w.close(']');
    w.key("coverage");
    w.open('[');
    for c in &r.coverage {
        w.item();
        w.open('{');
        w.key("name");
        w.str(&c.place.name);
        w.key("line");
        w.num(c.place.line(src, lines));
        w.key("lines");
        w.open('[');
        for (first, last) in c.place.lines(src, lines) {
            w.item();
            w.open('[');
            for line in [first, last] {
                w.item();
                w.num(line);
            }
            w.close(']');
        }
        w.close(']');
        w.key("happened");
        w.bool(c.happened);
        if let Some(why) = &c.why {
            w.key("why");
            w.str(why);
        }
        w.close('}');
    }
    w.close(']');
    w.key("results");
    w.open('[');
    for res in &r.results {
        w.item();
        w.open('{');
        w.key("name");
        w.str(&res.name);
        w.key("binding");
        w.str(&res.binding);
        let (verdict, trace, why) = match &res.verdict {
            Verdict::Holds => ("holds", None, None),
            Verdict::Witnessed(t) => ("witnessed", Some(t), None),
            Verdict::Fails(t) => ("fails", Some(t), None),
            Verdict::Unknown(why) => ("unknown", None, Some(why.as_str())),
        };
        w.key("verdict");
        w.str(verdict);
        w.key("reason");
        w.opt_str(why);
        if let Some(relies) = &res.relies {
            w.key("relies");
            w.str(relies);
        }
        w.key("trace");
        match trace {
            Some(t) => self::trace(w, m, roles, t),
            None => w.raw("null"),
        }
        w.close('}');
    }
    w.close(']');
    w.key("graph");
    match &r.graph {
        None => w.raw("null"),
        Some(g) => {
            w.open('{');
            w.key("init");
            w.open('[');
            for i in &g.init {
                w.item();
                w.num(i);
            }
            w.close(']');
            w.key("states");
            w.open('[');
            for s in &g.states {
                w.item();
                state(w, m, roles, s);
            }
            w.close(']');
            w.key("edges");
            w.open('[');
            for (from, to, u) in &g.edges {
                w.item();
                w.open('{');
                w.key("from");
                w.num(from);
                w.key("to");
                w.num(to);
                w.key("unit");
                w.num(u);
                w.close('}');
            }
            w.close(']');
            w.close('}');
        }
    }
    w.close('}');
}

fn trace(w: &mut W, m: &Model, roles: &[Role], t: &Trace) {
    w.open('{');
    w.key("loop_start");
    match t.loop_start {
        Some(l) => w.num(l),
        None => w.raw("null"),
    }
    w.key("failure");
    w.opt_str(t.failure.as_deref());
    if !t.waiting.is_empty() {
        w.key("waiting");
        w.strs(t.waiting.iter().map(String::as_str));
    }
    w.key("steps");
    w.open('[');
    for (i, step) in t.steps.iter().enumerate() {
        w.item();
        w.open('{');
        w.key("unit");
        match step.unit {
            Some(u) => w.num(u),
            None => w.raw("null"),
        }
        w.key("text");
        if i == 0 {
            w.str("initial state");
        } else {
            w.str(&describe_step(m, step.unit, &step.events));
        }
        w.key("events");
        w.open('[');
        for ev in &step.events {
            w.item();
            event(w, m, ev);
        }
        w.close(']');
        w.key("state");
        state(w, m, roles, &step.state);
        w.close('}');
    }
    w.close(']');
    w.close('}');
}

fn who(w: &mut W, m: &Model, who: &Option<(u32, u32)>) {
    w.key("who");
    let name = who.map(|(a, c)| m.actor_copy_name(a, c));
    w.opt_str(name.as_deref());
}

fn event(w: &mut W, m: &Model, ev: &Event) {
    w.open('{');
    match ev {
        Event::Step { who: x, name, .. } => {
            w.key("kind");
            w.str("step");
            who(w, m, x);
            w.key("name");
            w.str(m.syms.name(*name));
        }
        Event::Send { who: x, msg } => {
            w.key("kind");
            w.str("send");
            who(w, m, x);
            w.key("msg");
            value(w, m, msg);
        }
        Event::Receive { who: x, msg } => {
            w.key("kind");
            w.str("receive");
            who(w, m, x);
            w.key("msg");
            value(w, m, msg);
        }
    }
    w.close('}');
}

/// Serialize one on-demand state with the same schema as graph and trace states.
pub fn editor_state(m: &Model, s: &State) -> String {
    let mut w = W::default();
    state(&mut w, m, &roles(m), s);
    w.out
}

/// A state split by owner: globals, monitors, actor copies and channels.
fn state(w: &mut W, m: &Model, roles: &[Role], s: &State) {
    w.open('{');
    for (condition, colour) in m.state_colours.iter().rev() {
        let env = crate::eval::Env::new(m, s);
        if matches!(
            crate::eval::eval(&env, condition, &mut Vec::new()),
            Ok(Value::Bool(true))
        ) {
            w.key("colour");
            w.str(colour);
            break;
        }
    }
    if !m.view_shows.is_empty() {
        let env = crate::eval::Env::new(m, s);
        w.key("shown");
        w.open('{');
        for shown in &m.view_shows {
            // A value that does not exist in this state is left out.
            if let Ok(v) = crate::eval::eval(&env, &shown.value, &mut Vec::new()) {
                w.key(&shown.name);
                value(w, m, &v);
            }
        }
        w.close('}');
    }
    w.key("globals");
    w.open('{');
    for (slot, v) in s.iter().enumerate() {
        if role(roles, slot) == Role::Global {
            w.key(&m.slots[slot].name);
            value(w, m, v);
        }
    }
    w.close('}');
    w.key("monitors");
    w.open('{');
    for (slot, v) in s.iter().enumerate() {
        if role(roles, slot) == Role::Monitor {
            let name = &m.slots[slot].name;
            w.key(name.trim_end_matches(" (monitor)"));
            value(w, m, v);
        }
    }
    w.close('}');
    w.key("actors");
    w.open('[');
    for (ai, a) in m.actors.iter().enumerate() {
        for c in 0..a.copies {
            w.item();
            w.open('{');
            w.key("copy");
            w.str(&m.actor_copy_name(ai as u32, c));
            w.key("actor");
            w.num(ai);
            w.key("vars");
            w.open('{');
            for (vi, var) in a.vars.iter().enumerate() {
                w.key(m.syms.name(var.name));
                value(w, m, &s[a.slot(c, vi as u32)]);
            }
            w.close('}');
            w.key("at");
            // A position of -1 means done.
            let label = match a.pc.map(|o| &s[a.slot(c, o)]) {
                Some(Value::Int(p)) => usize::try_from(*p)
                    .ok()
                    .and_then(|p| a.process.as_ref()?.label_at.get(&p))
                    .map(|l| m.syms.name(*l)),
                _ => None,
            };
            w.opt_str(label);
            w.key("done");
            w.bool(matches!(
                a.pc.map(|o| &s[a.slot(c, o)]),
                Some(Value::Int(-1))
            ));
            w.key("alive");
            w.bool(a.alive.is_none_or(|o| s[a.slot(c, o)] == Value::Bool(true)));
            w.key("crashed");
            w.bool(
                a.crashed
                    .is_some_and(|o| s[a.slot(c, o)] == Value::Bool(true)),
            );
            w.close('}');
        }
    }
    w.close(']');
    w.key("channels");
    w.open('[');
    for c in &m.channels {
        for i in 0..c.instances {
            let slot = (c.base + i) as usize;
            w.item();
            w.open('{');
            w.key("name");
            w.str(&m.slots[slot].name);
            w.key("channel");
            w.str(&c.name);
            w.key("messages");
            w.open('[');
            // A queue is always a list.
            if let Value::List(items) = &s[slot] {
                for v in items.iter() {
                    w.item();
                    value(w, m, v);
                }
            }
            w.close(']');
            w.close('}');
        }
    }
    w.close(']');
    w.close('}');
}

/// A tagged value: `{"k": kind, ...}`.
fn value(w: &mut W, m: &Model, v: &Value) {
    w.open('{');
    w.key("k");
    match v {
        Value::Bool(b) => {
            w.str("bool");
            w.key("v");
            w.bool(*b);
        }
        Value::Int(i) => {
            w.str("int");
            w.key("v");
            w.num(i);
        }
        Value::None => w.str("none"),
        Value::Sym(s) => {
            w.str("enum");
            w.key("v");
            w.str(m.syms.name(*s));
        }
        Value::Variant(s, fields) => {
            w.str("variant");
            w.key("v");
            w.str(m.syms.name(*s));
            w.key("fields");
            w.open('[');
            let names = m.variant_fields(*s).unwrap_or(&[]);
            for (i, f) in fields.iter().enumerate() {
                w.item();
                w.open('{');
                w.key("name");
                w.str(names.get(i).map_or("", |n| m.syms.name(*n)));
                w.key("value");
                value(w, m, f);
                w.close('}');
            }
            w.close(']');
        }
        Value::Actor(a, c) => {
            w.str("actor");
            w.key("v");
            w.str(&m.actor_copy_name(*a, *c));
            w.key("actor");
            w.str(m.actor_name(*a));
        }
        Value::Tuple(items) => {
            w.str("tuple");
            items_of(w, m, items.iter());
        }
        Value::Record(fields) => {
            w.str("record");
            w.key("fields");
            w.open('[');
            for (n, f) in fields.iter() {
                w.item();
                w.open('{');
                w.key("name");
                w.str(m.syms.name(*n));
                w.key("value");
                value(w, m, f);
                w.close('}');
            }
            w.close(']');
        }
        Value::Set(items) => {
            w.str("set");
            items_of(w, m, items.iter());
        }
        Value::List(items) => {
            w.str("list");
            items_of(w, m, items.iter());
        }
        Value::Map(entries) => {
            w.str("map");
            w.key("entries");
            w.open('[');
            for (k, v) in entries.iter() {
                w.item();
                w.open('[');
                w.item();
                value(w, m, k);
                w.item();
                value(w, m, v);
                w.close(']');
            }
            w.close(']');
        }
    }
    w.close('}');
}

fn items_of<'a>(w: &mut W, m: &Model, items: impl Iterator<Item = &'a Value>) {
    w.key("items");
    w.open('[');
    for v in items {
        w.item();
        value(w, m, v);
    }
    w.close(']');
}

#[cfg(test)]
mod tests {
    use super::*;
    use qedo_core::Span;

    #[test]
    fn escapes_every_control_character() {
        let mut w = W::default();
        w.str("a\"b\\c\nd\te\rf\u{1}g\u{1f}h é");
        assert_eq!(w.out, r#""a\"b\\c\nd\te\rf\u0001g\u001fh é""#);
    }

    #[test]
    fn commas_go_between_entries() {
        let mut w = W::default();
        w.open('[');
        w.item();
        w.num(1);
        w.item();
        w.open('{');
        w.key("a");
        w.bool(true);
        w.key("b");
        w.opt_str(None);
        w.close('}');
        w.close(']');
        assert_eq!(w.out, r#"[1,{"a":true,"b":null}]"#);
    }

    fn ins(i: I) -> Ins {
        Ins {
            i,
            span: Span::default(),
        }
    }

    #[test]
    fn step_exits_follow_every_branch() {
        let lit = || E::new(K::Lit(Value::Bool(true)), Span::default());
        // 0: if not c goto 3; 1: fail; 2: (unreached); 3: then 6; 4: then 6;
        // 5: stop; 6: jump 8; 7: end; 8: then 0
        let code = vec![
            ins(I::JumpIfNot(lit(), 3)),
            ins(I::Fail("no".into())),
            ins(I::Stop),
            ins(I::Then {
                next: 6,
                clear: vec![],
            }),
            ins(I::Then {
                next: 6,
                clear: vec![],
            }),
            ins(I::Stop),
            ins(I::Jump(8)),
            ins(I::End),
            ins(I::Then {
                next: 0,
                clear: vec![],
            }),
        ];
        assert_eq!(step_exits(&code, 0), (vec![6], false));
        assert_eq!(step_exits(&code, 6), (vec![0], false));
        assert_eq!(step_exits(&code, 5), (vec![], true));
        assert_eq!(step_exits(&code, 7), (vec![], true));
        // Running off the end stops quietly; loops are visited once.
        assert_eq!(step_exits(&code[..1], 0), (vec![], false));
        // Two ways to the same step are one.
        let then = || {
            ins(I::Then {
                next: 6,
                clear: vec![],
            })
        };
        let twice = [ins(I::JumpIfNot(lit(), 2)), then(), then()];
        assert_eq!(step_exits(&twice, 0), (vec![6], false));
        let looping = vec![ins(I::Jump(1)), ins(I::Jump(0))];
        assert_eq!(step_exits(&looping, 0), (vec![], false));
        // Both ways out of a match and a for loop.
        let code = vec![
            ins(I::Match {
                value: lit(),
                pat: Pat::Any,
                otherwise: 2,
            }),
            ins(I::Then {
                next: 5,
                clear: vec![],
            }),
            ins(I::ForNext {
                iter: 0,
                vars: vec![],
                exit: 4,
            }),
            ins(I::Then {
                next: 3,
                clear: vec![],
            }),
            ins(I::End),
        ];
        assert_eq!(step_exits(&code, 0), (vec![3, 5], true));
    }
}
