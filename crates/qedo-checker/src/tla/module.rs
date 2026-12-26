//! The module around the steps: declarations, the start, fairness, the
//! rules, and the configurations for TLC.

use super::expr::{quoted, Cx, AND, IMPLIES, NOT, OPERATOR, X};
use super::step::{print, Item, Progress};
use super::{Export, Helper, Memory, Src, Unit, View, Why, Writer, R};
use crate::ir::*;
use crate::value::Value;
use std::collections::HashSet;

/// The name of a property, as one word.
fn slug(name: &str) -> String {
    let words = name.split(|c: char| !c.is_ascii_alphanumeric());
    let mut out = String::new();
    // The name is also that of a file.
    for w in words.filter(|w| !w.is_empty()) {
        if !out.is_empty() && out.len() + w.len() > 60 {
            break;
        }
        if !out.is_empty() {
            out.push('_');
        }
        out += w;
    }
    out.truncate(100);
    out
}

/// Rules of one kind, with the text of each.
#[derive(Default)]
struct Rules {
    text: String,
    invariants: Vec<String>,
    properties: Vec<String>,
    /// Name of the invariant to break, and of the property.
    possible: Vec<(String, String)>,
    left_out: Vec<(String, String)>,
}

struct Shape<'a> {
    units: &'a [Unit],
    memory: &'a Memory,
    /// `WF_model(…)` for each `fair` line, and the steps that it is about.
    promises: Vec<(&'static str, String)>,
    /// The variables that say how far each pattern has matched.
    marks: Vec<String>,
    /// Runs that end take one more step, which clears what is remembered.
    finish: bool,
}

impl Shape<'_> {
    /// The steps that are `(unfair)`, or that only a `fair` line is about.
    fn unfair(&self) -> impl Iterator<Item = &Unit> {
        let unfair = |u: &&Unit| u.fairness == Fairness::Unfair;
        self.units.iter().filter(unfair)
    }

    /// The steps that a run cannot leave out forever. It may stop where none
    /// of them is possible.
    fn owed(&self) -> &'static str {
        match self.unfair().next() {
            Some(_) => "FairStep",
            None => "Next",
        }
    }

    /// Whether the variable `last` exists.
    fn last(&self) -> bool {
        self.memory.events || self.memory.progress || self.finish
    }
}

/// The modules of TLC that every module uses.
pub(super) const EXTENDS: [&str; 5] = ["Integers", "Sequences", "FiniteSets", "Bags", "TLC"];

/// A name from the model on one line of the module.
fn line(name: &str) -> String {
    name.replace(['\n', '\r'], " ")
}

