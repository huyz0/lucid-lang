//! Expressions and values, written in TLA+.

use super::step::Doubt;
use super::types::{self, fits, join, nothing, numbers, one_of, present, range};
use super::{Changes, Helper, Src, View, Writer, R};
use crate::ir::*;
use crate::ty::Ty;
use crate::value::{Sym, Value};
use qedo_core::ast::{BinaryOp, QuantKind};
use qedo_core::Span;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;

/// The text as an element between `{` and `}`: TLA+ would read `{a \in b}`
/// as the start of `{a \in b: test}`.
pub(super) fn element_text(s: &str) -> String {
    let name = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let filter = match s.starts_with("<<") {
        true => s.contains(">> \\in "),
        false => s.trim_start_matches(name).starts_with(" \\in "),
    };
    match filter {
        true => format!("({s})"),
        false => s.into(),
    }
}

/// How tightly a piece of text holds together, loosest first.
pub(super) const OPEN: u8 = 0;
pub(super) const IMPLIES: u8 = 1;
pub(super) const AND: u8 = 2;
pub(super) const OR: u8 = 3;
pub(super) const NOT: u8 = 4;
pub(super) const COMPARE: u8 = 5;
pub(super) const OPERATOR: u8 = 6;
pub(super) const TIGHT: u8 = 9;

/// A piece of TLA+ with the type of its value.
#[derive(Clone, Debug)]
pub(super) struct X {
    pub s: String,
    pub level: u8,
    pub ty: Ty,
}

impl X {
    pub fn new(s: impl Into<String>, level: u8, ty: Ty) -> X {
        let s = s.into();
        X { s, level, ty }
    }

    pub fn tight(s: impl Into<String>, ty: Ty) -> X {
        X::new(s, TIGHT, ty)
    }

    /// The text, in brackets unless it holds together at `level`.
    pub fn at(&self, level: u8) -> String {
        match self.level >= level {
            true => self.s.clone(),
            false => format!("({})", self.s),
        }
    }

    pub fn atom(&self) -> String {
        self.at(TIGHT)
    }

    /// A condition as a comparison, unless it is one or the opposite of a
    /// condition already.
    pub fn compared(self) -> X {
        match self.level {
            NOT | COMPARE => self,
            _ => X::new(format!("{} = TRUE", self.atom()), COMPARE, Ty::Bool),
        }
    }
}

/// Where an expression stands.
#[derive(Clone)]
pub(super) struct Cx {
    pub view: View,
    /// The actor taking the step, and how its copy is written.
    pub me: Option<(u32, String)>,
    pub locals: Vec<Option<X>>,
    pub names: Rc<Vec<String>>,
    /// Names bound around this expression.
    pub bound: Vec<String>,
    /// Texts that will stand in the scope of the names bound now.
    pub pending: Vec<String>,
    /// What the step put somewhere without knowing that it fits. It is
    /// checked later on.
    pub doubts: Vec<Doubt>,
    pub depth: usize,
    /// The next value goes where its whole type is checked.
    pub checked: bool,
}

/// A set with at most this many elements is written out in its order.
const WRITTEN_OUT: usize = 12;

/// How often the result of a `fold` may turn out to be of a wider kind.
const KINDS: usize = 8;

/// Whether `e`, written `text`, has a value for sure.
pub(super) fn sure(e: &E, text: &str) -> bool {
    match &e.k {
        K::Lit(_) | K::Global(_) | K::Own { .. } | K::Local(_) | K::Me => true,
        K::Set(xs) | K::List(xs) | K::Tuple(xs) => xs.iter().all(|x| sure(x, text)),
        K::ActorIndex(_, i) => sure(i, text) && !text.contains("Assert("),
        _ => false,
    }
}

impl Cx {
    pub fn new(view: View, me: Option<(u32, String)>, names: &[String]) -> Cx {
        let bound = me.iter().map(|m| m.1.clone()).collect();
        Cx {
            view,
            me,
            locals: vec![],
            names: Rc::new(names.to_vec()),
            bound,
            pending: vec![],
            doubts: vec![],
            depth: 0,
            checked: false,
        }
    }

    pub fn set(&mut self, l: Local, x: X) {
        let l = l as usize;
        if self.locals.len() <= l {
            self.locals.resize(l + 1, None);
        }
        self.locals[l] = Some(x);
    }

    /// Whether something that may be written here mentions `name`.
    fn hides(&self, name: &str) -> bool {
        let mut locals = self.locals.iter().flatten();
        // A name on its own is free again after its scope.
        locals.any(|x| x.s != name && super::step::mentions(&x.s, name))
            || self.view.changes.values().any(|v| v.mentions(name))
            || self.doubts.iter().any(|d| d.mentions(name))
            || (self.pending.iter()).any(|s| super::step::mentions(s, name))
    }

    pub fn name(&self, l: Local) -> String {
        let name = self.names.get(l as usize).map_or("x", |n| n.as_str());
        name.to_string()
    }
}

/// `"text"`, as TLA+ writes it.
pub(super) fn quoted(s: &str) -> String {
    // TLC reads no other letters.
    let plain = |c: char| {
        if matches!(c, ' '..='~' | '\n') {
            c
        } else {
            '?'
        }
    };
    let s: String = s.chars().map(plain).collect();
    format!("{s:?}").replace("\\'", "'")
}

/// The place `i` (from 0) of a sequence, which TLA+ counts from 1.
fn place(i: &X) -> String {
    match i.s.parse::<i64>() {
        Ok(n) => format!("[{}]", n + 1),
        Err(_) => format!("[{} + 1]", i.atom()),
    }
}

/// The type of the number of elements in a collection of type `t`, or of all
/// ways to choose `names` of them.
fn count(t: Option<&Ty>, names: usize) -> Ty {
    let most = match t {
        Some(Ty::Set(t) | Ty::Map(t, _)) => t.cardinality(),
        Some(Ty::List(_, n)) => Some(*n as u128),
        _ => None,
    };
    let most = most.and_then(|n| n.checked_pow(names as u32));
    range(
        most.and_then(|n| i32::try_from(n).ok())
            .map(|n| (0, n.into())),
    )
}

fn bool_x(s: String, level: u8) -> X {
    X::new(s, level, Ty::Bool)
}

/// `x` if `test` holds, and an error otherwise.
fn or_fail(test: &str, x: &X, msg: &str, ty: Ty) -> X {
    let s = format!(
        "(IF {test} THEN {} ELSE Assert(FALSE, {}))",
        x.s,
        quoted(msg)
    );
    X::tight(s, ty)
}

fn list(xs: &[X]) -> String {
    let xs: Vec<&str> = xs.iter().map(|x| x.s.as_str()).collect();
    xs.join(", ")
}

