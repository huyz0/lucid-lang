//! Reads the arguments of a test step in the types that a method takes.
use super::super::host::{Holds, Kind, Param};

/// An argument of an action: its name, its kind and its smallest and largest
/// number.
pub(super) struct Argument {
    pub name: String,
    pub kind: Kind,
    pub range: (i64, i64),
}

/// The numbers that a type holds without a loss.
fn range(lang: &str, ty: &str) -> (i64, i64) {
    match (lang, ty) {
        ("go", "byte" | "uint8") | ("rs", "u8") => (0, 0xff),
        ("go", "uint16") | ("rs", "u16") => (0, 0xffff),
        (_, "int8" | "i8" | "byte" | "Byte") => (-0x80, 0x7f),
        (_, "int16" | "i16" | "short" | "Short") => (-0x8000, 0x7fff),
        (_, "uint" | "uint32" | "uint64" | "uintptr") => (0, i64::MAX),
        (_, "u32" | "u64" | "u128" | "usize") => (0, i64::MAX),
        // These lose digits of large numbers.
        (_, "float32" | "f32" | "float" | "Float") => (-(1 << 24), 1 << 24),
        _ => (i64::MIN, i64::MAX),
    }
}

/// Where an adapter finds a value of a test step.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Source {
    Argument,
    State,
}

/// The value for a parameter, converted if its type is another number.
pub(super) fn read(
    lang: &str,
    source: Source,
    arg: &Argument,
    param: Option<&Param>,
) -> Result<String, String> {
    let k = format!("{:?}", arg.name);
    let state = source == Source::State;
    let value = match lang {
        "java" if state => format!("s.state().get({k})"),
        "kt" if state => format!("s.state()[{k}]"),
        "go" if state => format!("s.State[{k}]"),
        _ if state => format!("s.state[{k}]"),
        "go" => format!("s.Arg({k})"),
        "rs" => format!("s.arg({k})?"),
        "ts" => format!("arg(s, {k})"),
        _ => format!("s.arg({k})"),
    };
    // `reset` of an adapter in Rust cannot return an error.
    let or = |message: &str| match state {
        true => "unwrap()".to_owned(),
        false => format!("ok_or({message:?})?"),
    };
    if arg.kind == Kind::Bool {
        return Ok(match lang {
            "java" if param.is_some_and(|p| p.ty.ends_with("Boolean")) => {
                format!("(Boolean) {value}")
            }
            "java" => format!("(boolean) {value}"),
            "kt" => format!("{value} as Boolean"),
            "rs" => format!("{value}.as_bool().{}", or("expected true or false")),
            "go" => match param {
                Some(p) if p.holds == Holds::Bool && p.ty != "bool" => {
                    format!("{}({value}.(bool))", p.ty)
                }
                _ => format!("{value}.(bool)"),
            },
            _ => format!("{value} as boolean"),
        });
    }
    let base = fitting(lang, &arg.name, arg.range, param)?;
    let int = match lang {
        "java" => format!("Math.toIntExact((Long) {value})"),
        "kt" => format!("Math.toIntExact({value} as Long)"),
        "rs" => format!("{value}.as_i64().{}", or("expected a number")),
        "go" => {
            let ty = param.filter(|_| base.is_some()).map_or("int", |p| &p.ty);
            return Ok(format!("{ty}({value}.(float64))"));
        }
        _ => format!("{value} as number"),
    };
    Ok(match (lang, base) {
        ("java", Some(ty @ ("long" | "Long"))) => format!("({ty}) {value}"),
        ("kt", Some("Long")) => format!("{value} as Long"),
        (_, base) => convert(lang, int, base),
    })
}

/// The number of the copy of an actor, which is `id` in the adapter.
pub(super) fn number(
    lang: &str,
    id: &str,
    copies: u32,
    param: Option<&Param>,
) -> Result<String, String> {
    let base = fitting(lang, "the number of the actor", (1, copies.into()), param)?;
    Ok(match (lang, base) {
        ("rs", Some("u32")) => id.to_owned(),
        // The test may not see an alias.
        ("rs", Some(base)) => format!("{id} as {base}"),
        ("go", Some(_)) if param.is_some_and(|p| p.ty != "int") => {
            format!("{}({id})", param.map_or("", |p| &p.ty))
        }
        ("go", _) => id.to_owned(),
        (_, base) => convert(lang, id.to_owned(), base),
    })
}

/// The type of number that the parameter has, if the files show it.
fn fitting<'a>(
    lang: &str,
    name: &str,
    (lo, hi): (i64, i64),
    param: Option<&'a Param>,
) -> Result<Option<&'a str>, String> {
    let Some((ty, Holds::Number(base))) = param.map(|p| (&p.ty, &p.holds)) else {
        return Ok(None);
    };
    let (least, most) = range(lang, base);
    if lo < least || hi > most {
        return Err(format!(
            "takes {ty}, which cannot hold every value of {name}, from {lo} to {hi}. \
             Give it a smaller range in the model, or bind a small method that takes a larger type"
        ));
    }
    Ok(Some(base))
}

/// Converts an `int` of Java, an `Int` of Kotlin, an `i64` of Rust or a number
/// of TypeScript.
fn convert(lang: &str, int: String, base: Option<&str>) -> String {
    match (lang, base) {
        ("java", Some("Long")) => format!("(Long) (long) {int}"),
        ("java", Some("Short")) => format!("(Short) (short) {int}"),
        ("java", Some("Byte")) => format!("(Byte) (byte) {int}"),
        ("java", Some("Double")) => format!("(Double) (double) {int}"),
        ("java", Some("Float")) => format!("(Float) (float) {int}"),
        // Also for `Integer`: of several methods, Java prefers one for `long`.
        ("java", Some(base)) if base != "int" => format!("({base}) {int}"),
        ("kt", Some(base)) if base != "Int" => format!("({int}).to{base}()"),
        ("rs", Some(base)) if base != "i64" => format!("{int} as {base}"),
        ("ts", Some("bigint")) => format!("BigInt({int})"),
        _ => int,
    }
}
