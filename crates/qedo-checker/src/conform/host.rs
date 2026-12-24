//! What the source says about a type: whether it is a struct, and what its
//! methods give back. This reads text, not types, so a name that it does not
//! know is never guessed.
use std::collections::BTreeMap;

#[cfg(any(not(target_family = "wasm"), feature = "sources"))]
mod read;

/// How a method says that it refused. The numbers are results before that one.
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
    /// Go: `error`, or a value and `error`.
    Error(usize),
    /// Go: `(bool, error)`.
    BoolError(usize),
    /// Go: a value and `bool`.
    ValueBool(usize),
    /// Rust: `Result`, whose value is not a Boolean.
    Result,
    /// Rust: `Result<bool, _>`.
    ResultBool,
    /// Rust: `Option`, whose value is not a Boolean.
    Option,
    /// A type that says nothing about refusals.
    Other(String),
    Async,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Method {
    pub gives: Gives,
    /// Rust: `&mut self`.
    pub changes: bool,
    /// Java: a `throws` clause.
    pub throws: bool,
}

#[derive(Debug, Default)]
pub(super) struct Host {
    /// A struct of Go or Rust, not an interface or a trait.
    pub is_struct: bool,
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

    /// The method that code would call. `None` if the files do not show it, as
    /// for one that the type inherits.
    pub fn method(&self, name: &str) -> Result<Option<&Method>, String> {
        let Some((first, others)) = self.methods.get(name).and_then(|all| all.split_first()) else {
            return Ok(None);
        };
        if others.iter().any(|other| other != first) {
            return Err(format!(
                "there are several methods called {name} with different results"
            ));
        }
        Ok(Some(first))
    }
}
