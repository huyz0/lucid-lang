//! What the source says about a type: whether it is a struct, and what its
//! methods take and give back. This reads text, not types, so a name that it
//! does not know is never guessed.
use std::collections::BTreeMap;

#[cfg(any(not(target_family = "wasm"), feature = "sources"))]
mod read;

/// How a method says that it refused. The names are types of other results,
/// which the adapter does not look at.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    all(target_family = "wasm", not(feature = "sources")),
    allow(dead_code)
)]
pub(super) enum Gives {
    Bool,
    /// The method does not say.
    Nothing,
    /// Numbers or strings, which do not say either.
    Value(Vec<String>),
    /// The declaration has no type for the result.
    Undeclared,
    /// Go: `error`, or values and `error`.
    Error(Vec<String>),
    /// Go: `(bool, error)`, or values before them.
    BoolError(Vec<String>),
    /// Go: values and `bool`.
    ValueBool(Vec<String>),
    /// Rust: `Result`, and the value that it holds.
    Result(Option<String>),
    /// Rust: `Result<bool, _>`.
    ResultBool,
    /// Rust: `Option`.
    Option(String),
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
    /// The kinds of arguments that can go here. Only types that surely do not
    /// fit are left out: they show that a call means another method.
    fits: Vec<Kind>,
    /// It has the very type that the adapter gives.
    exact: bool,
    /// A call can leave it out.
    optional: bool,
    /// It takes any number of arguments.
    rest: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Method {
    pub gives: Gives,
    /// Rust: `&mut self`.
    pub changes: bool,
    /// Go and Rust: it returns an error or a `Result`. Go: after how many values.
    pub fails: Option<usize>,
    /// Java: a `throws` clause.
    pub throws: bool,
    params: Vec<Param>,
}

#[cfg(any(not(target_family = "wasm"), feature = "sources"))]
impl Param {
    /// Any arguments, if the files do not show the parameters.
    fn any() -> Self {
        Self {
            fits: vec![Kind::Bool, Kind::Int],
            exact: false,
            optional: true,
            rest: true,
        }
    }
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
                param.is_some_and(|p| p.fits.contains(kind))
            })
    }

    /// It takes these arguments as they are.
    fn exact(&self, args: &[Kind]) -> bool {
        self.params.len() == args.len() && self.params.iter().all(|p| p.exact && !p.rest)
    }
}

#[derive(Debug, Default)]
pub(super) struct Host {
    /// A type of Go or Rust with values of its own, not an interface or a trait.
    pub is_struct: bool,
    /// It has type parameters without defaults.
    pub generic: bool,
    /// Kotlin: only its own module can see it.
    pub internal: bool,
    /// Java and Kotlin: the compiler prefers the method with the very types of
    /// the arguments. TypeScript takes the first declaration that fits, and Go
    /// and Rust have only one method of a name.
    closest: bool,
    pub package: Option<String>,
    methods: BTreeMap<String, Vec<Method>>,
}

impl Host {
    /// Every method of that name.
    fn methods(&self, name: &str) -> &[Method] {
        self.methods.get(name).map_or(&[], Vec::as_slice)
    }

    /// The methods that a call with these arguments can mean.
    pub fn meant(&self, name: &str, args: &[Kind]) -> Vec<&Method> {
        let mut all: Vec<_> = self
            .methods(name)
            .iter()
            .filter(|m| m.takes(args))
            .collect();
        if self.closest && all.iter().any(|m| m.exact(args)) {
            all.retain(|m| m.exact(args));
        }
        all
    }

    /// The method that a call with these arguments means. `None` if the files
    /// do not show it, as for one that the type inherits.
    pub fn method(&self, name: &str, args: &[Kind]) -> Result<Option<&Method>, String> {
        let all = self.meant(name, args);
        let Some(first) = all.first().copied() else {
            return Ok(None);
        };
        if all
            .iter()
            .any(|m| (&m.gives, m.throws) != (&first.gives, first.throws))
        {
            return Err(format!(
                "has several methods called {name} with different results that could take \
                 these arguments. Bind a small method with a name of its own"
            ));
        }
        Ok(Some(first))
    }
}
