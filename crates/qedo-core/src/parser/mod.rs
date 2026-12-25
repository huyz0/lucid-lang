//! Recursive-descent parser for Qedo (spec v0.3).
//!
//! The parser never stops at the first problem. When a line cannot be parsed it
//! reports a diagnostic, skips that line (and any block under it), and carries on,
//! so the editor can show every error at once and the rest of the model still
//! produces a tree.
//!
//! Layout: this file holds the token cursor and shared helpers; `items.rs`
//! parses declarations, `stmt.rs` statements, `expr.rs` expressions and
//! `types.rs` type expressions.

mod annotations;
mod expr;
mod items;
mod stmt;
mod types;

use crate::ast::{Ident, Model, StrLit};
use crate::diagnostic::Diagnostic;
use crate::lexer::{self, Token, TokenKind};
use crate::span::Span;

/// The tree for one file plus every problem found while reading it.
#[derive(Clone, Debug)]
pub struct ParseResult {
    pub model: Model,
    pub diagnostics: Vec<Diagnostic>,
}

impl ParseResult {
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.severity == crate::diagnostic::Severity::Error)
    }
}

/// Parses a whole `.qed` file.
pub fn parse(src: &str) -> ParseResult {
    let mut p = Parser::new(src);
    let model = p.model();
    let mut diagnostics = p.diags;
    diagnostics.sort_by_key(|d| d.span.start);
    ParseResult { model, diagnostics }
}

/// Parses a single expression, for the REPL, the `view` editor and tests.
pub fn parse_expr(src: &str) -> (Option<crate::ast::Expr>, Vec<Diagnostic>) {
    let mut p = Parser::new(src);
    let e = p.expr().ok();
    if e.is_some() {
        p.eat(TokenKind::Newline);
        if !p.at(TokenKind::Eof) {
            let found = p.found();
            p.diags.push(Diagnostic::error(
                p.span(),
                format!("expected the end of the expression, found {found}"),
            ));
        }
    }
    (e, p.diags)
}

/// Marker for "an error was reported; recover at the enclosing line".
#[derive(Debug)]
pub(crate) struct Recover;

pub(crate) type PResult<T> = Result<T, Recover>;

pub(crate) struct Parser<'a> {
    annotations: std::collections::BTreeMap<u32, Vec<crate::ast::Annotation>>,
    src: &'a str,
    tokens: Vec<Token>,
    pos: usize,
    /// End offset of the last consumed token that is not layout.
    last_end: usize,
    pub(crate) diags: Vec<Diagnostic>,
    /// Set while parsing a bound such as `max 2 * N (lossy)`, where a `(` after
    /// the expression starts a list of options, not a call.
    pub(crate) no_calls: bool,
    /// Current nesting of expressions and blocks, limited by [`MAX_DEPTH`].
    depth: u32,
    /// Operators seen in the current line, limited by [`MAX_CHAIN`].
    chained: u32,
    /// Whether the file has a `def next(…)`.
    defines_next: bool,
}

/// How deeply expressions and blocks may nest. Deeper input is reported as an
/// error instead of overflowing the stack (which would abort a browser tab).
pub(crate) const MAX_DEPTH: u32 = 64;

/// How many operators one line may chain (`a + b + c …`). A chain nests to the
/// left without going through [`Parser::nested`], one level per operator.
pub(crate) const MAX_CHAIN: u32 = 1000;

impl<'a> Parser<'a> {
    fn new(src: &'a str) -> Self {
        let (tokens, diags) = lexer::lex(src);
        let defines_next = tokens.windows(3).any(|t| {
            let kinds = [t[0].kind, t[1].kind, t[2].kind];
            kinds == [TokenKind::Def, TokenKind::Ident, TokenKind::LParen]
                && &src[t[1].span.range()] == "next"
        });
        Parser {
            defines_next,
            annotations: Default::default(),
            src,
            tokens,
            pos: 0,
            last_end: 0,
            diags,
            no_calls: false,
            depth: 0,
            chained: 0,
        }
    }

