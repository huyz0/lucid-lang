//! What the source says about a type: whether it is a struct, and what its
//! methods take and give back. This reads text, not types, so a name that it
//! does not know is never guessed.
use std::collections::BTreeMap;

mod call;
mod member;
pub(super) use call::{Call, From};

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
    /// A name of the model, such as `red` of `type Colour = red | green`.
    Name,
}

/// What a parameter can hold.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    all(target_family = "wasm", not(feature = "sources")),
    allow(dead_code)
)]
pub(super) enum Holds {
    Bool,
    /// The type of the language that the parameter has, or that its type is
    /// made from.
    Number(String),
    /// Text, and the type of the language like that of a number.
    Text(String),
    /// TypeScript: a union of text with one of the others.
    OrText(Box<Holds>),
    /// Java and Kotlin: an enum of the files, with the types around it.
    Enum(String),
    /// None of these, such as a list.
    Never,
    /// Go: `context.Context`.
    Context,
    /// A type that the files do not explain.
    Other,
}

impl Holds {
    /// The type of number, if it surely holds one.
    pub fn number(&self) -> Option<&str> {
        match self {
            Self::Number(base) => Some(base),
            Self::OrText(other) => other.number(),
            _ => None,
        }
    }

    /// Only types that surely do not fit are left out.
    fn takes(&self, kind: Kind) -> bool {
        match self {
            Self::Bool => kind == Kind::Bool,
            Self::Number(_) => kind == Kind::Int,
            Self::Text(_) | Self::Enum(_) => kind == Kind::Name,
            Self::OrText(other) => kind == Kind::Name || other.takes(kind),
            Self::Never | Self::Context => false,
            Self::Other => true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Param {
    /// Empty if it has none.
    pub name: String,
    /// As it is written.
    pub ty: String,
    pub holds: Holds,
    /// It has the very type that the adapter gives without a conversion.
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
    /// Go: the type of the result, as far as the names in the files explain it.
    value: String,
    /// TypeScript: `private` or `protected`. The other languages have no such
    /// methods here.
    pub private: bool,
    /// A look at the state cannot call it: it is not one of a shared object,
    /// gives its value later, or gives several.
    barred: bool,
    /// Java: a `throws` clause.
    pub throws: bool,
    /// `None` if the files do not show them.
    params: Option<Vec<Param>>,
}

/// Data of a type, or a getter that looks like it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Field {
    name: String,
    /// As far as the names in the files explain it.
    ty: String,
    private: bool,
}

/// Where an adapter reads a variable of the model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Member {
    Field {
        name: String,
        ty: String,
        private: bool,
    },
    Getter {
        name: String,
        ty: String,
        throws: bool,
    },
}

impl Param {
    /// A string or a character.
    fn text(&self) -> bool {
        matches!(
            self.ty.as_str(),
            "string" | "String" | "&str" | "char" | "Char"
        )
    }
}

impl Host {
    /// Whether the type has a method of this name that an adapter can call.
    #[cfg(any(not(target_family = "wasm"), feature = "sources"))]
    pub fn has(&self, method: &str) -> bool {
        self.methods(method).iter().any(|method| !method.private)
    }

    /// Whether a method of this name can give the state of so many variables.
    #[cfg(any(not(target_family = "wasm"), feature = "sources"))]
    pub fn observes(&self, method: &str, variables: usize) -> bool {
        self.methods(method).iter().any(|method| {
            let says = match method.gives {
                Gives::Nothing | Gives::Async => false,
                Gives::Bool => variables == 1,
                _ => true,
            };
            says && !method.private && !method.changes && method.takes(&[])
        })
    }
}

impl Method {
    pub fn shows_parameters(&self) -> bool {
        self.params.is_some()
    }

    /// Go: the first parameter is a `context.Context`.
    pub fn takes_context(&self) -> bool {
        let first = self.params.as_ref().and_then(|params| params.first());
        first.is_some_and(|p| p.holds == Holds::Context)
    }

    /// It can take these arguments, in this order.
    fn takes(&self, args: &[Kind]) -> bool {
        let Some(params) = &self.params else {
            return true;
        };
        let mut params = params.iter().filter(|p| p.holds != Holds::Context);
        let mut last = None;
        args.iter().all(|kind| {
            last = last.filter(|p: &&Param| p.rest).or_else(|| params.next());
            last.is_some_and(|p| p.holds.takes(*kind))
        }) && params.all(|p| p.optional || p.rest)
    }

    /// It takes these arguments as they are.
    fn exact(&self, args: &[Kind]) -> bool {
        self.params.as_ref().is_some_and(|params| {
            params.len() == args.len() && params.iter().all(|p| p.exact && !p.rest)
        })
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
    fields: Vec<Field>,
}

impl Host {
    /// Every method of that name.
    fn methods(&self, name: &str) -> &[Method] {
        self.methods.get(name).map_or(&[], Vec::as_slice)
    }

    /// The methods that a call with these arguments, in this order, can mean.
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
}
