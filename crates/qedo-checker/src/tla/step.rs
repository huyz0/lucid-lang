//! Steps, written as TLA+ actions.
//!
//! A step is a small program, and an action is one formula about the state
//! before and after, so each program is run on symbols: every path through
//! it ends in what each variable becomes. Both sides of an `if` are brought
//! together again (`IF … THEN … ELSE …` in each value) unless one of them
//! waits for a choice; then the rest of the step is written once per side.

use super::enabled::Kind;
use super::expr::{element_text, quoted, Cx, AND, COMPARE, IMPLIES, NOT, OPEN, OPERATOR, TIGHT, X};
use super::{Changes, Helper, Src, Unit, View, Why, Writer, R};
use crate::ir::*;
use crate::ty::Ty;
use crate::value::Value;
use qedo_core::ast::AssignOp;
use qedo_core::Span;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::rc::Rc;

/// Longer values are named, so that they are written once.
const LONG: usize = 100;
/// The most elements a loop inside one step may go through.
const LOOP: usize = 32;
/// How many instructions one step may take, over all ways to go.
pub(super) const FUEL: usize = 20_000;
/// How often TLC may compute one value again.
const COSTLY: usize = 64;
/// Operators that TLC computes from arguments that it needs once.
const QUICK: [&str; 10] = [
    "Append",
    "Assert",
    "BagCardinality",
    "BagToSet",
    "Cardinality",
    "Head",
    "Len",
    "SetToBag",
    "SubSeq",
    "Tail",
];
const NO_VARIABLE: &str = "the actor has no such variable";
const WATCHES: &str = "a monitor may only change its own variables";

/// One line of an action; those after a `Let` or a `Some` are inside it.
#[derive(Clone, Debug)]
pub(super) enum Item {
    Is(String),
    Let(String, String),
    /// A `Let` that makes sense only on this condition.
    Maybe(String, String, String),
    /// The rest happens only if this is so. Otherwise the step leads nowhere.
    Unless(String),
    Some(String, String),
    If(String, Vec<Item>, Vec<Item>),
}

/// Writes `items` as a list of conditions, starting at column `at` of the
/// current line.
pub(super) fn print(items: &[Item], at: usize, out: &mut String) {
    lines(&once(items, &mut HashMap::new()), at, out);
}

/// What it takes TLC to compute a value that `LET` names, at each use.
#[derive(Clone, Copy, Default)]
struct Work {
    /// How many named values go into it, each counted at each use.
    values: usize,
    /// Whether one of them, or the value itself, is heavy.
    heavy: bool,
}

/// TLC computes what `LET` names again at each use, which doubles the work
/// with every value that builds on the one before. Those that would take
/// long are chosen from a set of one instead: that computes them once.
fn once(items: &[Item], works: &mut HashMap<String, Work>) -> Vec<Item> {
    let mut out = vec![];
    for item in items {
        out.push(match item {
            Item::Let(name, value) | Item::Maybe(name, value, _) => {
                let mut values: usize = 1;
                let mut inside = false;
                for word in value.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
                    if let Some(work) = works.get(word) {
                        values = values.saturating_add(work.values);
                        inside |= work.heavy;
                    }
                }
                let heavy = heavy(value);
                if values <= COSTLY && !(heavy && inside) {
                    let heavy = heavy || inside;
                    works.insert(name.clone(), Work { values, heavy });
                    item.clone()
                } else {
                    let value = match item {
                        Item::Maybe(_, _, when) => format!("IF {when} THEN {value} ELSE none"),
                        _ => value.clone(),
                    };
                    works.insert(name.clone(), Work::default());
                    Item::Some(name.clone(), format!("{{{}}}", element_text(&value)))
                }
            }
            Item::Some(name, _) => {
                works.insert(name.clone(), Work::default());
                item.clone()
            }
            Item::If(c, a, b) => {
                let a = once(a, &mut works.clone());
                Item::If(c.clone(), a, once(b, &mut works.clone()))
            }
            Item::Is(_) | Item::Unless(_) => item.clone(),
        });
    }
    out
}

fn lines(items: &[Item], at: usize, out: &mut String) {
    let pad = " ".repeat(at);
    if items.is_empty() {
        out.push_str("TRUE\n");
    }
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(&pad);
        }
        let rest = &items[i + 1..];
        match item {
            Item::Is(s) => *out += &format!("/\\ {s}\n"),
            Item::Let(..) | Item::Maybe(..) => {
                out.push_str("/\\ LET ");
                let mut n = 0;
                while let Some(Item::Let(name, value) | Item::Maybe(name, value, _)) =
                    items.get(i + n)
                {
                    if n > 0 {
                        *out += &format!("{pad}       ");
                    }
                    *out += &format!("{name} == {value}\n");
                    n += 1;
                }
                *out += &format!("{pad}   IN  ");
                return lines(&items[i + n..], at + 7, out);
            }
            Item::Unless(c) => {
                *out += &format!("/\\ IF {c}\n{pad}   THEN ");
                lines(rest, at + 8, out);
                *out += &format!("{pad}   ELSE UNCHANGED vars\n");
                return;
            }
            Item::Some(name, set) => {
                *out += &format!("/\\ \\E {name} \\in {set}:\n{pad}     ");
                return lines(rest, at + 5, out);
            }
            Item::If(c, a, b) => {
                *out += &format!("/\\ IF {c}\n{pad}   THEN ");
                lines(a, at + 8, out);
                *out += &format!("{pad}   ELSE ");
                lines(b, at + 8, out);
            }
        }
    }
}

/// What a variable has become: its value before, with some places replaced.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Val {
    base: (String, u8),
    places: Vec<(Vec<String>, (String, u8))>,
    /// Those that may not exist.
    unsure: BTreeSet<Vec<String>>,
}

fn tight((s, level): &(String, u8)) -> String {
    X::new(s.as_str(), *level, Ty::Bool).atom()
}

/// Whether an expression mentions `name`, outside of quotes. A name that is
/// bound inside may not be bound again around it, and a free one must not be
/// caught.
pub(super) fn mentions(s: &str, name: &str) -> bool {
    if !s.contains(name) {
        return false;
    }
    let mut parts = s.split('"').step_by(2);
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    parts.any(|p| p.split(|c| !word(c)).any(|w| w == name))
}

/// Whether an expression binds names. If so, it gets a name of its own where
/// other names are bound before it is used.
fn binds(s: &str) -> bool {
    let words = ["\\A", "\\E", "LET ", "LAMBDA ", "CHOOSE "];
    let in_word = |c: char| c.is_ascii_alphanumeric() || "_<>, ".contains(c);
    words.iter().any(|w| s.contains(w))
        || (s.match_indices(" \\in ")).any(|(i, _)| {
            let before = s[..i].trim_end_matches(in_word);
            before.ends_with(['{', '[', ':'])
        })
}

/// Whether TLC may need a name in this expression again and again: for each
/// element of a collection, or in a definition.
fn heavy(s: &str) -> bool {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    binds(s)
        || s.match_indices('(').any(|(i, _)| {
            let start = s[..i].trim_end_matches(word).len();
            start < i && !QUICK.contains(&&s[start..i])
        })
}

/// Whether TLC tries the parts of this condition one by one when it stands as
/// a line of an action, even those that make no sense after the others.
fn falls_apart(s: &str, splits: &[String]) -> bool {
    let choice = |s: &str| ["\\/", "\\E"].iter().any(|c| s.contains(c));
    choice(s) || splits.iter().any(|n| mentions(s, n))
}

/// `s` from the first `=>` that is not in brackets.
fn after_arrow(s: &str) -> &str {
    let mut depth = 0;
    for (i, c) in s.char_indices() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            '=' if s[i..].starts_with("=>") && depth == 0 => return &s[i..],
            _ => {}
        }
    }
    s
}

/// Whether two steps of a path (`[1]`, `.f`) certainly differ.
fn differ(a: &str, b: &str) -> bool {
    let fixed = |s: &str| {
        let key = s.trim_start_matches('[').trim_end_matches(']');
        s.starts_with('.') || key.starts_with('"') || key.parse::<i64>().is_ok()
    };
    a != b && fixed(a) && fixed(b)
}

impl Val {
    pub fn new(name: &str) -> Val {
        Val {
            base: (name.to_string(), TIGHT),
            places: vec![],
            unsure: BTreeSet::new(),
        }
    }

    fn full(&self) -> (String, u8) {
        if self.places.is_empty() {
            return self.base.clone();
        }
        let places = self.places.iter();
        let places = places.map(|(p, v)| format!("!{} = {}", p.concat(), v.0));
        let places: Vec<String> = places.collect();
        let s = format!("[{} EXCEPT {}]", tight(&self.base), places.join(", "));
        (s, TIGHT)
    }

    /// Whether some part of the text mentions `name`.
    pub fn mentions(&self, name: &str) -> bool {
        let mut places = self.places.iter();
        mentions(&self.base.0, name)
            || places.any(|(p, v)| mentions(&v.0, name) || p.iter().any(|p| mentions(p, name)))
    }

    /// The value at `path`.
    pub fn at(&self, path: &[String]) -> X {
        let x = |(s, level): (String, u8)| X::new(s, level, Ty::Bool);
        if path.is_empty() {
            return x(self.full());
        }
        for (p, v) in self.places.iter().rev() {
            if p == path {
                return x(v.clone());
            }
            if path.starts_with(p) {
                return X::tight(tight(v) + &path[p.len()..].concat(), Ty::Bool);
            }
            if !p.iter().zip(path).any(|(a, b)| differ(a, b)) {
                return X::tight(self.full().0 + &path.concat(), Ty::Bool);
            }
        }
        X::tight(tight(&self.base) + &path.concat(), Ty::Bool)
    }

    /// All that is written in it.
    fn texts(&self) -> impl Iterator<Item = &String> {
        let places = self.places.iter();
        let places = places.flat_map(|(at, v)| at.iter().chain([&v.0]));
        places.chain([&self.base.0])
    }

    fn set(&mut self, path: Vec<String>, v: (String, u8)) {
        if path.is_empty() {
            *self = Val {
                base: v,
                places: vec![],
                unsure: BTreeSet::new(),
            };
            return;
        }
        if self.places.last().is_some_and(|(p, _)| *p == path) {
            self.places.pop();
        }
        self.places.push((path, v));
    }

    /// Whether the place `path` exists, and means something where only the
    /// names `bound` do.
    fn sure(&self, path: &[String], bound: &[String]) -> bool {
        let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
        !self.unsure.contains(path)
            && path.iter().filter(|p| p.starts_with('[')).all(|p| {
                let key: String = p[1..p.len() - 1].split('"').step_by(2).collect();
                let mut words = key.split(|c| !word(c)).filter(|w| !w.is_empty());
                key.chars().all(|c| word(c) || "<>, -".contains(c))
                    && words.all(|w| {
                        let plain = ["TRUE", "FALSE", "none"].contains(&w);
                        plain || w.parse::<u64>().is_ok() || bound.iter().any(|b| b == w)
                    })
            })
    }

    /// `a` when `c` holds, `b` otherwise. Only the names `bound` make sense
    /// in both cases.
    fn either(c: &str, a: &Val, b: &Val, bound: &[String]) -> Val {
        let pick = |x: (String, u8), y: (String, u8)| match x == y {
            true => x,
            false => (format!("IF {c} THEN {} ELSE {}", x.0, y.0), OPEN),
        };
        let whole = || Val {
            base: pick(a.full(), b.full()),
            places: vec![],
            unsure: BTreeSet::new(),
        };
        if a.base != b.base {
            return whole();
        }
        let same = a.places.iter().zip(&b.places);
        let same = same.take_while(|(x, y)| x == y).count();
        let (x, y) = (&a.places[same..], &b.places[same..]);
        let mut out = Val {
            base: a.base.clone(),
            places: a.places[..same].to_vec(),
            unsure: a.unsure.union(&b.unsure).cloned().collect(),
        };
        if x.iter().map(|p| &p.0).eq(y.iter().map(|p| &p.0)) {
            for ((p, v), (_, w)) in x.iter().zip(y) {
                out.places.push((p.clone(), pick(v.clone(), w.clone())));
            }
            return out;
        }
        if !(x.iter().all(|(p, _)| a.sure(p, bound)) && y.iter().all(|(p, _)| b.sure(p, bound))) {
            return whole();
        }
        for (p, v) in x {
            let now = out.at(p);
            out.set(p.clone(), pick(v.clone(), (now.s, now.level)));
        }
        for (p, v) in y {
            let now = out.at(p);
            out.set(p.clone(), pick((now.s, now.level), v.clone()));
        }
        out
    }
}

