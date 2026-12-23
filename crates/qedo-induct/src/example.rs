//! Examples: which values to ask the solver for, and how to show them the
//! way Qedo writes them.

use crate::expr::{is_none, some, sort, Cx, R};
use crate::query::{Proof, Question};
use crate::smt;
use crate::step::{Holds, Slot};
use crate::value::{Set, Ty, SHORT};
use qedo_core::ast::{Multiplicity, TypeDef};

/// How the answers to some terms make up a value.
enum Shape {
    One(Ty),
    /// Whether each of these is a member.
    Set(Vec<String>),
    /// The length and the items up to the largest length, or the first ones.
    List(Vec<Shape>),
    /// Whether it is `none`, and the value if not.
    Opt(Box<Shape>),
    Tuple(Vec<Shape>),
    /// The variants with their names, each with whether it is this one and its
    /// fields. A record has one without a name.
    Variants(Vec<(Option<String>, Fields)>),
}

type Fields = Vec<(String, Shape)>;

enum Line {
    Value(String, Shape),
    Position(String, usize),
}

/// Terms to ask the solver for, with their sorts.
type Terms = Vec<(String, String)>;

/// The lines of an example, with the terms they need in order.
#[derive(Default)]
struct Example {
    terms: Terms,
    choices: Vec<Line>,
    before: Vec<Line>,
    after: Vec<Line>,
}

/// The terms whose values make up the example of a question.
pub fn terms(proof: &Proof, q: &Question) -> Terms {
    example(proof, q).terms
}

fn example(proof: &Proof, q: &Question) -> Example {
    let mut cx = Cx::new(proof.cx.m, proof.cx.fixed.clone());
    let mut out = Example::default();
    let Example {
        terms,
        choices,
        before,
        after,
    } = &mut out;
    if let Some(path) = &q.path {
        if let Some((a, me)) = &path.me {
            let me = shape(&mut cx, &Ty::Actor(*a), me, terms);
            choices.push(Line::Value(String::new(), me));
        }
        for p in &path.picks {
            let (ty, term) = match &p.shown {
                Some((ty, term)) => (ty, term),
                None => (&p.ty, &p.symbol),
            };
            value(&mut cx, p.name.clone(), ty, term, terms, choices);
        }
    }
    let states = [
        (Some(&proof.now), before),
        (q.path.as_ref().map(|p| &p.state), after),
    ];
    for (state, lines) in states {
        for slot in state.iter().flat_map(|_| &proof.sys.slots) {
            if let Some(state) = state {
                variable(&mut cx, slot, &state[&slot.key], terms, lines);
            }
        }
    }
    out
}

/// The members of a set, if they are known.
fn members(set: R<Set>) -> Option<Vec<(String, String)>> {
    let mut items = set.ok()?.items?;
    items.retain(|(_, held)| held != "false");
    Some(items)
}

/// A variable of the model, or of each copy of an actor.
fn variable(cx: &mut Cx, slot: &Slot, term: &str, terms: &mut Terms, out: &mut Vec<Line>) {
    let Some(a) = slot.actor else {
        if let Holds::Value(ty) | Holds::Messages(ty) = &slot.holds {
            value(cx, slot.key.clone(), ty, term, terms, out);
        }
        return;
    };
    let copies = members(cx.copies(a)).unwrap_or_default();
    let var = slot.key.rsplit('.').next().unwrap_or_default();
    for (id, _) in copies {
        let copy = show(cx, &Ty::Actor(a), &id);
        let term = smt::select(term, &id);
        match &slot.holds {
            Holds::Value(ty) => value(cx, format!("{copy}.{var}"), ty, &term, terms, out),
            Holds::Messages(ty) => {
                let label = format!("{}[{copy}]", slot.key);
                value(cx, label, ty, &term, terms, out)
            }
            Holds::Crashed => value(cx, format!("{copy} crashed"), &Ty::Bool, &term, terms, out),
            Holds::Position(_) => {
                terms.push((term, "Int".into()));
                out.push(Line::Position(copy, a));
            }
        }
    }
}

/// A line for a value, or one for each key of a map.
fn value(cx: &mut Cx, label: String, ty: &Ty, term: &str, terms: &mut Terms, out: &mut Vec<Line>) {
    if let Ty::Map(k, v) = ty {
        if let Some(keys) = members(cx.all(k)) {
            for (key, _) in keys {
                let label = format!("{label}[{}]", show(cx, k, &key));
                value(cx, label, v, &smt::select(term, &key), terms, out);
            }
            return;
        }
    }
    let shape = shape(cx, ty, term, terms);
    out.push(Line::Value(label, shape));
}

