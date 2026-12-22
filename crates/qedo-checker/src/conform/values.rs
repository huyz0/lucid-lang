//! Values as plain JSON, the way code logs them (§8.5 of the spec): numbers,
//! booleans, `null` for `none`, strings for enum constants and actor copies,
//! `{"Name": {fields}}` for variants with fields, objects for records and
//! maps, arrays for lists, tuples and sets.

use super::jsonv::Json;
use crate::ir::Model;
use crate::sorted::{SortedMap as BTreeMap, SortedSet as BTreeSet};
use crate::ty::{Misfit, Ty};
use crate::value::{Names, Value};
use std::sync::Arc;

/// Writes a value as plain JSON.
pub fn encode(m: &Model, v: &Value) -> Json {
    match v {
        Value::Bool(b) => Json::Bool(*b),
        Value::Int(i) => Json::Int(*i),
        Value::None => Json::Null,
        Value::Sym(s) => Json::Str(m.syms.name(*s).to_string()),
        Value::Variant(name, vals) => {
            let names = m.variant_fields(*name).unwrap_or(&[]);
            let fields = names
                .iter()
                .zip(vals.iter())
                .map(|(f, x)| (m.syms.name(*f).to_string(), encode(m, x)))
                .collect();
            Json::Obj(vec![(m.syms.name(*name).to_string(), Json::Obj(fields))])
        }
        Value::Actor(a, c) => Json::Str(m.actor_copy(*a, *c)),
        Value::Tuple(xs) | Value::List(xs) => Json::Arr(xs.iter().map(|x| encode(m, x)).collect()),
        Value::Set(xs) => Json::Arr(xs.iter().map(|x| encode(m, x)).collect()),
        Value::Record(fields) => Json::Obj(
            fields
                .iter()
                .map(|(f, x)| (m.syms.name(*f).to_string(), encode(m, x)))
                .collect(),
        ),
        Value::Map(entries) => Json::Obj(
            entries
                .iter()
                .map(|(k, x)| (key_text(m, k), encode(m, x)))
                .collect(),
        ),
    }
}

/// A map key as an object key: strings stay as they are, anything else is its
/// JSON text (`1`, `true`, `[1,2]`).
fn key_text(m: &Model, k: &Value) -> String {
    match encode(m, k) {
        Json::Str(s) => s,
        other => other.text(),
    }
}

/// A type as the test file describes it, so runners can compare sets without
/// regard to order.
pub fn describe(m: &Model, t: &Ty) -> Json {
    let s = |x: &str| Json::Str(x.to_string());
    let one = |k: &str, v: Json| Json::Obj(vec![(k.to_string(), v)]);
    match t {
        Ty::Bool => s("bool"),
        Ty::Int | Ty::Range(..) => s("int"),
        Ty::OneOf(vals) => {
            if vals.iter().all(|v| matches!(v, Value::Int(_))) {
                s("int")
            } else if vals.iter().all(|v| matches!(v, Value::Sym(_))) {
                s("enum")
            } else {
                s("value")
            }
        }
        Ty::Union(variants) => one(
            "variant",
            Json::Obj(
                variants
                    .iter()
                    .map(|(name, fields)| {
                        (
                            m.syms.name(*name).to_string(),
                            Json::Obj(
                                fields
                                    .iter()
                                    .map(|(f, ft)| (m.syms.name(*f).to_string(), describe(m, ft)))
                                    .collect(),
                            ),
                        )
                    })
                    .collect(),
            ),
        ),
        Ty::Record(fields) => one(
            "record",
            Json::Obj(
                fields
                    .iter()
                    .map(|(f, ft)| (m.syms.name(*f).to_string(), describe(m, ft)))
                    .collect(),
            ),
        ),
        Ty::Tuple(ts) => one(
            "tuple",
            Json::Arr(ts.iter().map(|x| describe(m, x)).collect()),
        ),
        Ty::Set(x) => one("set", describe(m, x)),
        Ty::List(x, _) => one("list", describe(m, x)),
        Ty::Map(k, v) => one("map", Json::Arr(vec![describe(m, k), describe(m, v)])),
        Ty::Optional(x) => one("optional", describe(m, x)),
        Ty::Actor { .. } => s("actor"),
    }
}

/// Reads a logged value as a value of type `t`.
pub fn decode(m: &Model, t: &Ty, j: &Json) -> Result<Value, String> {
    let v = decode_raw(m, t, j)?;
    match t.check(&v, (i64::MIN, i64::MAX)) {
        Err(Misfit::Outside) => Err(format!("{} is not a value of type {}", j.text(), t.show(m))),
        _ => Ok(v),
    }
}