pub(super) fn write(
    mut w: Writer,
    name: &str,
    units: &[Unit],
    memory: &Memory,
    patterns: &[(&Pattern, &[String])],
) -> R<Export> {
    let m = w.m;
    // A pattern that cannot be written leaves out its rule only.
    let mut broken = vec![];
    let mut fine = vec![];
    for (p, names) in patterns {
        let mut one = |start| w.matched(p, "seen", names, start).err();
        let why = one(true).or_else(|| one(false));
        if why.is_none() {
            fine.push((*p, *names));
        }
        broken.push(why);
    }
    let patterns = &fine[..];
    let marks = patterns.iter().map(|_| w.global("matched", None)).collect();
    for v in &memory.was {
        let name = w.global(&format!("was_{}", w.vars[*v].name), None);
        w.was.insert(*v, name);
    }
    let runs = |p: &Property| p.instances.iter().any(|i| matches!(i.check, Check::Ltl(_)));
    let live = m.properties.iter().any(runs);
    let model = match live && !m.promises.is_empty() {
        true => w.global("model", None),
        false => String::new(),
    };
    let promises = m.promises.iter().map(|promise| {
        let steps = promise.steps.iter().flat_map(|step| {
            let whole = step.of_any_copy();
            let units = units.iter().filter(move |unit| whole.is(&unit.of));
            units.map(|unit| match (unit.each, step.who) {
                (Some(_), Some((a, Some(c)))) => format!("{}({})", unit.name, w.copy(a, c)),
                _ => call(&w, unit),
            })
        });
        let steps: Vec<String> = steps.collect();
        let fair = match promise.fairness {
            Fairness::Strong => "SF",
            _ => "WF",
        };
        (fair, steps.join(" \\/ "))
    });
    let promises = promises.collect();
    let shape = Shape {
        promises,
        units,
        memory,
        marks,
        finish: live && !memory.is_empty(),
    };
    let stop = m.settings.deadlock && (m.done_when.is_some() || m.has_processes);
    let init = start(&mut w, &shape, patterns)?;
    let (record, finish) = match w.record {
        true => remember(&mut w, &shape, patterns)?,
        false => Default::default(),
    };
    let ended = if stop { Some(w.ended()?) } else { None };
    let typed = w.typed()?;
    let explored = match &m.settings.constraint {
        Some(c) => Some(w.condition(c, &mut Cx::new(View::now(), None, &[]))?.s),
        None => None,
    };
    let fields = m.variant_fields.values().flatten();
    let fields: Vec<String> = fields.map(|f| w.field_name(*f)).collect();
    // TLC compares records field by field, and orders the fields by where it
    // first saw each name. These tell the records apart, so they go first.
    let mut first = vec![];
    if !fields.is_empty() {
        first.push("type");
    }
    if w.events {
        first.extend(["kind", "actor", "channel"]);
        w.taken.extend(["id", "msg"].map(String::from));
    }
    // TLC reads the names of the rules before the module.
    w.taken.extend(fields);
    let rules = rules(&mut w, &shape, broken);

    w.actor_sets.extend(units.iter().filter_map(|u| u.each));

    // Everything is written, so the names in use are known.
    let mut vars: Vec<String> = w.vars.iter().map(|v| v.name.clone()).collect();
    vars.extend(remembered(&w, &shape));
    let mut out = format!(
        "{} MODULE {name} {}\n\\* {}\n\\* Written by `qedo export --tla`.\n",
        "-".repeat(20),
        "-".repeat(20),
        line(&m.name)
    );
    for (n, v) in &m.sweep {
        out += &format!("\\* With {n} = {}.\n", m.show(v));
    }
    out += &format!("EXTENDS {}\n\n", EXTENDS.join(", "));
    if !first.is_empty() {
        let first: Vec<String> = first.iter().map(|f| format!("{f} |-> 0")).collect();
        out += "\\* TLC compares fields in the order in which it finds their names.\n";
        out += &format!("FieldOrder == [{}]\n\n", first.join(", "));
    }
    out += "CONSTANT none\n";
    let mut own = String::new();
    if w.helpers.contains(&Helper::Before) {
        let names: Vec<String> = names(m).iter().map(|s| quoted(s)).collect();
        own += &format!("NameOrder == <<{}>>\n", names.join(", "));
    }
    for h in Helper::ALL {
        if w.helpers.contains(&h) {
            own += h.text();
        }
    }
    for a in &w.actor_sets {
        let all: Vec<String> = (0..m.actors[*a as usize].copies)
            .map(|c| w.copy(*a, c))
            .collect();
        let all = match (&m.actors[*a as usize].keys, all.len()) {
            (None, n @ 2..) => format!("1..{n}"),
            _ => format!("{{{}}}", all.join(", ")),
        };
        own += &format!("{} == {all}\n", w.actor_names[*a as usize]);
    }
    if !own.is_empty() {
        out += &format!("\n{own}");
    }
    if !vars.is_empty() {
        out += &format!("\nVARIABLES {}\n", vars.join(", "));
    }
    out += &format!("vars == <<{}>>\n", vars.join(", "));
    if !model.is_empty() {
        let slots = m.slots.iter().zip(0..);
        let watches = slots.filter(|(slot, _)| slot.is_monitor()).map(|(_, i)| i);
        let hidden = watches.chain(m.settings.ignore.iter().copied());
        let hidden: HashSet<usize> = hidden.map(|s: Slot| w.slots[s as usize].0).collect();
        let own = (0..).zip(&w.vars).filter(|(i, _)| !hidden.contains(i));
        let own: Vec<&str> = own.map(|(_, v)| v.name.as_str()).collect();
        out += &format!(
            "\n\\* What a step has to change to count for a `fair` line.\n{model} == <<{}>>\n",
            own.join(", ")
        );
    }
    if !w.definitions.is_empty() {
        out += &format!("\n{}{}", w.recursive.concat(), w.definitions.concat());
    }
    out += "\nTypeOK ==\n    ";
    print(&typed, 4, &mut out);
    out += "\nInit ==\n    ";
    print(&init, 4, &mut out);
    out += &record;
    for u in units {
        let arg = if u.each.is_some() { "(self)" } else { "" };
        for (part, text) in &u.parts {
            out += &format!("\n{part}{arg} ==\n{text}");
        }
        out += &format!("\n{}{arg} ==\n{}", u.name, u.text);
    }
    out += "\nNext ==\n";
    for u in units {
        out += &match u.each {
            Some(a) => format!(
                "    \\/ \\E self \\in {}: {}(self)\n",
                w.actor_names[a as usize], u.name
            ),
            None => format!("    \\/ {}\n", u.name),
        };
    }
    if units.is_empty() {
        out += "    FALSE\n";
    }
    let mut steps = "Next".to_string();
    if live && shape.owed() == "FairStep" {
        out += "\n\\* A run may stop where none of these is possible.\nFairStep ==\n";
        let fair = units.iter().filter(|u| u.fairness != Fairness::Unfair);
        let mut fair: String = fair.map(|u| format!("    \\/ {}\n", call(&w, u))).collect();
        for (_, steps) in &shape.promises {
            fair += &format!("    \\/ <<{steps}>>_{model}\n");
        }
        out += if fair.is_empty() {
            "    FALSE\n"
        } else {
            &fair
        };
        if shape.finish {
            out += "\n\\* A run that has stopped where more was possible is no deadlock.\nStopped == last.ended /\\ ENABLED Next /\\ UNCHANGED vars\n";
            steps = "(~last.ended /\\ Next) \\/ Stopped".into();
        }
    }
    if let Some(ended) = &ended {
        out += &format!(
            "\n\\* The run may stop here, so this is no deadlock.\nEnded == {}\nTerminating == Ended{} /\\ UNCHANGED vars\n",
            ended.s,
            // TLC would look at each side of `\\/` on its own.
            if w.whole(ended) { "" } else { " = TRUE" }
        );
        steps += " \\/ Terminating";
    }
    if shape.finish {
        out += &finish;
        steps += " \\/ Finish";
    }
    if live {
        out += &fair(&w, &shape, &model);
        out += &format!("\nSpec == Init /\\ [][{steps}]_vars /\\ Fairness\n");
    } else {
        out += &format!("\nSpec == Init /\\ [][{steps}]_vars\n");
    }
    let mut config = String::from("SPECIFICATION Spec\nCONSTANT none = none\n");
    if let Some(c) = explored {
        out += &format!("\nExplored == {c}\n");
        config += "CONSTRAINT Explored\n";
    }
    if !m.settings.ignore.is_empty() {
        let hidden: HashSet<usize> = m
            .settings
            .ignore
            .iter()
            .map(|s| w.slots[*s as usize].0)
            .collect();
        let seen = vars.iter().enumerate().filter(|(i, _)| !hidden.contains(i));
        let seen: Vec<&str> = seen.map(|(_, v)| v.as_str()).collect();
        // TLC checks runs on the reduced graph, where it can miss one.
        let note = match live {
            true => {
                "\\* All except what `ignore` names. With it, TLC may miss a run that breaks a\n\
                 \\* rule with ~> or <>. To be sure, remove VIEW from the configuration.\n"
            }
            false => "",
        };
        // TLC wants to look it up in a state, also if nothing is left.
        let seen = match seen.as_slice() {
            [] => "vars = vars".into(),
            seen => seen.join(", "),
        };
        out += &format!("\n{note}View == <<{seen}>>\n");
        config += "VIEW View\n";
    }
    if !m.settings.deadlock {
        config += "CHECK_DEADLOCK FALSE\n";
    }
    out += &rules.text;
    for (name, why) in &rules.left_out {
        out += &format!("\n\\* Left out: \"{name}\": {why}.\n");
    }
    out += &"=".repeat(48 + name.len());
    out.push('\n');
    // Something is possible even if the model ends or goes wrong elsewhere.
    let on = if m.settings.deadlock {
        "CHECK_DEADLOCK FALSE\n"
    } else {
        ""
    };
    let goal = |n: &str| format!("{config}{on}CONSTRAINT TypeOK\nINVARIANT {n}\n");
    let possible = rules.possible.iter();
    let possible = possible.map(|(n, p)| (n.clone(), p.clone(), goal(n)));
    let possible = possible.collect();
    config += "INVARIANT TypeOK\n";
    for i in &rules.invariants {
        config += &format!("INVARIANT {i}\n");
    }
    for p in &rules.properties {
        config += &format!("PROPERTY {p}\n");
    }
    Ok(Export {
        module: out,
        config,
        possible,
        left_out: rules.left_out,
    })
}