impl Writer<'_> {
    /// A name for something bound here: `base`, or `base_1`, … when taken.
    pub fn binder(&mut self, cx: &mut Cx, base: &str) -> String {
        let base = super::identifier(base);
        let mut name = base.clone();
        let mut k = 1;
        while self.taken.contains(&name) || cx.bound.contains(&name) || cx.hides(&name) {
            name = format!("{base}_{k}");
            k += 1;
        }
        self.binders.insert(name.clone());
        cx.bound.push(name.clone());
        self.step_names.entry(name.clone()).or_insert(1);
        name
    }

    /// A name for something bound around `text`, which may bind names too.
    pub fn binder_around(&mut self, cx: &mut Cx, base: &str, text: &str) -> String {
        loop {
            let name = self.binder(cx, base);
            if !super::step::mentions(text, &name) {
                return name;
            }
        }
    }

    /// Binds local `l` to a fresh name that `text`, which stays in its scope,
    /// does not mention.
    fn bind_around(&mut self, cx: &mut Cx, l: Local, ty: Ty, text: &str) -> String {
        let name = self.binder_around(cx, &cx.name(l), text);
        cx.set(l, X::tight(name.clone(), ty));
        name
    }

    /// Binds local `l`, whose values have type `ty`, to a fresh name.
    pub fn bind(&mut self, cx: &mut Cx, l: Local, ty: Ty) -> String {
        let name = self.binder(cx, &cx.name(l));
        cx.set(l, X::tight(name.clone(), ty));
        name
    }

    pub fn helper(&mut self, h: Helper) -> &'static str {
        self.helpers.insert(h);
        h.name()
    }

    /// Copy `c` of actor `a`.
    pub fn copy(&self, a: u32, c: u32) -> String {
        match &self.m.actors[a as usize].keys {
            Some(keys) => self.value(&keys[c as usize]).atom(),
            None => (c + 1).to_string(),
        }
    }

    /// Every copy of actor `a`.
    pub fn copies(&mut self, a: u32) -> String {
        self.actor_sets.insert(a);
        self.actor_names[a as usize].clone()
    }

    pub fn copy_ty(&self, a: u32) -> Ty {
        let copies = self.m.actors[a as usize].copies;
        Ty::Actor { actor: a, copies }
    }

    pub fn value(&self, v: &Value) -> X {
        let ty = types::of_value(self.m, v).unwrap_or_else(|| one_of([v.clone()]));
        let all = |vs: &mut dyn Iterator<Item = &Value>| {
            list(&vs.map(|v| self.value(v)).collect::<Vec<_>>())
        };
        let s = match v {
            Value::Bool(true) => "TRUE".into(),
            Value::Bool(false) => "FALSE".into(),
            Value::Int(i) if *i < 0 => return X::new(i.to_string(), OPERATOR, ty),
            Value::Int(i) => i.to_string(),
            Value::None => "none".into(),
            Value::Sym(s) if self.m.constants.contains(s) => format!("[type |-> {}]", self.sym(*s)),
            Value::Sym(s) => self.sym(*s),
            Value::Variant(s, vals) => {
                let mut out = format!("[type |-> {}", self.sym(*s));
                for (i, v) in vals.iter().enumerate() {
                    let v = self.value(v);
                    out += &format!(", {} |-> {}", self.variant_field(*s, i), v.s);
                }
                out + "]"
            }
            Value::Actor(a, c) => return X::new(self.copy(*a, *c), TIGHT, ty),
            Value::Tuple(vs) => format!("<<{}>>", all(&mut vs.iter())),
            Value::Record(fs) => {
                let fs = fs.iter().map(|(n, v)| {
                    let v = self.value(v);
                    format!("{} |-> {}", self.field_name(*n), v.s)
                });
                format!("[{}]", fs.collect::<Vec<_>>().join(", "))
            }
            Value::Set(s) => {
                let ints: Vec<i64> = s
                    .iter()
                    .filter_map(|v| match v {
                        Value::Int(i) => Some(*i),
                        _ => None,
                    })
                    .collect();
                if let (Some(lo), Some(hi)) = (ints.first(), ints.last()) {
                    if ints.len() == s.len() && ints.len() > 2 && hi - lo + 1 == s.len() as i64 {
                        return X::new(format!("{lo}..{hi}"), OPERATOR, ty);
                    }
                }
                format!("{{{}}}", all(&mut s.iter()))
            }
            Value::List(l) => {
                format!("<<{}>>", all(&mut l.iter()))
            }
            Value::Map(kvs) if kvs.is_empty() => "<<>>".into(),
            Value::Map(kvs) => {
                let pairs: Vec<(X, X)> = kvs
                    .iter()
                    .map(|(k, v)| (self.value(k), self.value(v)))
                    .collect();
                return X::new(self.pairs(&pairs), OPERATOR, ty);
            }
        };
        X::tight(s, ty)
    }

    /// A function given key by key (the first of equal keys counts).
    fn pairs(&self, pairs: &[(X, X)]) -> String {
        let pairs = pairs.iter();
        // `:>` binds tighter than the `@@` of a map inside this one.
        let one = |v: &X| match v.s.contains("@@") {
            true => v.atom(),
            false => v.at(OPERATOR),
        };
        let pairs = pairs.map(|(k, v)| format!("({} :> {})", one(k), one(v)));
        pairs.collect::<Vec<_>>().join(" @@ ")
    }

    fn sym(&self, s: Sym) -> String {
        quoted(self.m.syms.name(s))
    }

    pub fn field_name(&self, f: Sym) -> String {
        self.fields[f as usize].clone()
    }

    /// The name of field `i` of variant `s`.
    pub fn variant_field(&self, s: Sym, i: usize) -> String {
        let mut name = self.field_name(self.m.variant_fields[&s][i]);
        // `type` says which variant it is.
        if name == "type" {
            name.clone_from(&self.type_field);
        }
        name
    }

    /// Variable `var`, or its value for one copy of its actor.
    pub fn read(&self, var: usize, copy: Option<&str>, src: Src, changes: &Changes) -> X {
        let v = &self.vars[var];
        let ty = v.ty.clone();
        let key: Vec<String> = copy.iter().map(|c| format!("[{c}]")).collect();
        let base = match src {
            Src::Now => match changes.get(&var) {
                Some(changed) => {
                    return X {
                        ty,
                        ..changed.at(&key)
                    }
                }
                None => v.name.clone(),
            },
            Src::Next => format!("{}'", v.name),
            Src::Before => self.was[&var].clone(),
        };
        X::tight(base + &key.concat(), ty)
    }

    fn read_slot(&self, slot: Slot, cx: &Cx) -> X {
        let (var, _) = self.slots[slot as usize];
        self.read(var, None, cx.view.cur, &cx.view.changes)
    }

    /// Variable `var` of the copy of actor `a` written `copy`.
    pub fn read_own(&self, a: u32, offset: u32, copy: &str, cx: &Cx) -> X {
        let var = self.actor_var(a, offset);
        let copy = (!self.m.actors[a as usize].single).then_some(copy);
        self.read(var, copy, cx.view.cur, &cx.view.changes)
    }

    pub fn exprs(&mut self, xs: &[E], cx: &mut Cx) -> R<Vec<X>> {
        xs.iter().map(|x| self.expr(x, cx, None)).collect()
    }

    fn text(&mut self, e: &E, level: u8, cx: &mut Cx) -> R<String> {
        Ok(self.expr(e, cx, None)?.at(level))
    }

    pub fn joined(&self, a: &Ty, b: &Ty, span: Span) -> R<Ty> {
        self.joined_in(a, b, true, span)
    }

    /// The type of a value that is one of `a` or one of `b`. A copy and its
    /// key would look the same from here on.
    pub fn kept(&self, a: &Ty, b: &Ty, span: Span) -> R<Ty> {
        self.joined_in(a, b, false, span)
    }

    /// Stops at what is no number: TLA+ would count with the number of a copy.
    pub fn number(&self, x: &X, span: Span) -> R<()> {
        let ty = types::plain(self.m, &x.ty);
        let ty = ty.as_ref().map(present);
        match ty.is_some_and(|t| numbers(t).is_some() || types::is_nothing(t)) {
            true => Ok(()),
            false => Err(super::Why::new(span, "a number is needed here")),
        }
    }

    /// Stops when a place of type `to` cannot take `from`.
    pub fn takes(&self, from: &Ty, to: &Ty, span: Span) -> R<()> {
        match types::goes(self.m, from, to) {
            true => Ok(()),
            false => Err(super::Why::new(
                span,
                "this value is of another kind than its place, and may be written the same in TLA+",
            )),
        }
    }

    /// Something about the copy `who`, which goes wrong if that is `none`.
    fn if_there(&self, who: &X, x: X) -> X {
        match who.ty {
            Ty::Optional(_) => {
                let test = format!("{} # none", who.at(OPERATOR));
                or_fail(&test, &x, "there is no copy here", x.ty.clone())
            }
            _ => x,
        }
    }

    /// The type for both; `top` when a copy may stand for its key.
    pub fn joined_in(&self, a: &Ty, b: &Ty, top: bool, span: Span) -> R<Ty> {
        let ty = match types::confuses(self.m, a, b, top) {
            true => Err(
                "this mixes copies of an actor with other values that are written the same in TLA+",
            ),
            false => join(self.m, a, b).ok_or(match (a, b) {
                (Ty::Set(t), Ty::Map(..)) | (Ty::Map(..), Ty::Set(t)) if types::is_nothing(t) => {
                    "`{}` stands for the empty map here, which TLA+ tools cannot compare with a set"
                }
                _ => "this mixes different kinds of values, which TLA+ tools cannot compare",
            }),
        };
        ty.map_err(|why| super::Why::new(span, why))
    }

    /// `x`, which stands where another value has type `other`: `{}` is also
    /// the empty map.
    pub fn as_map(&self, x: &X, other: &Ty) -> X {
        let kind = |t: &Ty| types::plain(self.m, t);
        match (kind(&x.ty), kind(present(other))) {
            (Some(Ty::Set(t)), Some(Ty::Map(..))) if types::is_nothing(&t) => {
                X::tight("<<>>", present(other).clone())
            }
            _ => x.clone(),
        }
    }

    /// A field of a new record or message, whose type is `t`. Unless that is
    /// `checked` where the whole value goes, a value that does not fit is an
    /// error here.
    fn part(&mut self, (name, e, t): (Sym, &E, &Ty), checked: bool, cx: &mut Cx) -> R<X> {
        cx.checked = checked;
        let x = self.expr(e, cx, Some(t))?;
        self.takes(&x.ty, t, e.span)?;
        if checked || !self.may_misfit(&x.ty, t) {
            return Ok(self.placed(x, Some(t)));
        }
        let depth = cx.bound.len();
        let test = self.has_type(&x.atom(), t, cx, e.span)?;
        cx.bound.truncate(depth);
        let msg = format!("{} would leave its type", self.m.syms.name(name));
        Ok(or_fail(&test.s, &x, &msg, t.clone()))
    }

    /// `x`, which goes to a place of type `want`, if that is known.
    fn placed(&self, x: X, want: Option<&Ty>) -> X {
        let ty = want.map_or_else(|| x.ty.clone(), |t| types::placed(self.m, &x.ty, t));
        X { ty, ..x }
    }

    /// The text and type of `e`. With `want`, the value goes straight to a
    /// place of that type.
    pub fn expr(&mut self, e: &E, cx: &mut Cx, want: Option<&Ty>) -> R<X> {
        match self.known_expr(e, cx, want) {
            // It may be fine once all types are known, in the next round.
            Err(_) if self.guessed => Ok(X::tight("none", nothing())),
            x => x,
        }
    }

    fn known_expr(&mut self, e: &E, cx: &mut Cx, want: Option<&Ty>) -> R<X> {
        let span = e.span;
        let fail = |why: &str| Err(super::Why::new(span, why));
        let checked = std::mem::take(&mut cx.checked);
        Ok(match &e.k {
            K::Lit(v) => {
                if let Value::Set(s) = v {
                    if let Some(Value::Actor(a, _)) = s.first() {
                        if s.len() == self.m.actors[*a as usize].copies as usize {
                            let ty = Ty::Set(Box::new(self.copy_ty(*a)));
                            return Ok(X::tight(self.copies(*a), ty));
                        }
                    }
                }
                if types::of_value(self.m, v).is_none() {
                    return fail(
                        "this mixes different kinds of values, which TLA+ tools cannot compare",
                    );
                }
                self.value(v)
            }
            K::Global(s) => self.read_slot(*s, cx),
            K::Own { actor, var } => {
                let Some((_, me)) = cx.me.clone() else {
                    return fail("no actor is taking this step");
                };
                self.read_own(*actor, *var, &me, cx)
            }
            K::Local(l) => match cx.locals.get(*l as usize) {
                Some(Some(x)) => x.clone(),
                _ => return fail("this name has no value here"),
            },
            K::Me => match cx.me.clone() {
                Some((a, me)) => X::tight(me, self.copy_ty(a)),
                None => return fail("no actor is taking this step"),
            },
            K::Field(b, f) => {
                let x = self.expr(b, cx, None)?;
                self.field(x, *f, cx, span)?
            }
            K::Index(b, i) => {
                let x = self.expr(b, cx, None)?;
                let i = self.expr(i, cx, None)?;
                self.element(x, &i, span)?
            }
            K::ActorIndex(a, i) => {
                let i = self.expr(i, cx, None)?;
                self.copy_at(*a, i, span)?
            }
            K::Neg(x) => {
                let x = self.expr(x, cx, None)?;
                self.number(&x, span)?;
                let ty = numbers(present(&x.ty)).flatten().map(|(a, b)| (-b, -a));
                X::new(format!("-{}", x.atom()), OPERATOR, range(ty))
            }
            K::Not(x) => bool_x(format!("~{}", self.text(x, TIGHT, cx)?), NOT),
            K::Binary(op, a, b) => self.binary(*op, (a, b), cx, want, span)?,
            K::Cond(c, a, b) => {
                let c = self.expr(c, cx, None)?;
                cx.checked = checked;
                let x = self.expr(a, cx, want)?;
                cx.checked = checked;
                let y = self.expr(b, cx, want)?;
                let (x, y) = (self.as_map(&x, &y.ty), self.as_map(&y, &x.ty));
                let (x, y) = (self.placed(x, want), self.placed(y, want));
                let ty = self.kept(&x.ty, &y.ty, span)?;
                X::new(format!("IF {} THEN {} ELSE {}", c.s, x.s, y.s), OPEN, ty)
            }
            K::Call(id, args) => self.call(*id, args, cx, span)?,
            K::Builtin(b, args) => self.builtin(*b, args, cx, want, span)?,
            K::Variant(s, fields) => {
                let mut out = format!("[type |-> {}", self.sym(*s));
                let mut tys = vec![];
                for (i, (e, t)) in fields.iter().enumerate() {
                    let place = match want.map(present) {
                        Some(Ty::Union(vs)) => vs.iter().find(|v| v.0 == *s),
                        _ => None,
                    };
                    let place = place.and_then(|v| v.1.get(i)).map(|f| &f.1);
                    let name = self.m.variant_fields[s][i];
                    let x = self.part((name, e, t), checked && place == Some(t), cx)?;
                    out += &format!(", {} |-> {}", self.variant_field(*s, i), x.s);
                    tys.push((self.m.variant_fields[s][i], x.ty));
                }
                X::tight(out + "]", Ty::Union(Arc::new(vec![(*s, tys)])))
            }
            K::Record(fields) => {
                let mut out = vec![];
                let mut tys = vec![];
                for (i, (n, e, t)) in fields.iter().enumerate() {
                    let place = match want.map(present) {
                        Some(Ty::Record(fs)) => fs.get(i).map(|f| &f.1),
                        _ => None,
                    };
                    let x = self.part((*n, e, t), checked && place == Some(t), cx)?;
                    out.push(format!("{} |-> {}", self.field_name(*n), x.s));
                    tys.push((*n, x.ty));
                }
                X::tight(format!("[{}]", out.join(", ")), Ty::Record(Arc::new(tys)))
            }
            K::Tuple(xs) => {
                let xs = self.exprs(xs, cx)?;
                let ty = Ty::Tuple(xs.iter().map(|x| x.ty.clone()).collect());
                X::tight(format!("<<{}>>", list(&xs)), ty)
            }
            K::List(xs) | K::Set(xs) => {
                let want = match want.map(present) {
                    Some(Ty::Set(t) | Ty::List(t, _)) => Some(&**t),
                    _ => None,
                };
                let mut out = vec![];
                let mut ty = nothing();
                for x in xs {
                    cx.checked = checked;
                    let x = self.expr(x, cx, want)?;
                    let x = self.placed(x, want);
                    ty = self.kept(&ty, &x.ty, span)?;
                    out.push(x);
                }
                let (n, ty) = (xs.len(), Box::new(ty));
                match &e.k {
                    K::Set(_) => {
                        let out: Vec<_> = out.iter().map(|x| element_text(&x.s)).collect();
                        X::tight(format!("{{{}}}", out.join(", ")), Ty::Set(ty))
                    }
                    _ => X::tight(format!("<<{}>>", list(&out)), Ty::List(ty, n)),
                }
            }
            K::MapLit(kvs) => {
                let want = match want.map(present) {
                    Some(Ty::Map(_, t)) => Some(&**t),
                    _ => None,
                };
                let mut out = vec![];
                let (mut kt, mut vt) = (nothing(), nothing());
                // In TLA+ the first of two equal keys counts, not the last.
                for (k, v) in kvs.iter().rev() {
                    let k = self.expr(k, cx, None)?;
                    cx.checked = checked;
                    let v = self.expr(v, cx, want)?;
                    let v = self.placed(v, want);
                    kt = self.kept(&kt, &k.ty, span)?;
                    vt = self.kept(&vt, &v.ty, span)?;
                    out.push((k, v));
                }
                let ty = Ty::Map(Box::new(kt), Box::new(vt));
                X::new(self.pairs(&out), OPERATOR, ty)
            }
            K::Comprehension {
                kind,
                element,
                value,
                binds,
                domain,
                filter,
            } => {
                let depth = cx.bound.len();
                let x = self.comprehension(
                    *kind,
                    (element, value.as_deref()),
                    binds,
                    domain,
                    filter.as_deref(),
                    cx,
                );
                cx.bound.truncate(depth);
                x?
            }
            K::Quant {
                kind,
                binds,
                domain,
                filter,
                body,
            } => {
                let depth = cx.bound.len();
                let x = self.quantifier(*kind, binds, domain, filter.as_deref(), body, cx);
                cx.bound.truncate(depth);
                x?
            }
            K::IsAt(who, label) => {
                let who = self.expr(who, cx, None)?;
                let Ty::Actor { actor, .. } = *present(&who.ty) else {
                    return fail("it is not clear which actor this is");
                };
                let a = &self.m.actors[actor as usize];
                let places = a.process.as_ref().and_then(|p| p.labels.get(label));
                let (Some(places), Some(pc)) = (places, a.pc) else {
                    return fail("this actor has no such step");
                };
                let at: BTreeSet<String> = places
                    .iter()
                    .map(|p| quoted(&self.steps[&(actor, *p)]))
                    .collect();
                let at: Vec<String> = at.into_iter().collect();
                let pc = self.read_own(actor, pc, &who.s, cx).atom();
                let here = match at.as_slice() {
                    [one] => format!("{pc} = {one}"),
                    many => format!("{pc} \\in {{{}}}", many.join(", ")),
                };
                let here = match a.alive {
                    None => bool_x(here, COMPARE),
                    Some(alive) => {
                        let alive = self.read_own(actor, alive, &who.s, cx).atom();
                        bool_x(format!("{alive} /\\ {here}"), AND)
                    }
                };
                match a.single {
                    true => self.if_there(&who, here),
                    false => here,
                }
            }
            K::IsDone(who) => {
                let who = self.expr(who, cx, None)?;
                let Ty::Actor { actor, .. } = *present(&who.ty) else {
                    return fail("it is not clear which actor this is");
                };
                let done = self.done(actor, &who.s, cx);
                let actor = &self.m.actors[actor as usize];
                // Without a process nothing looks up the copy.
                let never = actor.alive.is_none() && actor.pc.is_none();
                match actor.single || never {
                    true if never && who.s.contains("Assert") => {
                        let looks = format!("{} \\in {{}}", who.at(OPERATOR));
                        self.if_there(&who, bool_x(looks, COMPARE))
                    }
                    true => self.if_there(&who, done),
                    false => done,
                }
            }
            K::Expired(t) => {
                let t = self.expr(t, cx, None)?;
                self.number(&t, span)?;
                bool_x(format!("{} = 0", t.at(OPERATOR)), COMPARE)
            }
            K::Was(x) => {
                let before = cx.view.before();
                let view = std::mem::replace(&mut cx.view, before);
                let x = self.expr(x, cx, want);
                cx.view = view;
                x?
            }
            K::LastStep(p) => {
                if matches!(**p, EventPat::Progress) {
                    return Ok(X::tight(cx.view.progress.clone(), Ty::Bool));
                }
                let depth = cx.bound.len();
                let ev = self.binder(cx, "e");
                let events = cx.view.events.clone();
                // The names in the pattern mean nothing after it.
                let locals = cx.locals.clone();
                let test = self.event(p, &ev, cx)?;
                cx.locals = locals;
                cx.bound.truncate(depth);
                let elems = self.helper(Helper::Elems);
                bool_x(format!("\\E {ev} \\in {elems}({events}): {}", test.s), OPEN)
            }
            K::Fold {
                result,
                first,
                binds,
                domain,
                filter,
                body,
            } => self.fold(*result, first, (binds, domain, filter.as_deref()), body, cx)?,
            K::Enabled(p) => self.enabled(p, cx, span)?,
            K::Queue(..) => {
                let queue = self.queue_of(e, cx)?;
                match (self.is_bag(e), queue.ty.clone()) {
                    // Those who need to know how often a message waits ask
                    // `bag` first.
                    (true, Ty::List(t, _)) => {
                        X::tight(format!("BagToSet({})", queue.s), Ty::Set(t))
                    }
                    _ => queue,
                }
            }
        })
    }

    /// Whether `e` is a channel whose messages have no order. The compiler
    /// lets it stand only where a collection is asked for its members, itself
    /// or in a `was`.
    fn is_bag(&self, e: &E) -> bool {
        match &e.k {
            K::Was(e) => self.is_bag(e),
            K::Queue(c, _) => {
                let base = self.m.channels[*c as usize].base;
                self.vars[self.slots[base as usize].0].bag
            }
            _ => false,
        }
    }

    /// The bag of the messages, if `e` is a channel without an order.
    fn bag(&mut self, e: &E, cx: &mut Cx) -> R<Option<X>> {
        match &e.k {
            _ if !self.is_bag(e) => Ok(None),
            K::Was(e) => {
                let before = cx.view.before();
                let view = std::mem::replace(&mut cx.view, before);
                let bag = self.bag(e, cx);
                cx.view = view;
                bag
            }
            _ => self.queue_of(e, cx).map(Some),
        }
    }

    /// The variable for the channel or queue `e`: a sequence, or a bag.
    fn queue_of(&mut self, e: &E, cx: &mut Cx) -> R<X> {
        let K::Queue(c, copy) = &e.k else {
            unreachable!("only a channel has messages");
        };
        let ch = &self.m.channels[*c as usize];
        let (base, per) = (ch.base, ch.per);
        let (var, _) = self.slots[base as usize];
        let who = match (copy, per) {
            (Some(i), Some(a)) => {
                let i = self.expr(i, cx, None)?;
                Some((
                    self.copy_at(a, i, e.span)?,
                    self.m.actors[a as usize].single,
                ))
            }
            _ => None,
        };
        let key = who.as_ref().filter(|(_, single)| !single);
        let key = key.map(|(who, _)| who.s.as_str());
        let queue = self.read(var, key, cx.view.cur, &cx.view.changes);
        // Without copies nothing else would notice a wrong one.
        Ok(match &who {
            Some((who, true)) => self.if_there(who, queue),
            _ => queue,
        })
    }

    /// The copy of actor `a` with the number or key `i`.
    pub fn copy_at(&mut self, a: u32, i: X, span: Span) -> R<X> {
        let ty = self.copy_ty(a);
        let actor = &self.m.actors[a as usize];
        let known = match (&i.ty, &actor.keys) {
            (Ty::Actor { actor: b, .. }, _) => a == *b,
            (_, Some(keys)) => fits(self.m, &i.ty, &one_of(keys.iter().cloned())),
            _ => fits(self.m, &i.ty, &Ty::Range(1, actor.copies.into())),
        };
        if known {
            return Ok(X { ty, ..i });
        }
        if matches!(present(&i.ty), Ty::Actor { actor: b, .. } if a != *b) {
            return Err(super::Why::new(span, "this is a copy of another actor"));
        }
        // Variables of a single actor say nothing about the copy, so whoever
        // uses one asks first whether it is there.
        let ty = match actor.single {
            true => Ty::Optional(Box::new(ty)),
            false => ty,
        };
        let test = format!("{} \\in {}", i.at(OPERATOR), self.copies(a));
        let msg = format!("there is no such copy of {}", actor.name);
        Ok(or_fail(&test, &i, &msg, ty))
    }

    /// Whether a copy has finished its process (or is an unused pool copy).
    pub fn done(&mut self, a: u32, copy: &str, cx: &Cx) -> X {
        let actor = &self.m.actors[a as usize];
        let ended = actor.pc.map(|pc| {
            let pc = self.read_own(a, pc, copy, cx).atom();
            format!("{pc} = \"Done\"")
        });
        match (actor.alive, ended) {
            (None, None) => X::tight("FALSE", Ty::Bool),
            (None, Some(e)) => bool_x(e, COMPARE),
            // A pool copy goes back to its pool as soon as it ends.
            (Some(alive), _) => {
                let alive = self.read_own(a, alive, copy, cx).atom();
                bool_x(format!("~{alive}"), NOT)
            }
        }
    }

    pub fn field(&mut self, x: X, f: Sym, cx: &Cx, span: Span) -> R<X> {
        let name = self.m.syms.name(f);
        let missing = || super::Why::new(span, format!("this has no field `{name}`"));
        match types::plain(self.m, &x.ty).as_ref().map(present) {
            Some(Ty::Record(fs)) => {
                let (_, t) = fs.iter().find(|(n, _)| *n == f).ok_or_else(missing)?;
                let s = format!("{}.{}", x.atom(), self.field_name(f));
                Ok(X::tight(s, t.clone()))
            }
            Some(Ty::Union(vs)) => {
                let mut found: Vec<(Sym, String, Ty)> = vec![];
                for (v, fs) in vs.iter() {
                    if let Some(i) = fs.iter().position(|(n, _)| *n == f) {
                        found.push((*v, self.variant_field(*v, i), fs[i].1.clone()));
                    }
                }
                let (_, first, mut ty) = found.first().cloned().ok_or_else(missing)?;
                for (_, _, t) in &found {
                    ty = self.kept(&ty, t, span)?;
                }
                if found.iter().any(|(_, n, _)| *n != first) {
                    return Err(super::Why::new(
                        span,
                        format!("`{name}` holds different kinds of values in different messages"),
                    ));
                }
                Ok(X::tight(format!("{}.{first}", x.atom()), ty))
            }
            Some(Ty::Actor { actor, copies }) => {
                let a = &self.m.actors[*actor as usize];
                if name == "id" {
                    let ty = match &a.keys {
                        Some(keys) => one_of(keys.iter().cloned()),
                        None => Ty::Range(1, *copies as i64),
                    };
                    return Ok(self.if_there(&x, X { ty, ..x.clone() }));
                }
                let var = *a.var_index.get(&f).ok_or_else(missing)?;
                let own = self.read_own(*actor, var, &x.s, cx);
                // Without copies nothing else would notice that `x` is `none`.
                Ok(match a.single {
                    true => self.if_there(&x, own),
                    false => own,
                })
            }
            // Of an element of `{}`, which TLC never looks at.
            Some(t) if types::is_nothing(t) => Ok(X::tight(
                format!("{}.{}", x.atom(), self.field_name(f)),
                nothing(),
            )),
            _ => {
                let msg = format!("this may be a value without a field `{name}`");
                Err(super::Why::new(span, msg))
            }
        }
    }

    /// `x[i]`, counting lists and tuples from 0 as Qedo does.
    pub fn element(&self, x: X, i: &X, span: Span) -> R<X> {
        let (at, ty) = match types::plain(self.m, &x.ty).as_ref().map(present) {
            Some(Ty::Map(k, t)) => {
                self.takes(&i.ty, k, span)?;
                (format!("[{}]", i.s), (**t).clone())
            }
            Some(Ty::List(t, _)) => {
                self.number(i, span)?;
                (place(i), (**t).clone())
            }
            Some(Ty::Tuple(ts)) => {
                self.number(i, span)?;
                let one = i.s.parse::<usize>().ok().and_then(|n| ts.get(n).cloned());
                let ty = match one {
                    Some(t) => t,
                    None => ts
                        .iter()
                        .try_fold(nothing(), |a, b| self.kept(&a, b, span))?,
                };
                (place(i), ty)
            }
            // An element of `{}`, which TLC never looks at.
            _ => (format!("[{}]", i.s), nothing()),
        };
        Ok(X::tight(x.atom() + &at, ty))
    }

    fn binary(
        &mut self,
        op: BinaryOp,
        (a, b): (&E, &E),
        cx: &mut Cx,
        want: Option<&Ty>,
        span: Span,
    ) -> R<X> {
        use BinaryOp::*;
        match op {
            And | Or | Implies => {
                let (sign, level) = match op {
                    And => ("/\\", AND),
                    Or => ("\\/", OR),
                    _ => ("=>", IMPLIES),
                };
                let x = self.expr(a, cx, None)?;
                let y = self.expr(b, cx, None)?;
                // `/\` and `\/` do not mix without brackets, nor does `=>`
                // chain.
                let side = |x: &X| match op != Implies && x.level == level {
                    true => x.s.clone(),
                    false => x.at(NOT),
                };
                return Ok(bool_x(format!("{} {sign} {}", side(&x), side(&y)), level));
            }
            Eq | Ne => {
                let (x, y) = (self.expr(a, cx, None)?, self.expr(b, cx, None)?);
                let (x, y) = (self.as_map(&x, &y.ty), self.as_map(&y, &x.ty));
                let kinds = (types::plain(self.m, &x.ty), types::plain(self.m, &y.ty));
                // A set and a map are equal only if both are empty.
                let pair = match kinds {
                    (Some(Ty::Set(_)), Some(Ty::Map(..))) => Some((&x, &y)),
                    (Some(Ty::Map(..)), Some(Ty::Set(_))) => Some((&y, &x)),
                    _ => None,
                };
                if let Some((set, map)) = pair {
                    let (set, map) = (set.at(OPERATOR), map.atom());
                    let both = bool_x(format!("{set} = {{}} /\\ DOMAIN {map} = {{}}"), AND);
                    return Ok(match op {
                        Eq => both,
                        _ => bool_x(format!("~{}", both.atom()), NOT),
                    });
                }
                self.joined(&x.ty, &y.ty, span)?;
                let sign = if op == Eq { "=" } else { "#" };
                let s = format!("{} {sign} {}", x.at(OPERATOR), y.at(OPERATOR));
                return Ok(bool_x(s, COMPARE));
            }
            _ => {}
        }
        let mut x = self.expr(a, cx, None)?;
        let mut y = self.expr(b, cx, None)?;
        let set = types::plain(self.m, &y.ty).is_some_and(|t| matches!(present(&t), Ty::Set(_)));
        if matches!(op, Subset | Intersect) || op == Sub && set {
            // Where one side is empty, TLC does not look at the other.
            for side in [&mut x, &mut y] {
                if let Ty::Optional(ty) = side.ty.clone() {
                    let test = format!("{} # none", side.at(OPERATOR));
                    *side = or_fail(&test, side, "there is no set here", *ty);
                }
            }
        }
        let sign = |s: &str| format!("{} {s} {}", x.at(OPERATOR), y.at(OPERATOR));
        let nums = (
            numbers(present(&x.ty)).flatten(),
            numbers(present(&y.ty)).flatten(),
        );
        let over = |f: &dyn Fn(i64, i64) -> Option<i64>| -> Ty {
            let (Some((a, b)), Some((c, d))) = nums else {
                return Ty::Int;
            };
            let ends: Option<Vec<i64>> = [(a, c), (a, d), (b, c), (b, d)]
                .iter()
                .map(|&(p, q)| f(p, q))
                .collect();
            range(ends.and_then(|e| Some((*e.iter().min()?, *e.iter().max()?))))
        };
        let kind = types::plain(self.m, &y.ty);
        let kind = kind.as_ref().map(present);
        let lists = matches!(
            (op, kind),
            (Add, Some(Ty::List(..))) | (Sub, Some(Ty::Set(_)))
        );
        if op == Sub && matches!(kind, Some(Ty::Map(..))) {
            // `s - {}`, where `{}` is a map.
            self.joined(&x.ty, &y.ty, span)?;
        }
        let open = self.guessed && [&x, &y].iter().all(|x| types::is_nothing(&x.ty));
        if open && matches!(op, Add | Sub) {
            // Numbers or collections: the next round knows.
            return Ok(X::tight("none", nothing()));
        }
        if matches!(op, Add | Sub | Mul | Div | Mod | Range) && !lists {
            self.number(&x, span)?;
            self.number(&y, span)?;
        }
        let op2 = |s: &str, ty: Ty| X::new(format!("{} {s} {}", x.atom(), y.atom()), OPERATOR, ty);
        Ok(match op {
            Lt | Le | Gt | Ge => {
                let sizes = |t: &Ty| match types::plain(self.m, t).as_ref().map(present) {
                    Some(Ty::Tuple(ts)) => ts.iter().all(|t| numbers(t).is_some()),
                    t => t.is_some_and(|t| numbers(t).is_some() || types::is_nothing(t)),
                };
                if !(sizes(&x.ty) && sizes(&y.ty)) {
                    return Err(super::Why::new(span, "these have no size to compare"));
                }
                if numbers(present(&x.ty)).is_some() && numbers(present(&y.ty)).is_some() {
                    let s = match op {
                        Lt => "<",
                        Le => "<=",
                        Gt => ">",
                        _ => ">=",
                    };
                    return Ok(bool_x(sign(s), COMPARE));
                }
                let ty = self.joined(&x.ty, &y.ty, span)?;
                let (x, y) = (x.atom(), y.atom());
                match op {
                    Lt => self.less(&ty, &x, &y, span)?,
                    Gt => self.less(&ty, &y, &x, span)?,
                    Le => bool_x(format!("~{}", self.less(&ty, &y, &x, span)?.atom()), NOT),
                    _ => bool_x(format!("~{}", self.less(&ty, &x, &y, span)?.atom()), NOT),
                }
            }
            In | NotIn => {
                if let Some(Ty::Set(t) | Ty::Map(t, _) | Ty::List(t, _)) = kind {
                    // Keys, in a set or of a map, have the copies too, but not
                    // the reverse.
                    let copy = matches!(present(&x.ty), Ty::Actor { .. });
                    let list = matches!(kind, Some(Ty::List(..))) || self.is_bag(b);
                    let top = copy || list;
                    self.joined_in(&x.ty, t, top, span)?;
                }
                match kind {
                    Some(Ty::Set(_)) => {
                        let s = if op == In { "\\in" } else { "\\notin" };
                        bool_x(sign(s), COMPARE)
                    }
                    Some(Ty::Map(..)) => {
                        let s = if op == In { "\\in" } else { "\\notin" };
                        bool_x(
                            format!("{} {s} DOMAIN {}", x.at(OPERATOR), y.atom()),
                            COMPARE,
                        )
                    }
                    Some(Ty::List(..)) => {
                        let s = if op == In { "\\in" } else { "\\notin" };
                        let elems = self.helper(Helper::Elems);
                        bool_x(format!("{} {s} {elems}({})", x.at(OPERATOR), y.s), COMPARE)
                    }
                    _ => return Err(super::Why::new(span, "it is not clear what this looks in")),
                }
            }
            Subset => {
                self.joined(&x.ty, &y.ty, span)?;
                bool_x(sign("\\subseteq"), COMPARE)
            }
            Union => {
                let (x, y) = (&self.placed(x.clone(), want), &self.placed(y.clone(), want));
                op2("\\cup", self.joined(&x.ty, &y.ty, span)?)
            }
            Intersect => {
                let ty = self.joined(&x.ty, &y.ty, span)?;
                op2("\\cap", ty)
            }
            Sub if matches!(kind, Some(Ty::Set(_))) => {
                self.joined(&x.ty, &y.ty, span)?;
                op2("\\", x.ty.clone())
            }
            Add if matches!(kind, Some(Ty::List(..))) => {
                let (to, by) = (self.placed(x.clone(), want), self.placed(y.clone(), want));
                let Ty::List(t, _) = self.joined(&to.ty, &by.ty, span)? else {
                    return Err(super::Why::new(span, "this adds a list to something else"));
                };
                let most = |t: &Ty| match types::plain(self.m, t) {
                    Some(Ty::List(_, n)) => n,
                    _ => usize::MAX,
                };
                let n = most(&x.ty).saturating_add(most(&y.ty));
                op2("\\o", Ty::List(t, n))
            }
            Add => op2("+", over(&|a, b| a.checked_add(b))),
            Sub => op2("-", over(&|a, b| a.checked_sub(b))),
            Mul => op2("*", over(&|a, b| a.checked_mul(b))),
            Range => {
                let ty = match nums {
                    (Some((lo, _)), Some((_, hi))) if lo <= hi => Ty::Range(lo, hi),
                    (Some(_), Some(_)) => nothing(),
                    _ => Ty::Int,
                };
                X::new(
                    format!("{}..{}", x.atom(), y.atom()),
                    OPERATOR,
                    Ty::Set(Box::new(ty)),
                )
            }
            Mod => {
                // The result is never negative, whatever the signs.
                let ty = match nums.1 {
                    Some((lo, hi)) => Ty::Range(0, lo.abs().max(hi.abs()).max(1) - 1),
                    None => Ty::Int,
                };
                match nums.1 {
                    Some((1.., _)) => op2("%", ty),
                    _ => {
                        let abs = self.helper(Helper::Abs);
                        X::new(format!("{} % {abs}({})", x.atom(), y.s), OPERATOR, ty)
                    }
                }
            }
            Div => match nums {
                (Some((0.., hi)), Some((1.., _))) => op2("\\div", Ty::Range(0, hi)),
                _ => {
                    // TLA+ rounds down, Qedo towards zero.
                    let ty = nums.0.map(|(lo, hi)| {
                        let most = lo.abs().max(hi.abs());
                        (-most, most)
                    });
                    let quot = self.helper(Helper::Quot);
                    X::tight(format!("{quot}({}, {})", x.s, y.s), range(ty))
                }
            },
            _ => return Err(super::Why::new(span, "this operator has no value here")),
        })
    }

    /// Whether `a` comes before `b` in the order Qedo goes through a set.
    pub fn less(&mut self, ty: &Ty, a: &str, b: &str, span: Span) -> R<X> {
        let ty = types::plain(self.m, ty);
        let less = format!("{a} < {b}");
        Ok(match ty.as_ref() {
            Some(t) if numbers(t).is_some() || types::is_nothing(t) => bool_x(less, COMPARE),
            Some(Ty::Bool) => bool_x(format!("~{a} /\\ {b}"), AND),
            Some(Ty::OneOf(s)) if matches!(s.first(), Some(Value::Bool(_))) => {
                bool_x(format!("~{a} /\\ {b}"), AND)
            }
            Some(Ty::OneOf(_)) => {
                let before = self.helper(Helper::Before);
                bool_x(format!("{before}({a}, {b})"), TIGHT)
            }
            Some(Ty::Actor { actor, .. }) => match &self.m.actors[*actor as usize].keys {
                Some(keys) => self.less(&one_of(keys.iter().cloned()), a, b, span)?,
                None => bool_x(less, COMPARE),
            },
            Some(Ty::Tuple(ts)) => {
                let mut out: Option<X> = None;
                for (i, t) in ts.iter().enumerate().rev() {
                    let (p, q) = (format!("{a}[{}]", i + 1), format!("{b}[{}]", i + 1));
                    let here = self.less(t, &p, &q, span)?;
                    out = Some(match out {
                        None => here,
                        Some(rest) => bool_x(
                            format!("{} \\/ ({p} = {q} /\\ {})", here.at(OR), rest.at(NOT)),
                            OR,
                        ),
                    });
                }
                out.unwrap_or_else(|| X::tight("FALSE", Ty::Bool))
            }
            _ => {
                return Err(super::Why::new(
                    span,
                    "this depends on the order of values that are not numbers or names",
                ))
            }
        })
    }

    /// The members of set `s` as a sequence, in the order Qedo goes through
    /// them (backwards with `back`).
    fn sorted(&mut self, s: &str, ty: &Ty, back: bool, cx: &mut Cx, span: Span) -> R<String> {
        let depth = cx.bound.len();
        let a = self.binder(cx, "a");
        let b = self.binder(cx, "b");
        cx.bound.truncate(depth);
        let (x, y) = if back { (&b, &a) } else { (&a, &b) };
        let less = self.less(ty, x, y, span)?;
        let sorted = self.helper(Helper::Sorted);
        Ok(format!("{sorted}({s}, LAMBDA {a}, {b}: {})", less.s))
    }

    fn call(&mut self, id: u32, args: &[E], cx: &mut Cx, span: Span) -> R<X> {
        let args = self.exprs(args, cx)?;
        let def = &self.m.defs[id as usize];
        let reads = self.reads(id);
        let plain = !reads.step
            && match cx.view.cur {
                Src::Now => reads.vars.iter().all(|v| !cx.view.changes.contains_key(v)),
                _ => reads.vars.is_empty(),
            };
        if plain {
            return self.operator(id, args, cx, span);
        }
        // The definition is needed in another state than the current one.
        self.spend(span)?;
        if cx.depth > 20 {
            return Err(super::Why::new(
                span,
                format!(
                    "`{}` is needed in another state than the current one, and calls too many others or itself",
                    def.name
                ),
            ));
        }
        let mut inner = Cx::new(cx.view.clone(), cx.me.clone(), &def.names);
        inner.bound = cx.bound.clone();
        inner.depth = cx.depth + 1;
        inner.pending = args.iter().map(|a| a.s.clone()).collect();
        let mut lets = String::new();
        for (l, a) in args.into_iter().enumerate() {
            let l = l as Local;
            if a.level == TIGHT && a.s.len() < 30 {
                inner.set(l, a);
            } else {
                let name = self.bind(&mut inner, l, a.ty.clone());
                lets += &format!("{name} == {} ", a.s);
            }
        }
        inner.pending.clear();
        let body = self.expr(&def.body, &mut inner, None)?;
        if lets.is_empty() {
            return Ok(body);
        }
        Ok(X::new(format!("LET {lets}IN {}", body.s), OPEN, body.ty))
    }

    /// Like `over`, but several names are one tuple. With `again`, the set is
    /// also written where the names are bound.
    fn tuples(
        &mut self,
        binds: &[Local],
        domain: &E,
        again: bool,
        cx: &mut Cx,
    ) -> R<(String, String, Ty)> {
        let (names, set, ty) = self.over(binds, domain, again, cx)?;
        Ok(match binds {
            [_] => (names, set, ty),
            many => {
                let sets = vec![format!("({set})"); many.len()].join(" \\X ");
                let ty = Ty::Tuple(vec![ty; many.len()]);
                (format!("<<{names}>>"), sets, ty)
            }
        })
    }

    /// A comma-separated list of bound names in `domain`.
    fn over(
        &mut self,
        binds: &[Local],
        domain: &E,
        again: bool,
        cx: &mut Cx,
    ) -> R<(String, String, Ty)> {
        let d = self.expr(domain, cx, None)?;
        let text = if again { d.s.as_str() } else { "" };
        let (set, ty) = self.as_set(&d, domain.span)?;
        let names: Vec<String> = binds
            .iter()
            .map(|l| self.bind_around(cx, *l, ty.clone(), text))
            .collect();
        Ok((names.join(", "), set.at(OPERATOR), ty))
    }

    /// What `x in …` goes through, as a set, and the type of its members.
    pub fn as_set(&mut self, d: &X, span: Span) -> R<(X, Ty)> {
        match types::plain(self.m, &d.ty).as_ref().map(present) {
            Some(Ty::Set(t)) => Ok((d.clone(), (**t).clone())),
            Some(Ty::Map(k, _)) => {
                let ty = Ty::Set(k.clone());
                Ok((
                    X::new(format!("DOMAIN {}", d.atom()), OPERATOR, ty),
                    (**k).clone(),
                ))
            }
            Some(Ty::List(t, _)) => {
                let elems = self.helper(Helper::Elems);
                let ty = Ty::Set(t.clone());
                Ok((X::tight(format!("{elems}({})", d.s), ty), (**t).clone()))
            }
            _ => Err(super::Why::new(
                span,
                "it is not clear what this goes through",
            )),
        }
    }

    /// Binds names to every combination of elements, keeping count of equal
    /// ones: the bound pattern, the set it is in, what to define first, and
    /// how many there may be.
    fn each(
        &mut self,
        binds: &[Local],
        domain: &E,
        cx: &mut Cx,
    ) -> R<(String, String, String, Ty)> {
        let bag = self.bag(domain, cx)?;
        let d = match bag.clone() {
            Some(bag) => bag,
            None => self.expr(domain, cx, None)?,
        };
        let kind = types::plain(self.m, &d.ty);
        let count = count(kind.as_ref().map(present), binds.len());
        let (names, set, lets) = match kind.as_ref().map(present) {
            Some(Ty::List(t, _)) => {
                let mut names = vec![];
                let mut lets = String::from("LET ");
                for l in binds {
                    let i = self.binder_around(cx, "i", &d.s);
                    let x = self.bind_around(cx, *l, (**t).clone(), &d.s);
                    lets += &match bag {
                        Some(_) => format!("{x} == {i}[1] "),
                        None => format!("{x} == {}[{i}] ", d.atom()),
                    };
                    names.push(i);
                }
                let set = match bag {
                    Some(_) => format!("{}({})", self.helper(Helper::Copies), d.s),
                    None => format!("DOMAIN {}", d.atom()),
                };
                (names, set, lets + "IN ")
            }
            _ => {
                let (set, ty) = self.as_set(&d, domain.span)?;
                let bind = |l: &Local| self.bind_around(cx, *l, ty.clone(), &d.s);
                let names = binds.iter().map(bind);
                (names.collect(), set.at(OPERATOR), String::new())
            }
        };
        Ok(match names.as_slice() {
            [one] => (one.clone(), set, lets, count),
            many => {
                let set = format!("({set})");
                let sets = vec![set; many.len()].join(" \\X ");
                (format!("<<{}>>", many.join(", ")), sets, lets, count)
            }
        })
    }

    fn quantifier(
        &mut self,
        kind: QuantKind,
        binds: &[Local],
        domain: &E,
        filter: Option<&E>,
        body: &E,
        cx: &mut Cx,
    ) -> R<X> {
        match kind {
            QuantKind::All | QuantKind::Some => {
                let (names, set, _) = self.over(binds, domain, false, cx)?;
                let (sign, link) = match kind {
                    QuantKind::All => ("\\A", "=>"),
                    _ => ("\\E", "/\\"),
                };
                let filter = filter
                    .map(|f| self.text(f, NOT, cx))
                    .transpose()?
                    .map(|f| format!("{f} {link} "))
                    .unwrap_or_default();
                let level = if filter.is_empty() { OPEN } else { NOT };
                let body = self.text(body, level, cx)?;
                Ok(bool_x(
                    format!("{sign} {names} \\in {set}: {filter}{body}"),
                    OPEN,
                ))
            }
            QuantKind::Count | QuantKind::Sum => {
                let (name, set, lets, most) = self.each(binds, domain, cx)?;
                let count = kind == QuantKind::Count;
                let filter = filter.map(|f| self.text(f, NOT, cx)).transpose()?;
                let at = body.span;
                let body = self.expr(body, cx, None)?;
                if !count {
                    self.number(&body, at)?;
                }
                let s = match (count, filter) {
                    (true, f) => {
                        let f = f.map(|f| format!("{f} /\\ ")).unwrap_or_default();
                        let level = if f.is_empty() { OPEN } else { NOT };
                        let test = format!("{lets}{f}{}", body.at(level));
                        format!("Cardinality({{{name} \\in {set}: {test}}})")
                    }
                    (false, f) => {
                        let body = match f {
                            Some(f) => format!("IF {f} THEN {} ELSE 0", body.s),
                            None => body.s,
                        };
                        let sum = self.helper(Helper::Sum);
                        format!("{sum}([{name} \\in {set} |-> {lets}{body}])")
                    }
                };
                let ty = if count { most } else { Ty::Int };
                Ok(X::tight(s, ty))
            }
            QuantKind::Map => {
                if binds.len() > 1 {
                    return Err(super::Why::new(
                        domain.span,
                        "`map` with several names has no counterpart in TLA+",
                    ));
                }
                let (name, mut set, kt) = self.over(binds, domain, false, cx)?;
                if let Some(f) = filter {
                    set = format!("{{{name} \\in {set}: {}}}", self.text(f, OPEN, cx)?);
                }
                let v = self.expr(body, cx, None)?;
                let ty = Ty::Map(Box::new(kt), Box::new(v.ty));
                Ok(X::tight(format!("[{name} \\in {set} |-> {}]", v.s), ty))
            }
            QuantKind::Choose => {
                let (seq, ty, _) = self.in_order(binds, domain, cx)?;
                let x = self.bind_around(cx, binds[0], ty.clone(), &seq);
                let filter = filter.map(|f| self.text(f, NOT, cx)).transpose()?;
                let fits = match filter {
                    Some(f) => format!("{f} /\\ {}", self.text(body, NOT, cx)?),
                    None => self.text(body, OPEN, cx)?,
                };
                let first = self.helper(Helper::First);
                Ok(X::tight(format!("{first}({seq}, LAMBDA {x}: {fits})"), ty))
            }
            QuantKind::ForEach => Err(super::Why::new(
                domain.span,
                "`for each` only starts a property",
            )),
        }
    }

    fn comprehension(
        &mut self,
        kind: Comp,
        (element, value): (&E, Option<&E>),
        binds: &[Local],
        domain: &E,
        filter: Option<&E>,
        cx: &mut Cx,
    ) -> R<X> {
        if kind == Comp::List {
            return self.list_of(element, binds, domain, filter, cx);
        }
        let is = |e: &E, l: &Local| matches!(&e.k, K::Local(k) if k == l);
        let same = match (&element.k, binds) {
            (_, [b]) => is(element, b),
            (K::Tuple(es), _) => {
                es.len() == binds.len() && es.iter().zip(binds).all(|(e, b)| is(e, b))
            }
            _ => false,
        };
        let again = value.is_some() && !same;
        let (name, all, kt) = self.tuples(binds, domain, again, cx)?;
        let some = |w: &mut Self, name: &str, cx: &mut Cx| match filter {
            Some(f) => Ok(format!("{{{name} \\in {all}: {}}}", w.text(f, OPEN, cx)?)),
            None => Ok(all.clone()),
        };
        let set = some(self, &name, cx)?;
        let x = self.expr(element, cx, None)?;
        let Some(value) = value else {
            let ty = Ty::Set(Box::new(x.ty));
            return Ok(match same {
                true if filter.is_some() => X::tight(set, ty),
                true => X::new(set, OPERATOR, ty),
                false => {
                    let x = element_text(&x.s);
                    X::tight(format!("{{{x}: {name} \\in {set}}}"), ty)
                }
            });
        };
        let v = self.expr(value, cx, None)?;
        let ty = Ty::Map(Box::new(x.ty.clone()), Box::new(v.ty));
        if same {
            return Ok(X::tight(format!("[{name} \\in {set} |-> {}]", v.s), ty));
        }
        // Several elements may give the same key: the last one counts.
        let [l] = binds else {
            return Err(super::Why::new(
                element.span,
                "a map with several names has no counterpart in TLA+, unless its keys are just these names",
            ));
        };
        if !matches!(
            types::plain(self.m, &self.expr(domain, cx, None)?.ty),
            Some(Ty::Set(_))
        ) {
            return Err(super::Why::new(
                element.span,
                "a map made from a list has no counterpart in TLA+",
            ));
        }
        let later = self.bind_around(cx, *l, kt.clone(), &all);
        let y = self.expr(element, cx, None)?;
        let others = some(self, &later, cx)?;
        let less = self.less(&kt, &name, &later, element.span)?;
        let texts = format!("{set} {others} {} {}", x.s, y.s);
        let key = self.binder_around(cx, "k", &texts);
        let last = format!(
            "CHOOSE {name} \\in {set}: {} = {key} /\\ \\A {later} \\in {others}: {} = {key} => ~{}",
            x.at(OPERATOR),
            y.at(OPERATOR),
            less.atom()
        );
        // The name is bound again by the definition of the element.
        let again = self.bind(cx, *l, kt);
        let v = self.expr(value, cx, None)?;
        Ok(X::tight(
            format!(
                "[{key} \\in {{{}: {name} \\in {set}}} |-> LET {again} == {last} IN {}]",
                element_text(&x.s),
                v.s
            ),
            ty,
        ))
    }

    /// These values as a sequence, unless that takes too much space.
    fn written_out(&mut self, all: &[Value], cx: &mut Cx) -> Option<String> {
        let ints = all.iter().map(|v| match v {
            Value::Int(i) => Some(*i),
            _ => None,
        });
        let ints: Option<Vec<i64>> = ints.collect();
        let row = ints.filter(|ns| ns.len() > 3 && ns.windows(2).all(|w| w[1] - w[0] == 1));
        if let Some(row) = row {
            let depth = cx.bound.len();
            let i = self.binder(cx, "i");
            cx.bound.truncate(depth);
            let n = match row[0] - 1 {
                0 => i.clone(),
                more @ 1.. => format!("{i} + {more}"),
                less => format!("{i} - {}", -less),
            };
            return Some(format!("[{i} \\in 1..{} |-> {n}]", row.len()));
        }
        if !(1..=WRITTEN_OUT).contains(&all.len()) {
            return None;
        }
        let all: Vec<X> = all.iter().map(|v| self.value(v)).collect();
        Some(format!("<<{}>>", list(&all)))
    }

    /// The elements of `domain` as a sequence, in the order Qedo goes through
    /// them, their type and how many there may be. Several names go through
    /// tuples.
    fn in_order(&mut self, binds: &[Local], domain: &E, cx: &mut Cx) -> R<(String, Ty, usize)> {
        let d = self.expr(domain, cx, None)?;
        // The order of a set that never changes is known now.
        if let ([_], Ty::Set(ty)) = (binds, &d.ty) {
            let all = self.fixed(domain).unwrap_or_default();
            if let Some(seq) = self.written_out(&all, cx) {
                return Ok((seq, (**ty).clone(), all.len()));
            }
        }
        let kind = types::plain(self.m, &d.ty);
        Ok(match (kind.as_ref().map(present), binds) {
            (Some(Ty::List(t, n)), [_]) => (d.atom(), (**t).clone(), *n),
            (Some(Ty::List(..)), _) => {
                return Err(super::Why::new(
                    domain.span,
                    "going through pairs of a list has no counterpart in TLA+",
                ))
            }
            (_, [_]) => {
                let (set, ty) = self.as_set(&d, domain.span)?;
                let most = ty.values().map_or(usize::MAX, |vs| vs.len());
                (self.sorted(&set.s, &ty, false, cx, domain.span)?, ty, most)
            }
            (_, many) => {
                let (set, ty) = self.as_set(&d, domain.span)?;
                let sets = vec![format!("({})", set.s); many.len()].join(" \\X ");
                let ty = Ty::Tuple(vec![ty; many.len()]);
                let most = ty.values().map_or(usize::MAX, |vs| vs.len());
                (self.sorted(&sets, &ty, false, cx, domain.span)?, ty, most)
            }
        })
    }

    /// A name for an element of type `ty`. Several names are places of a tuple.
    fn bind_element(&mut self, binds: &[Local], ty: &Ty, cx: &mut Cx) -> String {
        if let [l] = binds {
            return self.bind(cx, *l, ty.clone());
        }
        let name = self.binder(cx, "t");
        let Ty::Tuple(ts) = ty else {
            unreachable!("several names go through tuples")
        };
        for (i, (l, t)) in binds.iter().zip(ts).enumerate() {
            cx.set(*l, X::tight(format!("{name}[{}]", i + 1), t.clone()));
        }
        name
    }

    /// `fold t from e for x in S where P: f(t, x)`.
    fn fold(
        &mut self,
        result: Local,
        first: &E,
        (binds, domain, filter): (&[Local], &E, Option<&E>),
        body: &E,
        cx: &mut Cx,
    ) -> R<X> {
        let first_at = first.span;
        let first = self.expr(first, cx, None)?;
        let (seq, of, _) = self.in_order(binds, domain, cx)?;
        let step = |w: &mut Self, cx: &mut Cx, ty: &Ty| -> R<(String, Ty)> {
            let depth = cx.bound.len();
            let t = w.bind(cx, result, ty.clone());
            let x = w.bind_element(binds, &of, cx);
            let filter = filter.map(|f| w.expr(f, cx, None)).transpose()?;
            let y = w.expr(body, cx, None)?;
            cx.bound.truncate(depth);
            // `{}` may turn out to be a map.
            let y = w.as_map(&y, ty);
            let before = w.as_map(&X::tight("", ty.clone()), &y.ty).ty;
            let both = w.kept(&before, &y.ty, body.span)?;
            let y = match filter {
                Some(f) => format!("IF {} THEN {} ELSE {t}", f.s, y.s),
                None => y.s,
            };
            Ok((format!("LAMBDA {t}, {x}: {y}"), both))
        };
        // The kind of the result so far is known once it stays the same. What
        // was written for another kind is dropped.
        let mut ty = self.widen(&first.ty);
        for _ in 0..KINDS {
            let mut trial = self.clone();
            let (step, now) = step(&mut trial, &mut cx.clone(), &ty)?;
            let now = self.widen(&now);
            if now == ty {
                *self = trial;
                let first = self.as_map(&first, &ty);
                let fold = self.helper(Helper::Fold);
                let text = format!("{fold}({seq}, {}, {step})", first.s);
                return Ok(X::tight(text, ty));
            }
            self.fuel = trial.fuel;
            ty = now;
        }
        Err(super::Why::new(
            first_at,
            "it is not clear what kind of value this `fold` gives back",
        ))
    }

    /// `[f(x) for x in S if P]`: goes through the elements in order.
    fn list_of(
        &mut self,
        element: &E,
        binds: &[Local],
        domain: &E,
        filter: Option<&E>,
        cx: &mut Cx,
    ) -> R<X> {
        let (mut seq, ty, most) = self.in_order(binds, domain, cx)?;
        if let Some(f) = filter {
            let x = self.bind_element(binds, &ty, cx);
            let f = self.expr(f, cx, None)?;
            seq = format!("SelectSeq({seq}, LAMBDA {x}: {})", f.s);
        }
        if matches!((&element.k, binds), (K::Local(l), [b]) if l == b) {
            return Ok(X::tight(seq, Ty::List(Box::new(ty), most)));
        }
        let name = self.binder(cx, "s");
        let i = self.binder(cx, "i");
        let x = self.bind_element(binds, &ty, cx);
        let y = self.expr(element, cx, None)?;
        Ok(X::new(
            format!(
                "LET {name} == {seq} IN [{i} \\in DOMAIN {name} |-> LET {x} == {name}[{i}] IN {}]",
                y.s
            ),
            OPEN,
            Ty::List(Box::new(y.ty), most),
        ))
    }

    fn builtin(
        &mut self,
        b: Builtin,
        args: &[E],
        cx: &mut Cx,
        want: Option<&Ty>,
        span: Span,
    ) -> R<X> {
        use Builtin::*;
        let unclear = || super::Why::new(span, "it is not clear what kind of collection this is");
        if let (Len, [e]) = (b, args) {
            if let Some(bag) = self.bag(e, cx)? {
                let most = count(Some(&bag.ty), 1);
                return Ok(X::tight(format!("BagCardinality({})", bag.s), most));
            }
        }
        let xs = self.exprs(args, cx)?;
        let x = &xs[0];
        let kind = types::plain(self.m, &x.ty);
        let kind = kind.as_ref().map(present);
        Ok(match b {
            Len => match kind {
                Some(Ty::Set(_)) => X::tight(format!("Cardinality({})", x.s), count(kind, 1)),
                Some(Ty::Map(..)) => {
                    X::tight(format!("Cardinality(DOMAIN {})", x.atom()), count(kind, 1))
                }
                Some(Ty::List(..)) => X::tight(format!("Len({})", x.s), count(kind, 1)),
                Some(Ty::Tuple(ts)) => {
                    let n = ts.len() as i64;
                    X::tight(format!("Len({})", x.s), Ty::Range(n, n))
                }
                _ => return Err(unclear()),
            },
            Min | Max => {
                if let [x, y] = xs.as_slice() {
                    self.number(x, span)?;
                    self.number(y, span)?;
                }
                let h = self.helper(if b == Min { Helper::Min } else { Helper::Max });
                if let [x, y] = xs.as_slice() {
                    let ty = match (
                        numbers(present(&x.ty)).flatten(),
                        numbers(present(&y.ty)).flatten(),
                    ) {
                        (Some((a, b2)), Some((c, d))) => Some(match b {
                            Min => (a.min(c), b2.min(d)),
                            _ => (a.max(c), b2.max(d)),
                        }),
                        _ => None,
                    };
                    return Ok(X::tight(format!("{h}({{{}, {}}})", x.s, y.s), range(ty)));
                }
                let (set, ty) = self.as_set(x, span)?;
                let one = X::tight("", ty.clone());
                self.number(&one, span)?;
                X::tight(format!("{h}({})", set.s), ty)
            }
            Abs => {
                self.number(x, span)?;
                let h = self.helper(Helper::Abs);
                let ty = numbers(present(&x.ty)).flatten().map(|(lo, hi)| {
                    let low = if lo <= 0 && hi >= 0 {
                        0
                    } else {
                        lo.abs().min(hi.abs())
                    };
                    (low, lo.abs().max(hi.abs()))
                });
                X::tight(format!("{h}({})", x.s), range(ty))
            }
            First | Last => match kind {
                Some(Ty::Set(t)) => {
                    if numbers(t).is_some() {
                        let h = self.helper(if b == First { Helper::Min } else { Helper::Max });
                        return Ok(X::tight(format!("{h}({})", x.s), (**t).clone()));
                    }
                    let s = self.sorted(&x.s, t, b == Last, cx, span)?;
                    X::tight(format!("{s}[1]"), (**t).clone())
                }
                Some(Ty::List(t, _)) if b == First => {
                    X::tight(format!("Head({})", x.s), (**t).clone())
                }
                Some(Ty::List(t, _)) => {
                    X::tight(format!("{}[Len({})]", x.atom(), x.s), (**t).clone())
                }
                _ => return Err(unclear()),
            },
            Rest => match kind {
                Some(Ty::List(..)) => X::tight(format!("Tail({})", x.s), x.ty.clone()),
                _ => return Err(unclear()),
            },
            Append => {
                let Some(Ty::List(t, n)) = kind else {
                    return Err(unclear());
                };
                let want = match want.map(present) {
                    Some(Ty::List(t, _)) => Some(&**t),
                    _ => None,
                };
                let one = self.placed(xs[1].clone(), want);
                let ty = self.kept(t, &one.ty, span)?;
                X::tight(
                    format!("Append({}, {})", x.s, xs[1].s),
                    Ty::List(Box::new(ty), n.saturating_add(1)),
                )
            }
            With | Without => {
                let one = X::tight("", Ty::Set(Box::new(xs[1].ty.clone())));
                let one = self.placed(one, want.filter(|_| b == With)).ty;
                let ty = self.joined(&x.ty, &one, span)?;
                let (sign, ty) = match b {
                    With => ("\\cup", ty),
                    _ => ("\\", x.ty.clone()),
                };
                let one = element_text(&xs[1].s);
                X::new(format!("{} {sign} {{{one}}}", x.atom()), OPERATOR, ty)
            }
            Keys => match kind {
                Some(Ty::Map(k, _)) => {
                    X::new(format!("DOMAIN {}", x.atom()), OPERATOR, Ty::Set(k.clone()))
                }
                // `{}` is also the empty map.
                Some(Ty::Set(t)) if types::is_nothing(t) => x.clone(),
                _ => return Err(unclear()),
            },
            Values => {
                let (k, v) = match kind {
                    Some(Ty::Map(k, v)) => (k, v),
                    // `{}` is also the empty map.
                    Some(Ty::Set(t)) if types::is_nothing(t) => {
                        return Ok(X::tight("<<>>", Ty::List(t.clone(), 0)));
                    }
                    _ => return Err(unclear()),
                };
                let (k, v) = ((**k).clone(), v.clone());
                let m = x.atom();
                let sorted = self.sorted(&format!("DOMAIN {m}"), &k, false, cx, span)?;
                let depth = cx.bound.len();
                let ks = self.binder_around(cx, "ks", &m);
                let i = self.binder_around(cx, "i", &m);
                cx.bound.truncate(depth);
                let most = k.values().map_or(usize::MAX, |k| k.len());
                X::new(
                    format!("LET {ks} == {sorted} IN [{i} \\in DOMAIN {ks} |-> {m}[{ks}[{i}]]]"),
                    OPEN,
                    Ty::List(v, most),
                )
            }
            Range => {
                self.number(&xs[0], span)?;
                self.number(&xs[1], span)?;
                let depth = cx.bound.len();
                let (lo, hi) = (xs[0].at(OPERATOR + 1), xs[1].at(OPERATOR + 1));
                let i = self.binder_around(cx, "i", &lo);
                cx.bound.truncate(depth);
                let ends = (
                    numbers(present(&xs[0].ty)).flatten(),
                    numbers(present(&xs[1].ty)).flatten(),
                );
                let (ty, most) = match ends {
                    (Some((lo, _)), Some((_, hi))) if lo < hi => {
                        (Some((lo, hi - 1)), (hi - lo) as usize)
                    }
                    _ => (None, usize::MAX),
                };
                let s = match lo.as_str() {
                    "0" => format!("[{i} \\in 1..{hi} |-> {i} - 1]"),
                    _ => format!("[{i} \\in 1..({hi} - {lo}) |-> {lo} + {i} - 1]"),
                };
                X::tight(s, Ty::List(Box::new(range(ty)), most))
            }
            Powerset => match kind {
                Some(Ty::Set(_)) => X::new(
                    format!("SUBSET {}", x.atom()),
                    OPERATOR,
                    Ty::Set(Box::new(x.ty.clone())),
                ),
                _ => return Err(unclear()),
            },
            Closure => {
                let pairs = match kind {
                    Some(Ty::Set(t)) => types::is_nothing(t) || types::is_tuple(self.m, t, 2),
                    _ => false,
                };
                if !pairs {
                    return Err(unclear());
                }
                let h = self.helper(Helper::Closure);
                X::tight(format!("{h}({})", x.s), x.ty.clone())
            }
            Reachable => {
                let pair = Ty::Tuple(vec![xs[1].ty.clone(), xs[2].ty.clone()]);
                self.joined(&x.ty, &Ty::Set(Box::new(pair)), span)?;
                let h = self.helper(Helper::Closure);
                bool_x(
                    format!("<<{}, {}>> \\in {h}({})", xs[1].s, xs[2].s, x.s),
                    COMPARE,
                )
            }
        })
    }

    /// Whether `x` matches `p`, setting the names it binds.
    pub fn pattern(&mut self, p: &Pat, x: &X, cx: &mut Cx) -> R<Vec<X>> {
        let mut out = vec![];
        match p {
            Pat::Any => {}
            Pat::Bind(l) => cx.set(*l, x.clone()),
            Pat::Eq(e) => {
                let y = self.expr(e, cx, None)?;
                self.joined(&x.ty, &y.ty, e.span)?;
                let s = format!("{} = {}", x.at(OPERATOR), y.at(OPERATOR));
                out.push(bool_x(s, COMPARE));
            }
            Pat::Variant(name, fields) => {
                let ty = types::plain(self.m, &x.ty).unwrap_or_else(nothing);
                let ty = self.as_elements(ty);
                if matches!(ty, Ty::Optional(_)) {
                    out.push(bool_x(format!("{} # none", x.at(OPERATOR)), COMPARE));
                }
                let known = match present(&ty) {
                    Ty::Union(vs) => vs.iter().find(|(n, _)| n == name).map(|(_, fs)| fs.clone()),
                    _ => None,
                };
                let s = match present(&ty) {
                    Ty::Union(_) => format!("{}.type = {}", x.atom(), self.sym(*name)),
                    Ty::OneOf(_) => format!("{} = {}", x.at(OPERATOR), self.sym(*name)),
                    // Nothing else is this name.
                    _ => "FALSE".into(),
                };
                out.push(bool_x(s, COMPARE));
                for (i, p) in fields {
                    let ty = known.as_ref().map_or_else(nothing, |fs| fs[*i].1.clone());
                    let f = format!("{}.{}", x.atom(), self.variant_field(*name, *i));
                    out.extend(self.pattern(p, &X::tight(f, ty), cx)?);
                }
            }
        }
        Ok(out)
    }

    /// Whether the event written `ev` matches `p`.
    pub fn event(&mut self, p: &EventPat, ev: &str, cx: &mut Cx) -> R<X> {
        let (kind, who) = match p {
            EventPat::Step { who, .. } => ("step", who),
            EventPat::Send { who, .. } => ("send", who),
            EventPat::Receive { who, .. } => ("receive", who),
            EventPat::State(c) => return self.expr(c, cx, None),
            EventPat::Progress => return Ok(X::tight(cx.view.progress.clone(), Ty::Bool)),
        };
        let mut all = vec![bool_x(format!("{ev}.kind = \"{kind}\""), COMPARE)];
        let actor = |a: u32| quoted(&self.m.actors[a as usize].name);
        let is = |a: u32| bool_x(format!("{ev}.actor = {}", actor(a)), COMPARE);
        if let EventPat::Step { name, .. } = p {
            all.push(bool_x(format!("{ev}.name = {}", self.sym(*name)), COMPARE));
        }
        match who {
            Who::Top => all.push(bool_x(format!("{ev}.actor = none"), COMPARE)),
            Who::AnyCopy(a) => all.push(is(*a)),
            Who::Bind(a, l) => {
                all.push(is(*a));
                let id = X::tight(format!("{ev}.id"), self.copy_ty(*a));
                let ty = match &self.m.actors[*a as usize].keys {
                    Some(keys) => one_of(keys.iter().cloned()),
                    None => Ty::Range(1, self.m.actors[*a as usize].copies as i64),
                };
                cx.set(*l, X { ty, ..id });
            }
            Who::Expr(e) => {
                let x = self.expr(e, cx, None)?;
                // `none` took no step.
                let x = self.with_copies(x);
                let Ty::Actor { actor, .. } = *present(&x.ty) else {
                    return Err(super::Why::new(
                        e.span,
                        "it is not clear which actor this is",
                    ));
                };
                // Qedo looks for the copy whichever actor it was.
                if !sure(e, &x.s) {
                    all.push(bool_x(format!("{ev}.actor # none"), COMPARE));
                    let there = format!("{} \\in {}", x.at(OPERATOR), self.copies(actor));
                    all.push(bool_x(there, COMPARE));
                }
                all.push(is(actor));
                all.push(bool_x(format!("{ev}.id = {}", x.at(OPERATOR)), COMPARE));
            }
        }
        match p {
            EventPat::Send { pat, .. } | EventPat::Receive { pat, .. } => {
                let value = match pat {
                    Pat::Eq(e) => {
                        let x = self.expr(e, &mut cx.clone(), None)?;
                        // Qedo looks for the value whatever the message.
                        if !sure(e, &x.s) {
                            let s = format!("{0} = {0}", x.at(OPERATOR));
                            all.push(bool_x(s, COMPARE));
                        }
                        Some(x.ty)
                    }
                    _ => None,
                };
                let chans = self.m.channels.iter();
                let may = |c: &&Channel| match &value {
                    Some(t) => self.may_be(t, &c.msg_ty),
                    None => self.may_hold(&c.msg_ty, pat),
                };
                let fit: Vec<&Channel> = chans.filter(may).collect();
                if fit.len() < self.m.channels.len() {
                    let names: Vec<String> = fit.iter().map(|c| quoted(&c.name)).collect();
                    let s = format!("{ev}.channel \\in {{{}}}", names.join(", "));
                    all.push(bool_x(s, COMPARE));
                }
                // Only `_` does not look at the message.
                let mut ty = nothing();
                for c in fit.iter().filter(|_| !matches!(pat, Pat::Any)) {
                    ty = self.kept(&ty, &c.msg_ty, Span::default())?;
                }
                let msg = X::tight(format!("{ev}.msg"), ty);
                all.extend(self.pattern(pat, &msg, cx)?);
            }
            _ => {}
        }
        Ok(self.all(&all))
    }

    /// Whether copies of actor `a` are the keys of actor `b`.
    fn key_of(&self, a: u32, b: u32) -> bool {
        let is_key = |k: &Value| matches!(k, Value::Actor(x, _) if *x == a);
        let keys = &self.m.actors[b as usize].keys;
        keys.as_ref().is_some_and(|keys| keys.iter().any(is_key))
    }

    /// Whether a value of type `a` may equal one of type `b`.
    fn may_be(&self, a: &Ty, b: &Ty) -> bool {
        // A copy of an `actor A in S` stands for its element of `S`.
        let key = |t: &Ty| match t {
            Ty::Actor { actor, .. } => match &self.m.actors[*actor as usize].keys {
                Some(keys) => one_of(keys.iter().cloned()),
                None => t.clone(),
            },
            t => t.clone(),
        };
        let actor = |t: &Ty| match present(t) {
            Ty::Actor { actor, .. } => Some(*actor),
            _ => None,
        };
        match (actor(a), actor(b)) {
            (Some(x), Some(y)) if x != y => self.key_of(x, y) || self.key_of(y, x),
            _ => crate::infer::may_equal(self.m, &key(a), &key(b)),
        }
    }

    /// `t`, or for copies of an `actor A in S` the type of their elements of
    /// `S`, as which they are written.
    fn as_elements(&self, t: Ty) -> Ty {
        match t {
            Ty::Optional(t) => Ty::Optional(Box::new(self.as_elements(*t))),
            Ty::Actor { actor, .. } => match &self.m.actors[actor as usize].keys {
                Some(keys) => {
                    let keys = one_of(keys.iter().cloned());
                    types::plain(self.m, &keys).unwrap_or(t)
                }
                None => t,
            },
            t => t,
        }
    }

    /// Whether a message of type `t` may match `p`, which is no value, as far
    /// as its kind says.
    pub fn may_hold(&self, t: &Ty, p: &Pat) -> bool {
        match p {
            Pat::Variant(..) => {
                let t = self.as_elements(t.clone());
                !matches!(present(&t), Ty::Actor { .. }) && crate::infer::may_match(self.m, &t, p)
            }
            _ => true,
        }
    }

    pub fn all(&self, xs: &[X]) -> X {
        match xs {
            [] => X::tight("TRUE", Ty::Bool),
            [one] => one.clone(),
            many => {
                let many: Vec<String> = many.iter().map(|x| x.at(NOT)).collect();
                bool_x(many.join(" /\\ "), AND)
            }
        }
    }

    /// The set of values of type `t`, when it can be written as one.
    pub fn set_of(&mut self, t: &Ty) -> Option<X> {
        let set = |s: String, level| X::new(s, level, Ty::Set(Box::new(nothing())));
        Some(match t {
            Ty::Bool => set("BOOLEAN".into(), TIGHT),
            Ty::Int => set("Int".into(), TIGHT),
            Ty::Range(lo, hi) => set(format!("{lo}..{hi}"), OPERATOR),
            Ty::OneOf(s) => self.value(&Value::Set(s.clone())),
            Ty::Actor { actor, copies } => match copies {
                1 => set(format!("{{{}}}", self.copy(*actor, 0)), TIGHT),
                _ => set(self.copies(*actor), TIGHT),
            },
            Ty::Optional(t) => {
                let t = self.set_of(t)?;
                set(format!("{} \\cup {{none}}", t.atom()), OPERATOR)
            }
            Ty::Tuple(ts) => {
                let ts = ts.iter().map(|t| Some(self.set_of(t)?.atom()));
                set(ts.collect::<Option<Vec<_>>>()?.join(" \\X "), OPERATOR)
            }
            Ty::Record(fs) => {
                let mut out = vec![];
                for (n, t) in fs.iter() {
                    out.push(format!("{}: {}", self.field_name(*n), self.set_of(t)?.s));
                }
                set(format!("[{}]", out.join(", ")), TIGHT)
            }
            Ty::Union(vs) => {
                let mut out = vec![];
                for (v, fs) in vs.iter() {
                    let mut one = format!("[type: {{{}}}", self.sym(*v));
                    for (i, (_, t)) in fs.iter().enumerate() {
                        let t = self.set_of(t)?;
                        one += &format!(", {}: {}", self.variant_field(*v, i), t.s);
                    }
                    out.push(one + "]");
                }
                let level = if out.len() == 1 { TIGHT } else { OPERATOR };
                set(out.join(" \\cup "), level)
            }
            Ty::Set(t) => set(format!("SUBSET {}", self.set_of(t)?.atom()), OPERATOR),
            Ty::Map(k, v) => {
                let (k, v) = (self.set_of(k)?, self.set_of(v)?);
                set(format!("[{} -> {}]", k.s, v.s), TIGHT)
            }
            Ty::List(..) => return None,
        })
    }

    /// Whether `x` is a value of type `t`.
    pub fn has_type(&mut self, x: &str, t: &Ty, cx: &mut Cx, span: Span) -> R<X> {
        let known = self.set_of(t);
        if let Some(s) = known {
            return Ok(bool_x(format!("{x} \\in {}", s.at(OPERATOR)), COMPARE));
        }
        let depth = cx.bound.len();
        let out = match t {
            Ty::List(e, n) => {
                let most = bool_x(format!("Len({x}) <= {n}"), COMPARE);
                let each = match self.set_of(e) {
                    Some(s) => bool_x(format!("{x} \\in Seq({})", s.s), COMPARE),
                    None => {
                        let i = self.binder_around(cx, "i", x);
                        let e = self.has_type(&format!("{x}[{i}]"), e, cx, span)?;
                        bool_x(format!("\\A {i} \\in DOMAIN {x}: {}", e.s), OPEN)
                    }
                };
                self.all(&[most, each])
            }
            Ty::Optional(t) => {
                let t = self.has_type(x, t, cx, span)?;
                bool_x(format!("{x} = none \\/ {}", t.at(NOT)), OR)
            }
            Ty::Set(e) => {
                let i = self.binder(cx, "x");
                let e = self.has_type(&i, e, cx, span)?;
                bool_x(format!("\\A {i} \\in {x}: {}", e.s), OPEN)
            }
            Ty::Map(k, v) => {
                let set = self.set_of(k).ok_or_else(|| {
                    super::Why::new(span, "a map with lists as keys has no counterpart in TLA+")
                })?;
                let k = self.binder_around(cx, "k", x);
                let v = self.has_type(&format!("{x}[{k}]"), v, cx, span)?;
                let each = bool_x(format!("\\A {k} \\in DOMAIN {x}: {}", v.s), OPEN);
                let keys = bool_x(format!("DOMAIN {x} = {}", set.at(OPERATOR)), COMPARE);
                self.all(&[keys, each])
            }
            Ty::Tuple(ts) => {
                let mut all = vec![bool_x(format!("Len({x}) = {}", ts.len()), COMPARE)];
                for (i, t) in ts.iter().enumerate() {
                    all.push(self.has_type(&format!("{x}[{}]", i + 1), t, cx, span)?);
                }
                self.all(&all)
            }
            Ty::Record(fs) => {
                let mut all = vec![];
                for (n, t) in fs.iter() {
                    all.push(self.has_type(
                        &format!("{x}.{}", self.field_name(*n)),
                        t,
                        cx,
                        span,
                    )?);
                }
                self.all(&all)
            }
            Ty::Union(vs) => {
                let mut any = vec![];
                for (v, fs) in vs.iter() {
                    let mut all = vec![bool_x(format!("{x}.type = {}", self.sym(*v)), COMPARE)];
                    for (i, (_, t)) in fs.iter().enumerate() {
                        let f = format!("{x}.{}", self.variant_field(*v, i));
                        all.push(self.has_type(&f, t, cx, span)?);
                    }
                    any.push(self.all(&all).at(NOT));
                }
                bool_x(any.join(" \\/ "), OR)
            }
            _ => unreachable!("written as a set"),
        };
        cx.bound.truncate(depth);
        Ok(out)
    }

    pub fn may_misfit(&self, from: &Ty, to: &Ty) -> bool {
        !fits(self.m, from, to)
    }
}
