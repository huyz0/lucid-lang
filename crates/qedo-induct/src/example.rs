//! Examples: which values to ask the solver for, and how to read its answers.

use crate::data::{Choice, Example, Held, Part, Step, Value};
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
    /// Needs no answer.
    Known(Value),
    /// The label of a step of this actor.
    Position(usize),
    /// Whether each of these is a member.
    Set(Vec<Value>),
    /// The value for each of these keys.
    Map(Vec<(Value, Shape)>),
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

/// Terms to ask the solver for, with their sorts.
pub type Terms = Vec<(String, String)>;

/// A part of a state, with its copy.
type Place = (Part, Option<Value>, Shape);

/// What an example shows, with the terms it needs in order.
#[derive(Default)]
struct Outline {
    terms: Terms,
    /// The copy that takes the step.
    by: Option<Shape>,
    /// The name of each, and whether it is written in the model.
    choices: Vec<(String, bool, Shape)>,
    before: Vec<Place>,
    after: Vec<Place>,
}

/// The terms whose values make up the example of a question.
pub fn terms(proof: &Proof, q: &Question) -> Terms {
    outline(proof, q).terms
}

fn outline(proof: &Proof, q: &Question) -> Outline {
    let mut cx = Cx::new(proof.cx.m, proof.cx.fixed.clone());
    let mut out = Outline::default();
    let terms = &mut out.terms;
    if let Some(path) = &q.path {
        if let Some((a, me)) = &path.me {
            out.by = Some(shape(&mut cx, &Ty::Actor(*a), me, terms));
        }
        for p in &path.picks {
            let (ty, term) = match &p.shown {
                Some((ty, term)) => (ty, term),
                None => (&p.ty, &p.symbol),
            };
            let shape = shape(&mut cx, ty, term, terms);
            out.choices.push((p.name.clone(), p.written, shape));
        }
    }
    for slot in &proof.sys.slots {
        places(&mut cx, slot, &proof.now[&slot.key], terms, &mut out.before);
    }
    if let Some(path) = &q.path {
        for slot in &proof.sys.slots {
            places(&mut cx, slot, &path.state[&slot.key], terms, &mut out.after);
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
fn places(cx: &mut Cx, slot: &Slot, term: &str, terms: &mut Terms, out: &mut Vec<Place>) {
    // The name of a variable of an actor comes after that of the actor.
    let name = match slot.actor {
        Some(_) => slot.key.rsplit('.').next().unwrap_or_default(),
        None => &slot.key,
    };
    let part = match &slot.holds {
        Holds::Value(_) => Part::Variable(name.into()),
        Holds::Messages(_) => Part::Messages(slot.key.clone()),
        Holds::Crashed => Part::Crashed,
        Holds::Position(_) => Part::Position,
    };
    let mut one = |cx: &mut Cx, term: &str| match &slot.holds {
        Holds::Value(ty) | Holds::Messages(ty) => shape(cx, ty, term, terms),
        Holds::Crashed => shape(cx, &Ty::Bool, term, terms),
        Holds::Position(_) => {
            terms.push((term.into(), "Int".into()));
            Shape::Position(slot.actor.unwrap_or_default())
        }
    };
    let Some(a) = slot.actor else {
        out.push((part, None, one(cx, term)));
        return;
    };
    let copies = cx.copies(a);
    let Some(copies) = members(cx, copies) else {
        // Too many copies.
        let key = Some(Box::new(Value::Formula(String::new())));
        let copy = Value::Actor(cx.m.actors[a].name.into(), key);
        let value = Shape::Known(Value::Formula(String::new()));
        out.push((part, Some(copy), value));
        return;
    };
    for id in copies {
        let copy = value(cx, &Ty::Actor(a), &id);
        let shape = one(cx, &smt::select(term, &id));
        out.push((part.clone(), Some(copy), shape));
    }
}

fn shape(cx: &mut Cx, ty: &Ty, term: &str, terms: &mut Terms) -> Shape {
    match ty {
        Ty::Set(t) => {
            let items = cx.all(t);
            if let Some(items) = members(cx, items) {
                let member = |item: String| {
                    terms.push((smt::select(term, &item), "Bool".into()));
                    value(cx, t, &item)
                };
                return Shape::Set(items.into_iter().map(member).collect());
            }
        }
        Ty::Map(k, v) => {
            let keys = cx.all(k);
            if let Some(keys) = members(cx, keys) {
                let entry = |key: String| {
                    let held = shape(cx, v, &smt::select(term, &key), terms);
                    (value(cx, k, &key), held)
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

/// The value of a shape. `label` gives the label of a step of an actor.
fn read(
    cx: &mut Cx,
    label: &dyn Fn(usize, i64) -> Option<String>,
    shape: &Shape,
    answers: &mut std::slice::Iter<&str>,
) -> Value {
    let mut next = || answers.next().copied().unwrap_or_default();
    let formula = |text: &str| Value::Formula(text.into());
    match shape {
        Shape::Known(value) => value.clone(),
        Shape::One(ty) => match next() {
            text if is_value(text) => value(cx, ty, text),
            text => formula(text),
        },
        Shape::Position(actor) => {
            let text = next();
            let at = smt::number(text).map(|at| label(*actor, at));
            at.map_or_else(|| formula(text), |at| at.map_or(Value::None, Value::Name))
        }
        Shape::Set(items) => {
            let answers: Vec<_> = items.iter().map(|_| next()).collect();
            if !answers.iter().all(|a| is_value(a)) {
                return formula(&answers.join(" "));
            }
            let held = items
                .iter()
                .zip(answers)
                .filter(|(_, held)| *held == "true");
            Value::Set(held.map(|(item, _)| item.clone()).collect())
        }
        Shape::List(items) => {
            let len = next();
            let mut items: Vec<_> = items.iter().map(|i| read(cx, label, i, answers)).collect();
            match len.parse() {
                Ok(len) => {
                    items.truncate(len);
                    Value::List(items, len)
                }
                Err(_) => formula(len),
            }
        }
        Shape::Map(entries) => {
            let entry = |(key, s): &(Value, Shape)| (key.clone(), read(cx, label, s, answers));
            Value::Map(entries.iter().map(entry).collect(), None)
        }
        Shape::Opt(inner) => {
            let none = next();
            let inner = read(cx, label, inner, answers);
            match none {
                "true" => Value::None,
                "false" => inner,
                _ => formula(none),
            }
        }
        Shape::Tuple(parts) => {
            Value::Tuple(parts.iter().map(|p| read(cx, label, p, answers)).collect())
        }
        Shape::Variants(variants) => {
            let mut found = formula("");
            for (name, fields) in variants {
                let held = match name {
                    Some(_) => answers.next().copied().unwrap_or_default(),
                    None => "true",
                };
                let field = |(f, s): &(String, Shape)| (f.clone(), read(cx, label, s, answers));
                let fields = fields.iter().map(field).collect();
                match held {
                    "true" => found = Value::Fields(name.clone(), fields),
                    "false" => {}
                    _ => found = formula(held),
                }
            }
            found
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

/// What an array from the solver has at some positions, and at all others.
///
/// The solver writes one value in several ways when there is an array in it,
/// so positions are compared by their plain text.
fn entries(text: &str) -> Option<(BTreeMap<String, String>, String)> {
    let mut found = BTreeMap::new();
    // Whether `true` is stored somewhere.
    let mut again = false;
    let mut rest = text;
    loop {
        match smt::parts(rest).as_slice() {
            ["store", array, key, value] => {
                again |= *value == "true";
                // The outer one was written later.
                found.entry(plain(key)).or_insert_with(|| plain(value));
                rest = array;
            }
            [all, value] if all.starts_with("(as const ") => {
                let all = plain(value);
                // Z3 4.8.12 writes "`b` and not `a`" as true, except at `a`, and
                // true at `b`. The rest is false then, but nothing tells this
                // from a real `true` that a step has stored again.
                if all == "true" && again {
                    return None;
                }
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
fn position(cx: &mut Cx, ty: &Ty, text: &str) -> Option<Value> {
    Some(value(cx, ty, text)).filter(|value| !value.has_formula())
}

/// A set, map or list from the solver, if it lists what is in it.
fn array(cx: &mut Cx, ty: &Ty, text: &str) -> Option<Value> {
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
            Value::Set(known)
        }
        Ty::Map(k, v) => {
            let (found, all) = entries(text)?;
            let mut known = vec![];
            for (key, held) in found {
                if is_of(cx, k, &key)? {
                    known.push((position(cx, k, &key)?, value(cx, v, &held)));
                }
            }
            // Outside of its type, it is for keys that do not exist.
            let others = is_of(cx, v, &all)?.then(|| Box::new(value(cx, v, &all)));
            Value::Map(known, others)
        }
        Ty::List(t, _) => {
            let parts = smt::parts(text);
            let [_, len, items] = parts.as_slice() else {
                return None;
            };
            let len: usize = len.parse().ok()?;
            let (found, all) = entries(items)?;
            let item = |i: usize| value(cx, t, found.get(&i.to_string()).unwrap_or(&all));
            Value::List((0..len.min(SMALL)).map(item).collect(), len)
        }
        _ => return None,
    })
}

/// A value from the solver.
fn value(cx: &mut Cx, ty: &Ty, text: &str) -> Value {
    let parts = smt::parts(text);
    match ty {
        Ty::Set(_) | Ty::Map(..) | Ty::List(..) => {
            array(cx, ty, text).unwrap_or_else(|| Value::Formula(text.into()))
        }
        Ty::OneOf { names: true, .. } => Value::Name(cx.m.show_sym(text)),
        Ty::Actor(a) => {
            let actor = &cx.m.actors[*a];
            let key = match (actor.copies, cx.copies(*a)) {
                (Multiplicity::Single, _) => None,
                (_, Ok(set)) => Some(value(cx, &set.elem, text)),
                _ => Some(plain_value(text)),
            };
            Value::Actor(actor.name.into(), key.map(Box::new))
        }
        Ty::Opt(t) => match parts.as_slice() {
            ["some", inner] => value(cx, t, inner),
            _ => Value::None,
        },
        Ty::Tuple(ts) => {
            let parts = ts.iter().zip(parts.iter().skip(1));
            Value::Tuple(parts.map(|(t, p)| value(cx, t, p)).collect())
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
            let fields = names.iter().zip(types).zip(parts.iter().skip(1));
            let fields = fields.map(|((f, t), p)| (f.name.name.clone(), value(cx, &t, p)));
            Value::Fields(variant.map(|_| name.into()), fields.collect())
        }
        _ => plain_value(text),
    }
}

fn plain_value(text: &str) -> Value {
    match text {
        "true" => Value::Bool(true),
        "false" => Value::Bool(false),
        _ => {
            let digits = match smt::parts(text)[..] {
                ["-", digits] => format!("-{digits}"),
                _ => text.into(),
            };
            let number = digits.parse().ok().map(Value::Int);
            number.unwrap_or_else(|| Value::Formula(text.into()))
        }
    }
}

/// The example that the values from the solver make up.
pub fn read_example(proof: &Proof, q: &Question, values: &str) -> Example {
    let outline = outline(proof, q);
    let pairs = smt::parts(values);
    let answer = |((term, _), pair): (&(String, String), &&str)| match proof.has_total(term) {
        true => format!("(val {term})"),
        false => smt::parts(pair).get(1).copied().unwrap_or_default().into(),
    };
    let answers: Vec<String> = outline.terms.iter().zip(&pairs).map(answer).collect();
    let answers: Vec<&str> = answers.iter().map(String::as_str).collect();
    let mut answers = answers.iter();
    let mut cx = Cx::new(proof.cx.m, proof.cx.fixed.clone());
    let label = |actor, at| proof.sys.label(actor, at);
    // In the order of the terms.
    let mut read = |shape: &Shape| read(&mut cx, &label, shape, &mut answers);
    let by = outline.by.as_ref().map(&mut read);
    let choices = outline.choices.iter();
    let choices = choices.map(|(name, written, shape)| Choice {
        name: name.clone(),
        value: read(shape),
        written: *written,
    });
    let choices = choices.collect();
    let mut state = |places: &[Place]| {
        let held = |(part, copy, shape): &Place| Held {
            part: part.clone(),
            copy: copy.clone(),
            value: read(shape),
        };
        places.iter().map(held).collect::<Vec<_>>()
    };
    let (before, after) = (state(&outline.before), state(&outline.after));
    let step = q.path.as_ref().map(|path| Step {
        // The name of a step of an actor starts with the name of the actor.
        name: match &path.me {
            Some((a, _)) => path.name[proof.cx.m.actors[*a].name.len() + 1..].into(),
            None => path.name.clone(),
        },
        by,
        choices,
        after,
    });
    Example {
        sizes: proof.cx.fixed.clone(),
        before,
        step,
        error: q.error.clone(),
    }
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
    }

    #[test]
    fn values_outside_of_a_type() {
        let src = "type R = {a: 1..2, b: P}\ntype U = X(n: 1..2) | Y\nconst N = 3\n\
                   actor P in {x for x in 1..100 if x != 2}\nactor Alone\n";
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
        assert_eq!(value(&mut cx, &Ty::Actor(0), "3").to_string(), "P[3]");
        assert_eq!(value(&mut cx, &Ty::Actor(1), "1").to_string(), "Alone");
        let items = "(store (store ((as const (Array Int Bool)) false) 9 true) 2 true)";
        assert_eq!(array(&mut cx, &set(), items).unwrap().to_string(), "{2}");
        let less = items.replace("2 true", "2 false");
        assert_eq!(array(&mut cx, &set(), &less).unwrap().to_string(), "{}");
        let one = "((as const (Array Int Bool)) false)";
        let (a, b) = (
            format!("(store (store {one} 1 true) 2 true)"),
            format!("(store (store (store {one} 2 true) 3 false) 1 true)"),
        );
        assert_eq!(plain(&a), plain(&b));
        assert_eq!(plain(&format!("(some {a})")), plain(&format!("(some {b})")));
        assert_eq!(plain("(as none (Opt Int))"), "(as none (Opt Int))");
        // The solver writes this for a map with a `true` only at 2, or everywhere
        // but at 1.
        let flags = Ty::Map(Box::new(range()), Box::new(Ty::Bool));
        let but_one = format!("(store {} 1 false)", one.replace("false", "true"));
        let shown = array(&mut cx, &flags, &but_one).unwrap().to_string();
        assert_eq!(shown, "{1: false, others: true}");
        let unclear = format!("(store {but_one} 2 true)");
        assert!(array(&mut cx, &flags, &unclear).is_none());
        let later = format!("(store {unclear} 2 false)");
        assert!(array(&mut cx, &flags, &later).is_none());
        let inside = format!("(store ((as const (Array Int (Array Int Bool))) {one}) 1 {unclear})");
        let lists = Ty::Map(Box::new(range()), Box::new(flags));
        let shown = array(&mut cx, &lists, &inside).unwrap().to_string();
        assert_eq!(shown, "{1: (not shown), others: {others: false}}");
        let sets = "((as const (Array (Array Int Bool) Bool)) false)";
        let sets = |held| format!("(store (store {sets} {a} true) {b} {held})");
        let of = Ty::Set(set());
        let shown = |cx: &mut Cx, text: &str| array(cx, &of, text).unwrap().to_string();
        assert_eq!(shown(&mut cx, &sets("true")), "{{1, 2}}");
        assert_eq!(shown(&mut cx, &sets("false")), "{}");
        let outside = sets("true").replace("3 false", "9 true");
        assert_eq!(shown(&mut cx, &outside), "{{1, 2}}");
        let map = "((as const (Array (Array Int Bool) Int)) 3)";
        let map = format!("(store (store (store {map} {a} 1) {one} 3) {b} 2)");
        let of_map = Ty::Map(set(), Box::new(range()));
        let shown_map = array(&mut cx, &of_map, &map).unwrap().to_string();
        assert_eq!(shown_map, "{{1, 2}: 2, others: 3}");
        let unknown = sets("true").replace(&a, "s");
        assert!(array(&mut cx, &of, &unknown).is_none());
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
        let label = |_, at| (at == 1).then(|| "L".to_owned());
        let variants = vec![
            (Some("A".to_owned()), vec![("n".to_owned(), int())]),
            (Some("B".to_owned()), vec![]),
        ];
        let formula = "(select x 1)";
        let set = Shape::Set(vec![Value::Int(1), Value::Int(2)]);
        for (shape, answers, text) in [
            (&int(), &["2"][..], "2"),
            (&int(), &[formula], "(not shown)"),
            (
                &Shape::One(Ty::Opt(Box::new(Ty::Int))),
                &[formula],
                "(not shown)",
            ),
            (&Shape::Position(0), &["1"], "L"),
            (&Shape::Position(0), &["2"], "none"),
            (&Shape::Position(0), &[formula], "(not shown)"),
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
            let shown = read(&mut cx, &label, shape, &mut answers);
            assert_eq!(shown.to_string(), text);
            assert!(answers.next().is_none());
        }
        let b = Shape::Variants(vec![(Some("B".into()), vec![])]);
        let shown = read(&mut cx, &label, &b, &mut [formula].iter());
        assert_eq!(shown.to_string(), "(not shown)");
    }
}
