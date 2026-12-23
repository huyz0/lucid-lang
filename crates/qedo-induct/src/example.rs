//! Examples: which values to ask the solver for, and how to show them the
//! way Qedo writes them.

use crate::expr::{is_none, some, sort, Cx, R};
use crate::query::{Proof, Question};
use crate::smt;
use crate::step::{Holds, Slot};
use crate::value::{Set, Ty, SHORT, SMALL};
use qedo_core::ast::{Multiplicity, TypeDef};
use std::collections::BTreeMap;

/// How the answers to some terms make up a value.
enum Shape {
    One(Ty),
    /// Whether each of these is a member.
    Set(Vec<String>),
    /// The value for each of these keys.
    Map(Vec<(String, Shape)>),
    /// The length and the items up to the largest length, or the first ones.
    List(Vec<Shape>),
    /// Whether it is `none`, and the value if not.
    Opt(Box<Shape>),
    Tuple(Vec<Shape>),
    /// The variants with their names, each with whether it is this one and its
    /// fields. A record has one without a name.
    Variants(Vec<(Option<String>, Fields)>),
}

/// In the place of a value that the solver gives as a formula, or not at all.
const NOT_SHOWN: &str = "(not shown)";

type Fields = Vec<(String, Shape)>;

enum Line {
    Value(String, Shape),
    Position(String, usize),
    /// A variable of too many copies.
    LeftOut(String),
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
fn members(cx: &Cx, set: R<Set>) -> Option<Vec<String>> {
    let mut found = vec![];
    for (item, held) in set.ok()?.items? {
        match cx.fold(&held).as_str() {
            "true" => found.push(item),
            "false" => {}
            _ => return None,
        }
    }
    Some(found)
}

/// A variable of the model, or of each copy of an actor.
fn variable(cx: &mut Cx, slot: &Slot, term: &str, terms: &mut Terms, out: &mut Vec<Line>) {
    let Some(a) = slot.actor else {
        if let Holds::Value(ty) | Holds::Messages(ty) = &slot.holds {
            value(cx, slot.key.clone(), ty, term, terms, out);
        }
        return;
    };
    let var = slot.key.rsplit('.').next().unwrap_or_default();
    let copies = cx.copies(a);
    let Some(copies) = members(cx, copies) else {
        let name = cx.m.actors[a].name;
        out.push(Line::LeftOut(match &slot.holds {
            Holds::Value(_) => format!("{name}[…].{var} = {NOT_SHOWN}"),
            Holds::Messages(_) => format!("{}[…] = {NOT_SHOWN}", slot.key),
            Holds::Crashed => format!("{name}[…] crashed = {NOT_SHOWN}"),
            Holds::Position(_) => format!("{name}[…] is at {NOT_SHOWN}"),
        }));
        return;
    };
    for id in copies {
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
        let keys = cx.all(k);
        if let Some(keys) = members(cx, keys) {
            for key in keys {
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
            let items = cx.all(t);
            if let Some(items) = members(cx, items) {
                let member = |item: String| {
                    terms.push((smt::select(term, &item), "Bool".into()));
                    show(cx, t, &item)
                };
                return Shape::Set(items.into_iter().map(member).collect());
            }
        }
        Ty::Map(k, v) => {
            let keys = cx.all(k);
            if let Some(keys) = members(cx, keys) {
                let entry = |key: String| {
                    let value = shape(cx, v, &smt::select(term, &key), terms);
                    (show(cx, k, &key), value)
                };
                return Shape::Map(keys.into_iter().map(entry).collect());
            }
        }
        Ty::List(t, max) => {
            if let Some(max) = smt::number(max) {
                terms.push((format!("(len {term})"), "Int".into()));
                let item = |i: i64| smt::select(&format!("(items {term})"), &i.to_string());
                // Fewer inside of other lists.
                let most = match terms.len() {
                    0..500 => SMALL as i64,
                    _ => SHORT,
                };
                let items = (0..max.min(most)).map(|i| shape(cx, t, &item(i), terms));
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

/// Whether values of the type have a list, set or map inside, which the
/// solver shows as a function.
fn has_parts(cx: &mut Cx, ty: &Ty) -> bool {
    match ty {
        Ty::Set(_) | Ty::Map(..) | Ty::List(..) => true,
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

/// The text for a value. A long list is shortened, unless it is for a
/// comparison.
fn read(cx: &mut Cx, shape: &Shape, answers: &mut std::slice::Iter<&str>, full: bool) -> String {
    let mut next = || answers.next().copied().unwrap_or_default();
    match shape {
        Shape::One(ty) => match next() {
            text if is_value(text) => show(cx, ty, text),
            text => hidden(text),
        },
        Shape::Set(names) => {
            let answers: Vec<_> = names.iter().map(|_| next()).collect();
            if !answers.iter().all(|a| is_value(a)) {
                return hidden(&answers.join(" "));
            }
            let held = names
                .iter()
                .zip(answers)
                .filter(|(_, held)| *held == "true");
            let held: Vec<_> = held.map(|(name, _)| name.as_str()).collect();
            format!("{{{}}}", held.join(", "))
        }
        Shape::List(items) => {
            let len = next();
            let items: Vec<_> = items.iter().map(|i| read(cx, i, answers, full)).collect();
            match len.parse() {
                Ok(len) => list(&items, len, full),
                Err(_) => hidden(len),
            }
        }
        Shape::Map(entries) => {
            let entry =
                |(key, s): &(String, Shape)| format!("{key}: {}", read(cx, s, answers, full));
            let entries: Vec<_> = entries.iter().map(entry).collect();
            format!("{{{}}}", entries.join(", "))
        }
        Shape::Opt(inner) => {
            let none = next();
            let inner = read(cx, inner, answers, full);
            match none {
                "true" => "none".into(),
                "false" => inner,
                _ => hidden(none),
            }
        }
        Shape::Tuple(parts) => {
            let parts: Vec<_> = parts.iter().map(|p| read(cx, p, answers, full)).collect();
            format!("({})", parts.join(", "))
        }
        Shape::Variants(variants) => {
            let mut shown = String::new();
            for (name, fields) in variants {
                let held = match name {
                    Some(_) => answers.next().copied().unwrap_or_default(),
                    None => "true",
                };
                let field =
                    |(f, s): &(String, Shape)| format!("{f}: {}", read(cx, s, answers, full));
                let fields: Vec<_> = fields.iter().map(field).collect();
                match held {
                    "true" => shown = with_fields(name.as_deref(), &fields),
                    "false" => {}
                    _ => shown = hidden(held),
                }
            }
            shown
        }
    }
}

/// Whether an answer of the solver is a value, or has functions inside, and is
/// not some other formula.
fn is_value(text: &str) -> bool {
    let formulas = [
        "(ite ", "(exists ", "(forall ", "(select ", "(val ", "((_ is ",
    ];
    !text.is_empty() && !formulas.iter().any(|f| text.contains(f))
}

/// Stands for a value that the solver gives as a formula, to compare it.
fn hidden(text: &str) -> String {
    format!("\u{1}{text}\u{2}")
}

/// Leaves the formulas out.
fn hide(text: &str) -> String {
    let mut parts = text.split('\u{1}');
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        out.push_str(NOT_SHOWN);
        out.push_str(part.split_once('\u{2}').map_or("", |(_, rest)| rest));
    }
    out
}

/// A list of `len` items, of which the first are known.
fn list(items: &[String], len: usize, full: bool) -> String {
    let known = items.len().min(len);
    let short = SHORT as usize;
    if len <= short || (full && len == known) {
        return format!("[{}]", items[..known].join(", "));
    }
    let first = items[..if full { known } else { short.min(known) }].join(", ");
    match items.get(len - 1) {
        // The last item, because messages arrive there.
        Some(last) if len > short + 1 => format!("[{first}, …, {last}] with {len} items"),
        Some(last) => format!("[{first}, {last}]"),
        None => format!("[{first}, …] with {len} items"),
    }
}

/// What an array from the solver has at some positions, and at all others.
///
/// The solver writes one value in several ways when there is an array in it,
/// so positions are compared by their plain text.
fn entries(text: &str) -> Option<(BTreeMap<String, String>, String)> {
    let mut found = BTreeMap::new();
    let mut rest = text;
    loop {
        match smt::parts(rest).as_slice() {
            ["store", array, key, value] => {
                // The outer one was written later.
                found.entry(plain(key)).or_insert_with(|| plain(value));
                rest = array;
            }
            [all, value] if all.starts_with("(as const ") => {
                let all = plain(value);
                found.retain(|_, value| *value != all);
                return Some((found, all));
            }
            _ => return None,
        }
    }
}

/// The same text for equal values: arrays list their positions in order, once,
/// and only where the value is not the one at all others.
fn plain(text: &str) -> String {
    let parts = smt::parts(text);
    if parts.len() < 2 {
        return text.into();
    }
    if let (["store", mut rest, ..], Some((found, _))) = (parts.as_slice(), entries(text)) {
        while let ["store", array, ..] = smt::parts(rest)[..] {
            rest = array;
        }
        let array = plain(rest);
        return found.iter().fold(array, |array, (key, value)| {
            format!("(store {array} {key} {value})")
        });
    }
    let parts: Vec<_> = parts.iter().map(|part| plain(part)).collect();
    format!("({})", parts.join(" "))
}

/// Whether a value is one of a type, if that is known.
fn is_of(cx: &mut Cx, ty: &Ty, text: &str) -> Option<bool> {
    let parts = smt::parts(text);
    let mut all = |types: &[Ty], values: &[&str]| {
        let mut pairs = types.iter().zip(values);
        pairs.try_fold(true, |all, (t, v)| Some(is_of(cx, t, v)? && all))
    };
    match ty {
        Ty::Opt(t) => match parts.as_slice() {
            ["some", inner] => is_of(cx, t, inner),
            _ => Some(true),
        },
        Ty::Tuple(ts) => all(ts, &parts[1..]),
        Ty::Record(at) | Ty::Union(at) => {
            let names = cx.names(*at);
            let name = |n: &Option<String>| {
                n.as_ref()
                    .is_none_or(|n| parts[0].strip_prefix("C_") == Some(n))
            };
            let types = cx.field_types(*at, names.iter().position(name)?).ok()?;
            let mut pairs = types.iter().zip(&parts[1..]);
            pairs.try_fold(true, |all, (t, v)| Some(is_of(cx, t, v)? && all))
        }
        Ty::Set(t) => match entries(text) {
            Some((found, all)) if all == "false" => {
                let mut items = found.keys();
                items.try_fold(true, |all, item| Some(is_of(cx, t, item)? && all))
            }
            _ => Some(true),
        },
        Ty::Map(..) | Ty::List(..) => Some(true),
        _ => {
            let fits = cx.fits(ty, text).ok()?;
            cx.fold(&fits).parse().ok()
        }
    }
}

/// A member of a set or a key of a map. One that is not known may be the same
/// as another.
fn position(cx: &mut Cx, ty: &Ty, text: &str) -> Option<String> {
    let shown = show(cx, ty, text);
    (hide(&shown) == shown).then_some(shown)
}

/// A set, map or list from the solver, if it lists what is in it.
fn show_array(cx: &mut Cx, ty: &Ty, text: &str) -> Option<String> {
    Some(match ty {
        Ty::Set(t) => {
            let (found, all) = entries(text)?;
            if all != "false" {
                return None;
            }
            let mut known = vec![];
            for (item, held) in found {
                if held == "true" && is_of(cx, t, &item)? {
                    known.push(position(cx, t, &item)?);
                }
            }
            format!("{{{}}}", known.join(", "))
        }
        Ty::Map(k, v) => {
            let (found, all) = entries(text)?;
            let mut known = vec![];
            for (key, value) in found {
                if is_of(cx, k, &key)? {
                    known.push(format!(
                        "{}: {}",
                        position(cx, k, &key)?,
                        show(cx, v, &value)
                    ));
                }
            }
            // Outside of its type, it is for keys that do not exist.
            if is_of(cx, v, &all)? {
                known.push(format!("others: {}", show(cx, v, &all)));
            }
            format!("{{{}}}", known.join(", "))
        }
        Ty::List(t, _) => {
            let parts = smt::parts(text);
            let [_, len, items] = parts.as_slice() else {
                return None;
            };
            let len: usize = len.parse().ok()?;
            let (found, all) = entries(items)?;
            let item = |i: usize| show(cx, t, found.get(&i.to_string()).unwrap_or(&all));
            let items: Vec<_> = (0..len.min(SMALL)).map(item).collect();
            list(&items, len, false)
        }
        _ => return None,
    })
}

/// A value from the solver as Qedo writes it.
fn show(cx: &mut Cx, ty: &Ty, text: &str) -> String {
    let parts = smt::parts(text);
    match ty {
        Ty::Set(_) | Ty::Map(..) | Ty::List(..) => {
            show_array(cx, ty, text).unwrap_or_else(|| hidden(text))
        }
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
    let answer = |((term, _), pair): (&(String, String), &&str)| match proof.has_total(term) {
        true => format!("(val {term})"),
        false => smt::parts(pair).get(1).copied().unwrap_or_default().into(),
    };
    let answers: Vec<String> = example.terms.iter().zip(&pairs).map(answer).collect();
    let answers: Vec<&str> = answers.iter().map(String::as_str).collect();
    let mut cx = Cx::new(proof.cx.m, proof.cx.fixed.clone());
    let mut lines = |full: bool| {
        let mut answers = answers.iter();
        [&example.choices, &example.before, &example.after].map(|lines| {
            let line = |line: &Line| match line {
                Line::Value(label, shape) => {
                    let mut value = read(&mut cx, shape, &mut answers, full);
                    if !full {
                        value = hide(&value);
                    }
                    match label.as_str() {
                        "" => value,
                        label => format!("{label} = {value}"),
                    }
                }
                Line::LeftOut(text) => text.clone(),
                Line::Position(copy, actor) => {
                    let at = answers.next().and_then(|at| smt::number(at));
                    match at.and_then(|at| proof.sys.label(*actor, at)) {
                        Some(label) => format!("{copy} is at {label}"),
                        None => format!("{copy} is done"),
                    }
                }
            };
            lines.iter().map(line).collect::<Vec<_>>()
        })
    };
    let [choices, before, after] = lines(false);
    let [_, all_before, all_after] = lines(true);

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
    let same = all_before.iter().zip(&all_after).map(|(a, b)| a == b);
    let changes = after.iter().zip(same).filter(|(_, same)| !same);
    let changes: Vec<_> = changes.map(|(new, _)| new.as_str()).collect();
    let changes = match changes.as_slice() {
        [] if before
            .iter()
            .any(|b| b.contains('…') || b.contains(NOT_SHOWN)) =>
        {
            "nothing that is shown here changes".into()
        }
        [] => "nothing changes".into(),
        _ => changes.join(", "),
    };
    format!("{out}after:  {changes}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_that_are_formulas() {
        for text in ["1", "(- 1)", "(some 1)", "((as const (Array Int Int)) 1)"] {
            assert!(is_value(text), "{text}");
        }
        for text in ["", "(ite (exists ((x Int)) (> x 1)) 1 2)", "(+ 1 (val x))"] {
            assert!(!is_value(text), "{text}");
        }
        assert_eq!(entries("((as const (Array Int Int)) 1)").unwrap().1, "1");
        assert!(entries("(- 1)").is_none());
        let text = format!("{}, 1, {}]", hidden("(f 1)"), hidden("x"));
        assert_eq!(hide(&text), "(not shown), 1, (not shown)]");
    }

    #[test]
    fn long_lists_are_shortened() {
        let items: Vec<_> = (0..20).map(|i| i.to_string()).collect();
        let all = format!("[{}]", items.join(", "));
        assert_eq!(list(&items, 20, true), all);
        let short = list(&items, 20, false);
        assert!(short.ends_with("15, …, 19] with 20 items"), "{short}");
        assert!(list(&items, 30, true).ends_with("19, …] with 30 items"));
    }

    #[test]
    fn values_outside_of_a_type() {
        let src = "type R = {a: 1..2, b: P}\ntype U = X(n: 1..2) | Y\nconst N = 3\n\
                   actor P in {x for x in 1..100 if x != 2}\n";
        let ast = qedo_core::parse(src).model;
        let model = crate::model::Model::new(src, &ast).expect("a model");
        let mut cx = Cx::new(&model, BTreeMap::new());
        let range = || Ty::Range("1".into(), "3".into());
        let set = || Box::new(Ty::Set(Box::new(range())));
        let names = Ty::OneOf {
            names: true,
            items: vec!["2".into()],
        };
        let at = |name: &str| model.types.iter().position(|t| t.0 == name).unwrap();
        let pair = Ty::Tuple(vec![range(), Ty::Actor(0)]);
        for (ty, inside, outside) in [
            (&range(), "3", "4"),
            (&names, "2", "1"),
            (&Ty::Actor(0), "3", "2"),
            (&Ty::Actor(0), "100", "101"),
            (&Ty::Opt(Box::new(range())), "(some 1)", "(some 0)"),
            (&pair, "(tup2 1 3)", "(tup2 1 2)"),
            (&pair, "(tup2 3 1)", "(tup2 4 1)"),
            (&Ty::Record(at("R")), "(C_R 1 1)", "(C_R 3 1)"),
            (&Ty::Union(at("U")), "(C_X 2)", "(C_X 3)"),
        ] {
            assert_eq!(is_of(&mut cx, ty, inside), Some(true), "{inside}");
            assert_eq!(is_of(&mut cx, ty, outside), Some(false), "{outside}");
        }
        for (ty, text) in [
            (&Ty::Int, "9"),
            (&Ty::Bool, "true"),
            (&Ty::Opt(Box::new(range())), "(as none (Opt Int))"),
            (&Ty::Union(at("U")), "C_Y"),
            (&Ty::Opt(set()), "(some s)"),
            (&Ty::Tuple(vec![*set(), range()]), "(tup2 s 1)"),
        ] {
            assert_eq!(is_of(&mut cx, ty, text), Some(true), "{text}");
        }
        assert_eq!(
            is_of(&mut cx, &Ty::Range("1".into(), "c_N".into()), "9"),
            None
        );
        let items = "(store (store ((as const (Array Int Bool)) false) 9 true) 2 true)";
        assert_eq!(show_array(&mut cx, &set(), items).as_deref(), Some("{2}"));
        let less = items.replace("2 true", "2 false");
        assert_eq!(show_array(&mut cx, &set(), &less).as_deref(), Some("{}"));
        let one = "((as const (Array Int Bool)) false)";
        let (a, b) = (
            format!("(store (store {one} 1 true) 2 true)"),
            format!("(store (store (store {one} 2 true) 3 false) 1 true)"),
        );
        assert_eq!(plain(&a), plain(&b));
        assert_eq!(plain(&format!("(some {a})")), plain(&format!("(some {b})")));
        assert_eq!(plain("(as none (Opt Int))"), "(as none (Opt Int))");
        let sets = "((as const (Array (Array Int Bool) Bool)) false)";
        let sets = |held| format!("(store (store {sets} {a} true) {b} {held})");
        let of = Ty::Set(set());
        let shown = |cx: &mut Cx, text: &str| show_array(cx, &of, text).unwrap();
        assert_eq!(shown(&mut cx, &sets("true")), "{{1, 2}}");
        assert_eq!(shown(&mut cx, &sets("false")), "{}");
        let outside = sets("true").replace("3 false", "9 true");
        assert_eq!(shown(&mut cx, &outside), "{{1, 2}}");
        let map = "((as const (Array (Array Int Bool) Int)) 3)";
        let map = format!("(store (store (store {map} {a} 1) {one} 3) {b} 2)");
        let of_map = Ty::Map(set(), Box::new(range()));
        let shown_map = show_array(&mut cx, &of_map, &map);
        assert_eq!(shown_map.as_deref(), Some("{{1, 2}: 2, others: 3}"));
        let unknown = sets("true").replace(&a, "s");
        assert!(show_array(&mut cx, &of, &unknown).is_none());
        let outside = b.replace("3 false", "9 true");
        assert_eq!(is_of(&mut cx, &set(), &outside), Some(false));
        assert_eq!(is_of(&mut cx, &set(), &a), Some(true));
        let all_but = "(store ((as const (Array Int Bool)) true) 9 false)";
        assert_eq!(is_of(&mut cx, &set(), all_but), Some(true));
        assert_eq!(cx.fold("(f!X!n (C_X 2))"), "2");
        assert_eq!(cx.fold("(f!R!b (C_R 2 3))"), "3");
    }

    #[test]
    fn values_that_are_not_known() {
        let src = "type T = A(n: 0..1) | B\n";
        let ast = qedo_core::parse(src).model;
        let model = crate::model::Model::new(src, &ast).expect("a model");
        let mut cx = Cx::new(&model, BTreeMap::new());
        let int = || Shape::One(Ty::Int);
        let variants = vec![
            (Some("A".to_owned()), vec![("n".to_owned(), int())]),
            (Some("B".to_owned()), vec![]),
        ];
        let formula = "(select x 1)";
        let set = Shape::Set(vec!["1".into(), "2".into()]);
        for (shape, answers, text) in [
            (&int(), &["2"][..], "2"),
            (&int(), &[formula], "(not shown)"),
            (&set, &["false", "true"], "{2}"),
            (&set, &["false", formula], "(not shown)"),
            (&Shape::List(vec![int(), int()]), &["1", "2", "3"], "[2]"),
            (&Shape::List(vec![int()]), &[formula, "2"], "(not shown)"),
            (&Shape::Opt(Box::new(int())), &["true", "2"], "none"),
            (&Shape::Opt(Box::new(int())), &["false", "2"], "2"),
            (&Shape::Opt(Box::new(int())), &[formula, "2"], "(not shown)"),
            (
                &Shape::Variants(variants),
                &["true", "1", "false"],
                "A(n: 1)",
            ),
        ] {
            let mut answers = answers.iter();
            let shown = read(&mut cx, shape, &mut answers, true);
            assert_eq!(hide(&shown), text);
            assert!(answers.next().is_none());
        }
        let b = Shape::Variants(vec![(Some("B".into()), vec![])]);
        let shown = read(&mut cx, &b, &mut [formula].iter(), true);
        assert_eq!(hide(&shown), "(not shown)");
    }
}
