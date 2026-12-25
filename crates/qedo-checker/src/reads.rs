//! What an expression reads while it is evaluated, for messages that say why
//! a condition is false. Only what the evaluation reaches is noted.

use crate::eval::{self, eval, eval_plain, Env, R};
use crate::ir::*;
use crate::value::{Sym, Value};
use std::cell::RefCell;

/// More are not noted. Nobody would read them all.
const MOST: usize = 1000;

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
pub(crate) struct Reads(RefCell<Vec<Read>>);

impl Reads {
    /// Everything noted so far, each once.
    pub fn take(&self) -> Vec<Read> {
        let mut out: Vec<Read> = Vec::new();
        for read in self.0.take() {
            if !out.contains(&read) {
                out.push(read);
            }
        }
        out
    }

    pub fn count(&self) -> usize {
        self.0.borrow().len()
    }

    /// Forgets the notes from `from` to `to`.
    pub fn forget(&self, from: usize, to: usize) {
        self.0.borrow_mut().drain(from..to);
    }

    fn insert(&self, at: usize, read: Read) {
        let mut all = self.0.borrow_mut();
        if all.len() < MOST {
            all.insert(at, read);
        }
    }

    fn note(&self, read: Read) {
        self.insert(self.count(), read);
    }

    /// The note at `at` is about this part only.
    fn narrow(&self, at: usize, part: Part) {
        if let Some(Read::Slot(_, path)) = self.0.borrow_mut().get_mut(at) {
            path.push(part);
        }
    }
}

/// Evaluates `e` as `eval` does, with notes.
#[cold]
pub(crate) fn eval_noted(env: &Env, reads: &Reads, e: &E, frame: &mut Vec<Value>) -> R<Value> {
    noted(env, reads, e, frame).map(|(v, _)| v)
}

/// The value, and whether it is a variable or a part of one. If so, the first
/// note that `e` made is about it.
fn noted(env: &Env, reads: &Reads, e: &E, frame: &mut Vec<Value>) -> R<(Value, bool)> {
    let first = reads.count();
    match &e.k {
        K::Global(slot) => {
            let v = eval_plain(env, e, frame)?;
            reads.note(Read::Slot(*slot as usize, vec![]));
            Ok((v, true))
        }
        K::Own { actor, var } => {
            let v = eval_plain(env, e, frame)?;
            if let Some((_, copy)) = env.me {
                let slot = env.m.actors[*actor as usize].slot(copy, *var);
                reads.note(Read::Slot(slot, vec![]));
            }
            Ok((v, true))
        }
        // In a definition, it is a name for what the caller reads.
        K::Local(l) if env.depth.get() == 0 => {
            let v = eval_plain(env, e, frame)?;
            reads.note(Read::Local(*l, v.clone()));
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
            let mut key = eval(env, i, frame)?;
            if let K::Local(_) = i.k {
                // The key itself is shown, so its name says little.
                reads.forget(before, reads.count());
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
            let copy = eval(env, x, frame)?;
            if let Value::Actor(a, c) = copy {
                let actor = &env.m.actors[a as usize];
                let slot = match eval::alive(env.m, env.state, a, c) {
                    true => actor.pc,
                    false => actor.alive,
                };
                if let Some(var) = slot {
                    reads.insert(first, Read::Slot(actor.slot(c, var), vec![]));
                }
            }
            let copy = Box::new(E::new(K::Lit(copy), x.span));
            let k = match &e.k {
                K::IsAt(_, label) => K::IsAt(copy, *label),
                _ => K::IsDone(copy),
            };
            let v = eval_plain(env, &E::new(k, e.span), frame)?;
            Ok((v, false))
        }
        _ => Ok((eval_plain(env, e, frame)?, false)),
    }
}
