//! Types and paths as MIR prints them.

/// How a character changes the number of open brackets.
fn change(c: char, previous: char) -> i32 {
    match c {
        '(' | '[' | '{' | '<' => 1,
        '>' if previous == '-' || previous == '=' => 0,
        ')' | ']' | '}' | '>' => -1,
        _ => 0,
    }
}

/// Every character outside of strings and character constants, with the
/// number of brackets that are open after it.
fn scan(text: &str) -> impl Iterator<Item = (usize, char, i32)> + '_ {
    let (mut depth, mut previous) = (0, ' ');
    let mut rest = text.char_indices();
    std::iter::from_fn(move || {
        let (at, c) = rest.next()?;
        let after = rest.as_str();
        // A single quote without a partner starts a lifetime.
        let quoted = c == '"'
            || (c == '\'' && (after.starts_with('\\') || after.chars().nth(1) == Some('\'')));
        if quoted {
            while let Some((_, inner)) = rest.next() {
                match inner {
                    '\\' => drop(rest.next()),
                    _ if inner == c => break,
                    _ => {}
                }
            }
        } else {
            depth += change(c, previous);
        }
        previous = c;
        Some((at, c, depth))
    })
}

/// Split at commas that are not inside brackets or strings.
pub fn split(text: &str) -> Vec<&str> {
    let (mut parts, mut start) = (vec![], 0);
    for (i, c, depth) in scan(text) {
        if c == ',' && depth == 0 {
            parts.push(text[start..i].trim());
            start = i + 1;
        }
    }
    let last = text[start..].trim();
    if !last.is_empty() {
        parts.push(last);
    }
    parts
}

/// The position of the bracket that closes the one at the start.
pub fn closing(text: &str) -> Option<usize> {
    scan(text)
        .find(|(_, _, depth)| *depth == 0)
        .map(|(i, ..)| i)
}

/// The position of `what` outside of brackets and strings.
pub fn find(text: &str, what: &str) -> Option<usize> {
    scan(text)
        .find(|(i, _, depth)| *depth == 0 && text[*i..].starts_with(what))
        .map(|(i, ..)| i)
}

/// A path without generic arguments: `Result::<(), Low>::Err` is
/// `["Result", "Err"]`, and `<A as B>::c` is `["<A as B>", "c"]`.
pub fn segments(path: &str) -> Vec<&str> {
    let mut parts = vec![];
    let mut rest = path.trim();
    while !rest.is_empty() {
        let end = if rest.starts_with(['<', '{']) {
            closing(rest).map_or(rest.len(), |i| i + 1)
        } else {
            rest.find([':', '<', '(']).unwrap_or(rest.len()).max(1)
        };
        let part = &rest[..end];
        // `Vec::<T>` has arguments, `<impl T>` and `<A as B>` are names.
        let arguments = part.starts_with('<') && !parts.is_empty() && !part.starts_with("<impl ");
        if !arguments {
            parts.push(part);
        }
        rest = rest[end..].trim_start_matches("::");
    }
    parts
}

/// The last name of a type: `std::sync::Mutex<State>` is `Mutex`.
pub fn base(ty: &str) -> &str {
    let ty = ty.trim().trim_start_matches("dyn ");
    segments(ty).last().copied().unwrap_or("")
}

/// The type arguments, without lifetimes.
pub fn arguments(ty: &str) -> Vec<&str> {
    let Some(open) = ty.find('<') else {
        return vec![];
    };
    let end = closing(&ty[open..]).map_or(ty.len(), |i| open + i);
    let mut parts = split(&ty[open + 1..end]);
    parts.retain(|p| !p.starts_with('\''));
    parts
}

/// Whether a type is `Box` or a pointer inside of it: `Unique` with a
/// `NonNull`, or `BoxRaw` since Rust 1.101. MIR writes the whole path of
/// those, so a type of another crate with such a name is not one of them.
pub fn is_owner(ty: &str) -> bool {
    match segments(ty)[..] {
        ["std" | "alloc", "boxed", "BoxRaw"] => true,
        ["std" | "core", "ptr", "Unique" | "NonNull"] => true,
        _ => base(ty) == "Box",
    }
}

/// The type behind a reference or a pointer.
pub fn target(ty: &str) -> Option<&str> {
    let ty = ty.trim();
    if let Some(rest) = ty.strip_prefix('&') {
        let rest = match rest.strip_prefix('\'') {
            Some(named) => named.split_once(' ').map_or(named, |(_, rest)| rest),
            None => rest,
        };
        return Some(rest.trim_start_matches("mut "));
    }
    ty.strip_prefix("*const ")
        .or_else(|| ty.strip_prefix("*mut "))
        .or_else(|| is_owner(ty).then(|| arguments(ty).first().copied().unwrap_or("")))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Class {
    /// A number or a truth value, with its name in a flow program.
    Scalar(&'static str),
    Reference,
    /// Anything with parts, or that the proof cannot look into.
    Compound,
}

pub fn class(ty: &str) -> Class {
    let name = match ty.trim() {
        "bool" => "bool",
        "i8" => "i8",
        "i16" => "i16",
        "i32" => "i32",
        "i64" | "isize" => "i64",
        "u8" => "u8",
        "u16" => "u16",
        "u32" | "char" => "u32",
        "u64" | "usize" => "u64",
        ty if target(ty).is_some() || ty.starts_with("fn(") => return Class::Reference,
        _ => return Class::Compound,
    };
    Class::Scalar(name)
}

pub fn is_guard(ty: &str) -> bool {
    ["MutexGuard", "RwLockReadGuard", "RwLockWriteGuard"].contains(&base(ty))
}

/// Types that can change behind a shared reference, or hold any code.
pub fn is_open(ty: &str) -> bool {
    const NAMES: [&str; 7] = [
        "Cell", "Atomic", "Mutex", "RwLock", "dyn ", "{closure", "fn(",
    ];
    NAMES.iter().any(|name| ty.contains(name))
}
