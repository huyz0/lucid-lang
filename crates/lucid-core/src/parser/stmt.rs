//! Statements inside actions, processes and handlers.

use super::{PResult, Parser};
use crate::ast::*;
use crate::lexer::TokenKind as T;

impl<'a> Parser<'a> {
    /// The body after a `:` in `if`, `for`, `loop` and `case`: an indented block,
    /// or a single statement on the same line (`if k == next: next += 1`).
    fn body(&mut self, after: &str) -> PResult<Block> {
        if self.at(T::Newline) {
            self.block(after, Self::stmt)
        } else {
            Ok(vec![self.stmt()?])
        }
    }

    pub(super) fn stmt(&mut self) -> PResult<Stmt> {
        self.nested(Self::stmt_inner)
    }

    fn stmt_inner(&mut self) -> PResult<Stmt> {
        let start = self.start();
        let kind = match self.kind() {
            T::When => {
                self.bump();
                let c = self.expr()?;
                self.end_line()?;
                StmtKind::When(c)
            }
            T::Let => {
                self.bump();
                let names = if self.eat(T::LParen) {
                    let names = self.ident_list("a name")?;
                    self.expect(T::RParen, "to close the names")?;
                    names
                } else {
                    vec![self.ident("a name after 'let'")?]
                };
                self.expect(T::Assign, "after the name")?;
                let value = self.expr()?;
                self.end_line()?;
                StmtKind::Let { names, value }
            }
            T::Pick => {
                self.bump();
                let name = self.ident("a name after 'pick'")?;
                self.expect(T::From, "after the name, like `pick v from 1..3`")?;
                let domain = self.expr()?;
                let weights = if self.eat_word("weighted") {
                    Some(self.expr()?)
                } else {
                    None
                };
                self.end_line()?;
                StmtKind::Pick {
                    name,
                    domain,
                    weights,
                }
            }
            T::If => {
                self.bump();
                let cond = self.expr()?;
                self.expect(T::Colon, "after the condition")?;
                let mut branches = vec![(cond, self.body("if")?)];
                let mut otherwise = None;
                loop {
                    if self.eat(T::Elif) {
                        let c = self.expr()?;
                        self.expect(T::Colon, "after the condition")?;
                        branches.push((c, self.body("elif")?));
                    } else if self.eat(T::Else) {
                        self.expect(T::Colon, "after 'else'")?;
                        otherwise = Some(self.body("else")?);
                        break;
                    } else {
                        break;
                    }
                }
                StmtKind::If {
                    branches,
                    otherwise,
                }
            }
            T::Match => {
                self.bump();
                let scrutinee = self.expr()?;
                self.expect(T::Colon, "after the value to match")?;
                let cases = self.block("match", |p| {
                    let start = p.start();
                    p.expect(T::Case, "inside 'match'")?;
                    let pattern = p.expr()?;
                    p.expect(T::Colon, "after the case pattern")?;
                    let body = p.body("case")?;
                    Ok(Case {
                        pattern,
                        body,
                        span: p.since(start),
                    })
                })?;
                StmtKind::Match { scrutinee, cases }
            }
            T::For => {
                self.bump();
                let names = self.ident_list("a loop variable")?;
                self.expect(T::In, "after the loop variable, like `for x in S:`")?;
                let domain = self.expr()?;
                self.expect(T::Colon, "after the collection")?;
                let body = self.body("for")?;
                StmtKind::For {
                    names,
                    domain,
                    body,
                }
            }
            T::Loop => {
                self.bump();
                self.expect(T::Colon, "after 'loop'")?;
                StmtKind::Loop(self.body("loop")?)
            }
            T::Then => {
                self.bump();
                let label = if self.at(T::Ident) {
                    Some(self.ident("a step name")?)
                } else {
                    None
                };
                let modifiers = self.modifiers()?;
                self.end_line()?;
                StmtKind::Then { label, modifiers }
            }
            T::Stop => {
                self.bump();
                self.end_line()?;
                StmtKind::Stop
            }
            T::Fail => {
                self.bump();
                let msg = self.string("explaining the failure, like fail \"lost the lock\"")?;
                self.end_line()?;
                StmtKind::Fail(msg)
            }
            T::Assert => {
                self.bump();
                let cond = self.expr()?;
                let message = if self.eat(T::Comma) {
                    Some(self.string("as the assertion's message")?)
                } else {
                    None
                };
                self.end_line()?;
                StmtKind::Assert { cond, message }
            }
            T::Send | T::Broadcast => {
                let broadcast = self.at(T::Broadcast);
                self.bump();
                let message = self.expr()?;
                self.expect(T::On, "and a channel, like `send Ping on net`")?;
                let channel = self.expr()?;
                self.end_line()?;
                if broadcast {
                    StmtKind::Broadcast { message, channel }
                } else {
                    StmtKind::Send { message, channel }
                }
            }
            T::Receive => {
                self.bump();
                let pattern = self.expr()?;
                self.expect(T::From, "and a channel, like `receive Ping from net`")?;
                let channel = self.expr()?;
                self.end_line()?;
                StmtKind::Receive { pattern, channel }
            }
            T::Spawn => {
                self.bump();
                let e = self.expr()?;
                self.end_line()?;
                StmtKind::Spawn(e)
            }
            T::Ident if self.at_word("start") && self.nth(1) == T::Ident => {
                self.bump();
                let timer = self.postfix()?;
                self.expect(T::For, "and a duration, like `start t for 3`")?;
                let duration = self.expr()?;
                self.end_line()?;
                StmtKind::StartTimer { timer, duration }
            }
            T::Elif | T::Else => {
                let span = self.span();
                let kw = self.text();
                return Err(self.error_help(
                    span,
                    format!("'{kw}' without a matching 'if'"),
                    "line it up with its `if`",
                ));
            }
            _ => {
                let target = self.expr()?;
                if let ExprKind::Binary {
                    op: BinaryOp::Eq, ..
                } = target.kind
                {
                    if !matches!(self.kind(), T::Assign | T::PlusAssign | T::MinusAssign) {
                        return Err(self.error_help(
                            target.span,
                            "a comparison on its own does nothing here",
                            "write `when a == b` for a guard, or `a = b` to assign",
                        ));
                    }
                }
                let op =
                    match self.kind() {
                        T::Assign => AssignOp::Set,
                        T::PlusAssign => AssignOp::Add,
                        T::MinusAssign => AssignOp::Sub,
                        _ => return Err(self.unexpected(
                            "'=' (an assignment), or a statement such as `when`, `pick` or `send`",
                        )),
                    };
                self.bump();
                let value = self.expr()?;
                self.end_line()?;
                StmtKind::Assign { target, op, value }
            }
        };
        Ok(Stmt {
            kind,
            span: self.since(start),
        })
    }
}
