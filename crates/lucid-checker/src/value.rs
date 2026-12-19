//! Runtime values.
//!
//! Collections are reference-counted so that copying a state is cheap; they are
//! copied on write. Sets and maps are ordered, so equal values always look the
//! same and hash the same.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::Arc;

/// An interned name: enum constants, variant names, record fields, step labels.
pub type Sym = u32;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Value {
    Bool(bool),
    Int(i64),
    None,
    /// An enum constant or a variant without fields.
    Sym(Sym),
    /// A variant with fields, in declaration order.
    Variant(Sym, Arc<Vec<Value>>),
    /// A copy of an actor: actor index and copy index (from 0).
    Actor(u32, u32),
    Tuple(Arc<Vec<Value>>),
    /// A record: fields sorted by name symbol.
    Record(Arc<Vec<(Sym, Value)>>),
    Set(Arc<BTreeSet<Value>>),
    List(Arc<Vec<Value>>),
    Map(Arc<BTreeMap<Value, Value>>),
}

impl Value {
    pub fn set(items: impl IntoIterator<Item = Value>) -> Value {
        Value::Set(Arc::new(items.into_iter().collect()))
    }

    pub fn list(items: Vec<Value>) -> Value {
        Value::List(Arc::new(items))
    }

    pub fn tuple(items: Vec<Value>) -> Value {
        Value::Tuple(Arc::new(items))
    }

    pub fn map(items: impl IntoIterator<Item = (Value, Value)>) -> Value {
        Value::Map(Arc::new(items.into_iter().collect()))
    }

    pub fn empty_set() -> Value {
        Value::Set(Arc::new(BTreeSet::new()))
    }

    /// A short name for the kind of value, for error messages.
    pub fn kind(&self) -> &'static str {
        match self {
            Value::Bool(_) => "a true/false value",
            Value::Int(_) => "a number",
            Value::None => "none",
            Value::Sym(_) => "a name",
            Value::Variant(..) => "a message or variant",
            Value::Actor(..) => "an actor",
            Value::Tuple(_) => "a tuple",
            Value::Record(_) => "a record",
            Value::Set(_) => "a set",
            Value::List(_) => "a list",
            Value::Map(_) => "a map",
        }
    }
}

/// Names needed to print values.
pub trait Names {
    fn sym(&self, s: Sym) -> &str;
    /// How copy `copy` of actor `actor` is written, e.g. `Phil[2]` or `Server`.
    fn actor_copy(&self, actor: u32, copy: u32) -> String;
    /// The field names of a variant, when it was declared with fields.
    fn variant_fields(&self, variant: Sym) -> Option<&[Sym]>;
    /// The declared name of an actor.
    fn actor_name(&self, actor: u32) -> &str;
}

/// Renders a value the way it would be written in a model.
pub fn show(v: &Value, n: &dyn Names) -> String {
    let mut s = String::new();
    write_value(&mut s, v, n);
    s
}

fn write_value(out: &mut String, v: &Value, n: &dyn Names) {
    match v {
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Int(i) => {
            let _ = write!(out, "{i}");
        }
        Value::None => out.push_str("none"),
        Value::Sym(s) => out.push_str(n.sym(*s)),
        Value::Variant(s, fields) => {
            out.push_str(n.sym(*s));
            out.push('(');
            let names = n.variant_fields(*s);
            for (i, f) in fields.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                if let Some(name) = names.and_then(|ns| ns.get(i)) {
                    out.push_str(n.sym(*name));
                    out.push_str(": ");
                }
                write_value(out, f, n);
            }
            out.push(')');
        }
        Value::Actor(a, c) => out.push_str(&n.actor_copy(*a, *c)),
        Value::Tuple(items) => {
            out.push('(');
            for (i, x) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                write_value(out, x, n);
            }
            if items.len() == 1 {
                out.push(',');
            }
            out.push(')');
        }
        Value::Record(fields) => {
            out.push_str("{ ");
            for (i, (f, x)) in fields.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(n.sym(*f));
                out.push_str(": ");
                write_value(out, x, n);
            }
            out.push_str(" }");
        }
        Value::Set(items) => {
            out.push('{');
            for (i, x) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                write_value(out, x, n);
            }
            out.push('}');
        }
        Value::List(items) => {
            out.push('[');
            for (i, x) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                write_value(out, x, n);
            }
            out.push(']');
        }
        Value::Map(items) => {
            out.push('{');
            for (i, (k, x)) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                write_value(out, k, n);
                out.push_str(": ");
                write_value(out, x, n);
            }
            out.push('}');
        }
    }
}