    // --- Cursor -----------------------------------------------------------

    pub(crate) fn kind(&self) -> TokenKind {
        self.tokens[self.pos].kind
    }

    pub(crate) fn nth(&self, n: usize) -> TokenKind {
        let i = (self.pos + n).min(self.tokens.len() - 1);
        self.tokens[i].kind
    }

    pub(crate) fn span(&self) -> Span {
        self.tokens[self.pos].span
    }

    fn nth_text(&self, n: usize) -> &'a str {
        let i = (self.pos + n).min(self.tokens.len() - 1);
        &self.src[self.tokens[i].span.range()]
    }

    /// Whether no space comes before the token `n` places on.
    fn nth_touches(&self, n: usize) -> bool {
        let i = (self.pos + n).min(self.tokens.len() - 1);
        i > 0 && self.tokens[i - 1].span.end == self.tokens[i].span.start
    }

    pub(crate) fn text(&self) -> &'a str {
        self.nth_text(0)
    }

    pub(crate) fn at(&self, kind: TokenKind) -> bool {
        self.kind() == kind
    }

    /// Whether the current token is the identifier `word` (a contextual keyword
    /// such as `pool`, `leads`, `timer` or `max`).
    pub(crate) fn at_word(&self, word: &str) -> bool {
        self.at(TokenKind::Ident) && self.text() == word
    }

    pub(crate) fn nth_is_word(&self, n: usize, word: &str) -> bool {
        self.nth(n) == TokenKind::Ident && self.nth_text(n) == word
    }

    pub(crate) fn bump(&mut self) -> Token {
        let tok = self.tokens[self.pos];
        if !matches!(
            tok.kind,
            TokenKind::Newline | TokenKind::Indent | TokenKind::Dedent | TokenKind::Eof
        ) {
            self.last_end = tok.span.end as usize;
        }
        if tok.kind != TokenKind::Eof {
            self.pos += 1;
        }
        if tok.kind == TokenKind::Newline {
            self.chained = 0;
        }
        tok
    }

    pub(crate) fn eat(&mut self, kind: TokenKind) -> bool {
        if self.at(kind) {
            self.bump();
            true
        } else {
            false
        }
    }

    pub(crate) fn eat_word(&mut self, word: &str) -> bool {
        if self.at_word(word) {
            self.bump();
            true
        } else {
            false
        }
    }

    /// Start offset of the current token, for building node spans.
    pub(crate) fn start(&self) -> usize {
        self.span().start as usize
    }

    /// Span from `start` to the end of the last consumed token.
    pub(crate) fn since(&self, start: usize) -> Span {
        Span::new(start, self.last_end.max(start))
    }

    fn prev_kind(&self) -> Option<TokenKind> {
        self.pos.checked_sub(1).map(|i| self.tokens[i].kind)
    }

    /// Runs `f` one nesting level deeper, failing past [`MAX_DEPTH`].
    pub(crate) fn nested<T>(&mut self, f: impl FnOnce(&mut Self) -> PResult<T>) -> PResult<T> {
        if self.depth >= MAX_DEPTH {
            let span = self.span();
            return Err(self.error_help(
                span,
                "this is nested too deeply",
                format!("Qedo allows at most {MAX_DEPTH} levels of brackets, operators or blocks; split it up with `def`"),
            ));
        }
        self.depth += 1;
        let result = f(self);
        self.depth -= 1;
        result
    }

    /// Counts one more operator in the current line, failing past [`MAX_CHAIN`].
    pub(crate) fn chain(&mut self) -> PResult<()> {
        self.chained += 1;
        if self.chained > MAX_CHAIN {
            let span = self.span();
            return Err(self.error_help(
                span,
                "this expression is too long",
                format!(
                    "Qedo allows at most {MAX_CHAIN} operators in one line; split it up with `def`"
                ),
            ));
        }
        Ok(())
    }

    // --- Errors -----------------------------------------------------------

    /// How the current token is named in an error message.
    pub(crate) fn found(&self) -> String {
        let k = self.kind();
        match k {
            TokenKind::Ident | TokenKind::Int => format!("'{}'", self.text()),
            TokenKind::Str => format!("the text {}", self.text()),
            _ if k.is_keyword() => format!("the keyword '{}'", self.text()),
            _ => k.describe().to_string(),
        }
    }

    pub(crate) fn error(&mut self, span: Span, message: impl Into<String>) -> Recover {
        self.diags.push(Diagnostic::error(span, message));
        Recover
    }

    pub(crate) fn error_help(
        &mut self,
        span: Span,
        message: impl Into<String>,
        help: impl Into<String>,
    ) -> Recover {
        self.diags
            .push(Diagnostic::error(span, message).with_help(help));
        Recover
    }

    /// Reports "expected X, found Y" at the current token.
    pub(crate) fn unexpected(&mut self, expected: &str) -> Recover {
        if self.at(TokenKind::Error) {
            // The lexer already explained what is wrong with this character.
            return Recover;
        }
        let msg = format!("expected {expected}, found {}", self.found());
        self.error(self.span(), msg)
    }

    pub(crate) fn expect(&mut self, kind: TokenKind, context: &str) -> PResult<Token> {
        if self.at(kind) {
            Ok(self.bump())
        } else {
            let name = if kind.is_keyword() {
                format!("'{}'", kind.describe())
            } else {
                kind.describe().to_string()
            };
            let what = if context.is_empty() {
                name
            } else {
                format!("{name} {context}")
            };
            Err(self.unexpected(&what))
        }
    }

    pub(crate) fn expect_word(&mut self, word: &str, context: &str) -> PResult<()> {
        if self.eat_word(word) {
            Ok(())
        } else {
            Err(self.unexpected(&format!("'{word}' {context}")))
        }
    }

    // --- Small pieces -----------------------------------------------------

    pub(crate) fn ident(&mut self, what: &str) -> PResult<Ident> {
        if self.at(TokenKind::Ident) {
            let tok = self.bump();
            Ok(Ident {
                name: self.src[tok.span.range()].to_string(),
                span: tok.span,
            })
        } else {
            let mut msg = format!("expected {what}, found {}", self.found());
            if self.kind().is_keyword() {
                msg.push_str(" (keywords cannot be used as names)");
            }
            Err(self.error(self.span(), msg))
        }
    }

    /// A name where keywords are also accepted: field names (`Request(from: c)`),
    /// modifier words (`drop when full`) and settings (`deadlock on`).
    pub(crate) fn name_like(&mut self, what: &str) -> PResult<Ident> {
        if self.at_name_like() {
            let tok = self.bump();
            Ok(Ident {
                name: self.src[tok.span.range()].to_string(),
                span: tok.span,
            })
        } else {
            Err(self.unexpected(what))
        }
    }

    pub(crate) fn at_name_like(&self) -> bool {
        self.at(TokenKind::Ident) || self.kind().is_keyword()
    }

    /// One or more names separated by commas: `p, q`.
    pub(crate) fn ident_list(&mut self, what: &str) -> PResult<Vec<Ident>> {
        let mut names = vec![self.ident(what)?];
        while self.at(TokenKind::Comma) && self.nth(1) == TokenKind::Ident {
            self.bump();
            names.push(self.ident(what)?);
        }
        Ok(names)
    }

    pub(crate) fn string(&mut self, what: &str) -> PResult<StrLit> {
        let tok = self.expect(TokenKind::Str, what)?;
        Ok(StrLit {
            value: lexer::unescape(&self.src[tok.span.range()]),
            span: tok.span,
        })
    }

    // --- Lines and blocks -------------------------------------------------

    /// Requires the end of the current line. A line whose last part was an
    /// indented block has already ended.
    pub(crate) fn end_line(&mut self) -> PResult<()> {
        match self.kind() {
            TokenKind::Newline => {
                self.bump();
                Ok(())
            }
            _ if self.prev_kind() == Some(TokenKind::Dedent) => Ok(()),
            TokenKind::Assign => {
                let span = self.span();
                Err(self.error_help(
                    span,
                    "expected the end of the line, found '='",
                    "to compare two values write `==`",
                ))
            }
            _ => Err(self.unexpected("the end of the line")),
        }
    }

    /// Skips the rest of the current line, and the indented block under it if
    /// there is one, so parsing can resume at the next line.
    pub(crate) fn recover_line(&mut self) {
        let mut depth = 0u32;
        loop {
            match self.kind() {
                TokenKind::Eof => break,
                TokenKind::Newline => {
                    self.bump();
                    if depth == 0 && !self.at(TokenKind::Indent) {
                        break;
                    }
                }
                TokenKind::Indent => {
                    depth += 1;
                    self.bump();
                }
                TokenKind::Dedent => {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                    self.bump();
                    if depth == 0 && !self.at(TokenKind::Indent) {
                        break;
                    }
                }
                _ => {
                    self.bump();
                }
            }
        }
    }

    /// Parses an indented block of lines after a `:` at the end of a line,
    /// calling `line` once per line. Errors inside a line are recovered there.
    pub(crate) fn block<T>(
        &mut self,
        after: &str,
        mut line: impl FnMut(&mut Self) -> PResult<T>,
    ) -> PResult<Vec<T>> {
        if !self.at(TokenKind::Newline) {
            return Err(self.unexpected(&format!("the end of the line after '{after}:'")));
        }
        self.bump();
        if !self.at(TokenKind::Indent) {
            let span = self.span();
            return Err(self.error_help(
                span,
                format!("expected an indented block after '{after}:'"),
                "indent the lines that belong to it by 4 more spaces",
            ));
        }
        self.bump();
        let mut out = Vec::new();
        while !self.at(TokenKind::Dedent) && !self.at(TokenKind::Eof) {
            if self.at(TokenKind::Indent) {
                let span = self.span();
                self.error_help(
                    span,
                    "this line is indented more than the line before it",
                    "only lines after a ':' start a new indented block",
                );
                self.recover_line();
                continue;
            }
            let before = self.pos;
            match line(self) {
                Ok(item) => out.push(item),
                Err(Recover) => {
                    if self.pos == before || !self.just_finished_line() {
                        self.recover_line();
                    }
                }
            }
        }
        self.eat(TokenKind::Dedent);
        Ok(out)
    }

    /// Whether the parser sits at the start of a fresh line (so no recovery is
    /// needed after an error that was reported inside a nested block).
    fn just_finished_line(&self) -> bool {
        matches!(
            self.prev_kind(),
            Some(TokenKind::Newline) | Some(TokenKind::Dedent)
        )
    }

    // --- Whole file -------------------------------------------------------

    fn model(&mut self) -> Model {
        let mut items = Vec::new();
        while !self.at(TokenKind::Eof) {
            match self.kind() {
                TokenKind::Indent => {
                    let span = self.span();
                    self.error_help(
                        span,
                        "this line is indented, but it is not inside a block",
                        "declarations such as `var` and `action` start at the left edge",
                    );
                    self.recover_line();
                    continue;
                }
                TokenKind::Dedent | TokenKind::Newline => {
                    self.bump();
                    continue;
                }
                _ => {}
            }
            let before = self.pos;
            match self.item() {
                Ok(item) => items.push(item),
                Err(Recover) => {
                    if self.pos == before || !self.just_finished_line() {
                        self.recover_line();
                    }
                }
            }
        }
        Model {
            items,
            annotations: std::mem::take(&mut self.annotations),
            files: vec![],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookahead_and_recovery_stop_at_the_end() {
        let mut p = Parser::new("x");
        while !p.at(TokenKind::Eof) {
            p.bump();
        }
        assert_eq!(p.nth(0), TokenKind::Eof);
        assert_eq!(p.nth(5), TokenKind::Eof);
        assert_eq!(p.nth_text(5), "");
        p.recover_line();
        assert!(p.at(TokenKind::Eof));
    }
}