/// Every plain name of the model, in the order Qedo sorts them.
fn names(m: &Model) -> Vec<String> {
    let plain = |s: &u32| !m.constants.contains(s);
    let mut all = std::collections::BTreeSet::new();
    let mut value = |v: &Value| {
        let mut todo = vec![v.clone()];
        while let Some(v) = todo.pop() {
            match v {
                Value::Sym(s) => {
                    all.insert(s);
                }
                Value::Variant(_, vs) | Value::Tuple(vs) | Value::List(vs) => {
                    todo.extend(vs.iter().cloned())
                }
                Value::Record(fs) => todo.extend(fs.iter().map(|f| f.1.clone())),
                Value::Set(vs) => todo.extend(vs.iter().cloned()),
                Value::Map(kvs) => {
                    todo.extend(kvs.iter().flat_map(|(k, v)| [k.clone(), v.clone()]))
                }
                _ => {}
            }
        }
    };
    crate::visit::model(m, &mut |e, _| {
        crate::visit::walk(e, &mut |x| {
            if let K::Lit(v) = &x.k {
                value(v);
            }
        })
    });
    for a in &m.actors {
        a.keys.iter().flatten().for_each(&mut value);
    }
    for s in &m.slots {
        let mut todo = vec![&s.ty];
        while let Some(t) = todo.pop() {
            use crate::ty::Ty;
            match t {
                Ty::OneOf(vs) => vs.iter().for_each(&mut value),
                Ty::Set(t) | Ty::List(t, _) | Ty::Optional(t) => todo.push(t),
                Ty::Map(k, v) => todo.extend([&**k, &**v]),
                Ty::Tuple(ts) => todo.extend(ts),
                Ty::Record(fs) => todo.extend(fs.iter().map(|f| &f.1)),
                Ty::Union(vs) => todo.extend(vs.iter().flat_map(|v| v.1.iter().map(|f| &f.1))),
                _ => {}
            }
        }
    }
    let names = all.iter().filter(|s| plain(s));
    names.map(|s| m.syms.name(*s).to_string()).collect()
}

