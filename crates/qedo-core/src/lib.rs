//! Qedo core: lexer, parser and syntax tree for the Qedo modeling language
//! (spec: `design/qedo-spec-v0.md`). Name resolution, type checking and
//! desugaring will build on the tree defined in [`ast`].
//!
//! The crate has no dependencies and does no I/O, so it compiles unchanged to
//! `wasm32-unknown-unknown` for the browser.
//!
//! ```
//! let result = qedo_core::parse("var x: 0..3 = 0\nexpect \"small\": always x < 3\n");
//! assert!(!result.has_errors());
//! assert_eq!(result.model.items.len(), 2);
//! ```

#![forbid(unsafe_code)]

pub mod ast;
pub mod diagnostic;
pub mod lexer;
pub mod library;
pub mod modules;
pub mod outline;
pub mod parser;
pub mod patterns;
pub mod refine;
pub mod span;

pub use diagnostic::{Diagnostic, Severity};
pub use outline::outline;
pub use parser::{parse, parse_expr, ParseResult};
pub use span::{LineIndex, Span};