/// The elements a loop has left, in order; some only count on a condition.
#[derive(Clone, Debug)]
struct Loop {
    items: VecDeque<(Option<String>, X)>,
    /// The same as a sequence, for a process that stops in the middle.
    seq: Rest,
}

#[derive(Clone, Debug)]
enum Rest {
    /// The items of this set.
    In(String),
    /// The end of this list, whose length is given.
    Of(String, usize),
    /// All of them.
    All,
}

/// An event of the step, as a record.
#[derive(Clone, Debug)]
struct Did {
    kind: &'static str,
    text: String,
}

/// A value that may not fit where it was put.
#[derive(Clone, Debug)]
pub(super) struct Doubt {
    id: usize,
    var: usize,
    /// Only when this holds.
    when: Vec<X>,
    value: String,
    ty: Ty,
    name: String,
    span: Span,
}

impl Doubt {
    /// Whether what is written about it mentions `name`.
    pub fn mentions(&self, name: &str) -> bool {
        mentions(&self.value, name) || self.when.iter().any(|w| mentions(&w.s, name))
    }
}

/// A way through a step so far.
#[derive(Clone)]
pub(super) struct Path {
    cx: Cx,
    loops: BTreeMap<Local, Loop>,
    did: Vec<Did>,
    /// Where the step started, and each `loop:` that it went back to since.
    heads: Vec<usize>,
    /// The state after certainly differs from the state before.
    moved: bool,
    /// The process goes on to another place.
    left: bool,
    /// In a handler of a monitor, which changes nothing of the model.
    watching: bool,
    /// Variables that certainly differ, unless they are set again.
    counted: BTreeSet<usize>,
    sent: BTreeSet<usize>,
    received: BTreeSet<usize>,
}

impl Path {
    /// Notes a jump back to a `loop:`. The compiler makes sure that each pass
    /// ends a step, so the step never gets there twice: that way would need a
    /// value that no case of a `match` takes, for example.
    fn goes_to(&mut self, prog: &Program, to: usize, from: usize) -> bool {
        // The next round of a `for`.
        if to > from || matches!(prog.code[to].i, I::ForNext { .. }) {
            return true;
        }
        let new = !self.heads.contains(&to);
        self.heads.push(to);
        new
    }

    /// Whether `s` gets a name. Written out, values that build on each other
    /// would grow, and TLC would do heavy work in each of them again: those of
    /// the rounds of a loop, and those with the work of an earlier value.
    fn grows(&self, s: &str) -> bool {
        let again = |v: &Val| v.texts().any(|t| heavy(t) && s.contains(t));
        let again = || !self.loops.is_empty() || self.cx.view.changes.values().any(again);
        s.len() > LONG || heavy(s) && again()
    }
}

/// What an instruction adds to the action.
#[derive(Default)]
struct Sink {
    lets: Vec<Item>,
    conds: Vec<Cond>,
}

/// A condition on the way through a step, and what happens if it is false.
struct Cond {
    x: X,
    or: Or,
}

#[derive(Clone, Copy, PartialEq)]
enum Or {
    /// An error: the condition is an `Assert`.
    Fail,
    /// The step is not possible.
    Wait,
    /// The step leaves the range of `int`. Qedo does not follow it, but the
    /// state it starts from is no deadlock.
    Leave,
}

impl Sink {
    fn cond(&mut self, or: Or, s: String, level: u8) {
        let x = X::new(s, level, Ty::Bool);
        self.conds.push(Cond { x, or });
    }

    /// Names a value. It may make no sense where the step has ended before.
    fn name(&mut self, name: String, value: String) {
        self.push(vec![], name, value);
    }

    /// Names a value that makes sense only if all of `when` holds, too.
    fn push(&mut self, when: Vec<String>, name: String, value: String) {
        let ends = self.conds.iter().filter(|c| c.or != Or::Fail);
        let mut all: Vec<String> = ends.map(|c| c.x.at(NOT)).collect();
        all.extend(when);
        self.lets.push(match all.is_empty() {
            true => Item::Let(name, value),
            false => Item::Maybe(name, value, all.join(" /\\ ")),
        });
    }
}

/// A step is written as a condition: whether it is possible, whatever it
/// changes, or whether a message of it passes the test `Fits`. A search may
/// stop at a bound for `int` or at a monitor, but the step stays possible.
#[derive(Clone)]
pub(super) struct Asks {
    pub kind: Kind,
    /// The variables in the state that the question is about, unless it is
    /// the current one.
    pub state: Changes,
}

/// The program being run.
#[derive(Clone, Copy)]
struct Code<'a> {
    prog: &'a Program,
    /// The actor whose process this is, with the step being taken.
    process: Option<(u32, usize)>,
    monitor: bool,
}

/// A variable, and the copy whose it is.
type Start = (usize, Option<String>);

type Next<'k> = &'k mut dyn FnMut(&mut Writer, Path) -> R<Vec<Item>>;

impl<'m> Writer<'m> {
    /// Whether TLC evaluates `x` as one condition in an action.
    pub fn whole(&self, x: &X) -> bool {
        !falls_apart(&x.s, &self.splits)
    }

    /// `x` as a line of an action. TLC tries both sides of `\/` there, and
    /// the second may make sense only when the first is false.
    pub fn guard(&self, x: &X) -> Item {
        // The left side of `=>` stays whole.
        let part = if x.level == IMPLIES {
            after_arrow(&x.s)
        } else {
            &x.s
        };
        Item::Is(match falls_apart(part, &self.splits) {
            true => format!("({}) = TRUE", x.s),
            false => x.at(AND),
        })
    }

    /// What becomes of a step where `c` does not hold, though it has to: an
    /// error, or no step for a rule that asks what is possible.
    fn must(&self, c: &X, msg: &str) -> (Or, X) {
        match self.asks {
            None => {
                let s = format!("Assert({}, {})", c.s, quoted(msg));
                (Or::Fail, X::tight(s, Ty::Bool))
            }
            Some(_) => (Or::Wait, c.clone()),
        }
    }

    fn insist(&self, sink: &mut Sink, c: &X, msg: &str) {
        let (or, c) = self.must(c, msg);
        sink.cond(or, c.s, c.level);
    }

    /// Computes `x`, which stands for `e`, in a step that is only asked about.
    /// Nothing there stores it, and a step whose values go wrong does not
    /// count: without this, TLC would not even notice.
    fn compute(&mut self, (path, sink): (&mut Path, &mut Sink), e: &E, x: &X) -> R<()> {
        if self.asks.is_some() && !self.certain(e, &path.cx)? {
            self.compute_parts((path, sink), e)?;
            self.force(path, sink, x);
        }
        Ok(())
    }

    /// Computes the parts of `e` that TLC may pass over although it computes
    /// `e`: what a definition is called with, and collections, of which it
    /// only looks at what it needs. This leaves out what stands in a definition
    /// and, as Qedo may not need it either, in a branch or behind `for`.
    fn compute_parts(&mut self, (path, sink): (&mut Path, &mut Sink), e: &E) -> R<()> {
        use qedo_core::ast::BinaryOp::*;
        if self.asks.is_none() {
            return Ok(());
        }
        let (all, parts): (bool, Vec<&E>) = match &e.k {
            K::Call(_, args) | K::Builtin(_, args) => (true, args.iter().collect()),
            K::Fold { first, domain, .. } => (true, vec![first, domain]),
            K::Comprehension { domain, .. } | K::Quant { domain, .. } => (true, vec![domain]),
            K::Binary(And | Or | Implies, a, _) | K::Cond(a, ..) => (false, vec![a]),
            K::Binary(_, a, b) | K::Index(a, b) => (false, vec![a, b]),
            K::Neg(a) | K::Not(a) | K::Field(a, _) | K::ActorIndex(_, a) => (false, vec![a]),
            K::IsAt(a, _) | K::IsDone(a) | K::Expired(a) => (false, vec![a]),
            K::Tuple(xs) | K::List(xs) | K::Set(xs) => (false, xs.iter().collect()),
            K::Variant(_, fs) => (false, fs.iter().map(|f| &f.0).collect()),
            K::Record(fs) => (false, fs.iter().map(|f| &f.1).collect()),
            K::MapLit(kvs) => (false, kvs.iter().flat_map(|(k, v)| [k, v]).collect()),
            _ => return Ok(()),
        };
        for part in parts {
            if self.certain(part, &path.cx)? {
                continue;
            }
            let x = self.expr(part, &mut path.cx.clone(), None)?;
            let ty = super::types::plain(self.m, &x.ty);
            let many = |t: &Ty| matches!(t, Ty::Set(_) | Ty::Map(..) | Ty::List(..));
            match all || ty.is_some_and(|t| many(super::types::present(&t))) {
                true => self.compute((path, sink), part, &x)?,
                false => self.compute_parts((path, sink), part)?,
            }
        }
        Ok(())
    }

    fn force(&mut self, path: &mut Path, sink: &mut Sink, x: &X) {
        if self.asks.is_none() {
            return;
        }
        let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let s = match x.s.chars().all(word) {
            true => format!("{0} = {0}", x.s),
            false => {
                let now = self.named(&mut path.cx, "now");
                format!("LET {now} == {} IN {now} = {now}", x.s)
            }
        };
        // Like an `Assert`, it is true or an error.
        sink.cond(Or::Fail, s, OPEN);
    }

    /// `none` is a value for TLC, but not one that a step can go through or
    /// decide by.
    fn needs(&self, sink: &mut Sink, x: &X) {
        if self.asks.is_some() && matches!(x.ty, Ty::Optional(_)) {
            let there = X::new(format!("{} # none", x.at(OPERATOR)), COMPARE, Ty::Bool);
            self.insist(sink, &there, "");
        }
    }

    /// Whether `e` has a value in every state. What is not known here has
    /// none, as far as this goes.
    fn certain(&mut self, e: &E, cx: &Cx) -> R<bool> {
        use qedo_core::ast::BinaryOp::*;
        // Only for expressions that are certain themselves.
        let ty = |w: &mut Self, e: &E| -> R<Option<Ty>> {
            let x = w.expr(e, &mut cx.clone(), None)?;
            Ok(super::types::plain(w.m, &x.ty))
        };
        let number = |t: &Ty| super::types::numbers(t).is_some();
        let truth = |t: &Ty| *t == Ty::Bool;
        let parts: Vec<&E> = match &e.k {
            // What a name stands for has been computed before.
            K::Lit(_) | K::Global(_) | K::Own { .. } | K::Local(_) | K::Me => vec![],
            K::Tuple(xs) | K::List(xs) | K::Set(xs) => xs.iter().collect(),
            K::Variant(_, fs) => fs.iter().map(|f| &f.0).collect(),
            K::Record(fs) => fs.iter().map(|f| &f.1).collect(),
            K::Neg(a) | K::Not(a) | K::Field(a, _) | K::ActorIndex(_, a) => vec![a],
            K::Binary(_, a, b) | K::Index(a, b) => vec![a, b],
            K::Cond(a, b, c) => vec![a, b, c],
            _ => return Ok(false),
        };
        for part in parts {
            if !self.certain(part, cx)? {
                return Ok(false);
            }
        }
        let mut is = |e: &E, test: &dyn Fn(&Ty) -> bool| -> R<bool> {
            Ok(ty(self, e)?.is_some_and(|t| test(&t)))
        };
        Ok(match &e.k {
            K::Neg(a) => is(a, &number)?,
            K::Not(a) | K::Cond(a, ..) => is(a, &truth)?,
            K::Binary(Eq | Ne, ..) => true,
            K::Binary(And | Or | Implies, a, b) => is(a, &truth)? && is(b, &truth)?,
            K::Binary(Add | Sub | Mul | Range | Lt | Le | Gt | Ge, a, b) => {
                is(a, &number)? && is(b, &number)?
            }
            K::Binary(..) => false,
            K::Field(a, _) => is(a, &|t| matches!(t, Ty::Record(_) | Ty::Actor { .. }))?,
            K::Index(a, i) => match (ty(self, a)?, ty(self, i)?) {
                (Some(Ty::Map(k, _)), Some(i)) => !self.may_misfit(&i, &k),
                _ => false,
            },
            // Checked where it is written.
            K::Variant(..) | K::Record(_) | K::ActorIndex(..) => {
                let x = self.expr(e, &mut cx.clone(), None)?;
                !x.s.contains("Assert(")
            }
            _ => true,
        })
    }

