//! What an expression reads while it is evaluated, for messages that say why
//! a condition is false. Only what the evaluation reaches is noted.

use crate::eval::{self, eval, Env, R};
use crate::ir::*;
use crate::value::{Sym, Value};
use crate::visit::walk;
use std::cell::{Cell, RefCell};

/// More are not kept while evaluating.
const MOST: usize = 100_000;
/// Nobody would read more different ones.
const DIFFERENT: usize = 50;

/// A variable or a part of one, or a local of the step.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Read {
    Slot(usize, Vec<Part>),
    Local(Local, Value),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Part {
    Index(Value),
    Field(Sym),
}

/// The notes, in the order of the reads.
#[derive(Default)]
pub(crate) struct Reads {
    notes: RefCell<Vec<Read>>,
    /// Some notes were not kept.
    cut: Cell<bool>,
    /// The locals that the expression binds itself, as in `all x in S: …`.
    /// They say nothing about the state.
    bound: Vec<Local>,
}

impl Reads {
    /// For notes about `e`.
    pub fn new(e: &E) -> Reads {
        let mut bound = Vec::new();
        walk(e, &mut |e| match &e.k {
            K::Quant { binds, .. } | K::Comprehension { binds, .. } => bound.extend(binds),
            K::Fold { binds, result, .. } => {
                bound.extend(binds);
                bound.push(*result);
            }
            _ => {}
        });
        Reads {
            bound,
            ..Reads::default()
        }
    }

    /// The locals that `e` names, also those that it binds itself.
    pub fn locals(e: &E) -> Vec<Local> {
        let mut out = Vec::new();
        walk(e, &mut |e| {
            if let K::Local(l) = e.k {
                out.push(l);
            }
        });
        out
    }

    /// Everything noted so far, each once, and whether that is not all.
    pub fn take(&self) -> (Vec<Read>, bool) {
        let mut out: Vec<Read> = Vec::new();
        for read in self.notes.take() {
            if !out.contains(&read) {
                if out.len() == DIFFERENT {
                    self.cut.set(true);
                    break;
                }
                out.push(read);
            }
        }
        (out, self.cut.take())
    }

    /// Before the items of `all` and `some`.
    pub fn items(&self) -> Items<'_> {
        Items {
            reads: self,
            from: self.count(),
            this: self.count(),
            cut: self.cut.get(),
        }
    }

    fn count(&self) -> usize {
        self.notes.borrow().len()
    }

    fn insert(&self, at: usize, read: Read) {
        let mut all = self.notes.borrow_mut();
        all.insert(at, read);
        if all.len() > MOST {
            all.truncate(MOST);
            self.cut.set(true);
        }
    }

    fn note(&self, read: Read) {
        self.insert(self.count(), read);
    }

    /// The note at `at` is about this part only.
    fn narrow(&self, at: usize, part: Part) {
        if let Some(Read::Slot(_, path)) = self.notes.borrow_mut().get_mut(at) {
            path.push(part);
        }
    }
}

/// The notes about the items of `all` or `some`. Often one item decides.
pub(crate) struct Items<'a> {
    reads: &'a Reads,
    /// Where the notes about the items and about this item begin.
    from: usize,
    this: usize,
    /// Whether notes were missing before the items.
    cut: bool,
}

impl Items<'_> {
    pub fn next(&mut self) {
        let mut notes = self.reads.notes.borrow_mut();
        if notes.len() == MOST {
            // Make room, as this item could be the one that decides.
            notes.truncate(self.from);
            self.reads.cut.set(true);
        }
        self.this = notes.len();
    }

    /// Forgets the items before this one.
    pub fn only_this(self) {
        let mut notes = self.reads.notes.borrow_mut();
        notes.drain(self.from..self.this);
        if notes.len() < MOST {
            self.reads.cut.set(self.cut);
        }
    }
}