fn mismatch(m: &Model, t: &Ty, j: &Json) -> String {
    format!("{} is not a value of type {}", j.text(), t.show(m))
}

fn decode_raw(m: &Model, t: &Ty, j: &Json) -> Result<Value, String> {
    let bad = || mismatch(m, t, j);
    match (t, j) {
        (Ty::Optional(_), Json::Null) => Ok(Value::None),
        (Ty::Optional(x), _) => decode_raw(m, x, j).map_err(|_| bad()),
        (Ty::Bool, Json::Bool(b)) => Ok(Value::Bool(*b)),
        (Ty::Int | Ty::Range(..), Json::Int(i)) => Ok(Value::Int(*i)),
        (Ty::OneOf(vals), _) => vals
            .iter()
            .find(|v| encode(m, v) == *j)
            .cloned()
            .ok_or_else(bad),
        (Ty::Union(variants), Json::Str(s)) => variants
            .iter()
            .find(|(n, f)| f.is_empty() && m.syms.name(*n) == s)
            .map(|(n, _)| Value::Sym(*n))
            .ok_or_else(bad),
        (Ty::Union(variants), Json::Obj(fields)) if fields.len() == 1 => {
            let (name, inner) = &fields[0];
            let (sym, ftys) = variants
                .iter()
                .find(|(n, _)| m.syms.name(*n) == name)
                .ok_or_else(bad)?;
            let vals = ftys
                .iter()
                .map(|(f, ft)| {
                    let x = inner.get(m.syms.name(*f)).ok_or_else(bad)?;
                    decode_raw(m, ft, x)
                })
                .collect::<Result<Vec<_>, _>>()?;
            if ftys.is_empty() {
                Ok(Value::Sym(*sym))
            } else {
                Ok(Value::Variant(*sym, Arc::new(vals)))
            }
        }
        (Ty::Record(ftys), Json::Obj(_)) => {
            let vals = ftys
                .iter()
                .map(|(f, ft)| {
                    let x = j.get(m.syms.name(*f)).ok_or_else(bad)?;
                    Ok((*f, decode_raw(m, ft, x)?))
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok(Value::Record(Arc::new(vals)))
        }
        (Ty::Tuple(ts), Json::Arr(xs)) => Ok(Value::tuple(
            ts.iter()
                .zip(xs)
                .map(|(t, x)| decode_raw(m, t, x))
                .collect::<Result<_, _>>()?,
        )),
        (Ty::List(x, _), Json::Arr(xs)) => Ok(Value::list(
            xs.iter()
                .map(|e| decode_raw(m, x, e))
                .collect::<Result<_, _>>()?,
        )),
        (Ty::Set(x), Json::Arr(xs)) => Ok(Value::Set(Arc::new(
            xs.iter()
                .map(|e| decode_raw(m, x, e))
                .collect::<Result<BTreeSet<_>, _>>()?,
        ))),
        (Ty::Map(k, x), Json::Obj(fields)) => {
            let mut out = BTreeMap::new();
            for (key, val) in fields {
                out.insert(decode_key(m, k, key)?, decode_raw(m, x, val)?);
            }
            Ok(Value::Map(Arc::new(out)))
        }
        (Ty::Map(k, x), Json::Arr(pairs)) => {
            let mut out = BTreeMap::new();
            for p in pairs {
                let Json::Arr(kv) = p else { return Err(bad()) };
                let [key, val] = kv.as_slice() else {
                    return Err(bad());
                };
                out.insert(decode_raw(m, k, key)?, decode_raw(m, x, val)?);
            }
            Ok(Value::Map(Arc::new(out)))
        }
        (Ty::Actor { actor, copies }, Json::Str(s)) => (0..*copies)
            .find(|c| m.actor_copy(*actor, *c) == *s)
            .map(|c| Value::Actor(*actor, c))
            .ok_or_else(bad),
        _ => Err(bad()),
    }
}

/// A map key written as an object key: as a string first, then as JSON text.
fn decode_key(m: &Model, k: &Ty, key: &str) -> Result<Value, String> {
    let as_str = Json::Str(key.to_string());
    decode_raw(m, k, &as_str).or_else(|e| match super::jsonv::parse(key) {
        Ok(j) => decode_raw(m, k, &j),
        Err(_) => Err(e),
    })
}