/// The variables that remember the last step.
fn remembered(w: &Writer, shape: &Shape) -> Vec<String> {
    let last = shape.last().then(|| "last".to_string());
    let mut out: Vec<String> = last.into_iter().collect();
    out.extend(w.was.values().cloned());
    out.extend(shape.marks.iter().cloned());
    out
}

/// What `last` holds: only what some rule asks for.
fn last(shape: &Shape, events: &str, progress: &str, ended: &str) -> String {
    let parts = [
        (shape.memory.events, "events", events),
        (shape.memory.progress, "progress", progress),
        (shape.finish, "ended", ended),
    ];
    let parts = parts.iter().filter(|p| p.0);
    let parts: Vec<String> = parts.map(|(_, n, v)| format!("{n} |-> {v}")).collect();
    format!("[{}]", parts.join(", "))
}

fn start(w: &mut Writer, shape: &Shape, patterns: &[(&Pattern, &[String])]) -> R<Vec<Item>> {
    let mut out: Vec<Item> = w.start()?.into_iter().map(Item::Is).collect();
    if shape.last() {
        let none = last(shape, "<<>>", "FALSE", "FALSE");
        out.push(Item::Is(format!("last = {none}")));
    }
    for (v, was) in &w.was {
        out.push(Item::Is(format!("{was} = {}", w.vars[*v].name)));
    }
    for ((p, names), mark) in patterns.iter().zip(&shape.marks) {
        out.push(Item::Is(format!(
            "{mark} = {}",
            w.matched(p, mark, names, true)?
        )));
    }
    for a in &w.m.assumes {
        let x = w.expr(a, &mut Cx::new(View::now(), None, &[]), None)?;
        out.push(w.guard(&x));
    }
    Ok(out)
}

