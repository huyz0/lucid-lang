//! Finite account maps. Enumerate the same actor IDs used by dispatch,
//! keeping key evaluation and reference updates correlated on each path.
use super::{compact, statements, Body, Statement};
use crate::conform::{bind::ident, project::parse};

pub(super) fn root(lang: &str, snapshot: bool) -> &'static str {
    match lang {
        "rs" => "b.accounts",
        "go" => "b.book.accounts",
        "ts" if snapshot => "this.racyBook.accounts",
        "ts" => "this.book.accounts",
        _ => "book.accounts",
    }
}
pub(super) fn balances(lang: &str, snapshot: bool) -> (String, String) {
    let map = root(lang, snapshot);
    let field = |k| match lang {
        "rs" => format!("{map}[&{k}].balance.get()"),
        "go" => format!("{map}[{k}].balance"),
        "ts" => format!("{map}.get({k})!.balance"),
        "kt" => format!("{map}.getValue({k}).balance"),
        _ => format!("{map}.get({k}).balance"),
    };
    (field(1), field(2))
}
pub(super) fn observe(lang: &str, b: &mut Body, x: &str, y: &str) -> Result<(), String> {
    if lang == "rs" {
        return b.expect(&format!("let after=({x},{y})"));
    }
    let (decl, op) = match lang {
        "go" => ("", ":="),
        "kt" => ("val ", "="),
        "ts" => ("const ", "="),
        _ => ("var ", "="),
    };
    b.expect(&format!("{decl}afterAlice{op}{x}"))?;
    b.expect(&format!("{decl}afterBob{op}{y}"))
}

// The contract projects keys 1 and 2. Check that both exist exactly once
// and each entry allocates its own plain, mutable account.
pub(super) fn layout(lang: &str, code: &str) -> Result<bool, String> {
    let (prefix, suffix, entry, end) = match lang {
        "rs" if code.contains("token:Arc<()>") => (
            concat!(
                "pub(super)struct Account{pub(super)balance:Cell<i64>,pub(super)token:Arc<()>,}",
                "pub(super)struct Book{pub(super)accounts:HashMap<u32,Account>,}",
                "impl Book{pub(super)fn new()->Self{Self{accounts:HashMap::from(["
            ),
            "]),}}}",
            "(#,Account{token:Arc::new(()),balance:Cell::new(",
            "),},)",
        ),
        "rs" => (
            concat!(
                "pub(super)struct Account{pub(super)balance:Cell<i64>,}",
                "pub(super)struct Book{pub(super)accounts:HashMap<u32,Account>,}",
                "impl Book{pub(super)fn new()->Self{Self{accounts:HashMap::from(["
            ),
            "]),}}}",
            "(#,Account{balance:Cell::new(",
            "),},)",
        ),
        "go" => (
            concat!(
                "type Account struct{balance int}type Book struct{accounts map[int]*Account}",
                "func newBook()Book{return Book{accounts:map[int]*Account{"
            ),
            "}}}",
            "#:{balance:",
            "}",
        ),
        "ts" if code.contains("accounts:Map<") => (
            concat!(
                "export class Account{constructor(public balance:number){}}",
                "export class Book{readonly accounts:Map<number,Account>=new Map(["
            ),
            "]);}",
            "[#,new Account(",
            ")]",
        ),
        "ts" => (
            concat!(
                "export class Account{constructor(public balance:number){}}",
                "export class Book{readonly accounts:ReadonlyMap<number,Account>=new Map(["
            ),
            "]);}",
            "[#,new Account(",
            ")]",
        ),
        "kt" if code.contains("accounts=mutableMapOf(") => (
            "internal class Account(@Volatile var balance:Int)internal class Book{val accounts=mutableMapOf(",
            ")}",
            "# to Account(",
            ")",
        ),
        "kt" => (
            "internal class Account(@Volatile var balance:Int)internal class Book{val accounts=mapOf(",
            ")}",
            "# to Account(",
            ")",
        ),
        "java" if code.contains("accounts=new HashMap<>(") => (
            concat!(
                "final class JavaBook{static final class Account{int balance;",
                "Account(int value){balance=value;}}final Map<Integer,Account>accounts=new HashMap<>(Map.of("
            ),
            "));}",
            "#,new Account(",
            ")",
        ),
        _ => (
            concat!(
                "final class JavaBook{static final class Account{int balance;",
                "Account(int value){balance=value;}}final Map<Integer,Account>accounts=Map.of("
            ),
            ");}",
            "#,new Account(",
            ")",
        ),
    };
    let Some(entries) = code.strip_prefix(prefix) else {
        return Ok(false);
    };
    let mut rest = entries.strip_suffix(suffix).ok_or("invalid account map")?;
    let mut seen = [false; 2];
    for n in 0..2 {
        if n > 0 {
            rest = rest.strip_prefix(',').ok_or("missing account entry")?;
        }
        let (idx, tail) = (0..2)
            .find_map(|idx| {
                rest.strip_prefix(&entry.replace('#', &(idx + 1).to_string()))
                    .map(|tail| (idx, tail))
            })
            .ok_or("expected fresh account at key 1 or 2")?;
        if seen[idx] {
            return Err("duplicate account key".into());
        }
        seen[idx] = true;
        let (value, tail) = tail
            .split_once(end)
            .ok_or("unsupported account initializer")?;
        if value.parse::<i32>().is_err()
            && !value
                .split(if lang == "rs" { "::" } else { "." })
                .all(ident)
        {
            return Err("unsupported balance initializer".into());
        }
        rest = tail;
    }
    if !matches!(rest, "" | ",") {
        return Err("unsupported account map entries".into());
    }
    Ok(true)
}

