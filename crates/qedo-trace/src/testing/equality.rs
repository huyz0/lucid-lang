use serde_json::Value;

/// Equal as values of a type: sets in any order but with each value once,
/// numbers by value.
pub fn same(ty: Option<&Value>, a: &Value, b: &Value) -> bool {
    let inner = |key: &str| ty.and_then(|t| t.get(key));
    if let (Value::Number(x), Value::Number(y)) = (a, b) {
        same_number(x, y)
    } else if let Some(elem) = inner("set") {
        same_set(elem, a, b)
    } else if let (Some(Value::Array(kv)), Value::Object(xs), Value::Object(ys)) =
        (inner("map"), a, b)
    {
        same_fields(xs, ys, |_| kv.get(1))
    } else if let Some(vt) = inner("variant") {
        same_variant(vt, a, b)
    } else if let Some(t) = inner("optional") {
        (a.is_null() && b.is_null()) || same(Some(t), a, b)
    } else {
        same_structural(ty, a, b)
    }
}

fn same_number(x: &serde_json::Number, y: &serde_json::Number) -> bool {
    // Compare signed and unsigned JSON integers without rounding either
    // operand. Mixed pairs still allow a service to return 1.0 for 1.
    let mixed = |i: i128, f: &serde_json::Number| {
        f.as_f64()
            .is_some_and(|v| v.fract() == 0.0 && v as i128 == i)
    };
    match (x.as_i128(), y.as_i128()) {
        (Some(i), None) => mixed(i, y),
        (None, Some(i)) => mixed(i, x),
        _ => x == y,
    }
}

fn same_set(elem: &Value, a: &Value, b: &Value) -> bool {
    let (Some(xs), Some(ys)) = (a.as_array(), b.as_array()) else {
        return false;
    };
    let has = |zs: &[Value], x: &Value| zs.iter().any(|z| same(Some(elem), x, z));
    // The model has each value once, so code that has one twice is wrong.
    xs.len() == ys.len() && xs.iter().all(|x| has(ys, x)) && ys.iter().all(|y| has(xs, y))
}

fn same_variant(vt: &Value, a: &Value, b: &Value) -> bool {
    // {"Name": {fields}}: the fields are a record of the types listed.
    if let (Some(xo), Some(yo)) = (a.as_object(), b.as_object()) {
        let Some((name, xf)) = xo.iter().next().filter(|_| xo.len() == 1 && yo.len() == 1) else {
            return false;
        };
        let rec = serde_json::json!({ "record": vt.get(name) });
        return yo.get(name).is_some_and(|yf| same(Some(&rec), xf, yf));
    }
    a == b
}

fn same_fields<'a>(
    xs: &serde_json::Map<String, Value>,
    ys: &serde_json::Map<String, Value>,
    field_type: impl Fn(&str) -> Option<&'a Value>,
) -> bool {
    xs.len() == ys.len()
        && xs
            .iter()
            .all(|(k, x)| ys.get(k).is_some_and(|y| same(field_type(k), x, y)))
}

fn same_structural(ty: Option<&Value>, a: &Value, b: &Value) -> bool {
    let inner = |key: &str| ty.and_then(|t| t.get(key));
    match (a, b) {
        (Value::Array(xs), Value::Array(ys)) => {
            let elem = |i: usize| match (inner("list"), inner("tuple")) {
                (Some(t), _) => Some(t),
                (_, Some(Value::Array(ts))) => ts.get(i),
                _ => None,
            };
            xs.len() == ys.len()
                && xs
                    .iter()
                    .zip(ys)
                    .enumerate()
                    .all(|(i, (x, y))| same(elem(i), x, y))
        }
        (Value::Object(xs), Value::Object(ys)) => {
            let fields = inner("record");
            same_fields(xs, ys, |k| fields.and_then(|f| f.get(k)))
        }
        _ => a == b,
    }
}