/// `Record`, the end of every step, and `Finish`.
fn remember(
    w: &mut Writer,
    shape: &Shape,
    patterns: &[(&Pattern, &[String])],
) -> R<(String, String)> {
    let mut items = vec![];
    let mut done = vec![
        Item::Is("~last.ended".into()),
        Item::Is(format!("~ENABLED {}", shape.owed())),
    ];
    if shape.last() {
        let now = last(shape, "events", "progress", "FALSE");
        items.push(Item::Is(format!("last' = {now}")));
        let end = last(shape, "<<>>", "TRUE", "TRUE");
        done.push(Item::Is(format!("last' = {end}")));
    }
    for (v, was) in &w.was {
        let same = Item::Is(format!("{was}' = {}", w.vars[*v].name));
        items.push(same.clone());
        done.push(same);
    }
    for ((p, names), mark) in patterns.iter().zip(&shape.marks) {
        items.push(Item::Is(format!(
            "{mark}' = {}",
            w.matched(p, mark, names, false)?
        )));
    }
    let mut record = String::from(
        "\n\\* What the rules need to know about the last step: its events, and\n\
         \\* whether it was marked as progress.\nRecord(events, progress) ==\n    ",
    );
    print(&items, 4, &mut record);
    let mut finish = String::new();
    if shape.finish {
        let same = w.vars.iter().map(|v| v.name.as_str());
        let same: Vec<&str> = same.chain(shape.marks.iter().map(|s| s.as_str())).collect();
        done.push(Item::Is(format!("UNCHANGED <<{}>>", same.join(", "))));
        finish.push_str("\n\\* When a run ends, there is no last step any more.\nFinish ==\n    ");
        print(&done, 4, &mut finish);
    }
    Ok((record, finish))
}

/// A step of any copy.
fn call(w: &Writer, u: &Unit) -> String {
    match u.each {
        Some(a) => format!(
            "(\\E self \\in {}: {}(self))",
            w.actor_names[a as usize], u.name
        ),
        None => u.name.clone(),
    }
}