    fn pour(&self, sink: Sink, out: &mut Vec<Item>) {
        out.extend(sink.lets);
        out.extend(sink.conds.iter().map(|c| match c.or {
            Or::Leave => Item::Unless(c.x.s.clone()),
            _ => self.guard(&c.x),
        }));
    }

    pub fn spend(&mut self, span: Span) -> R<()> {
        self.spend_all(1, span)
    }

    fn spend_all(&mut self, n: usize, span: Span) -> R<()> {
        self.fuel = self.fuel.checked_sub(n).ok_or_else(|| too_long(span))?;
        Ok(())
    }

    fn change(&self, path: &mut Path, var: usize) -> Val {
        let known = path.cx.view.changes.get(&var).cloned();
        known.unwrap_or_else(|| Val::new(&self.vars[var].name))
    }

    /// A name for a value of the step. No other part of the step may use it:
    /// what paths beside each other do is written in the scope of the names of
    /// all of them.
    fn named(&mut self, cx: &mut Cx, base: &str) -> String {
        let base = super::identifier(base);
        let mut name = base.clone();
        let mut k = self.step_names.get(&base).copied().unwrap_or(1);
        let used = |w: &Self, n: &str| w.step_names.contains_key(n) || w.taken.contains(n);
        while used(self, &name) {
            name = format!("{base}_{k}");
            k += 1;
        }
        self.step_names.insert(base, k);
        // What is bound around it is one of these names, too.
        let bound = self.binder(cx, &name);
        debug_assert_eq!(bound, name);
        bound
    }

    /// Names the next part of the place `at`, which is about to change.
    fn place(&mut self, path: &mut Path, sink: &mut Sink, at: &[String], value: String) -> String {
        path.cx.pending = at.to_vec();
        let name = self.named(&mut path.cx, "at");
        path.cx.pending.clear();
        sink.name(name.clone(), value);
        name
    }

    /// Replaces the place `at` of variable `var`.
    fn put(&mut self, path: &mut Path, sink: &mut Sink, var: usize, at: Vec<String>, x: &X) {
        let mut v = (x.s.clone(), x.level);
        if path.grows(&v.0) {
            let name = format!("new_{}", self.vars[var].name);
            path.cx.pending = at.clone();
            let name = self.named(&mut path.cx, &name);
            path.cx.pending.clear();
            sink.name(name.clone(), v.0);
            v = (name, TIGHT);
        }
        let mut val = self.change(path, var);
        val.set(at, v);
        Rc::make_mut(&mut path.cx.view.changes).insert(var, val);
        path.counted.remove(&var);
    }

    /// Replaces offset `offset` of the copy of actor `a` written `copy`.
    fn put_own(
        &mut self,
        path: &mut Path,
        sink: &mut Sink,
        (a, offset, copy): (u32, u32, &str),
        x: &X,
    ) {
        let single = self.m.actors[a as usize].single;
        let at = if single {
            vec![]
        } else {
            vec![format!("[{copy}]")]
        };
        self.put(path, sink, self.actor_var(a, offset), at, x);
    }

    /// Checks now the values that `TypeOK` would not see after the step:
    /// those of `var`, which is about to change again, or all of them.
    fn settle(&mut self, path: &mut Path, sink: &mut Sink, var: Option<usize>) -> R<()> {
        let doubts = std::mem::take(&mut path.cx.doubts);
        let (now, later): (Vec<_>, _) =
            (doubts.into_iter()).partition(|d| var.is_none_or(|v| v == d.var));
        path.cx.doubts = later;
        for d in now {
            let when = self.all(&d.when);
            let fits = self.has_type(&d.value, &d.ty, &mut path.cx, d.span)?;
            let (or, fits) = self.must(&fits, &format!("{} would leave its type", d.name));
            match d.when.is_empty() {
                true => sink.cond(or, fits.s, fits.level),
                false => sink.cond(or, format!("{} => {}", when.at(NOT), fits.at(NOT)), IMPLIES),
            }
        }
        Ok(())
    }

    /// Notes that `value` may not be of type `ty`, and ends the step if it
    /// leaves the range of `int`.
    fn doubt(
        &mut self,
        (path, sink): (&mut Path, &mut Sink),
        var: usize,
        value: &X,
        ty: &Ty,
        name: &str,
        span: Span,
    ) -> R<()> {
        self.takes(&value.ty, ty, span)?;
        if self.may_misfit(&value.ty, ty) {
            self.doubts += 1;
            path.cx.doubts.push(Doubt {
                id: self.doubts,
                var,
                when: vec![],
                value: value.atom(),
                ty: ty.clone(),
                name: name.to_string(),
                span,
            });
        }
        let bounded = super::types::bounded(ty, self.m.settings.int_bound);
        // Whether a step is possible does not depend on where a search stops.
        let bound = self.asks.is_none() && bounded != *ty;
        if bound && self.may_misfit(&value.ty, &bounded) {
            // Whatever went wrong before counts.
            self.settle(path, sink, None)?;
            let fits = self.has_type(&value.atom(), &bounded, &mut path.cx, span)?;
            sink.cond(Or::Leave, fits.s, fits.level);
        }
        Ok(())
    }

    fn assign(
        &mut self,
        path: &mut Path,
        sink: &mut Sink,
        target: &LVal,
        op: AssignOp,
        value: &E,
    ) -> R<()> {
        let span = target.span;
        let single = |w: &Self, a: u32| w.m.actors[a as usize].single;
        let (var, copy) = match &target.root {
            Root::Global(s) => (self.slots[*s as usize].0, None),
            Root::Own { actor, var } => {
                let me = path.cx.me.clone().map(|m| m.1);
                let me = me.filter(|_| !single(self, *actor));
                (self.actor_var(*actor, *var), me)
            }
            Root::ActorVar(..) if path.watching => return Err(Why::new(span, WATCHES)),
            Root::ActorVar(e, f) => {
                let x = self.expr(e, &mut path.cx, None)?;
                self.compute((path, sink), e, &x)?;
                let x = self.with_copies(x);
                match *super::types::present(&x.ty) {
                    Ty::Actor { actor, .. } => {
                        let var = self.m.actors[actor as usize].var_index.get(f);
                        let var = *var.ok_or_else(|| Why::new(span, NO_VARIABLE))?;
                        self.present(sink, &x);
                        let copy = (!single(self, actor)).then_some(x.s);
                        (self.actor_var(actor, var), copy)
                    }
                    // A name for a value: some step leads to a copy.
                    _ => {
                        let mut cur = self.field(x, *f, &path.cx, span)?;
                        for (n, step) in target.path.iter().enumerate() {
                            cur = self.with_copies(cur);
                            if let Some(start) = self.through_copy(&cur, step, sink, span)? {
                                self.force(path, sink, &cur);
                                let rest = &target.path[n + 1..];
                                return self.assign_at((path, sink), start, rest, op, value, span);
                            }
                            cur = match step {
                                PathStep::Field(f) => self.field(cur, *f, &path.cx, span)?,
                                PathStep::Index(e) => {
                                    let i = self.expr(e, &mut path.cx, None)?;
                                    self.compute((path, sink), e, &i)?;
                                    self.element(cur, &i, span)?
                                }
                            };
                        }
                        return Err(Why::new(span, "only variables can be assigned"));
                    }
                }
            }
            Root::Local(_) => return Err(Why::new(span, "only variables can be assigned")),
        };
        let start = (var, copy);
        self.assign_at((path, sink), start, &target.path, op, value, span)
    }

    /// A copy whose variable changes has to be there: `EXCEPT` skips `none`.
    fn present(&self, sink: &mut Sink, x: &X) {
        if matches!(x.ty, Ty::Optional(_)) {
            let there = X::new(format!("{} # none", x.at(OPERATOR)), COMPARE, Ty::Bool);
            self.insist(sink, &there, "there is no copy here");
        }
    }

    /// `x`, known to be a copy of an actor also where its type is a set of
    /// copies.
    pub(super) fn with_copies(&self, mut x: X) -> X {
        let ty = super::types::plain(self.m, &x.ty);
        if let Some(ty) = ty.filter(|t| matches!(super::types::present(t), Ty::Actor { .. })) {
            x.ty = ty;
        }
        x
    }

    /// The variable, with its copy, that `step` leads to from a value that is
    /// a copy of an actor.
    fn through_copy(
        &self,
        x: &X,
        step: &PathStep,
        sink: &mut Sink,
        span: Span,
    ) -> R<Option<Start>> {
        let holds = super::types::present(&x.ty);
        let (PathStep::Field(f), &Ty::Actor { actor, .. }) = (step, holds) else {
            return Ok(None);
        };
        let actor_vars = &self.m.actors[actor as usize];
        let offset = actor_vars.var_index.get(f);
        let offset = *offset.ok_or_else(|| Why::new(span, NO_VARIABLE))?;
        self.present(sink, x);
        let copy = (!actor_vars.single).then(|| x.s.clone());
        Ok(Some((self.actor_var(actor, offset), copy)))
    }

    /// Assigns to the place that `steps` lead to from a variable.
    fn assign_at(
        &mut self,
        (path, sink): (&mut Path, &mut Sink),
        (var, copy): Start,
        steps: &[PathStep],
        op: AssignOp,
        value: &E,
        span: Span,
    ) -> R<()> {
        self.settle(path, sink, Some(var))?;
        let copy = copy.map(|c| match path.grows(&c) {
            true => self.place(path, sink, &[], c),
            false => c,
        });
        let mut at: Vec<String> = copy.iter().map(|c| format!("[{c}]")).collect();
        let mut cur = self.read(var, copy.as_deref(), Src::Now, &path.cx.view.changes);
        let mut sure = true;
        let mut there = true;
        // Whether a message is on the way: its fields only lead on to copies.
        let mut fixed = false;
        for (n, step) in steps.iter().enumerate() {
            cur = self.with_copies(cur);
            if let Some(start) = self.through_copy(&cur, step, sink, span)? {
                if path.watching {
                    return Err(Why::new(span, WATCHES));
                }
                self.force(path, sink, &cur);
                return self.assign_at((path, sink), start, &steps[n + 1..], op, value, span);
            }
            there &= !matches!(cur.ty, Ty::Optional(_));
            sure &= there;
            let (next, key) = match step {
                PathStep::Index(e) => {
                    let mut i = self.expr(e, &mut path.cx, None)?;
                    self.compute((path, sink), e, &i)?;
                    if path.grows(&i.s) {
                        i = X::tight(self.place(path, sink, &at, i.s), i.ty);
                    }
                    let next = self.element(cur.clone(), &i, span)?;
                    let bare = X::tight("", cur.ty.clone());
                    let key = self.element(bare, &i, span)?.s;
                    let known = match super::types::present(&cur.ty) {
                        Ty::Map(k, _) => !self.may_misfit(&i.ty, k),
                        Ty::Tuple(ts) => {
                            let fixed = i.s.parse::<usize>().is_ok_and(|n| n < ts.len());
                            if !fixed && ts.iter().any(|t| *t != ts[0]) {
                                return Err(Why::new(
                                    span,
                                    "the place in a tuple is only known during the step, and its places have different types",
                                ));
                            }
                            fixed
                        }
                        _ => false,
                    };
                    sure &= known;
                    if !known {
                        let place = match super::types::present(&cur.ty) {
                            Ty::Map(..) => i.at(OPERATOR),
                            _ => key[1..key.len() - 1].into(),
                        };
                        let test = format!("{place} \\in DOMAIN {}", cur.atom());
                        let test = X::new(test, COMPARE, Ty::Bool);
                        let msg = format!("{} has no such place", self.vars[var].name);
                        self.insist(sink, &test, &msg);
                    }
                    (next, key)
                }
                PathStep::Field(f) => {
                    fixed |= !matches!(super::types::present(&cur.ty), Ty::Record(_));
                    sure &= matches!(cur.ty, Ty::Record(_));
                    let next = self.field(cur, *f, &path.cx, span)?;
                    (next, format!(".{}", self.field_name(*f)))
                }
            };
            cur = next;
            at.push(key);
        }
        if fixed {
            return Err(Why::new(
                span,
                "only a field of a variable whose type is a record can be changed on its own",
            ));
        }
        // Reading back the place itself is shorter than reading through it.
        let val = self.change(path, var);
        let now = val.at(&at);
        if !there {
            self.force(path, sink, &cur);
        }
        let ty = cur.ty;
        path.cx.checked = op == AssignOp::Set;
        let place = (op == AssignOp::Set).then_some(&ty);
        let mut x = self.expr(value, &mut path.cx, place)?;
        self.compute((path, sink), value, &x)?;
        if op != AssignOp::Set {
            self.number(&x, value.span)?;
            let whole = [&ty, &x.ty].iter().all(|t| !matches!(t, Ty::Optional(_)));
            let sign = if op == AssignOp::Add { "+" } else { "-" };
            let fixed = matches!(value.k, K::Lit(Value::Int(n)) if n != 0);
            let first = !path.cx.view.changes.contains_key(&var);
            let s = format!("{} {sign} {}", now.atom(), x.atom());
            x = X::new(s, 6, Ty::Int);
            if !whole {
                self.force(path, sink, &x);
            }
            self.put(path, sink, var, at.clone(), &x);
            if fixed && first {
                path.counted.insert(var);
            }
        } else {
            self.put(path, sink, var, at.clone(), &x);
        }
        if !sure {
            if let Some(val) = Rc::make_mut(&mut path.cx.view.changes).get_mut(&var) {
                val.unsure.insert(at.clone());
            }
        }
        let name = self.vars[var].name.clone();
        let mut placed = self.change(path, var).at(&at);
        placed.ty = x.ty;
        self.doubt((path, sink), var, &placed, &ty, &name, span)
    }