pub(super) fn lookup(lang: &str, map: &str, rhs: &str, teller: usize) -> Result<usize, String> {
    let (prefix, end) = match lang {
        "rs" => (format!("&{map}[&"), "]"),
        "go" => (format!("{map}["), "]"),
        "kt" => (format!("{map}.getValue("), ")"),
        "ts" => (format!("{map}.get("), ")!"),
        _ => (format!("{map}.get("), ")"),
    };
    let key = rhs
        .strip_prefix(&prefix)
        .and_then(|v| v.strip_suffix(end))
        .ok_or_else(|| format!("unknown account lookup {rhs}"))?;
    let key = key
        .strip_prefix('(')
        .and_then(|k| k.strip_suffix(')'))
        .unwrap_or(key);
    // Evaluate on each feasible dispatch path. Only accept portable decimal
    // literals and one checked arithmetic operation on integer operands.
    let operand = |term: &str| -> Option<i32> {
        if term == "teller" {
            return i32::try_from(teller).ok();
        }
        let n = term.parse::<i32>().ok()?;
        (n >= 0 && term == n.to_string()).then_some(n)
    };
    let eval = || {
        if let Some((lhs, rhs)) = key.split_once('-') {
            operand(lhs)?.checked_sub(operand(rhs)?)
        } else if let Some((lhs, rhs)) = key.split_once('+') {
            operand(lhs)?.checked_add(operand(rhs)?)
        } else {
            operand(key)
        }
    };
    match eval() {
        Some(1) => Ok(0),
        Some(2) => Ok(1),
        Some(k) => Err(format!("missing account key {k} for teller {teller}")),
        None => Err(format!("unsupported account key expression {key}")),
    }
}

// Consume a complete, braced conditional. Reuse the host statement walker
// so that semicolon-free languages and nested expressions retain real spans.
pub(super) fn conditional(
    lang: &str,
    src: &str,
    line: &Statement,
) -> Result<(usize, Vec<Statement>), String> {
    let s = &src[line.range.clone()];
    let start = line.range.start + s.find('{').ok_or("expected braced reference assignments")?;
    let guard = compact(&src[line.range.start..start]);
    let actor = (1..=2)
        .find(|i| {
            guard
                == match lang {
                    "go" | "rs" => format!("if teller=={i}"),
                    "ts" => format!("if(teller==={i})"),
                    _ => format!("if(teller=={i})"),
                }
        })
        .ok_or("unsupported reference guard")?;
    let tree = parse(lang, src)?;
    let node = tree
        .root_node()
        .descendant_for_byte_range(start, line.range.end)
        .ok_or("missing reference block")?;
    if node.start_byte() != start
        || node.end_byte() != line.range.end
        || !matches!(node.kind(), "block" | "statement_block")
    {
        return Err(format!("unsupported reference block {}", node.kind()));
    }
    let mut lines = vec![];
    statements(node, src, &mut lines)?;
    Ok((actor, lines))
}
#[cfg(test)]
mod tests {
    use super::layout;
    #[test]
    fn fixed_maps_do_not_require_lifecycle_methods_or_generation_tokens() {
        for (lang,src) in [
            ("rs","pub(super)struct Account{pub(super)balance:Cell<i64>,}pub(super)struct Book{pub(super)accounts:HashMap<u32,Account>,}impl Book{pub(super)fn new()->Self{Self{accounts:HashMap::from([(1,Account{balance:Cell::new(30),},),(2,Account{balance:Cell::new(0),},)]),}}}"),
            ("kt","internal class Account(@Volatile var balance:Int)internal class Book{val accounts=mapOf(1 to Account(30),2 to Account(0))}"),
            ("ts","export class Account{constructor(public balance:number){}}export class Book{readonly accounts:ReadonlyMap<number,Account>=new Map([[1,new Account(30)],[2,new Account(0)]]);}"),
            ("java","final class JavaBook{static final class Account{int balance;Account(int value){balance=value;}}final Map<Integer,Account>accounts=Map.of(1,new Account(30),2,new Account(0));}")
        ] {assert!(layout(lang,src).unwrap(),"{lang}");}
    }
}