/// The fairness of the steps, exactly as Qedo sees it.
fn fair(w: &Writer, shape: &Shape, model: &str) -> String {
    let mut out = String::new();
    let mut lines = vec![];
    let mut idle = false;
    // A step that changes nothing also counts as taken; TLA+ does not see
    // it, so where one is possible the step owes nothing.
    let mut weak = |what: &str, moves: bool| {
        idle |= !moves;
        match moves {
            true => format!("WF_vars({what})"),
            false => format!("WF_vars({what} /\\ ~ENABLED ({what} /\\ UNCHANGED vars))"),
        }
    };
    for u in shape.units {
        let arg = if u.each.is_some() { "(self)" } else { "" };
        let what = format!("{}{arg}", u.name);
        let fair = match u.fairness {
            Fairness::Unfair => continue,
            Fairness::Weak => weak(&what, u.moves),
            Fairness::Strong if u.moves => format!("SF_vars({what})"),
            Fairness::Strong => {
                format!("(SF_vars({what}) \\/ []<>(ENABLED ({what} /\\ UNCHANGED vars)))")
            }
        };
        lines.push(match u.each {
            Some(a) => format!("\\A self \\in {}: {fair}", w.actor_names[a as usize]),
            None => fair,
        });
    }
    let promises = shape.promises.iter();
    lines.extend(promises.map(|(fair, steps)| format!("{fair}_{model}({steps})")));
    if shape.finish {
        // A run may also go on forever with steps that need not happen.
        let mut one = vec!["WF_vars(Finish)".to_string()];
        if shape.unfair().next().is_some() {
            one.push("[]<><<Next>>_vars".into());
            one.extend(shape.unfair().filter(|u| !u.moves).map(|u| {
                let idle = format!("ENABLED ({} /\\ UNCHANGED vars)", call(w, u));
                format!("[]<>({idle})")
            }));
        }
        lines.push(match one.len() {
            1 => one.concat(),
            _ => format!("({})", one.join(" \\/ ")),
        });
    }
    if idle {
        out += "\n\\* A step that would change nothing counts as taken.";
    }
    out += "\nFairness ==\n    ";
    let items: Vec<Item> = lines.into_iter().map(Item::Is).collect();
    print(&items, 4, &mut out);
    out
}

fn rules(w: &mut Writer, shape: &Shape, broken: Vec<Option<Why>>) -> Rules {
    let m = w.m;
    let mut out = Rules::default();
    let mut marks = shape.marks.iter();
    let mut broken = broken.into_iter();
    for p in &m.properties {
        let mut wrong = None;
        let marks: Vec<&String> = p
            .instances
            .iter()
            .map(|i| match i.check {
                Check::Never(_) | Check::Witness(_) => match broken.next().flatten() {
                    None => marks.next(),
                    why => {
                        wrong = why;
                        None
                    }
                },
                _ => None,
            })
            .map(|m| m.unwrap_or(&p.name))
            .collect();
        if let Some(why) = wrong {
            out.left_out.push((line(&p.name), why.message));
            continue;
        }
        let base = slug(&p.name);
        let before = (w.operators.len(), w.recursive.len(), w.definitions.len());
        w.fuel = super::step::FUEL;
        if let Err(why) = rule(w, shape, p, &base, &marks, &mut out) {
            w.forget(before);
            out.left_out.push((line(&p.name), why.message));
        }
    }
    out
}

