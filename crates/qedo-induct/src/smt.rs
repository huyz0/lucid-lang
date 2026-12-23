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

/// Whether a term is a value that has no other spelling: a number, `true`, a
/// variant, or an optional value, tuple or record made of those.
pub fn is_literal(term: &str) -> bool {
    if matches!(term, "true" | "false") || number(term).is_some() {
        return true;
    }
    if !term.starts_with('(') {
        return term.starts_with("C_");
    }
    let made = ["(as none ", "(some ", "(tup", "(C_"];
    if !made.iter().any(|m| term.starts_with(m)) {
        return false;
    }
    let all = parts(term);
    all[0] == "as" || all[1..].iter().all(|part| is_literal(part))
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

/// The name of a condition that `lift` took out.
pub fn condition(i: usize) -> String {
    format!("condition!{i}")
}

/// Puts names in the place of the conditions that bind a name, unless they are
/// inside of a function.
pub fn lift(term: &str, conditions: &mut Vec<String>) -> String {
    let binds = ["(exists ", "(forall ", "(lambda "];
    let mut out = String::new();
    let mut rest = term;
    while let Some(at) = binds.iter().filter_map(|b| rest.find(b)).min() {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let mut depth = 0;
        let end = rest.find(|c| {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => {}
            }
            depth == 0
        });
        let (whole, after) = rest.split_at(end.map_or(rest.len(), |end| end + 1));
        rest = after;
        if whole.starts_with("(lambda ") {
            out.push_str(whole);
            continue;
        }
        let known = conditions.iter().position(|c| c == whole);
        let i = known.unwrap_or_else(|| {
            conditions.push(whole.into());
            conditions.len() - 1
        });
        out.push_str(&condition(i));
    }
    out + rest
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

/// Works out a term again, after a value has taken the place of a name.
/// `field` says which field a selector takes.
pub fn fold(term: &str, field: &dyn Fn(&str) -> Option<usize>) -> String {
    let all = parts(term);
    if all.len() < 2 || number(term).is_some() {
        return term.into();
    }
    if ["as", "exists", "forall", "lambda", "match"].contains(&all[0]) {
        // `match` only asks whether a value is `none`.
        if let ["match", value, cases] = all[..] {
            let value = fold(value, field);
            return match value.starts_with("(as none ") || value.starts_with("(some ") {
                true => value.starts_with("(as none ").to_string(),
                false => format!("(match {value} {cases})"),
            };
        }
        return term.into();
    }
    let args: Vec<String> = all[1..].iter().map(|a| fold(a, field)).collect();
    let known: Vec<&str> = args.iter().map(String::as_str).collect();
    let part = |i: usize| parts(known[0]).get(i + 1).map(|p| (*p).to_owned());
    let made = known[0].starts_with("(C_") || known[0].starts_with("(tup");
    let found = match (all[0], &known[..]) {
        ("and", _) => Some(and(&known)),
        ("or", _) => Some(or(&known)),
        ("not", [a]) => Some(not(a)),
        ("=>", [a, b]) => Some(implies(a, b)),
        ("=", [a, b]) => Some(eq(a, b)),
        ("ite", [c, a, b]) => Some(ite(c, a, b)),
        (op @ ("<" | "<=" | ">" | ">="), [a, b]) => Some(less(op, a, b)),
        (op @ ("+" | "-" | "*"), [a, b]) => Some(math(op, a, b)),
        ("select", [array, at]) => Some(select(array, at)),
        ("val", [value]) if value.starts_with("(some ") => part(0),
        (selector, [_]) if made => field(selector).and_then(part),
        _ => None,
    };
    found.unwrap_or_else(|| format!("({} {})", all[0], args.join(" ")))
}

pub fn store(array: &str, index: &str, value: &str) -> String {
    format!("(store {array} {index} {value})")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn different_values_are_not_equal() {
        for (a, b, value) in [
            ("(tup2 0 (- 1))", "(tup2 0 1)", "false"),
            ("(some (C_R 1 C_X))", "(some (C_R 1 C_Y))", "false"),
            ("(some 1)", "(as none (Opt Int))", "false"),
            ("(tup2 0 x)", "(tup2 1 0)", "(= (tup2 0 x) (tup2 1 0))"),
            ("(f 1)", "(some 1)", "(= (f 1) (some 1))"),
        ] {
            assert_eq!(eq(a, b), value);
        }
        let array = "(store (store a (tup2 0 1) u) (tup2 0 2) v)";
        assert_eq!(select(array, "(tup2 0 1)"), "u");
    }

    #[test]
    fn terms_with_values_are_worked_out() {
        let field = |selector: &str| match selector {
            "f!R!a" | "at0of2" => Some(0),
            "f!R!b" | "at1of2" => Some(1),
            _ => None,
        };
        let none = "(match (as none (Opt Int)) ((none true) ((some some!) false)))";
        let some = "(match (some (+ 1 x)) ((none true) ((some some!) false)))";
        let open = "(match x ((none true) ((some some!) false)))";
        for (term, value) in [
            ("x", "x"),
            ("(- 3)", "(- 3)"),
            ("(< (ite (= 1 3) 1 (ite (= 1 2) 1 2)) 2)", "false"),
            ("(and (<= 1 2) (> 2 1) (>= 2 2) x)", "x"),
            ("(or (not (= 1 1)) (=> (= 1 1) (= y 2)))", "(= y 2)"),
            ("(= (+ 1 (* 2 3)) (- 9 2))", "true"),
            ("(f!R!b (C_R 1 (- 2)))", "(- 2)"),
            ("(f!R!c (C_R 1 2))", "(f!R!c (C_R 1 2))"),
            ("(f!R!a (g (+ 1 1)))", "(f!R!a (g 2))"),
            ("(+ (at0of2 (tup2 1 2)) (at1of2 (tup2 1 2)))", "3"),
            ("(val (some 4))", "4"),
            ("(val z)", "(val z)"),
            ("(val (g 4))", "(val (g 4))"),
            (
                "(select (store ((as const (Array Int Int)) 7) 1 2) (+ 0 1))",
                "2",
            ),
            ("(select ((as const (Array Int Int)) 7) 3)", "7"),
            ("(exists ((x Int)) (= 1 1))", "(exists ((x Int)) (= 1 1))"),
            (none, "true"),
            (some, "false"),
            (open, open),
        ] {
            assert_eq!(fold(term, &field), value);
        }
    }

    #[test]
    fn conditions_are_taken_out() {
        let mut found = vec![];
        let some = "(exists ((x Int)) (> x (f 1)))";
        let all = "(forall ((x Int)) (exists ((y Int)) (> x y)))";
        let term = format!("(ite (and {some} {all}) (g {some}) 2)");
        let lifted = "(ite (and condition!0 condition!1) (g condition!0) 2)";
        assert_eq!(lift(&term, &mut found), lifted);
        assert_eq!(found, [some, all]);
        let function = format!("(select (lambda ((z Int)) {some}) 1)");
        assert_eq!(lift(&function, &mut found), function);
        assert_eq!(lift("(+ 1 2)", &mut found), "(+ 1 2)");
        assert_eq!(found.len(), 2);
    }
}
