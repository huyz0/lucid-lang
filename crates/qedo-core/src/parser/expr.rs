//! Expressions, following the precedence table of spec §3.2 (loosest first):
//!
//! | level | forms | function |
//! |---|---|---|
//! | 11 | `always`, `eventually`, `never`, `possible`, `next`, `conserved` (prefix); `until`, `leads to` (right-assoc); `for each`, `all`/`some`/`count`/`sum`/`map`/`choose … in`, `fold … from … for` | [`Parser::expr`] |
//! | 10½ | event sequences `A then B`, `then immediately`, `then, without E,` | `seq` |
//! | 10 | `a if c else b` | `cond` |
//! | 9 | `implies` (right-assoc) | `implies` |
//! | 8, 7 | `or`, `and` | `or`, `and` |
//! | 6 | `not` | `not` |
//! | 5 | comparisons, `in`, `not in`, `is at`, `is done`, `subset of`, `sends`, `receives`, `expired` (non-chaining) | `comparison` |
//! | 4½ | `a..b` | `range` |
//! | 4 | `+`, `-`, `\|` | `additive` |
//! | 3 | `*`, `/`, `mod`, `&` | `multiplicative` |
//! | 2 | unary `-` | `unary` |
//! | 1 | `was x`, `enabled A`, `x.f`, `x[i]`, `f(x)` | `prefix`, `postfix` |
//!
//! Quantifier-like forms extend as far right as possible, so they are only
//! accepted where an expression starts (the whole right-hand side, inside
//! brackets, a call argument); anywhere else they must be parenthesised and
//! the parser says so instead of guessing (spec §3.2).

use super::{PResult, Parser};
use crate::ast::*;
use crate::lexer::TokenKind as T;
use crate::span::Span;

impl<'a> Parser<'a> {
    fn mk(&self, kind: ExprKind, start: usize) -> Expr {
        Expr::new(kind, self.since(start))
    }