/// Whether [`eval_noted`] is for this expression. All others are evaluated
/// as usual, and what they are made of comes here.
pub(crate) fn is_noted(e: &E) -> bool {
    matches!(
        e.k,
        K::Global(_)
            | K::Own { .. }
            | K::Local(_)
            | K::Field(..)
            | K::Index(..)
            | K::IsAt(..)
            | K::IsDone(_)
    )
}

/// Evaluates `e` as `eval` does, with notes.
#[cold]
pub(crate) fn eval_noted(env: &Env, reads: &Reads, e: &E, frame: &mut Vec<Value>) -> R<Value> {
    noted(env, reads, e, frame).map(|(v, _)| v)
}

/// The value of any expression, with notes. `eval` gives the same, but takes
/// more of the stack, which counts for calls in calls.
#[cold]
pub(crate) fn value(env: &Env, reads: &Reads, e: &E, frame: &mut Vec<Value>) -> R<Value> {
    match is_noted(e) {
        true => eval_noted(env, reads, e, frame),
        false => eval(env, e, frame),
    }
}

/// The value, and whether it is a variable or a part of one. If so, the first
/// note that `e` made is about it.
fn noted(env: &Env, reads: &Reads, e: &E, frame: &mut Vec<Value>) -> R<(Value, bool)> {
    let first = reads.count();
    let whole = |slot: usize| {
        let v = eval::read(env, slot, e.span)?;
        reads.note(Read::Slot(slot, vec![]));
        Ok((v, true))
    };
    match &e.k {
        K::Global(slot) => whole(*slot as usize),
        K::Own { actor, var } => {
            // Only the steps of a copy have variables of their own.
            let (_, copy) = env.me.unwrap_or_default();
            whole(env.m.actors[*actor as usize].slot(copy, *var))
        }
        K::Local(l) => {
            let v = eval::get_local(frame, *l);
            // In a definition, it is a name for what the caller reads.
            if env.depth.get() == 0 && !reads.bound.contains(l) {
                reads.note(Read::Local(*l, v.clone()));
            }
            Ok((v, false))
        }
        K::Field(x, f) => {
            let (of, part) = noted(env, reads, x, frame)?;
            let v = eval::field(env, &of, *f, e.span)?;
            if let Value::Actor(a, c) = of {
                let actor = &env.m.actors[a as usize];
                // Its `id` is no variable.
                let var = actor.var_index.get(f);
                if let Some(var) = var {
                    reads.insert(first, Read::Slot(actor.slot(c, *var), vec![]));
                }
                return Ok((v, var.is_some()));
            }
            if part {
                reads.narrow(first, Part::Field(*f));
            }
            Ok((v, part))
        }
        K::Index(x, i) => {
            let (of, part) = noted(env, reads, x, frame)?;
            let before = reads.count();
            let mut key = value(env, reads, i, frame)?;
            if let (K::Local(_), true) = (&i.k, part) {
                // The key itself is shown, so its name says little.
                reads.notes.borrow_mut().truncate(before);
            }
            let v = eval::index(env, &of, &key, e.span)?;
            if let (Value::Map(m), &Value::Actor(a, c)) = (&of, &key) {
                if !m.contains_key(&key) {
                    key = env.key(a, c).unwrap_or(key);
                }
            }
            if part {
                reads.narrow(first, Part::Index(key));
            }
            Ok((v, part))
        }
        K::IsAt(x, _) | K::IsDone(x) => {
            let (a, c) = eval::copy_of(env, x, frame)?;
            let actor = &env.m.actors[a as usize];
            let slot = match eval::alive(env.m, env.state, a, c) {
                true => actor.pc,
                false => actor.alive,
            };
            if let Some(var) = slot {
                reads.insert(first, Read::Slot(actor.slot(c, var), vec![]));
            }
            let v = match &e.k {
                K::IsAt(_, label) => eval::is_at(env, (a, c), *label, e.span)?,
                _ => eval::copy_done(env.m, env.state, a, c),
            };
            Ok((Value::Bool(v), false))
        }
        _ => Ok((eval(env, e, frame)?, false)),
    }
}