    /// The queue a channel reference names, as a place of its variable.
    fn queue(&mut self, c: &ChanRef, path: &mut Path, sink: &mut Sink) -> R<(usize, Vec<String>)> {
        let ch = &self.m.channels[c.chan as usize];
        let var = self.slots[ch.base as usize].0;
        // The one queue of a single actor is not a function.
        let single = ch.per.is_none_or(|a| self.m.actors[a as usize].single);
        let mut at = vec![];
        if let Some(e) = &c.index {
            let x = self.expr(e, &mut path.cx, None)?;
            let mut x = self.with_copies(x);
            match *super::types::present(&x.ty) {
                Ty::Actor { actor, .. } if Some(actor) != ch.per => {
                    return Err(Why::new(e.span, "this is a copy of another actor"));
                }
                Ty::Actor { .. } => {}
                // A number or key. TLC would not miss a queue that is not
                // there: `EXCEPT` skips it.
                _ => x = self.copy_at(ch.per.expect("an index"), x, e.span)?,
            }
            self.present(sink, &x);
            match x.s.contains("Assert(") {
                true => self.force(path, sink, &x),
                false => self.compute((path, sink), e, &x)?,
            }
            at.push(format!("[{}]", x.s));
        }
        Ok((var, if single { vec![] } else { at }))
    }

    fn did(&self, me: &Option<(u32, String)>, kind: &'static str, rest: String) -> Did {
        let (actor, id) = match me {
            Some((a, me)) => (quoted(&self.m.actors[*a as usize].name), me.clone()),
            None => ("none".into(), "none".into()),
        };
        Did {
            kind,
            text: format!("[kind |-> \"{kind}\", actor |-> {actor}, id |-> {id}, {rest}]"),
        }
    }

    fn message(&self, me: &Option<(u32, String)>, kind: &'static str, c: u32, msg: &str) -> Did {
        let chan = quoted(&self.m.channels[c as usize].name);
        self.did(me, kind, format!("channel |-> {chan}, msg |-> {msg}"))
    }

    fn send(&mut self, path: &mut Path, sink: &mut Sink, c: &ChanRef, msg: &E, all: bool) -> R<()> {
        let ch = &self.m.channels[c.chan as usize];
        let bag = ch.delivery == Delivery::Reorder;
        path.cx.checked = true;
        let mut x = self.expr(msg, &mut path.cx, Some(&ch.msg_ty))?;
        if (x.s.len() > LONG / 2 || binds(&x.s)) && (all || self.events) {
            let name = self.named(&mut path.cx, "msg");
            sink.name(name.clone(), x.s);
            x = X::tight(name, x.ty);
        }
        self.compute((path, sink), msg, &x)?;
        let (var, mut at) = self.queue(c, path, sink)?;
        if let Some(to) = at
            .first_mut()
            .filter(|to| to.contains("Assert(") || path.grows(to))
        {
            path.cx.pending = vec![x.s.clone()];
            let name = self.named(&mut path.cx, "to");
            path.cx.pending.clear();
            let text = std::mem::replace(to, format!("[{name}]"));
            let text = text[1..text.len() - 1].to_string();
            sink.name(name, text);
        }
        self.doubt((path, sink), var, &x, &ch.msg_ty, "a message", msg.span)?;
        // A full queue stops the step here, so what came before is checked.
        self.settle(path, sink, None)?;
        let len = if bag { "BagCardinality" } else { "Len" };
        let one = X::tight(x.s.clone(), x.ty.clone());
        let add = |q: &X| match bag {
            true => format!("{} (+) SetToBag({{{}}})", q.atom(), one.s),
            false => format!("Append({}, {})", q.s, one.s),
        };
        let level = if bag { 6 } else { TIGHT };
        let room = |q: &X| format!("{len}({}) < {}", q.s, ch.capacity);
        let depth = path.cx.bound.len();
        let (at, value) = match (all, ch.per) {
            (true, Some(per)) if !self.m.actors[per as usize].single => {
                let copies = self.copies(per);
                let q = self.binder(&mut path.cx, "q");
                let now = self.change(path, var).at(&[format!("[{q}]")]);
                let mut new = add(&now);
                if ch.drop_when_full {
                    new = format!("IF {} THEN {new} ELSE {}", room(&now), now.s);
                } else {
                    let all = format!("\\A {q} \\in {copies}: {}", room(&now));
                    sink.cond(Or::Wait, all, OPEN);
                }
                let s = format!("[{q} \\in {copies} |-> {new}]");
                (vec![], X::tight(s, Ty::Bool))
            }
            _ => {
                let now = self.change(path, var).at(&at);
                let mut new = X::new(add(&now), level, Ty::Bool);
                if ch.drop_when_full {
                    let s = format!("IF {} THEN {} ELSE {}", room(&now), new.s, now.s);
                    new = X::new(s, OPEN, Ty::Bool);
                } else {
                    sink.cond(Or::Wait, room(&now), COMPARE);
                }
                (at, new)
            }
        };
        path.cx.bound.truncate(depth);
        // The names of the lets above stay in use.
        for item in &sink.lets {
            if let Item::Let(n, _) | Item::Maybe(n, ..) = item {
                path.cx.bound.push(n.clone());
            }
        }
        self.put(path, sink, var, at, &value);
        path.sent.insert(var);
        if self.events {
            path.did
                .push(self.message(&path.cx.me, "send", c.chan, &x.s));
        }
        Ok(())
    }

    /// What `for … in e` goes through.
    fn elements(&mut self, e: &E, path: &mut Path, sink: &mut Sink) -> R<Loop> {
        let all = |items: Vec<X>| Loop {
            items: items.into_iter().map(|x| (None, x)).collect(),
            seq: Rest::All,
        };
        if let Some(vs) = self.fixed(e) {
            self.spend_all(vs.len(), e.span)?;
            // Of values of different kinds, each may be any of them.
            let ty = super::types::plain(self.m, &super::types::one_of(vs.iter().cloned()));
            return Ok(all(vs
                .iter()
                .map(|v| self.one_of(v, ty.as_ref()))
                .collect()));
        }
        let mut x = self.expr(e, &mut path.cx, None)?;
        let too_many = || {
            Why::new(
                e.span,
                format!("a loop inside one step may go through at most {LOOP} elements, and there could be more here"),
            )
        };
        if x.s.len() > 20 || heavy(&x.s) {
            let name = self.named(&mut path.cx, "all");
            sink.name(name.clone(), x.s);
            x = X::tight(name, x.ty);
        }
        self.compute((path, sink), e, &x)?;
        self.needs(sink, &x);
        let ty = super::types::plain(self.m, &x.ty);
        if let Some(Ty::List(t, n)) = ty.as_ref().map(super::types::present) {
            if *n > LOOP {
                return Err(too_many());
            }
            let item = |i| {
                let one = X::tight(format!("{}[{i}]", x.atom()), (**t).clone());
                (Some(format!("{i} <= Len({})", x.s)), one)
            };
            return Ok(Loop {
                items: (1..=*n).map(item).collect(),
                seq: Rest::Of(x.s.clone(), *n),
            });
        }
        let (set, t) = self.as_set(&x, e.span)?;
        let values = t.values().map_err(|_| too_many())?;
        if values.len() > LOOP {
            return Err(too_many());
        }
        let item = |v: &Value| {
            let one = self.one_of(v, Some(&t));
            (
                Some(format!("{} \\in {}", one.at(OPERATOR), set.at(OPERATOR))),
                one,
            )
        };
        Ok(Loop {
            items: values.iter().map(item).collect(),
            seq: Rest::In(set.at(OPERATOR)),
        })
    }

    /// Element `v` of a collection of type `ty`.
    fn one_of(&self, v: &Value, ty: Option<&Ty>) -> X {
        let one = self.value(v);
        match ty {
            // The number itself says more.
            Some(ty) if super::types::numbers(ty).is_none() => X {
                ty: ty.clone(),
                ..one
            },
            _ => one,
        }
    }

    /// The elements of a collection that is the same in every state.
    pub(super) fn fixed(&self, e: &E) -> Option<Vec<Value>> {
        let (mut used, mut bound) = (BTreeSet::new(), BTreeSet::new());
        crate::visit::walk(e, &mut |x| match &x.k {
            K::Local(l) => {
                used.insert(*l);
            }
            K::Comprehension { binds, .. } | K::Quant { binds, .. } => bound.extend(binds),
            _ => {}
        });
        if !used.is_subset(&bound) || !crate::explore::state_free(&self.m.defs, e) {
            return None;
        }
        match crate::eval::eval_const(self.m, e, &mut vec![]).ok()? {
            Value::Set(s) => Some(s.iter().cloned().collect()),
            Value::List(l) => Some(l.to_vec()),
            Value::Map(m) => Some(m.keys().cloned().collect()),
            _ => None,
        }
    }

    /// Gives the names of a loop their next value.
    fn step_loop(&mut self, path: &mut Path, vars: &[Local], x: X, span: Span) -> R<()> {
        if let [l] = vars {
            path.cx.set(*l, x);
            return Ok(());
        }
        // A list or a map would be taken apart in the same way.
        if !super::types::is_tuple(self.m, &x.ty, vars.len()) {
            let what = format!(
                "it is not clear that this is a tuple of {} values",
                vars.len()
            );
            return Err(Why::new(span, what));
        }
        for (i, l) in vars.iter().enumerate() {
            let i = self.value(&Value::Int(i as i64));
            let one = self.element(x.clone(), &i, span)?;
            path.cx.set(*l, one);
        }
        Ok(())
    }

    /// The first conditions of a `match` or `if` at `ins`, setting names.
    fn test(&mut self, ins: &I, path: &mut Path) -> R<Option<(X, usize)>> {
        Ok(match ins {
            I::JumpIfNot(c, t) => Some((self.expr(c, &mut path.cx, None)?, *t)),
            I::Match {
                value,
                pat,
                otherwise,
            } => {
                let x = self.expr(value, &mut path.cx, None)?;
                let tests = self.pattern(pat, &x, &mut path.cx)?;
                Some((self.all(&tests), *otherwise))
            }
            _ => None,
        })
    }

    /// Computes what `test` decides by, also where both ways are the same.
    fn decide(&mut self, ins: &I, path: &mut Path, sink: &mut Sink) -> R<()> {
        let (e, truth) = match (&self.asks, ins) {
            (Some(_), I::JumpIfNot(c, _)) => (c, true),
            (Some(_), I::Match { value, .. }) => (value, false),
            _ => return Ok(()),
        };
        let x = self.expr(e, &mut path.cx.clone(), None)?;
        self.compute((path, sink), e, &x)?;
        if truth {
            self.needs(sink, &x);
        }
        Ok(())
    }

