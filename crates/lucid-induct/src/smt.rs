//! SMT terms as text, folded where both sides are known.

/// The value of a literal number.
pub fn number(term: &str) -> Option<i64> {
    match term.strip_prefix("(- ").and_then(|t| t.strip_suffix(')')) {
        Some(digits) => digits.parse::<i64>().ok().map(|n| -n),
        None => term.parse().ok(),
    }
}

pub fn int(n: i64) -> String {
    if n < 0 {
        format!("(- {})", n.unsigned_abs())
    } else {
        n.to_string()
    }
}

fn is_literal(term: &str) -> bool {
    matches!(term, "true" | "false") || number(term).is_some()
}

pub fn not(a: &str) -> String {
    match a {
        "true" => "false".into(),
        "false" => "true".into(),
        _ => match a.strip_prefix("(not ").and_then(|t| t.strip_suffix(')')) {
            Some(inner) => inner.into(),
            None => format!("(not {a})"),
        },
    }
}

pub fn and<S: AsRef<str>>(terms: impl IntoIterator<Item = S>) -> String {
    join("and", "true", "false", terms)
}

pub fn or<S: AsRef<str>>(terms: impl IntoIterator<Item = S>) -> String {
    join("or", "false", "true", terms)
}

fn join<S: AsRef<str>>(
    op: &str,
    unit: &str,
    zero: &str,
    terms: impl IntoIterator<Item = S>,
) -> String {
    let mut out: Vec<String> = vec![];
    for t in terms {
        let t = t.as_ref();
        if t == zero {
            return zero.into();
        }
        if t != unit && !out.iter().any(|o| o == t) {
            out.push(t.into());
        }
    }
    match out.as_slice() {
        [] => unit.into(),
        [one] => one.clone(),
        _ => format!("({op} {})", out.join(" ")),
    }
}

pub fn implies(a: &str, b: &str) -> String {
    match (a, b) {
        ("true", _) => b.into(),
        ("false", _) | (_, "true") => "true".into(),
        (_, "false") => not(a),
        _ => format!("(=> {a} {b})"),
    }
}

pub fn eq(a: &str, b: &str) -> String {
    if a == b {
        return "true".into();
    }
    if is_literal(a) && is_literal(b) {
        return "false".into();
    }
    match (a, b) {
        ("true", x) | (x, "true") => x.into(),
        ("false", x) | (x, "false") => not(x),
        _ => format!("(= {a} {b})"),
    }
}

pub fn ite(c: &str, a: &str, b: &str) -> String {
    match c {
        "true" => a.into(),
        "false" => b.into(),
        _ if a == b => a.into(),
        _ if a == "true" && b == "false" => c.into(),
        _ if a == "false" && b == "true" => not(c),
        _ => format!("(ite {c} {a} {b})"),
    }
}

pub fn less(op: &str, a: &str, b: &str) -> String {
    if let (Some(x), Some(y)) = (number(a), number(b)) {
        let holds = match op {
            "<" => x < y,
            "<=" => x <= y,
            ">" => x > y,
            _ => x >= y,
        };
        return holds.to_string();
    }
    format!("({op} {a} {b})")
}

pub fn between(lo: &str, x: &str, hi: &str) -> String {
    and([less("<=", lo, x), less("<=", x, hi)])
}

pub fn math(op: &str, a: &str, b: &str) -> String {
    if let (Some(x), Some(y)) = (number(a), number(b)) {
        let value = match op {
            "+" => x.checked_add(y),
            "-" => x.checked_sub(y),
            _ => x.checked_mul(y),
        };
        if let Some(value) = value {
            return int(value);
        }
    }
    match (op, a, b) {
        ("+", "0", x) | ("+" | "-", x, "0") => x.into(),
        _ => format!("({op} {a} {b})"),
    }
}

pub fn sum(terms: &[String]) -> String {
    let mut total = String::from("0");
    for t in terms {
        total = math("+", &total, t);
    }
    total
}

/// Splits `(op a b …)` into its parts, or a word into itself.
pub fn parts(term: &str) -> Vec<&str> {
    let Some(inner) = term.strip_prefix('(').and_then(|t| t.strip_suffix(')')) else {
        return vec![term];
    };
    let mut out = vec![];
    let (mut depth, mut start) = (0, None);
    for (i, c) in inner.char_indices() {
        match c {
            '(' => {
                start = start.or(Some(i));
                depth += 1;
            }
            ')' => depth -= 1,
            c if c.is_whitespace() => {
                if depth == 0 {
                    if let Some(from) = start.take() {
                        out.push(&inner[from..i]);
                    }
                }
                continue;
            }
            _ => start = start.or(Some(i)),
        }
    }
    if let Some(from) = start {
        out.push(&inner[from..]);
    }
    out
}

/// `a[i]`, looking through writes at known positions.
pub fn select(array: &str, index: &str) -> String {
    let mut array = array;
    loop {
        if array.starts_with("((as const ") {
            // `((as const S) v)` holds `v` everywhere.
            return parts(array)[1].into();
        }
        if !array.starts_with("(store ") {
            return format!("(select {array} {index})");
        }
        let all = parts(array);
        let (inner, at, value) = (all[1], all[2], all[3]);
        if at == index {
            return value.into();
        }
        if !(is_literal(at) && is_literal(index)) {
            return format!("(select {array} {index})");
        }
        array = inner;
    }
}

pub fn store(array: &str, index: &str, value: &str) -> String {
    format!("(store {array} {index} {value})")
}