    fn binary(&self, op: BinaryOp, lhs: Expr, rhs: Expr) -> Expr {
        let span = lhs.span.to(rhs.span);
        Expr::new(
            ExprKind::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            },
            span,
        )
    }

    /// Whether the current token can begin an expression.
    pub(super) fn at_expr_start(&self) -> bool {
        token_starts_expr(self.kind())
    }

    /// A full expression (level 11).
    pub(crate) fn expr(&mut self) -> PResult<Expr> {
        // A full expression only appears at the start of a line part or inside
        // brackets, where `(` is always a call.
        let saved = std::mem::replace(&mut self.no_calls, false);
        let e = self.nested(Self::expr_inner);
        self.no_calls = saved;
        e
    }

    fn expr_inner(&mut self) -> PResult<Expr> {
        let start = self.start();
        if let Some(e) = self.far_reaching() {
            return e;
        }
        if let Some(op) = self.temporal_prefix() {
            self.bump();
            let operand = self.expr()?;
            return Ok(self.mk(
                ExprKind::Unary {
                    op,
                    operand: Box::new(operand),
                },
                start,
            ));
        }
        let lhs = self.seq()?;
        if self.eat(T::Until) {
            let rhs = self.expr()?;
            return Ok(self.binary(BinaryOp::Until, lhs, rhs));
        }
        if self.at_word("leads") && self.nth_is_word(1, "to") {
            self.bump();
            self.bump();
            let rhs = self.expr()?;
            return Ok(self.binary(BinaryOp::LeadsTo, lhs, rhs));
        }
        Ok(lhs)
    }

    /// `next` is a temporal operator only when an operand follows it; otherwise
    /// it is an ordinary name (`var next: 0..3`, `next += 1`, `Sender.next`).
    fn next_is_temporal(&self) -> bool {
        // Tokens that more likely continue an expression about a variable named
        // `next` (`next - 1`, `next[i]`, `next not in S`) keep it a name.
        self.at_word("next")
            && token_starts_expr(self.nth(1))
            && !matches!(self.nth(1), T::Minus | T::LBracket)
            && !(self.nth(1) == T::Not && self.nth(2) == T::In)
            // `next(x)` calls a definition of that name.
            && !(self.nth(1) == T::LParen && self.nth_touches(1) && self.defines_next)
    }

    fn temporal_prefix(&self) -> Option<UnaryOp> {
        Some(match self.kind() {
            T::Always => UnaryOp::Always,
            T::Eventually => UnaryOp::Eventually,
            T::Never => UnaryOp::Never,
            T::Possible => UnaryOp::Possible,
            T::Conserved => UnaryOp::Conserved,
            T::Ident if self.next_is_temporal() => UnaryOp::Next,
            _ => return None,
        })
    }

    /// `all x in S: P`, `fold …` and the like, which reach to the end of the line.
    fn far_reaching(&mut self) -> Option<PResult<Expr>> {
        if self.at_word("fold") && self.nth(1) == T::Ident && self.nth(2) == T::From {
            return Some(self.fold());
        }
        self.quantifier_kind().map(|kind| self.quantifier(kind))
    }

    /// `fold total from 0 for x in S where P: total + x`
    fn fold(&mut self) -> PResult<Expr> {
        let start = self.start();
        self.bump();
        let result = self.ident("a name for the result so far")?;
        self.expect(
            T::From,
            "before the first result, like `fold t from 0 for x in S: t + x`",
        )?;
        let first = self.nested(Self::implies)?;
        self.expect(
            T::For,
            "before the bound name, like `fold t from 0 for x in S: t + x`",
        )?;
        let names = self.ident_list("a name to bind, like `x` in `for x in S`")?;
        self.expect(T::In, "after the bound name, like `for x in S`")?;
        let (domain, filter, body) = self.quantified()?;
        Ok(self.mk(
            ExprKind::Fold {
                result,
                first: Box::new(first),
                names,
                domain,
                filter,
                body,
            },
            start,
        ))
    }

    /// What follows `in`: `S where P: body`.
    #[allow(clippy::type_complexity)]
    fn quantified(&mut self) -> PResult<(Box<Expr>, Option<Box<Expr>>, Box<Expr>)> {
        let domain = self.nested(Self::implies)?;
        let filter = if self.eat(T::Where) {
            Some(Box::new(self.nested(Self::implies)?))
        } else {
            None
        };
        self.expect(T::Colon, "before the body, like `all x in S: P`")?;
        let body = self.expr_after_colon()?;
        Ok((Box::new(domain), filter, Box::new(body)))
    }

    /// Recognises the start of `all x in`, `some x in`, `count x in`, `sum x in`,
    /// `choose x in`, `map k in` and `for each x in`.
    fn quantifier_kind(&self) -> Option<QuantKind> {
        let binder_follows = |n: usize| self.nth(n) == T::Ident;
        match self.kind() {
            T::All if binder_follows(1) => Some(QuantKind::All),
            T::KwSome if binder_follows(1) => Some(QuantKind::Some),
            T::Ident
                if (self.at_word("count") || self.at_word("sum"))
                    && binder_follows(1)
                    && matches!(self.nth(2), T::In | T::Comma) =>
            {
                Some(if self.at_word("count") {
                    QuantKind::Count
                } else {
                    QuantKind::Sum
                })
            }
            T::Ident if self.at_word("choose") && binder_follows(1) && self.nth(2) == T::In => {
                Some(QuantKind::Choose)
            }
            T::Map if binder_follows(1) && matches!(self.nth(2), T::In | T::Comma) => {
                Some(QuantKind::Map)
            }
            T::For if self.nth_is_word(1, "each") => Some(QuantKind::ForEach),
            _ => None,
        }
    }

    fn quantifier(&mut self, kind: QuantKind) -> PResult<Expr> {
        let start = self.start();
        self.bump();
        if kind == QuantKind::ForEach {
            self.bump(); // `each`
        }
        let names = self.ident_list("a name to bind, like `x` in `all x in S: …`")?;
        self.expect(T::In, "after the bound name, like `all x in S: …`")?;
        let (domain, filter, body) = self.quantified()?;
        Ok(self.mk(
            ExprKind::Quantifier {
                kind,
                names,
                domain,
                filter,
                body,
            },
            start,
        ))
    }

    /// Event sequences: `A then B`, `A then immediately B`, `A then, without E, B`.
    fn seq(&mut self) -> PResult<Expr> {
        let mut lhs = self.cond()?;
        while self.at(T::Then) {
            self.chain()?;
            self.bump();
            let kind = if self.eat_word("immediately") {
                SeqKind::Immediately
            } else if self.eat(T::Comma) {
                self.expect_word("without", "after 'then,', like `A then, without E, B`")?;
                let w = self.cond()?;
                self.expect(T::Comma, "after the excluded event")?;
                SeqKind::Without(Box::new(w))
            } else {
                SeqKind::Then
            };
            let rhs = self.cond()?;
            let span = lhs.span.to(rhs.span);
            lhs = Expr::new(
                ExprKind::Seq {
                    kind,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
                span,
            );
        }
        Ok(lhs)
    }

    /// `a if c else b`
    fn cond(&mut self) -> PResult<Expr> {
        let then = self.implies()?;
        if !self.at(T::If) {
            return Ok(then);
        }
        self.bump();
        let cond = self.implies()?;
        self.expect(T::Else, "in `a if c else b`")?;
        let otherwise = self.nested(Self::cond)?;
        let span = then.span.to(otherwise.span);
        Ok(Expr::new(
            ExprKind::Cond {
                then: Box::new(then),
                cond: Box::new(cond),
                otherwise: Box::new(otherwise),
            },
            span,
        ))
    }

    pub(super) fn implies(&mut self) -> PResult<Expr> {
        let lhs = self.or()?;
        if self.eat(T::Implies) {
            let rhs = self.nested(Self::implies)?;
            return Ok(self.binary(BinaryOp::Implies, lhs, rhs));
        }
        Ok(lhs)
    }

    fn or(&mut self) -> PResult<Expr> {
        let mut lhs = self.and()?;
        while self.eat(T::Or) {
            self.chain()?;
            let rhs = self.and()?;
            lhs = self.binary(BinaryOp::Or, lhs, rhs);
        }
        Ok(lhs)
    }

    fn and(&mut self) -> PResult<Expr> {
        let mut lhs = self.not()?;
        while self.eat(T::And) {
            self.chain()?;
            let rhs = self.not()?;
            lhs = self.binary(BinaryOp::And, lhs, rhs);
        }
        Ok(lhs)
    }

    fn not(&mut self) -> PResult<Expr> {
        if self.at(T::Not) {
            let start = self.start();
            self.bump();
            let operand = self.nested(Self::not)?;
            return Ok(self.mk(
                ExprKind::Unary {
                    op: UnaryOp::Not,
                    operand: Box::new(operand),
                },
                start,
            ));
        }
        self.comparison()
    }

    fn comparison(&mut self) -> PResult<Expr> {
        let lhs = self.range()?;
        let (e, applied) = self.comparison_tail(lhs)?;
        if applied && self.at_comparison_op() {
            let span = self.span();
            return Err(self.error_help(
                span,
                "comparisons do not chain",
                "write `a < b and b < c` instead of `a < b < c`",
            ));
        }
        Ok(e)
    }

    fn at_comparison_op(&self) -> bool {
        matches!(
            self.kind(),
            T::EqEq | T::NotEq | T::Lt | T::Le | T::Gt | T::Ge | T::In | T::Is
        ) || (self.at(T::Not) && self.nth(1) == T::In)
            || (self.at_word("subset") && self.nth(1) == T::Of)
            || self.at_word("sends")
            || self.at_word("receives")
            || self.at_word("expired")
    }

    /// Applies one comparison-level operator to `lhs`, if there is one; the
    /// flag says whether one was applied.
    fn comparison_tail(&mut self, lhs: Expr) -> PResult<(Expr, bool)> {
        let start = lhs.span.start as usize;
        let op = match self.kind() {
            T::EqEq => BinaryOp::Eq,
            T::NotEq => BinaryOp::Ne,
            T::Lt => BinaryOp::Lt,
            T::Le => BinaryOp::Le,
            T::Gt => BinaryOp::Gt,
            T::Ge => BinaryOp::Ge,
            T::In => BinaryOp::In,
            T::Not if self.nth(1) == T::In => {
                self.bump();
                BinaryOp::NotIn
            }
            T::Ident if self.at_word("subset") && self.nth(1) == T::Of => {
                self.bump();
                BinaryOp::Subset
            }
            T::Is => {
                self.bump();
                if self.eat_word("done") {
                    return Ok((self.mk(ExprKind::IsDone(Box::new(lhs)), start), true));
                }
                if self.eat_word("at") {
                    let step = self.ident("a step name after 'is at'")?;
                    let e = self.mk(
                        ExprKind::IsAt {
                            subject: Box::new(lhs),
                            step,
                        },
                        start,
                    );
                    return Ok((e, true));
                }
                return Err(self.unexpected("`at <step>` or `done` after 'is'"));
            }
            T::Ident if self.at_word("sends") || self.at_word("receives") => {
                let direction = if self.at_word("sends") {
                    Direction::Sends
                } else {
                    Direction::Receives
                };
                self.bump();
                let message = self.postfix()?;
                let e = self.mk(
                    ExprKind::Message {
                        subject: Box::new(lhs),
                        direction,
                        message: Box::new(message),
                    },
                    start,
                );
                return Ok((e, true));
            }
            T::Ident if self.at_word("expired") => {
                self.bump();
                return Ok((self.mk(ExprKind::Expired(Box::new(lhs)), start), true));
            }
            _ => return Ok((lhs, false)),
        };
        self.bump();
        let rhs = self.range()?;
        Ok((self.binary(op, lhs, rhs), true))
    }

    fn range(&mut self) -> PResult<Expr> {
        let lhs = self.additive()?;
        if self.eat(T::DotDot) {
            let rhs = self.additive()?;
            return Ok(self.binary(BinaryOp::Range, lhs, rhs));
        }
        Ok(lhs)
    }

    pub(super) fn additive(&mut self) -> PResult<Expr> {
        let mut lhs = self.multiplicative()?;
        loop {
            let op = match self.kind() {
                T::Plus => BinaryOp::Add,
                T::Minus => BinaryOp::Sub,
                T::Pipe => BinaryOp::Union,
                _ => return Ok(lhs),
            };
            self.chain()?;
            self.bump();
            let rhs = self.multiplicative()?;
            lhs = self.binary(op, lhs, rhs);
        }
    }

    fn multiplicative(&mut self) -> PResult<Expr> {
        let mut lhs = self.unary()?;
        loop {
            let op = match self.kind() {
                T::Star => BinaryOp::Mul,
                T::Slash => BinaryOp::Div,
                T::Mod => BinaryOp::Mod,
                T::Amp => BinaryOp::Intersect,
                _ => return Ok(lhs),
            };
            self.chain()?;
            self.bump();
            let rhs = self.unary()?;
            lhs = self.binary(op, lhs, rhs);
        }
    }

    fn unary(&mut self) -> PResult<Expr> {
        if self.at(T::Minus) {
            let start = self.start();
            self.bump();
            let operand = self.nested(Self::unary)?;
            // Fold `-5` into a literal so ranges like `-5..5` stay simple.
            if let ExprKind::Int(n) = operand.kind {
                return Ok(self.mk(ExprKind::Int(-n), start));
            }
            return Ok(self.mk(
                ExprKind::Unary {
                    op: UnaryOp::Neg,
                    operand: Box::new(operand),
                },
                start,
            ));
        }
        self.prefix()
    }

    /// `was x` and `enabled A` bind tightest, to a single postfix expression:
    /// `was light == green` means `(was light) == green`.
    fn prefix(&mut self) -> PResult<Expr> {
        let op = match self.kind() {
            T::Was => UnaryOp::Was,
            T::Enabled => UnaryOp::Enabled,
            _ => return self.postfix(),
        };
        let start = self.start();
        self.bump();
        let operand = self.nested(Self::prefix)?;
        Ok(self.mk(
            ExprKind::Unary {
                op,
                operand: Box::new(operand),
            },
            start,
        ))
    }

    /// A primary expression followed by any `.field`, `[index]` and `(args)`.
    pub(super) fn postfix(&mut self) -> PResult<Expr> {
        let start = self.start();
        let mut e = self.primary()?;
        loop {
            if matches!(self.kind(), T::Dot | T::LBracket | T::LParen) {
                self.chain()?;
            }
            match self.kind() {
                T::Dot => {
                    self.bump();
                    let field = self.name_like("a field or step name after '.'")?;
                    // `Lock.Account { owner: ana }`: a record of a module.
                    if self.at(T::LBrace)
                        && field.name.starts_with(|c: char| c.is_ascii_uppercase())
                    {
                        if let Some(module) = dotted(&e) {
                            let name = format!("{module}.{}", field.name);
                            let span = self.since(start);
                            e = self.record(Ident { name, span }, start)?;
                            continue;
                        }
                    }
                    e = self.mk(
                        ExprKind::Field {
                            base: Box::new(e),
                            field,
                        },
                        start,
                    );
                }
                T::LBracket => {
                    self.bump();
                    let index = self.expr()?;
                    self.expect(T::RBracket, "to close the index")?;
                    e = self.mk(
                        ExprKind::Index {
                            base: Box::new(e),
                            index: Box::new(index),
                        },
                        start,
                    );
                }
                T::LParen if !self.no_calls => {
                    self.bump();
                    let args = self.args()?;
                    e = self.mk(
                        ExprKind::Call {
                            callee: Box::new(e),
                            args,
                        },
                        start,
                    );
                }
                _ => return Ok(e),
            }
        }
    }

    /// Call arguments after `(`, through the closing `)`.
    fn args(&mut self) -> PResult<Vec<Arg>> {
        let mut args = Vec::new();
        while !self.at(T::RParen) {
            let name = if self.at_name_like() && self.nth(1) == T::Colon {
                let n = self.name_like("an argument name")?;
                self.bump();
                Some(n)
            } else {
                None
            };
            let value = self.expr()?;
            args.push(Arg { name, value });
            if !self.eat(T::Comma) {
                break;
            }
        }
        self.expect(T::RParen, "to close the argument list")?;
        Ok(args)
    }

    /// A literal or a name, with nothing after it.
    pub(super) fn primary_atom(&mut self) -> PResult<Expr> {
        let start = self.start();
        match self.kind() {
            T::Int => {
                let tok = self.bump();
                let text = self.text_of(tok.span);
                match text.parse::<i64>() {
                    Ok(n) => Ok(self.mk(ExprKind::Int(n), start)),
                    Err(_) => Err(self.error(tok.span, format!("the number {text} is too large"))),
                }
            }
            T::Ident => {
                let id = self.ident("a name")?;
                Ok(self.mk(ExprKind::Name(id), start))
            }
            _ => Err(self.unexpected("a number or a name")),
        }
    }

    fn text_of(&self, span: Span) -> &'a str {
        &self.src[span.range()]
    }

    pub(super) fn primary(&mut self) -> PResult<Expr> {
        let start = self.start();
        // Parse it anyway so the rest of the line still makes sense.
        if let Some(e) = self.far_reaching() {
            let e = e?;
            self.diags.push(
                    crate::diagnostic::Diagnostic::error(
                        e.span,
                        "this needs parentheses because it is part of a larger expression",
                    )
                    .with_help(
                        "forms like `all x in S: P` reach to the end of the line; write `(all x in S: P)`",
                    ),
                );
            return Ok(e);
        }
        match self.kind() {
            T::Int => self.primary_atom(),
            T::Str => {
                let s = self.string("")?;
                Ok(self.mk(ExprKind::Str(s.value), start))
            }
            T::True | T::False => {
                let b = self.at(T::True);
                self.bump();
                Ok(self.mk(ExprKind::Bool(b), start))
            }
            T::KwNone => {
                self.bump();
                Ok(self.mk(ExprKind::None, start))
            }
            T::Ident => {
                if self.next_is_temporal() {
                    return self.expr();
                }
                if self.at_word("last") && self.nth_is_word(1, "step") && self.nth(2) == T::Is {
                    self.bump();
                    self.bump();
                    self.bump();
                    let event = self.event()?;
                    return Ok(self.mk(ExprKind::LastStep(Box::new(event)), start));
                }
                if self.nth(1) == T::LBrace
                    && self.text().starts_with(|c: char| c.is_ascii_uppercase())
                {
                    let start = self.start();
                    let name = self.ident("a record type name")?;
                    return self.record(name, start);
                }
                self.primary_atom()
            }
            T::LParen => {
                self.bump();
                if self.at(T::RParen) {
                    let span = self.span();
                    return Err(self.error(span, "empty parentheses"));
                }
                let first = self.expr()?;
                if self.at(T::Comma) {
                    let mut items = vec![first];
                    while self.eat(T::Comma) {
                        if self.at(T::RParen) {
                            break;
                        }
                        items.push(self.expr()?);
                    }
                    self.expect(T::RParen, "to close the tuple")?;
                    return Ok(self.mk(ExprKind::Tuple(items), start));
                }
                self.expect(T::RParen, "to close the parenthesis")?;
                Ok(self.mk(first.kind, start))
            }
            T::LBracket => {
                self.bump();
                if self.eat(T::RBracket) {
                    return Ok(self.mk(ExprKind::List(Vec::new()), start));
                }
                let first = self.expr()?;
                if self.at(T::For) {
                    return self.comprehension(
                        CollectionKind::List,
                        first,
                        None,
                        T::RBracket,
                        start,
                    );
                }
                let items = self.rest_of_list(first, T::RBracket)?;
                self.expect(T::RBracket, "to close the list")?;
                Ok(self.mk(ExprKind::List(items), start))
            }
            T::LBrace => {
                self.bump();
                if self.eat(T::RBrace) {
                    return Ok(self.mk(ExprKind::EmptyBraces, start));
                }
                let first = self.expr()?;
                if self.eat(T::Colon) {
                    let value = self.expr()?;
                    if self.at(T::For) {
                        return self.comprehension(
                            CollectionKind::Map,
                            first,
                            Some(value),
                            T::RBrace,
                            start,
                        );
                    }
                    let mut entries = vec![(first, value)];
                    while self.eat(T::Comma) {
                        if self.at(T::RBrace) {
                            break;
                        }
                        let k = self.expr()?;
                        self.expect(T::Colon, "between a key and its value")?;
                        let v = self.expr()?;
                        entries.push((k, v));
                    }
                    self.expect(T::RBrace, "to close the map")?;
                    return Ok(self.mk(ExprKind::MapLit(entries), start));
                }
                if self.at(T::For) {
                    return self.comprehension(CollectionKind::Set, first, None, T::RBrace, start);
                }
                let items = self.rest_of_list(first, T::RBrace)?;
                self.expect(T::RBrace, "to close the set")?;
                Ok(self.mk(ExprKind::Set(items), start))
            }
            T::Always | T::Eventually | T::Never | T::Possible | T::Conserved => self.expr(),
            T::Any => {
                let span = self.span();
                Err(self.error_help(
                    span,
                    "`any` can only be used as a variable's starting value",
                    "write `var x: T = any`, or `pick v from S` inside an action",
                ))
            }
            _ => Err(self.unexpected("an expression")),
        }
    }

    /// After the first element of a list or set: `, b, c` up to `close`.
    fn rest_of_list(&mut self, first: Expr, close: T) -> PResult<Vec<Expr>> {
        let mut items = vec![first];
        while self.eat(T::Comma) {
            if self.at(close) {
                break;
            }
            items.push(self.expr()?);
        }
        Ok(items)
    }

    /// `for x in S if c` and the closing bracket, after the element.
    fn comprehension(
        &mut self,
        kind: CollectionKind,
        element: Expr,
        value: Option<Expr>,
        close: T,
        start: usize,
    ) -> PResult<Expr> {
        self.expect(T::For, "")?;
        let names = self.ident_list("a name to bind")?;
        self.expect(T::In, "after the bound name")?;
        let domain = self.implies()?;
        let filter = if self.eat(T::If) {
            Some(Box::new(self.implies()?))
        } else {
            None
        };
        self.expect(close, "to close the comprehension")?;
        Ok(self.mk(
            ExprKind::Comprehension {
                kind,
                element: Box::new(element),
                value: value.map(Box::new),
                names,
                domain: Box::new(domain),
                filter,
            },
            start,
        ))
    }

    /// `Account { owner: ana, money: 5 }`, after the name.
    fn record(&mut self, name: Ident, start: usize) -> PResult<Expr> {
        self.expect(T::LBrace, "")?;
        let mut fields = Vec::new();
        while !self.at(T::RBrace) {
            let f = self.name_like("a field name")?;
            self.expect(T::Colon, "after the field name")?;
            let v = self.expr()?;
            fields.push((f, v));
            if !self.eat(T::Comma) {
                break;
            }
        }
        self.expect(T::RBrace, "to close the record")?;
        Ok(self.mk(ExprKind::Record { name, fields }, start))
    }

    /// The event in `last step is E`: `Server.Commit`, `Server receives Request`.
    fn event(&mut self) -> PResult<Expr> {
        let subject = self.postfix()?;
        if self.at_word("sends") || self.at_word("receives") {
            return Ok(self.comparison_tail(subject)?.0);
        }
        Ok(subject)
    }
}

fn token_starts_expr(kind: T) -> bool {
    matches!(
        kind,
        T::Ident
            | T::Int
            | T::Str
            | T::True
            | T::False
            | T::KwNone
            | T::LParen
            | T::LBracket
            | T::LBrace
            | T::Minus
            | T::Not
            | T::Was
            | T::Enabled
            | T::Always
            | T::Eventually
            | T::Never
            | T::Possible
            | T::Conserved
            | T::All
            | T::KwSome
            | T::Map
            | T::For
    )
}

/// `Lock` or `Net.Lock` as one name, for a type of a module.
pub(super) fn dotted(e: &Expr) -> Option<String> {
    match &e.kind {
        ExprKind::Name(n) => Some(n.name.clone()),
        ExprKind::Field { base, field } => Some(format!("{}.{}", dotted(base)?, field.name)),
        _ => None,
    }
}