    /// Runs one instruction that has a single result and does not decide
    /// where to go. `false`: it is not one of those.
    fn simple(&mut self, ins: &Ins, path: &mut Path, sink: &mut Sink, code: Code) -> R<bool> {
        let span = ins.span;
        match &ins.i {
            I::Assign { target, op, value } => self.assign(path, sink, target, *op, value)?,
            I::Let(l, e) => {
                let x = self.expr(e, &mut path.cx, None)?;
                if x.level == TIGHT && x.s.len() < 12 {
                    self.compute((path, sink), e, &x)?;
                    path.cx.set(*l, x);
                } else {
                    let base = path.cx.name(*l);
                    let name = self.named(&mut path.cx, &base);
                    let known = X::tight(name.clone(), x.ty);
                    sink.name(name, x.s);
                    self.compute((path, sink), e, &known)?;
                    path.cx.set(*l, known);
                }
            }
            I::LetTuple(ls, e) => {
                let x = self.expr(e, &mut path.cx, None)?;
                let name = self.named(&mut path.cx, "pair");
                sink.name(name.clone(), x.s);
                let pair = X::tight(name, x.ty);
                self.compute((path, sink), e, &pair)?;
                self.needs(sink, &pair);
                self.step_loop(path, ls, pair, span)?;
            }
            I::When(c) if !code.monitor => {
                // What went wrong before counts even if the step stops here.
                self.settle(path, sink, None)?;
                self.compute_parts((path, sink), c)?;
                let c = self.expr(c, &mut path.cx, None)?;
                sink.cond(Or::Wait, c.s, c.level);
            }
            I::Assert(c, msg) => {
                self.compute_parts((path, sink), c)?;
                let c = self.expr(c, &mut path.cx, None)?;
                self.insist(sink, &c, msg);
            }
            I::Send {
                chan,
                msg,
                broadcast,
            } => self.send(path, sink, chan, msg, *broadcast)?,
            I::StartTimer { target, duration } => {
                let x = self.expr(duration, &mut path.cx.clone(), None)?;
                self.number(&x, duration.span)?;
                if matches!(x.ty, Ty::Optional(_)) {
                    let there = format!("{} # none", x.at(OPERATOR));
                    let there = X::new(there, COMPARE, Ty::Bool);
                    self.insist(sink, &there, "a number is needed here");
                }
                self.assign(path, sink, target, AssignOp::Set, duration)?
            }
            I::ForInit(l, e) => {
                let all = self.elements(e, path, sink)?;
                path.loops.insert(*l, all);
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Runs from `pc` to `end` when no choice, wait or end of the step is on
    /// the way, so that the paths can come together there.
    fn region(
        &mut self,
        code: Code,
        mut pc: usize,
        end: usize,
        mut path: Path,
        sink: &mut Sink,
    ) -> R<Option<Path>> {
        while pc != end {
            let ins = &code.prog.code[pc];
            self.spend(ins.span)?;
            if self.simple(ins, &mut path, sink, code)? {
                if self.events && matches!(ins.i, I::Send { .. }) {
                    return Ok(None);
                }
                pc += 1;
                continue;
            }
            match &ins.i {
                I::Jump(t) => pc = *t,
                I::Fail(msg) => {
                    self.insist(sink, &X::tight("FALSE", Ty::Bool), msg);
                    return Ok(Some(path));
                }
                I::JumpIfNot(..) | I::Match { .. } => {
                    self.decide(&ins.i, &mut path, sink)?;
                    let mut yes = path.clone();
                    let Some((c, no)) = self.test(&ins.i, &mut yes)? else {
                        unreachable!("both kinds have a test")
                    };
                    let join = join_of(code.prog, no);
                    match self.branch(code, &c, (pc + 1, yes), (no, path), join, sink)? {
                        Some(p) => path = p,
                        None => return Ok(None),
                    }
                    pc = join;
                }
                I::ForNext { iter, vars, exit } => {
                    let Some(l) = path.loops.get_mut(iter) else {
                        return Ok(None);
                    };
                    if l.items.is_empty() {
                        pc = *exit;
                        continue;
                    }
                    let (c, x) = l.items.pop_front().expect("some are left");
                    let mut yes = path.clone();
                    self.step_loop(&mut yes, vars, x, ins.span)?;
                    let next = match c {
                        None => self.region(code, pc + 1, pc, yes, sink)?,
                        Some(c) => {
                            let c = X::new(c, COMPARE, Ty::Bool);
                            self.branch(code, &c, (pc + 1, yes), (pc, path), pc, sink)?
                        }
                    };
                    match next {
                        Some(p) => path = p,
                        None => return Ok(None),
                    }
                }
                _ => return Ok(None),
            }
        }
        Ok(Some(path))
    }

    /// Both sides of a condition, brought together at `join`.
    fn branch(
        &mut self,
        code: Code,
        c: &X,
        yes: (usize, Path),
        no: (usize, Path),
        join: usize,
        sink: &mut Sink,
    ) -> R<Option<Path>> {
        let base = no.1.clone();
        let around = base.cx.bound.clone();
        let mut c = c.clone();
        let mut test = None;
        let mut yes = yes;
        if c.s.len() > LONG / 3 || heavy(&c.s) {
            let name = self.named(&mut yes.1.cx, "test");
            test = Some((name.clone(), c.s));
            c = X::tight(name, Ty::Bool);
        }
        let (mut a, mut b) = (Sink::default(), Sink::default());
        let Some(p) = self.region(code, yes.0, join, yes.1, &mut a)? else {
            return Ok(None);
        };
        let mut other = no.1;
        other.cx.bound = p.cx.bound.clone();
        let Some(q) = self.region(code, no.0, join, other, &mut b)? else {
            return Ok(None);
        };
        if let Some((name, value)) = test {
            sink.name(name, value);
        }
        let not = X::new(format!("~{}", c.atom()), NOT, Ty::Bool);
        for (side, when) in [(&mut a, &c), (&mut b, &not)] {
            for item in side.lets.drain(..) {
                let when = when.at(NOT);
                match item {
                    Item::Let(name, value) => sink.push(vec![when], name, value),
                    Item::Maybe(name, value, also) => sink.push(vec![when, also], name, value),
                    _ => unreachable!("choices do not come together again"),
                }
            }
        }
        // A value from before that one side replaces is checked for both.
        let mut out = base;
        out.cx.bound = q.cx.bound.clone();
        let known: BTreeSet<usize> = out.cx.doubts.iter().map(|d| d.id).collect();
        let open = |side: &Path, d: &Doubt| side.cx.doubts.iter().any(|e| e.id == d.id);
        let (keep, check) = (out.cx.doubts.drain(..)).partition(|d| open(&p, d) && open(&q, d));
        out.cx.doubts = check;
        let mut first = Sink::default();
        self.settle(&mut out, &mut first, None)?;
        out.cx.doubts = keep;
        let again = |c: &Cond| first.conds.iter().any(|f| f.x.s == c.x.s);
        a.conds.retain(|x| !again(x));
        b.conds.retain(|x| !again(x));
        sink.conds.extend(first.conds);
        for (side, when) in [(a.conds, &c), (b.conds, &not)] {
            for Cond { x, or } in side {
                sink.cond(or, format!("{} => {}", when.at(NOT), x.at(NOT)), IMPLIES);
            }
        }
        let (x, y) = (&p.cx.view.changes, &q.cx.view.changes);
        let mut changes = BTreeMap::new();
        for var in x.keys().chain(y.keys()) {
            let fresh = Val::new(&self.vars[*var].name);
            let (a, b) = (x.get(var).unwrap_or(&fresh), y.get(var).unwrap_or(&fresh));
            let mut v = Val::either(&c.s, a, b, &around);
            let texts = v.places.iter().map(|p| &p.1).chain([&v.base]);
            if texts.map(|t| t.0.len()).max() > Some(3 * LONG) {
                let name = format!("new_{}", self.vars[*var].name);
                let name = self.named(&mut out.cx, &name);
                let text = v.full().0;
                sink.name(name.clone(), text);
                v = Val::new(&name);
            }
            changes.insert(*var, v);
        }
        let doubts = [(p.cx.doubts, c.clone()), (q.cx.doubts, not.clone())];
        for (side, when) in doubts {
            for mut d in side.into_iter().filter(|d| !known.contains(&d.id)) {
                d.when.insert(0, when.clone());
                out.cx.doubts.push(d);
            }
        }
        out.cx.view.changes = Rc::new(changes);
        out.counted = p.counted.intersection(&q.counted).copied().collect();
        out.sent = p.sent.union(&q.sent).copied().collect();
        Ok(Some(out))
    }

    /// Runs from `pc`, handing each path that gets through to `then`.
    fn run(&mut self, code: Code, mut pc: usize, mut path: Path, then: Next) -> R<Vec<Item>> {
        let mut out = vec![];
        loop {
            let ins = &code.prog.code[pc];
            let span = ins.span;
            self.spend(span)?;
            let mut sink = Sink::default();
            if self.simple(ins, &mut path, &mut sink, code)? {
                self.pour(sink, &mut out);
                pc += 1;
                continue;
            }
            match &ins.i {
                I::Jump(t) if !path.goes_to(code.prog, *t, pc) => {
                    out.push(Item::Is("FALSE".into()));
                    return Ok(out);
                }
                I::Jump(t) => pc = *t,
                I::When(c) => {
                    // A handler of a monitor that is not interested changes
                    // nothing.
                    let c = self.expr(c, &mut path.cx, None)?;
                    let no = then(self, path.clone())?;
                    let yes = self.run(code, pc + 1, path, then)?;
                    out.push(Item::If(c.s, yes, no));
                    return Ok(out);
                }
                I::Fail(msg) => {
                    let (_, never) = self.must(&X::tight("FALSE", Ty::Bool), msg);
                    out.push(Item::Is(never.s));
                    return Ok(out);
                }
                I::Pick(..) if code.monitor => {
                    return Err(Why::new(
                        span,
                        "a monitor that makes a choice has no counterpart in TLA+",
                    ))
                }
                I::Pick(l, d, _) => {
                    // What went wrong before counts even if there is nothing
                    // to choose.
                    self.settle(&mut path, &mut sink, None)?;
                    let from = d;
                    let d = self.expr(from, &mut path.cx, None)?;
                    self.compute((&mut path, &mut sink), from, &d)?;
                    self.pour(sink, &mut out);
                    let (set, ty) = self.as_set(&d, span)?;
                    let name = self.bind(&mut path.cx, *l, ty);
                    out.push(Item::Some(name, set.at(OPERATOR)));
                    pc += 1;
                }
                I::JumpIfNot(..) | I::Match { .. } => {
                    self.decide(&ins.i, &mut path, &mut sink)?;
                    self.pour(std::mem::take(&mut sink), &mut out);
                    let mut yes = path.clone();
                    let Some((c, no)) = self.test(&ins.i, &mut yes)? else {
                        unreachable!("both kinds have a test")
                    };
                    let join = join_of(code.prog, no);
                    let sides = ((pc + 1, yes.clone()), (no, path.clone()));
                    if let Some(p) = self.branch(code, &c, sides.0, sides.1, join, &mut sink)? {
                        self.pour(sink, &mut out);
                        path = p;
                        pc = join;
                        continue;
                    }
                    let yes = self.run(code, pc + 1, yes, then)?;
                    let no = self.run(code, no, path, then)?;
                    out.push(Item::If(c.s, yes, no));
                    return Ok(out);
                }
                I::ForNext { iter, vars, exit } => {
                    if let Some(l) = path.loops.get_mut(iter) {
                        if l.items.is_empty() {
                            pc = *exit;
                            continue;
                        }
                        let (c, mut x) = l.items.pop_front().expect("some are left");
                        if code.process.is_some() {
                            // Later steps may find any of them here.
                            let mut rest = l.items.iter().map(|i| &i.1.ty);
                            let ty = rest
                                .try_fold(x.ty.clone(), |t, u| super::types::join(self.m, &t, u));
                            x.ty = ty.unwrap_or(x.ty);
                        }
                        let mut yes = path.clone();
                        self.step_loop(&mut yes, vars, x, span)?;
                        let Some(c) = c else {
                            path = yes;
                            pc += 1;
                            continue;
                        };
                        let c = X::new(c, COMPARE, Ty::Bool);
                        let sides = ((pc + 1, yes.clone()), (pc, path.clone()));
                        if let Some(p) = self.branch(code, &c, sides.0, sides.1, pc, &mut sink)? {
                            self.pour(sink, &mut out);
                            path = p;
                            continue;
                        }
                        let yes = self.run(code, pc + 1, yes, then)?;
                        let no = self.run(code, pc, path, then)?;
                        out.push(Item::If(c.s, yes, no));
                        return Ok(out);
                    }
                    // The process stopped inside this loop in an earlier step.
                    let rest = self.expr(&E::new(K::Local(*iter), span), &mut path.cx, None)?;
                    let Ty::List(t, n) = rest.ty.clone() else {
                        unreachable!("a loop keeps a list")
                    };
                    if n == 0 {
                        pc = *exit;
                        continue;
                    }
                    let end = self.run(code, *exit, path.clone(), then)?;
                    let mut more = path;
                    let head = X::tight(format!("Head({})", rest.s), (*t).clone());
                    self.step_loop(&mut more, vars, head, span)?;
                    let tail = X::tight(format!("Tail({})", rest.s), Ty::List(t, n - 1));
                    more.cx.set(*iter, tail);
                    let more = self.run(code, pc + 1, more, then)?;
                    out.push(Item::If(format!("{} = <<>>", rest.atom()), end, more));
                    return Ok(out);
                }
                I::Then { .. } | I::Stop | I::End if self.asks.is_some() => {
                    self.pour(sink, &mut out);
                    out.extend(then(self, path)?);
                    return Ok(out);
                }
                I::Then { next, clear } => {
                    let (a, at) = code.process.expect("only processes have `then`");
                    self.go_to(&mut path, &mut sink, a, *next);
                    self.keep((&mut path, &mut sink), a, clear, span)?;
                    path.left = self.steps[&(a, *next)] != self.steps[&(a, at)];
                    path.moved |= path.left;
                    self.reached.push((a, *next));
                    self.pour(sink, &mut out);
                    out.extend(then(self, path)?);
                    return Ok(out);
                }
                I::Stop | I::End => {
                    if let Some((a, _)) = code.process {
                        // A copy that goes away leaves no values to look at.
                        if self.m.actors[a as usize].alive.is_some() {
                            self.settle(&mut path, &mut sink, None)?;
                        }
                        self.end(&mut path, &mut sink, a, span)?;
                    }
                    self.pour(sink, &mut out);
                    out.extend(then(self, path)?);
                    return Ok(out);
                }
                I::Receive { chan, pat } => {
                    self.settle(&mut path, &mut sink, None)?;
                    self.pour(sink, &mut out);
                    self.receive(&mut path, &mut out, chan, pat)?;
                    pc += 1;
                }
                I::Spawn { actor, args } => {
                    self.settle(&mut path, &mut sink, None)?;
                    self.spawn(&mut path, &mut sink, *actor, args, span)?;
                    self.pour(sink, &mut out);
                    pc += 1;
                }
                _ => unreachable!("handled as a simple instruction"),
            }
        }
    }

    fn me(path: &Path) -> String {
        path.cx.me.clone().map_or_else(String::new, |m| m.1)
    }

    fn go_to(&mut self, path: &mut Path, sink: &mut Sink, a: u32, next: usize) {
        let pc = self.m.actors[a as usize].pc.expect("a process has a pc");
        let step = quoted(&self.steps[&(a, next)]);
        let me = Self::me(path);
        self.put_own(path, sink, (a, pc, &me), &X::tight(step, Ty::Bool));
    }

    /// Stores the names of the loops a process is inside of; `clear` are the
    /// names that end with this step.
    fn keep(
        &mut self,
        (path, sink): (&mut Path, &mut Sink),
        a: u32,
        clear: &[Local],
        span: Span,
    ) -> R<()> {
        let me = Self::me(path);
        for (l, var) in self.frames[a as usize].clone() {
            let x = if clear.contains(&l) {
                X::tight("none", super::types::nothing())
            } else if let Some(rest) = path.loops.get(&l) {
                let mut types = rest.items.iter().map(|i| &i.1.ty);
                let ty = types.try_fold(super::types::nothing(), |t, u| {
                    super::types::join(self.m, &t, u)
                });
                let items: Vec<String> = rest.items.iter().map(|i| i.1.s.clone()).collect();
                let all = format!("<<{}>>", items.join(", "));
                let s = match &rest.seq {
                    Rest::All => all,
                    Rest::In(set) => {
                        let depth = path.cx.bound.len();
                        let x = self.binder(&mut path.cx, "x");
                        path.cx.bound.truncate(depth);
                        format!("SelectSeq({all}, LAMBDA {x}: {x} \\in {set})")
                    }
                    Rest::Of(s, n) => {
                        format!("SubSeq({s}, {}, Len({s}))", n - items.len() + 1)
                    }
                };
                let ty = Box::new(ty.unwrap_or_else(super::types::nothing));
                X::tight(s, Ty::List(ty, rest.items.len()))
            } else {
                match path.cx.locals.get(l as usize).cloned().flatten() {
                    Some(x) => x,
                    None => X::tight("none", super::types::nothing()),
                }
            };
            let old = self.kept.entry(var).or_insert_with(super::types::nothing);
            *old = super::types::join(self.m, old, &x.ty).ok_or_else(|| {
                Why::new(
                    span,
                    "a name holds different kinds of values from step to step, which TLA+ tools cannot compare",
                )
            })?;
            let single = self.m.actors[a as usize].single;
            let at = if single {
                vec![]
            } else {
                vec![format!("[{me}]")]
            };
            self.put(path, sink, var, at, &x);
        }
        Ok(())
    }

    /// A process finished: it is done, or its copy goes back to the pool.
    fn end(&mut self, path: &mut Path, sink: &mut Sink, a: u32, span: Span) -> R<()> {
        let actor = &self.m.actors[a as usize];
        let me = Self::me(path);
        let none = X::tight("none", super::types::nothing());
        for (_, var) in self.frames[a as usize].clone() {
            let at = if actor.single {
                vec![]
            } else {
                vec![format!("[{me}]")]
            };
            self.put(path, sink, var, at, &none);
        }
        (path.moved, path.left) = (true, true);
        let pc = actor.pc.expect("a process has a pc");
        let Some(alive) = actor.alive else {
            let done = X::tight("\"Done\"", Ty::Bool);
            self.put_own(path, sink, (a, pc, &me), &done);
            return Ok(());
        };
        let no = X::tight("FALSE", Ty::Bool);
        self.put_own(path, sink, (a, alive, &me), &no);
        let entry = actor.process.as_ref().map_or(0, |p| p.entry);
        self.go_to(path, sink, a, entry);
        let all: Vec<u32> = (0..actor.vars.len() as u32).collect();
        self.reset(path, sink, a, &all, span)
    }

    /// Gives variables of a copy an initial value again.
    fn reset(
        &mut self,
        path: &mut Path,
        sink: &mut Sink,
        a: u32,
        vars: &[u32],
        span: Span,
    ) -> R<()> {
        let me = Self::me(path);
        for &var in vars {
            let v = &self.m.actors[a as usize].vars[var as usize];
            let mut fresh = Cx::new(View::now(), path.cx.me.clone(), &[]);
            fresh.bound = path.cx.bound.clone();
            let x = match &v.init {
                Init::Value(e) => self.expr(e, &mut fresh, Some(&v.ty))?,
                init => {
                    let set = self.start_set(init, &v.ty, &mut fresh, span)?;
                    let name = self.binder(&mut path.cx, self.m.syms.name(v.name));
                    sink.lets.push(Item::Some(name.clone(), set.at(OPERATOR)));
                    X::tight(name, v.ty.clone())
                }
            };
            self.put_own(path, sink, (a, var, &me), &x);
        }
        Ok(())
    }

    fn receive(
        &mut self,
        path: &mut Path,
        out: &mut Vec<Item>,
        chan: &ChanRef,
        pat: &Pat,
    ) -> R<()> {
        let ch = &self.m.channels[chan.chan as usize];
        let mut sink = Sink::default();
        let (var, at) = self.queue(chan, path, &mut sink)?;
        self.pour(sink, out);
        let q = self.change(path, var).at(&at);
        path.cx.pending = at.clone();
        let msg = self.binder(&mut path.cx, "msg");
        path.cx.pending.clear();
        let rest = match ch.delivery {
            Delivery::Fifo => {
                out.push(Item::Is(format!("{} # <<>>", q.at(OPERATOR))));
                out.push(Item::Let(msg.clone(), format!("Head({})", q.s)));
                X::tight(format!("Tail({})", q.s), Ty::Bool)
            }
            Delivery::Reorder => {
                out.push(Item::Some(msg.clone(), format!("BagToSet({})", q.s)));
                X::new(
                    format!("{} (-) SetToBag({{{msg}}})", q.atom()),
                    OPERATOR,
                    Ty::Bool,
                )
            }
        };
        let x = X::tight(msg.clone(), ch.msg_ty.clone());
        for c in self.pattern(pat, &x, &mut path.cx)? {
            out.push(self.guard(&c));
        }
        let mut sink = Sink::default();
        self.put(path, &mut sink, var, at, &rest);
        self.pour(sink, out);
        path.received.insert(var);
        if self.events {
            let did = self.message(&path.cx.me, "receive", chan.chan, &msg);
            path.did.push(did);
        }
        Ok(())
    }

    fn spawn(
        &mut self,
        path: &mut Path,
        sink: &mut Sink,
        a: u32,
        args: &[(u32, E)],
        span: Span,
    ) -> R<()> {
        let alive = self.m.actors[a as usize].alive.expect("a pool");
        let copies = self.copies(a);
        let depth = path.cx.bound.len();
        let c = self.binder(&mut path.cx, "c");
        path.cx.bound.truncate(depth);
        let free = self.read_own(a, alive, &c, &path.cx).atom();
        sink.cond(Or::Wait, format!("\\E {c} \\in {copies}: ~{free}"), OPEN);
        let mut values = vec![];
        for (var, e) in args {
            let ty = &self.m.actors[a as usize].vars[*var as usize].ty;
            path.cx.checked = true;
            let x = self.expr(e, &mut path.cx, Some(ty))?;
            self.compute((path, sink), e, &x)?;
            values.push((*var, x));
        }
        path.cx.pending = values.iter().map(|(_, x)| x.s.clone()).collect();
        let new = self.binder(&mut path.cx, "new");
        path.cx.pending.clear();
        let min = self.helper(Helper::Min);
        let text = format!("{min}({{{c} \\in {copies}: ~{free}}})");
        // The name is used below, so it has to come after the condition.
        let before = std::mem::take(sink);
        self.pour(before, &mut sink.lets);
        sink.name(new.clone(), text);
        self.put_own(path, sink, (a, alive, &new), &X::tight("TRUE", Ty::Bool));
        for (var, x) in values {
            let v = &self.m.actors[a as usize].vars[var as usize];
            self.put_own(path, sink, (a, var, &new), &x);
            let (at, name) = (self.actor_var(a, var), self.m.syms.name(v.name));
            self.doubt((path, sink), at, &x, &v.ty, name, span)?;
        }
        path.moved = true;
        Ok(())
    }

    fn path(&self, me: Option<(u32, String)>, names: &[String]) -> Path {
        Path {
            cx: Cx::new(self.before_step(), me, names),
            loops: BTreeMap::new(),
            did: vec![],
            heads: vec![],
            moved: false,
            left: false,
            watching: false,
            counted: BTreeSet::new(),
            sent: BTreeSet::new(),
            received: BTreeSet::new(),
        }
    }

    /// The state that a step starts from.
    fn before_step(&self) -> View {
        let changes = self.asks.as_ref().map(|a| a.state.clone());
        View {
            changes: changes.unwrap_or_default(),
            ..View::now()
        }
    }

    /// Lets the monitors watch the step, then writes what has changed.
    fn finish(&mut self, mut path: Path, progress: bool) -> R<Vec<Item>> {
        if let Some(asks) = self.asks.clone() {
            return self.fits(path, &asks);
        }
        path.moved |= !path.counted.is_empty() || path.received.difference(&path.sent).count() > 0;
        self.still &= path.moved;
        self.leaves &= path.left || !progress;
        let mut out = vec![];
        let m = self.m;
        let handlers: Vec<&MonitorHandler> = m.monitors.iter().flat_map(|m| &m.handlers).collect();
        let kind = |p: &EventPat| match p {
            EventPat::Step { .. } => "step",
            EventPat::Send { .. } => "send",
            EventPat::Receive { .. } => "receive",
            _ => "",
        };
        // Name the events that some monitor looks at.
        let watched = |d: &Did| handlers.iter().any(|h| kind(&h.event) == d.kind);
        let mut dids = std::mem::take(&mut path.did);
        for d in &mut dids {
            if watched(d) {
                let name = self.binder(&mut path.cx, "event");
                let text = std::mem::replace(&mut d.text, name.clone());
                out.push(Item::Let(name, text));
            }
        }
        let texts: Vec<&str> = dids.iter().map(|d| d.text.as_str()).collect();
        let events = format!("<<{}>>", texts.join(", "));
        let mut todo = vec![];
        for h in handlers {
            for d in &dids {
                if matches!(h.event, EventPat::State(_)) {
                    todo.push((h, String::new()));
                    break;
                }
                if kind(&h.event) == d.kind {
                    todo.push((h, d.text.clone()));
                }
            }
        }
        out.extend(self.watch(path, &todo, &events, progress)?);
        Ok(out)
    }

    fn watch(
        &mut self,
        mut path: Path,
        todo: &[(&MonitorHandler, String)],
        events: &str,
        progress: bool,
    ) -> R<Vec<Item>> {
        let Some(((h, ev), rest)) = todo.split_first() else {
            return Ok(self.write(path, events, progress));
        };
        let prog = &self.m.programs[h.prog as usize];
        let outer = path.cx.clone();
        path.cx.names = Rc::new(prog.names.clone());
        path.cx.locals.clear();
        path.cx.me = None;
        path.cx.view.events = events.to_string();
        path.watching = true;
        let before = path.clone();
        let c = self.event(&h.event, ev, &mut path.cx)?;
        let code = Code {
            prog,
            process: None,
            monitor: true,
        };
        let back = |mut p: Path| {
            p.watching = false;
            p.cx = Cx {
                view: p.cx.view,
                bound: p.cx.bound,
                doubts: p.cx.doubts,
                ..outer.clone()
            };
            p
        };
        // Most handlers only update what they remember.
        let mut sink = Sink::default();
        let end = prog.code.len() - 1;
        let sides = ((0, path.clone()), (end, before.clone()));
        if let Some(p) = self.branch(code, &c, sides.0, sides.1, end, &mut sink)? {
            let mut out = vec![];
            self.pour(sink, &mut out);
            out.extend(self.watch(back(p), rest, events, progress)?);
            return Ok(out);
        }
        let mut then =
            |w: &mut Writer, p: Path| -> R<Vec<Item>> { w.watch(back(p), rest, events, progress) };
        let no = then(self, before)?;
        let yes = self.run(code, 0, path, &mut then)?;
        Ok(vec![Item::If(c.s, yes, no)])
    }

    /// What every variable is after the step.
    fn write(&mut self, path: Path, events: &str, progress: bool) -> Vec<Item> {
        let mut out = vec![];
        let mut same = vec![];
        for (i, v) in self.vars.iter().enumerate() {
            match path.cx.view.changes.get(&i) {
                Some(val) => {
                    let (s, level) = val.full();
                    let new = X::new(s, level, Ty::Bool).at(OPERATOR);
                    out.push(Item::Is(format!("{}' = {new}", v.name)))
                }
                None => same.push(v.name.as_str()),
            }
        }
        match same.as_slice() {
            [] => {}
            [one] => out.push(Item::Is(format!("UNCHANGED {one}"))),
            many => out.push(Item::Is(format!("UNCHANGED <<{}>>", many.join(", ")))),
        }
        if self.record {
            let progress = if progress { "TRUE" } else { "FALSE" };
            let events = if self.events { events } else { "<<>>" };
            out.push(Item::Is(format!("Record({events}, {progress})")));
        }
        out
    }

    /// The conditions for a copy to take a step at all.
    fn awake(&self, unit: &crate::ir::Unit, me: &Option<(u32, String)>) -> Vec<Item> {
        let mut out = vec![];
        if let Some((a, me)) = me {
            let actor = &self.m.actors[*a as usize];
            let cx = Cx::new(self.before_step(), None, &[]);
            if let Some(alive) = actor.alive {
                out.push(Item::Is(self.read_own(*a, alive, me, &cx).s));
            }
            if let Some(crashed) = actor.crashed {
                let crashed = self.read_own(*a, crashed, me, &cx).atom();
                let not = !matches!(unit.kind, UnitKind::Restart { .. });
                out.push(Item::Is(format!("{}{crashed}", if not { "~" } else { "" })));
            }
        }
        out
    }

    /// Every kind of step, with the copies that can take it.
    pub fn units(&mut self) -> R<Vec<Unit>> {
        let m = self.m;
        let mut out: Vec<Unit> = vec![];
        let mut seen = std::collections::HashSet::new();
        for unit in &m.units {
            // Units are per copy, actions take the copy as a parameter.
            let key = match &unit.kind {
                UnitKind::Program { prog, .. } => format!("program {prog}"),
                UnitKind::Process => "process".into(),
                UnitKind::Ignore { chan, .. } => format!("ignore {chan}"),
                UnitKind::Lose { chan, .. } => format!("lose {chan}"),
                UnitKind::Duplicate { chan, .. } => format!("duplicate {chan}"),
                UnitKind::Crash => "crash".into(),
                UnitKind::Restart { .. } => "restart".into(),
                UnitKind::Tick => "tick".into(),
            };
            if !seen.insert((unit.owner.map(|o| o.0), key)) {
                continue;
            }
            // What a process keeps in one step may have more kinds of values
            // than the steps before it knew of.
            let blank = self.clone();
            loop {
                let known = self.kept.clone();
                self.still = true;
                self.leaves = true;
                self.fuel = FUEL;
                self.step_names.clear();
                let new = self.unit(unit);
                if self.kept == known {
                    out.extend(new?);
                    break;
                }
                let kept = std::mem::take(&mut self.kept);
                *self = Writer {
                    kept,
                    ..blank.clone()
                };
            }
        }
        Ok(out)
    }

    /// The copy that takes a step: `self`, unless the actor has just one.
    pub(super) fn whose(&self, unit: &crate::ir::Unit) -> (Option<(u32, String)>, Option<u32>) {
        let Some((a, _)) = unit.owner else {
            return (None, None);
        };
        match self.m.actors[a as usize].single {
            true => (Some((a, "1".to_string())), None),
            false => (Some((a, "self".to_string())), Some(a)),
        }
    }

    fn unit(&mut self, unit: &crate::ir::Unit) -> R<Option<Unit>> {
        let m = self.m;
        let (me, mut each) = self.whose(unit);
        let actor = me
            .as_ref()
            .map(|(a, _)| m.actors[*a as usize].name.as_str());
        let mut items = self.awake(unit, &me);
        let mut progress = false;
        let nothing = |w: &Self| w.path(me.clone(), &[]);
        let name;
        match &unit.kind {
            UnitKind::Program {
                prog,
                event,
                progress: p,
            } => {
                progress = *p;
                let program = &m.programs[*prog as usize];
                let mut path = self.path(me.clone(), &program.names);
                let code = Code {
                    prog: program,
                    process: None,
                    monitor: false,
                };
                let what = match event {
                    Some(e) => m.syms.name(*e).to_string(),
                    None => {
                        let of = unit.name.rsplit("on ").next().unwrap_or("message");
                        format!("On_{of}")
                    }
                };
                if let (Some(_), true) = (event, self.events) {
                    let step = format!("name |-> {}", quoted(&what));
                    path.did.push(self.did(&me, "step", step));
                }
                name = self.global(&what, actor);
                let mut then = |w: &mut Writer, p: Path| w.finish(p, progress);
                items.extend(self.run(code, 0, path, &mut then)?);
            }
            UnitKind::Process => return self.process(unit, me, each, items),
            UnitKind::Ignore { chan, names, .. } => {
                let ch = &m.channels[*chan as usize];
                let me = |_| E::new(K::Me, Span::default());
                let c = ChanRef {
                    chan: *chan,
                    index: ch.per.map(me),
                };
                let mut path = nothing(self);
                self.receive(&mut path, &mut items, &c, &Pat::Any)?;
                path.did.clear();
                let msg = path.cx.bound.last().cloned().unwrap_or_default();
                let x = X::tight(msg, ch.msg_ty.clone());
                let mut any = vec![];
                for n in names {
                    let pat = Pat::Variant(*n, vec![]);
                    if self.may_hold(&ch.msg_ty, &pat) {
                        let is = self.pattern(&pat, &x, &mut path.cx)?;
                        any.push(self.all(&is));
                    }
                }
                items.push(Item::Is(match &any[..] {
                    [] => return Ok(None),
                    [one] => one.s.clone(),
                    many => {
                        let many: Vec<String> = many.iter().map(|x| x.at(NOT)).collect();
                        format!("({})", many.join(" \\/ "))
                    }
                }));
                name = self.global("Ignore", actor);
                items.extend(self.finish(path, false)?);
            }
            UnitKind::Lose { chan, .. } | UnitKind::Duplicate { chan, .. } => {
                let ch = &m.channels[*chan as usize];
                let per = ch.per.filter(|a| !m.actors[*a as usize].single);
                each = per;
                let at: Vec<String> = per.iter().map(|_| "[self]".to_string()).collect();
                let var = self.slots[ch.base as usize].0;
                let q = Val::new(&self.vars[var].name).at(&at).s;
                let mut path = nothing(self);
                path.cx.bound.push("self".into());
                let mut sink = Sink::default();
                let lose = matches!(unit.kind, UnitKind::Lose { .. });
                let new = if ch.delivery == Delivery::Reorder {
                    let msg = self.binder(&mut path.cx, "msg");
                    items.push(Item::Some(msg.clone(), format!("BagToSet({q})")));
                    let sign = if lose { "(-)" } else { "(+)" };
                    X::new(
                        format!("{q} {sign} SetToBag({{{msg}}})"),
                        OPERATOR,
                        Ty::Bool,
                    )
                } else {
                    let i = self.binder(&mut path.cx, "i");
                    items.push(Item::Some(i.clone(), format!("DOMAIN {q}")));
                    // The first of equal neighbours: the others do the same.
                    items.push(Item::Is(format!("({i} > 1 => {q}[{i} - 1] # {q}[{i}])")));
                    let from = if lose { format!("{i} + 1") } else { i.clone() };
                    let (start, end) = match lose {
                        true => (format!("{i} - 1"), from),
                        false => (i.clone(), from),
                    };
                    let s = format!("SubSeq({q}, 1, {start}) \\o SubSeq({q}, {end}, Len({q}))");
                    X::new(s, OPERATOR, Ty::Bool)
                };
                if !lose {
                    let len = match ch.delivery {
                        Delivery::Reorder => "BagCardinality",
                        Delivery::Fifo => "Len",
                    };
                    items.insert(0, Item::Is(format!("{len}({q}) < {}", ch.capacity)));
                }
                self.put(&mut path, &mut sink, var, at, &new);
                self.pour(sink, &mut items);
                path.moved = true;
                let what = if lose { "Lose" } else { "Duplicate" };
                name = self.global(what, Some(&ch.name));
                items.extend(self.finish(path, false)?);
            }
            UnitKind::Crash | UnitKind::Restart { .. } => {
                let (a, copy) = me.clone().expect("crashes belong to a copy");
                let flag = m.actors[a as usize].crashed.expect("may crash");
                let mut path = nothing(self);
                let mut sink = Sink::default();
                let crash = matches!(unit.kind, UnitKind::Crash);
                let on = X::tight(if crash { "TRUE" } else { "FALSE" }, Ty::Bool);
                self.put_own(&mut path, &mut sink, (a, flag, &copy), &on);
                if let UnitKind::Restart { reset } = &unit.kind {
                    if let Some(p) = &m.actors[a as usize].process {
                        self.go_to(&mut path, &mut sink, a, p.entry);
                    }
                    let clear: Vec<Local> = self.frames[a as usize].iter().map(|f| f.0).collect();
                    self.keep((&mut path, &mut sink), a, &clear, Span::default())?;
                    let none = X::tight("none", super::types::nothing());
                    for t in &m.actors[a as usize].timers {
                        self.put_own(&mut path, &mut sink, (a, *t, &copy), &none);
                    }
                    self.reset(&mut path, &mut sink, a, reset, Span::default())?;
                }
                self.pour(sink, &mut items);
                path.moved = true;
                name = self.global(if crash { "Crash" } else { "Restart" }, actor);
                items.extend(self.finish(path, false)?);
            }
            UnitKind::Tick => {
                let mut path = nothing(self);
                let mut any = vec![];
                let mut sink = Sink::default();
                let on = |t: &str| format!("({t} # none /\\ {t} > 0)");
                for (a, actor) in m.actors.iter().enumerate() {
                    for t in &actor.timers {
                        let var = self.actor_var(a as u32, *t);
                        let v = self.vars[var].name.clone();
                        let less = |t: &str| format!("IF {} THEN {t} - 1 ELSE {t}", on(t));
                        let new = match actor.single {
                            true => {
                                any.push(on(&v));
                                X::new(less(&v), OPEN, Ty::Bool)
                            }
                            false => {
                                let c = self.binder(&mut path.cx, "c");
                                path.cx.bound.pop();
                                let copies = self.copies(a as u32);
                                let one = format!("{v}[{c}]");
                                any.push(format!("(\\E {c} \\in {copies}: {})", on(&one)));
                                let s = format!("[{c} \\in {copies} |-> {}]", less(&one));
                                X::tight(s, Ty::Bool)
                            }
                        };
                        self.put(&mut path, &mut sink, var, vec![], &new);
                    }
                }
                items.push(Item::Is(match any.len() {
                    1 => any.concat(),
                    _ => format!("({})", any.join(" \\/ ")),
                }));
                self.pour(sink, &mut items);
                path.moved = true;
                name = self.global("Tick", None);
                items.extend(self.finish(path, false)?);
            }
        }
        let mut text = String::new();
        print(&items, 4, &mut text);
        Ok(Some(Unit {
            name,
            each,
            of: unit.clone(),
            text: format!("    {text}"),
            fairness: unit.fairness,
            progress: if progress {
                Progress::All
            } else {
                Progress::No
            },
            moves: self.still,
            leaves: self.leaves,
            parts: vec![],
        }))
    }

    /// The process of actor `a` before the step at `at`, with the names that
    /// it keeps from earlier steps.
    fn resume(&self, a: u32, at: usize, copy: &str) -> Path {
        let actor = &self.m.actors[a as usize];
        let p = actor.process.as_ref().expect("a process");
        let me = Some((a, copy.to_string()));
        let mut path = self.path(me, &self.m.programs[p.prog as usize].names);
        for (l, var) in &self.frames[a as usize] {
            if let Some(ty) = self.kept.get(var) {
                let copy = (!actor.single).then_some(copy);
                let x = self.read(*var, copy, Src::Now, &path.cx.view.changes);
                let ty = ty.clone();
                path.cx.set(*l, X { ty, ..x });
            }
        }
        path.heads.push(at);
        path
    }

    /// Whether the process of actor `a` is at the step at `at`.
    fn is_at(&self, a: u32, at: usize, path: &Path) -> Item {
        let pc = self.m.actors[a as usize].pc.expect("a process has a pc");
        let pc = self.read_own(a, pc, &Self::me(path), &path.cx).s;
        Item::Is(format!("{pc} = {}", quoted(&self.steps[&(a, at)])))
    }

    /// The conditions for a step of `unit`, at this place of a process, to be
    /// possible. `None`: it never has a message like that.
    pub(super) fn possible(
        &mut self,
        unit: &crate::ir::Unit,
        at: Option<usize>,
        asks: Asks,
    ) -> R<Option<Vec<Item>>> {
        let events = asks.kind != Kind::Step;
        let names = std::mem::take(&mut self.step_names);
        let before = (self.events, self.fuel, self.still, self.leaves, self.found);
        let asks = self.asks.replace(asks);
        (self.events, self.fuel, self.found) = (events, FUEL, !events);
        let items = self.conditions(unit, at);
        let found = self.found;
        (self.events, self.fuel, self.still, self.leaves, self.found) = before;
        self.asks = asks;
        self.step_names = names;
        let items = items?;
        Ok(found.then(|| used(&items, &mut String::new())))
    }

    fn conditions(&mut self, unit: &crate::ir::Unit, at: Option<usize>) -> R<Vec<Item>> {
        let (me, _) = self.whose(unit);
        let mut items = self.awake(unit, &me);
        let (prog, path) = match (&unit.kind, &me, at) {
            (UnitKind::Program { prog, .. }, ..) => {
                let names = &self.m.programs[*prog as usize].names;
                (*prog, self.path(me.clone(), names))
            }
            (_, Some((a, copy)), Some(at)) => {
                let path = self.resume(*a, at, copy);
                items.push(self.is_at(*a, at, &path));
                let process = self.m.actors[*a as usize].process.as_ref();
                (process.expect("a process").prog, path)
            }
            _ => unreachable!("only programs are asked about"),
        };
        let code = Code {
            prog: &self.m.programs[prog as usize],
            process: at.and_then(|at| Some((me?.0, at))),
            monitor: false,
        };
        let mut then = |w: &mut Writer, p: Path| w.finish(p, false);
        items.extend(self.run(code, at.unwrap_or(0), path, &mut then)?);
        Ok(items)
    }

    /// The end of a step that is only asked about. As in the action itself,
    /// what it stores has to be of its type.
    fn fits(&mut self, mut path: Path, asks: &Asks) -> R<Vec<Item>> {
        let mut sink = Sink::default();
        self.settle(&mut path, &mut sink, None)?;
        let mut out = vec![];
        self.pour(sink, &mut out);
        let kind = match asks.kind {
            Kind::Step => return Ok(out),
            Kind::Send => "send",
            Kind::Receive => "receive",
        };
        let fits = path.did.iter().filter(|d| d.kind == kind);
        let fits: Vec<String> = fits.map(|d| format!("Fits({})", d.text)).collect();
        self.found |= !fits.is_empty();
        out.push(Item::Is(match fits.as_slice() {
            [] => "FALSE".into(),
            [one] => one.clone(),
            many => format!("({})", many.join(" \\/ ")),
        }));
        Ok(out)
    }

    /// A process is one unit whose steps are separate actions.
    fn process(
        &mut self,
        unit: &crate::ir::Unit,
        me: Option<(u32, String)>,
        each: Option<u32>,
        awake: Vec<Item>,
    ) -> R<Option<Unit>> {
        let m = self.m;
        let (a, copy) = me.clone().expect("a process belongs to a copy");
        let actor = &m.actors[a as usize];
        let p = actor.process.as_ref().expect("a process");
        let program = &m.programs[p.prog as usize];
        let mut done: Vec<usize> = vec![];
        let mut parts = vec![];
        let mut good = vec![];
        self.reached = vec![(a, p.entry)];
        while let Some((_, at)) = self.reached.pop() {
            if done.contains(&at) {
                continue;
            }
            done.push(at);
            self.places.insert((a, at));
            let mut path = self.resume(a, at, &copy);
            let step = self.steps[&(a, at)].clone();
            if self.events {
                let label = p.label_at.get(&at).map_or("", |s| m.syms.name(*s));
                let did = self.did(&me, "step", format!("name |-> {}", quoted(label)));
                path.did.push(did);
            }
            let mut items = awake.clone();
            items.push(self.is_at(a, at, &path));
            let code = Code {
                prog: program,
                process: Some((a, at)),
                monitor: false,
            };
            let progress = p.progress.contains(&at);
            let mut then = |w: &mut Writer, p: Path| w.finish(p, progress);
            items.extend(self.run(code, at, path, &mut then)?);
            let name = self.global(&format!("{}_{step}", actor.name), None);
            let mut text = String::new();
            print(&items, 4, &mut text);
            if progress {
                good.push(name.clone());
            }
            parts.push((name, format!("    {text}")));
        }
        let name = self.global(&format!("{}_process", actor.name), None);
        let arg = if each.is_some() { "(self)" } else { "" };
        let text: Vec<String> = parts
            .iter()
            .map(|(n, _)| format!("    \\/ {n}{arg}\n"))
            .collect();
        Ok(Some(Unit {
            name,
            each,
            of: unit.clone(),
            text: text.concat(),
            fairness: unit.fairness,
            progress: match good.is_empty() {
                true => Progress::No,
                false => Progress::Parts(good),
            },
            moves: self.still,
            leaves: self.leaves,
            parts,
        }))
    }
}

fn too_long(span: Span) -> Why {
    Why::new(
        span,
        "this has too many different ways to go to write them all out",
    )
}

/// `items` without names for values that nothing uses. `after` is what comes
/// after them, and gets their own text.
fn used(items: &[Item], after: &mut String) -> Vec<Item> {
    let mut out = vec![];
    for item in items.iter().rev() {
        out.push(match item {
            Item::Let(name, _) | Item::Maybe(name, ..) if !mentions(after, name) => continue,
            Item::If(c, a, b) => {
                let (mut x, mut y) = (after.clone(), after.clone());
                let (a, b) = (used(a, &mut x), used(b, &mut y));
                *after = format!("{x} {y} {c}");
                Item::If(c.clone(), a, b)
            }
            _ => {
                match item {
                    Item::Is(s) | Item::Unless(s) => *after += &format!(" {s}"),
                    Item::Let(_, s) | Item::Some(_, s) => *after += &format!(" {s}"),
                    Item::Maybe(_, s, when) => *after += &format!(" {s} {when}"),
                    Item::If(..) => {}
                }
                item.clone()
            }
        });
    }
    out.reverse();
    out
}

/// Where the two sides of a condition meet: the first ends with a jump there.
fn join_of(prog: &Program, no: usize) -> usize {
    match prog.code[no - 1].i {
        I::Jump(t) => t,
        _ => no,
    }
}

/// Which steps of a unit are marked `(progress)`.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Progress {
    No,
    All,
    /// These actions of a process.
    Parts(Vec<String>),
}

/// The type of each variable that keeps a loop of a process between steps.
pub(super) type Kept = HashMap<usize, Ty>;

#[cfg(test)]
mod tests {
    use super::*;

    /// Which of these values TLC computes only once.
    fn bound(lets: &[(&str, &str)]) -> Vec<String> {
        let items: Vec<Item> = (lets.iter())
            .map(|(name, value)| Item::Let(name.to_string(), value.to_string()))
            .collect();
        let items = once(&items, &mut HashMap::new());
        let bound = items.iter().filter_map(|i| match i {
            Item::Some(name, _) => Some(name.clone()),
            _ => None,
        });
        bound.collect()
    }

    #[test]
    fn long_work_is_done_once() {
        // Each takes twice the work of the one before, and one more: 63 for f.
        let mut lets = vec![
            ("a", "x + 1"),
            ("b", "a + a"),
            ("c", "b * b"),
            ("d", "c + c"),
            ("e", "d * d"),
            ("f", "e + e"),
        ];
        assert_eq!(bound(&lets), [""; 0]);
        lets.push(("g", "f + 1"));
        assert_eq!(bound(&lets), [""; 0]);
        lets.extend([("h", "g + 1"), ("i", "h + h")]);
        assert_eq!(bound(&lets), ["h"]);
        // What a set or function is made of may need a name for each element.
        let lets = [
            ("a", "Sum([i \\in 1..9 |-> i])"),
            ("b", "Sum([i \\in 1..9 |-> a])"),
            ("c", "Sum([i \\in 1..9 |-> b])"),
            ("d", "c + c"),
            ("e", "Sum([i \\in 1..9 |-> d])"),
        ];
        assert_eq!(bound(&lets), ["b", "e"]);
        // So may the argument of a definition.
        let lets = [("a", "g(x)"), ("b", "a + 1"), ("c", "g(b)"), ("d", "g(c)")];
        assert_eq!(bound(&lets), ["c"]);
        let lets = [("a", "Len(x)"), ("b", "g(a)"), ("c", "Append(b, 1)")];
        assert_eq!(bound(&lets), [""; 0]);
    }

    #[test]
    fn names_that_nothing_uses() {
        let is = |s: &str| Item::Is(s.into());
        let named = |name: &str, s: &str| Item::Let(name.into(), s.into());
        let guarded = |name: &str, s: &str| Item::Maybe(name.into(), s.into(), "w".into());
        let items = [
            named("w", "x"),
            named("a", "x"),
            named("b", "a + 1"),
            guarded("c", "x"),
            named("d", "x"),
            Item::Some("e".into(), "S".into()),
            Item::If(
                "d".into(),
                vec![named("f", "x"), is("c")],
                vec![named("g", "x"), is("g")],
            ),
        ];
        let mut out = String::new();
        lines(&used(&items, &mut String::new()), 0, &mut out);
        let words: Vec<&str> = out.split_whitespace().filter(|w| w.len() == 1).collect();
        // `w` is the condition for `c`.
        assert_eq!(words.concat(), "wxcxdxedcgxg");
    }

    #[test]
    fn heavy_work() {
        for s in ["g(x)", "[i \\in 1..9 |-> i]", "1 + Fold(l, 0, op)"] {
            assert!(heavy(s), "{s}");
        }
        for s in ["(x + 1) * 2", "Len(Tail(q))", "x \\in (a \\cup b)", "m[1]"] {
            assert!(!heavy(s), "{s}");
        }
    }
}
