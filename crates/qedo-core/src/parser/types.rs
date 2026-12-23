//! Type expressions and `type` definitions.

use super::{PResult, Parser};
use crate::ast::*;
use crate::lexer::TokenKind as T;

impl<'a> Parser<'a> {
    /// A type, with any trailing `or none`: `map 1..N to Phil or none`.
    pub(super) fn type_expr(&mut self) -> PResult<TypeExpr> {
        let start = self.start();
        let mut ty = self.nested(Self::type_atom)?;
        while self.at(T::Or) && self.nth(1) == T::KwNone {
            self.chain()?;
            self.bump();
            self.bump();
            ty = TypeExpr {
                kind: TypeKind::Optional(Box::new(ty)),
                span: self.since(start),
            };
        }
        Ok(ty)
    }

    fn type_atom(&mut self) -> PResult<TypeExpr> {
        let start = self.start();
        let kind = match self.kind() {
            T::Set => {
                self.bump();
                self.expect(T::Of, "after 'set', like `set of 1..3`")?;
                TypeKind::Set(Box::new(self.type_expr()?))
            }
            T::List => {
                self.bump();
                self.expect(T::Of, "after 'list', like `list of Msg max 4`")?;
                let elem = self.type_expr()?;
                self.expect_word("max", "and a length limit, like `list of Msg max 4`")?;
                let max = self.bound()?;
                TypeKind::List {
                    elem: Box::new(elem),
                    max: Box::new(max),
                }
            }
            T::Map => {
                self.bump();
                let key = self.type_expr()?;
                self.expect_word(
                    "to",
                    "between the key and value types, like `map 1..3 to bool`",
                )?;
                let value = self.type_expr()?;
                TypeKind::Map {
                    key: Box::new(key),
                    value: Box::new(value),
                }
            }
            T::LParen => {
                self.bump();
                let mut items = vec![self.type_expr()?];
                while self.eat(T::Comma) {
                    if self.at(T::RParen) {
                        break;
                    }
                    items.push(self.type_expr()?);
                }
                self.expect(T::RParen, "to close the tuple type")?;
                if items.len() == 1 {
                    return Ok(items.pop().unwrap());
                }
                TypeKind::Tuple(items)
            }
            _ => {
                // A range (`0..N`, `-5..5`) or a type name (`bool`, `Colour`).
                if !self.at_expr_start() {
                    return Err(self.unexpected("a type such as `bool`, `0..10` or `set of T`"));
                }
                let lo = self.additive()?;
                if self.eat(T::DotDot) {
                    let hi = self.additive()?;
                    TypeKind::Range {
                        lo: Box::new(lo),
                        hi: Box::new(hi),
                    }
                } else if let Some(name) = super::expr::dotted(&lo) {
                    let span = lo.span;
                    TypeKind::Named(Ident { name, span })
                } else {
                    return Err(self.error_help(
                        lo.span,
                        "expected a type",
                        "types look like `bool`, `0..10`, `set of T`, `map K to V` or a type name",
                    ));
                }
            }
        };
        Ok(TypeExpr {
            kind,
            span: self.since(start),
        })
    }

    /// The right-hand side of `type Name = …`.
    pub(super) fn type_def(&mut self) -> PResult<TypeDef> {
        if self.at(T::LBrace) {
            self.bump();
            let fields = self.fields(T::RBrace)?;
            self.expect(T::RBrace, "to close the record type")?;
            return Ok(TypeDef::Record(fields));
        }
        let is_union = self.at(T::Ident)
            && (matches!(self.nth(1), T::Pipe | T::LParen)
                || (self.nth(1) == T::Newline
                    && self.nth(2) == T::Indent
                    && self.nth(3) == T::Pipe)
                || (matches!(self.nth(1), T::Newline | T::Eof)
                    && self.text().starts_with(|c: char| c.is_ascii_lowercase())
                    && !matches!(self.text(), "bool" | "int")));
        if !is_union {
            return Ok(TypeDef::Alias(self.type_expr()?));
        }
        let mut variants = Vec::new();
        let mut continued = false;
        loop {
            let start = self.start();
            let name = self.ident("a variant name")?;
            let fields = if self.eat(T::LParen) {
                let f = self.fields(T::RParen)?;
                self.expect(T::RParen, "to close the variant's fields")?;
                f
            } else {
                Vec::new()
            };
            variants.push(Variant {
                name,
                fields,
                span: self.since(start),
            });
            if self.eat(T::Pipe) {
                continue;
            }
            // A long union may continue on indented lines that start with `|`.
            if self.at(T::Newline) && self.nth(1) == T::Indent && self.nth(2) == T::Pipe {
                self.bump();
                self.bump();
                self.bump();
                continued = true;
                continue;
            }
            if continued && self.at(T::Newline) && self.nth(1) == T::Pipe {
                self.bump();
                self.bump();
                continue;
            }
            break;
        }
        if continued {
            self.eat(T::Newline);
            if !self.eat(T::Dedent) {
                return Err(self.unexpected("another `| Variant` line or the end of the type"));
            }
        }
        Ok(TypeDef::Union(variants))
    }

    /// `name: Type, …` up to (not including) `close`.
    fn fields(&mut self, close: T) -> PResult<Vec<Field>> {
        let mut fields = Vec::new();
        while !self.at(close) {
            let name = self.name_like("a field name")?;
            self.expect(T::Colon, "and a type after the field name")?;
            let ty = self.type_expr()?;
            fields.push(Field { name, ty });
            if !self.eat(T::Comma) {
                break;
            }
        }
        Ok(fields)
    }
}