fn shape(cx: &mut Cx, ty: &Ty, term: &str, terms: &mut Terms) -> Shape {
    match ty {
        Ty::Set(t) => {
            if let Some(items) = members(cx.all(t)) {
                let member = |(item, _): (String, String)| {
                    terms.push((smt::select(term, &item), "Bool".into()));
                    show(cx, t, &item)
                };
                return Shape::Set(items.into_iter().map(member).collect());
            }
        }
        Ty::List(t, max) => {
            if let Some(max) = smt::number(max) {
                terms.push((format!("(len {term})"), "Int".into()));
                let item = |i: i64| smt::select(&format!("(items {term})"), &i.to_string());
                let items = (0..max.min(SHORT)).map(|i| shape(cx, t, &item(i), terms));
                return Shape::List(items.collect());
            }
        }
        Ty::Opt(t) if has_parts(cx, t) => {
            terms.push((is_none(term), "Bool".into()));
            return Shape::Opt(Box::new(shape(cx, t, &some(term), terms)));
        }
        Ty::Tuple(ts) if has_parts(cx, ty) => {
            let part = |i: usize| format!("(at{i}of{} {term})", ts.len());
            let parts = ts.iter().enumerate();
            return Shape::Tuple(parts.map(|(i, t)| shape(cx, t, &part(i), terms)).collect());
        }
        Ty::Record(at) | Ty::Union(at) if has_parts(cx, ty) => {
            let mut all = vec![];
            for (v, name) in cx.names(*at).into_iter().enumerate() {
                if let Some(name) = &name {
                    terms.push((format!("((_ is C_{name}) {term})"), "Bool".into()));
                }
                let types = cx.field_types(*at, v).unwrap_or_default();
                let mut fields = vec![];
                for (i, t) in types.iter().enumerate() {
                    let field = format!("({} {term})", cx.selector(*at, v, i));
                    let label = cx.m.fields(*at, v)[i].name.name.clone();
                    fields.push((label, shape(cx, t, &field, terms)));
                }
                all.push((name, fields));
            }
            return Shape::Variants(all);
        }
        _ => {}
    }
    terms.push((term.to_owned(), sort(cx.m, ty)));
    Shape::One(ty.clone())
}

/// Whether values of the type have a list or a set inside, which the solver
/// shows as a function.
fn has_parts(cx: &mut Cx, ty: &Ty) -> bool {
    match ty {
        Ty::Set(_) | Ty::List(..) => true,
        Ty::Opt(t) => has_parts(cx, t),
        Ty::Tuple(ts) => ts.iter().any(|t| has_parts(cx, t)),
        Ty::Record(at) | Ty::Union(at) => (0..cx.names(*at).len()).any(|v| {
            let types = cx.field_types(*at, v).unwrap_or_default();
            types.iter().any(|t| has_parts(cx, t))
        }),
        _ => false,
    }
}

/// A record, or a variant if it has a name.
fn with_fields(name: Option<&str>, fields: &[String]) -> String {
    match (name, fields) {
        (Some(name), []) => name.into(),
        (Some(name), _) => format!("{name}({})", fields.join(", ")),
        (None, _) => format!("{{ {} }}", fields.join(", ")),
    }
}

fn read(cx: &mut Cx, shape: &Shape, answers: &mut dyn Iterator<Item = &str>) -> String {
    let mut next = || answers.next().unwrap_or_default();
    match shape {
        Shape::One(ty) => show(cx, ty, next()),
        Shape::Set(names) => {
            let held = names.iter().filter(|_| next() == "true");
            let held: Vec<_> = held.map(String::as_str).collect();
            format!("{{{}}}", held.join(", "))
        }
        Shape::List(items) => {
            let len = next().parse().unwrap_or(0);
            let items: Vec<_> = items.iter().map(|i| read(cx, i, answers)).collect();
            let more = if len > items.len() { ", …" } else { "" };
            format!("[{}{more}]", items[..items.len().min(len)].join(", "))
        }
        Shape::Opt(inner) => {
            let none = next() == "true";
            let inner = read(cx, inner, answers);
            if none {
                "none".into()
            } else {
                inner
            }
        }
        Shape::Tuple(parts) => {
            let parts: Vec<_> = parts.iter().map(|p| read(cx, p, answers)).collect();
            format!("({})", parts.join(", "))
        }
        Shape::Variants(variants) => {
            let mut shown = String::new();
            for (name, fields) in variants {
                let held = name.is_none() || answers.next() == Some("true");
                let field = |(f, s): &(String, Shape)| format!("{f}: {}", read(cx, s, answers));
                let fields: Vec<_> = fields.iter().map(field).collect();
                if held {
                    shown = with_fields(name.as_deref(), &fields);
                }
            }
            shown
        }
    }
}

