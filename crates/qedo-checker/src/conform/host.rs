//! What the source says about a type: whether it is a struct, and what its
//! methods take and give back. This reads text, not types, so a name that it
//! does not know is never guessed.
use std::collections::BTreeMap;

#[cfg(any(not(target_family = "wasm"), feature = "sources"))]
mod read;

/// How a method says that it refused. The numbers are results before that one,
/// which say neither yes nor no.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    all(target_family = "wasm", not(feature = "sources")),
    allow(dead_code)
)]
pub(super) enum Gives {
    Bool,
    /// Nothing, or a number or string: the method does not say.
    Nothing,
    /// The declaration has no type for the result.
    Undeclared,
    /// Go: `error`, or values and `error`.
    Error(usize),
    /// Go: `(bool, error)`.
    BoolError(usize),
    /// Go: values and `bool`.
    ValueBool(usize),
    /// Rust: `Result`. Whether it holds a value.
    Result(bool),
    /// Rust: `Result<bool, _>`.
    ResultBool,
    /// Rust: `Option`.
    Option,
    /// A type that does not tell what a refusal is.
    Other(String),
    Async,
}

/// The kinds of values that code in every language can take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Bool,
    Int,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Param {
    ty: String,
    /// A call can leave it out.
    optional: bool,
    /// It takes any number of arguments.
    rest: bool,
}

impl Param {
    /// Whether an argument can go here. Only types that surely do not fit are
    /// left out: they show that a call means another method of that name.
    fn fits(&self, kind: Kind) -> bool {
        let text = matches!(
            self.ty.as_str(),
            "string" | "String" | "&str" | "char" | "Char"
        );
        let boolean = matches!(self.ty.as_str(), "bool" | "boolean" | "Boolean");
        let number = number(&self.ty);
        match kind {
            Kind::Bool => !text && !number,
            Kind::Int => !text && !boolean,
        }
    }
}

/// A number in one of the languages.
fn number(ty: &str) -> bool {
    matches!(
        ty,
        "int"
            | "int8"
            | "int16"
            | "int32"
            | "int64"
            | "uint"
            | "uint8"
            | "uint16"
            | "uint32"
            | "uint64"
            | "float32"
            | "float64"
            | "rune"
            | "i8"
            | "i16"
            | "i32"
            | "i64"
            | "i128"
            | "isize"
            | "u8"
            | "u16"
            | "u32"
            | "u64"
            | "u128"
            | "usize"
            | "f32"
            | "f64"
            | "byte"
            | "short"
            | "long"
            | "float"
            | "double"
            | "Byte"
            | "Short"
            | "Int"
            | "Integer"
            | "Long"
            | "Float"
            | "Double"
            | "number"
            | "bigint"
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Method {
    pub gives: Gives,
    /// Rust: `&mut self`.
    pub changes: bool,
    /// Java: a `throws` clause.
    pub throws: bool,
    params: Vec<Param>,
}

impl Method {
    fn takes(&self, args: &[Kind]) -> bool {
        let needed = self
            .params
            .iter()
            .filter(|p| !p.optional && !p.rest)
            .count();
        let mut params = self.params.iter();
        let mut last = None;
        needed <= args.len()
            && args.iter().all(|kind| {
                let param = match last {
                    Some(rest) => Some(rest),
                    None => params.next(),
                };
                last = param.filter(|p| p.rest);
                param.is_some_and(|p| p.fits(*kind))
            })
    }
}

#[derive(Debug, Default)]
pub(super) struct Host {
    /// A struct of Go or Rust, not an interface or a trait.
    pub is_struct: bool,
    /// It has type parameters without defaults.
    pub generic: bool,
    pub package: Option<String>,
    methods: BTreeMap<String, Vec<Method>>,
}

impl Host {
    /// There are no parsers here.
    #[cfg(all(target_family = "wasm", not(feature = "sources")))]
    pub fn find(_: &str, _: &[&str], _: &str) -> Result<Option<Self>, String> {
        Ok(None)
    }

    /// Every method of that name.
    pub fn methods(&self, name: &str) -> &[Method] {
        self.methods.get(name).map_or(&[], Vec::as_slice)
    }

    /// The method that a call with these arguments means. `None` if the files
    /// do not show it, as for one that the type inherits.
    pub fn method(&self, name: &str, args: &[Kind]) -> Result<Option<&Method>, String> {
        let mut all = self.methods(name).iter().filter(|m| m.takes(args));
        let Some(first) = all.next() else {
            return Ok(None);
        };
        if all.any(|m| (&m.gives, m.throws) != (&first.gives, first.throws)) {
            return Err(format!(
                "has several methods called {name} with different results"
            ));
        }
        Ok(Some(first))
    }
}