fn rule(
    w: &mut Writer,
    shape: &Shape,
    p: &Property,
    base: &str,
    marks: &[&String],
    out: &mut Rules,
) -> R<()> {
    let title = format!("\n\\* {}\n", line(&p.name));
    let mut all: Vec<X> = vec![];
    let mut lasting = false;
    let mut text = String::new();
    let mut possible = vec![];
    for (i, mark) in p.instances.iter().zip(marks) {
        let mut cx = Cx::new(View::rule(), None, &i.names);
        let mut memory = Memory::default();
        crate::visit::check(&i.check, &mut |e| memory.note(w, e));
        // The step that ends a run is none of the model's.
        let over = |x: X| match shape.finish && !memory.is_empty() {
            true => X::new(format!("last.ended \\/ {}", x.at(NOT)), 3, x.ty),
            false => x,
        };
        let not = |x: X| X::new(format!("~{}", x.atom()), 4, x.ty);
        let steps = |p: &Pattern, mark: &str| {
            X::new(
                format!("{} \\notin {mark}", p.events.len()),
                5,
                crate::ty::Ty::Bool,
            )
        };
        match &i.check {
            Check::Invariant(e) => {
                let x = w.expr(e, &mut cx, None)?;
                all.push(over(x));
            }
            Check::Start(e) => {
                lasting = true;
                all.push(w.expr(e, &mut cx, None)?.compared());
            }
            Check::Conserved(e) => {
                lasting = true;
                let now = w.expr(e, &mut cx, None)?.at(OPERATOR);
                let step = View {
                    cur: Src::Next,
                    ..View::now()
                };
                let next = w
                    .expr(e, &mut Cx::new(step, None, &i.names), None)?
                    .at(OPERATOR);
                let same = X::new(format!("{next} = {now}"), 5, crate::ty::Ty::Bool);
                let s = format!("[][{}]_vars", same.s);
                all.push(X::new(s, 4, crate::ty::Ty::Bool));
            }
            c @ Check::Ltl(_) if super::is_progress(c) && !shape.memory.progress => {
                lasting = true;
                let steps: Vec<String> =
                    shape.units.iter().filter_map(|u| progress(w, u)).collect();
                text += match steps[..] {
                    // No run gets to one.
                    [] => "ProgressStep == FALSE\n",
                    _ => "ProgressStep ==\n",
                };
                for s in steps {
                    text += &format!("    \\/ {s}\n");
                }
                let mut stops = format!("<>[](~ENABLED {})", shape.owed());
                if shape.unfair().next().is_some() {
                    let idle = shape.unfair().filter(|u| !u.moves);
                    let idle =
                        idle.map(|u| format!(" /\\ ~ENABLED ({} /\\ UNCHANGED vars)", call(w, u)));
                    let idle: String = idle.collect();
                    stops = format!("(<>[][FALSE]_vars /\\ <>[](~ENABLED FairStep{idle}))");
                }
                let s = format!("[]<><<ProgressStep>>_vars \\/ {stops}");
                all.push(X::new(s, 3, crate::ty::Ty::Bool));
            }
            Check::Ltl(f) => {
                lasting = true;
                all.push(w.start_formula(f, &mut cx)?);
            }
            Check::Never(p) => all.push(steps(p, mark)),
            Check::Witness(p) => possible.push(steps(p, mark)),
            Check::Possible(e) => {
                let x = w.expr(e, &mut cx, None)?;
                possible.push(over(not(x)));
            }
            Check::AlwaysPossible(_) => {
                return Err(Why::new(
                    p.span,
                    "TLA+ cannot say that something stays possible",
                ))
            }
        }
    }
    let mut one = |w: &mut Writer, xs: &[X], title: &str| {
        let mut name = w.global(base, None);
        // Each names a file, and some systems take `Full` for `full`.
        while out.possible.iter().any(|p| p.0.eq_ignore_ascii_case(&name)) {
            name = w.global(base, None);
        }
        if !text.is_empty() {
            out.text += &format!("\n{text}");
        }
        out.text += title;
        match xs {
            [x] => out.text += &format!("{name} == {}\n", x.s),
            xs => {
                out.text += &format!("{name} ==\n    ");
                let xs: Vec<Item> = xs.iter().map(|x| Item::Is(x.at(AND))).collect();
                print(&xs, 4, &mut out.text);
            }
        }
        name
    };
    if possible.is_empty() {
        let name = one(w, &all, &title);
        let list = if lasting {
            &mut out.properties
        } else {
            &mut out.invariants
        };
        list.push(name);
        return Ok(());
    }
    let mut goals = vec![];
    for (x, i) in possible.into_iter().zip(&p.instances) {
        // States outside of their types are no answer: something went wrong.
        let x = X::new(format!("TypeOK => {}", x.at(NOT)), IMPLIES, x.ty);
        let title = match i.binding.is_empty() {
            true => format!("{title}\\* Possible if TLC finds this violated.\n"),
            false => format!(
                "{title}\\* With {}: possible if TLC finds this violated.\n",
                i.binding
            ),
        };
        let name = one(w, &[x], &title);
        goals.push((name, p.name.clone()));
    }
    out.possible.extend(goals);
    Ok(())
}

/// The steps of a unit marked as progress.
fn progress(w: &Writer, u: &Unit) -> Option<String> {
    let names = match &u.progress {
        Progress::No => return None,
        Progress::All => std::slice::from_ref(&u.name),
        Progress::Parts(names) => names,
    };
    let arg = if u.each.is_some() { "(self)" } else { "" };
    let all: Vec<String> = names.iter().map(|n| format!("{n}{arg}")).collect();
    let all = all.join(" \\/ ");
    Some(match u.each {
        Some(a) => format!("\\E self \\in {}: {all}", w.actor_names[a as usize]),
        None => all,
    })
}