/// A value from the solver as Qedo writes it.
fn show(cx: &mut Cx, ty: &Ty, text: &str) -> String {
    let parts = smt::parts(text);
    match ty {
        Ty::OneOf { names: true, .. } => cx.m.show_sym(text),
        Ty::Actor(a) => {
            let name = cx.m.actors[*a].name;
            match (cx.m.actors[*a].copies, cx.copies(*a)) {
                (Multiplicity::Single, _) => name.into(),
                (_, Ok(set)) => format!("{name}[{}]", show(cx, &set.elem, text)),
                _ => format!("{name}[{text}]"),
            }
        }
        Ty::Opt(t) => match parts.as_slice() {
            ["some", inner] => show(cx, t, inner),
            _ => "none".into(),
        },
        Ty::Tuple(ts) => {
            let parts = ts.iter().zip(parts.iter().skip(1));
            let parts: Vec<_> = parts.map(|(t, p)| show(cx, t, p)).collect();
            format!("({})", parts.join(", "))
        }
        Ty::Record(at) | Ty::Union(at) => {
            let name = parts[0].strip_prefix("C_").unwrap_or(parts[0]);
            let variant = match cx.m.types[*at].1 {
                TypeDef::Union(vs) => vs.iter().position(|v| v.name.name == name),
                _ => None,
            };
            let types = cx
                .field_types(*at, variant.unwrap_or(0))
                .unwrap_or_default();
            let names = cx.m.fields(*at, variant.unwrap_or(0));
            let fields: Vec<_> = names
                .iter()
                .zip(types)
                .zip(parts.iter().skip(1))
                .map(|((f, t), p)| format!("{}: {}", f.name.name, show(cx, &t, p)))
                .collect();
            with_fields(variant.map(|_| name), &fields)
        }
        _ => match parts.as_slice() {
            ["-", n] => format!("-{n}"),
            _ => text.into(),
        },
    }
}

/// An example in words: the state before the step, the step, and the changes.
pub fn describe(proof: &Proof, q: &Question, values: &str) -> String {
    let example = example(proof, q);
    let pairs = smt::parts(values);
    let answers: Vec<&str> = pairs
        .iter()
        .filter_map(|pair| smt::parts(pair).get(1).copied())
        .collect();
    let mut answers = answers.into_iter();
    let mut cx = Cx::new(proof.cx.m, proof.cx.fixed.clone());
    let mut read = |lines: &[Line]| -> Vec<String> {
        let line = |line: &Line| match line {
            Line::Value(label, shape) => match (label.as_str(), read(&mut cx, shape, &mut answers))
            {
                ("", value) => value,
                (label, value) => format!("{label} = {value}"),
            },
            Line::Position(copy, actor) => {
                let at = answers.next().and_then(smt::number);
                match at.and_then(|at| proof.sys.label(*actor, at)) {
                    Some(label) => format!("{copy} is at {label}"),
                    None => format!("{copy} is done"),
                }
            }
        };
        lines.iter().map(line).collect()
    };
    let choices = read(&example.choices);
    let before = read(&example.before);
    let after = read(&example.after);

    let mut out = String::new();
    let sizes: Vec<_> = proof
        .cx
        .fixed
        .iter()
        .map(|(n, v)| format!("{n} = {v}"))
        .collect();
    if !sizes.is_empty() {
        out = format!("with {}\n", sizes.join(", "));
    }
    let Some(path) = &q.path else {
        return match &q.error {
            Some(error) => format!("{out}{error}"),
            None => format!("{out}state: {}", before.join(", ")),
        };
    };
    out.push_str(&format!("before: {}\n", before.join(", ")));
    let (by, picks) = match &path.me {
        // The name of a step of an actor starts with the name of the actor.
        Some((a, _)) => {
            let step = &path.name[cx.m.actors[*a].name.len() + 1..];
            (format!("{}.{step}", choices[0]), &choices[1..])
        }
        None => (path.name.clone(), &choices[..]),
    };
    let with = if picks.is_empty() { "" } else { " with " };
    out.push_str(&format!("step:   {by}{with}{}\n", picks.join(", ")));
    if let Some(error) = &q.error {
        return format!("{out}fails:  {error}");
    }
    let changes = before.iter().zip(&after).filter(|(old, new)| old != new);
    let changes: Vec<_> = changes.map(|(_, new)| new.as_str()).collect();
    let changes = match changes.as_slice() {
        [] => "nothing changes".into(),
        _ => changes.join(", "),
    };
    format!("{out}after:  {changes}")
}
