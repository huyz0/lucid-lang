//! Declarations: top-level items, actor bodies, monitors, `view` and `check`.

use super::{PResult, Parser};
use crate::ast::*;
use crate::lexer::TokenKind as T;

impl<'a> Parser<'a> {
    pub(super) fn item(&mut self) -> PResult<Item> {
        self.annotations()?;
        let start = self.start();
        let kind = match self.kind() {
            T::Model => {
                self.bump();
                let name = self.string("after 'model'")?;
                self.end_line()?;
                ItemKind::Model(name)
            }
            T::Const => {
                self.bump();
                let name = self.ident("a name for the constant")?;
                self.expect(T::Assign, "after the constant's name")?;
                let value = self.expr()?;
                self.end_line()?;
                ItemKind::Const { name, value }
            }
            T::Type => {
                self.bump();
                let name = self.ident("a name for the type")?;
                self.expect(T::Assign, "after the type's name")?;
                let def = self.type_def()?;
                self.end_line()?;
                ItemKind::Type { name, def }
            }
            T::Var => ItemKind::Var(self.var_decl()?),
            T::Def => ItemKind::Def(self.def_decl()?),
            T::Action => ItemKind::Action(self.action_decl()?),
            T::Actor => ItemKind::Actor(self.actor_decl()?),
            T::Channel => ItemKind::Channel(self.channel_decl()?),
            T::Monitor => ItemKind::Monitor(self.monitor_decl()?),
            T::Expect => {
                self.bump();
                let name = self.string("naming the property, like expect \"no overdraft\": …")?;
                self.expect(T::Colon, "after the property's name")?;
                let formula = self.expr_after_colon()?;
                self.end_line()?;
                ItemKind::Expect { name, formula }
            }
            T::Scenario => {
                self.bump();
                let name = self.string("naming the scenario")?;
                let modifiers = self.modifiers()?;
                self.expect(T::Colon, "after the scenario's name")?;
                let pattern = self.expr_after_colon()?;
                self.end_line()?;
                ItemKind::Scenario {
                    name,
                    modifiers,
                    pattern,
                }
            }
            T::Ident if self.at_word("done") && self.nth(1) == T::When => {
                self.bump();
                self.expect(T::When, "after 'done'")?;
                let e = self.expr()?;
                self.end_line()?;
                ItemKind::DoneWhen(e)
            }
            T::Assume => {
                self.bump();
                let e = self.expr()?;
                self.end_line()?;
                ItemKind::Assume(e)
            }
            T::Ident
                if self.at_word("fair")
                    || self.at_word("strongly") && self.nth_is_word(1, "fair") =>
            {
                let strongly = self.eat_word("strongly");
                self.bump();
                let steps = match self.eat(T::Colon) {
                    true => self.expr_after_colon()?,
                    false if self.at(T::For) => self.expr()?,
                    false => {
                        return Err(self.unexpected(
                            "':' and the actions, like `fair: Take or Give`, or `for each`",
                        ))
                    }
                };
                self.end_line()?;
                ItemKind::Fair { strongly, steps }
            }
            T::View => {
                self.bump();
                self.expect(T::Colon, "after 'view'")?;
                ItemKind::View(self.block("view", Self::view_item)?)
            }
            T::Check => {
                self.bump();
                self.expect(T::Colon, "after 'check'")?;
                ItemKind::Check(self.block("check", Self::check_item)?)
            }
            T::Use => self.use_decl()?,
            T::Ident if self.at_word("refines") && self.nth(1) == T::Str => self.refines()?,
            _ => {
                let looks_like_statement = matches!(
                    self.kind(),
                    T::When | T::Pick | T::Let | T::Send | T::If | T::Then
                ) || (self.at(T::Ident)
                    && matches!(
                        self.nth(1),
                        T::Assign | T::PlusAssign | T::MinusAssign | T::LBracket | T::Dot
                    ));
                let msg = format!(
                    "expected a declaration such as `var`, `action`, `actor` or `expect`, found {}",
                    self.found()
                );
                let span = self.span();
                return Err(if looks_like_statement {
                    self.error_help(
                        span,
                        msg,
                        "statements belong inside an `action` or a `process`",
                    )
                } else {
                    self.error(span, msg)
                });
            }
        };
        Ok(Item {
            kind,
            span: self.since(start),
        })
    }

    /// An expression after a `:` that may continue on an indented next line:
    ///
    /// ```qedo
    /// expect "no shared fork": for each p, q in Phil where p != q:
    ///     never (p is at eat and q is at eat)
    /// ```
    pub(super) fn expr_after_colon(&mut self) -> PResult<Expr> {
        if self.at(T::Newline) && self.nth(1) == T::Indent {
            self.bump();
            self.bump();
            let e = self.expr()?;
            self.eat(T::Newline);
            if !self.eat(T::Dedent) {
                return Err(self.unexpected("the end of the indented expression"));
            }
            Ok(e)
        } else {
            self.expr()
        }
    }

    /// Zero or more parenthesised modifier lists: `(unfair)`, `(lossy, reorder)`,
    /// `(may crash, restart resetting log, x)`.
    pub(super) fn modifiers(&mut self) -> PResult<Vec<Modifier>> {
        let mut out: Vec<Modifier> = Vec::new();
        while self.at(T::LParen) {
            self.bump();
            loop {
                let start = self.start();
                let mut words = Vec::new();
                while self.at_name_like() {
                    words.push(self.name_like("a word")?);
                }
                if words.is_empty() {
                    return Err(self.unexpected("a word such as `unfair` or `lossy`"));
                }
                let span = self.since(start);
                // `restart resetting x, y`: a lone name after a `resetting` list
                // continues that list.
                let continues_list = words.len() == 1
                    && out
                        .last()
                        .is_some_and(|m| m.words.iter().any(|w| w.name == "resetting"))
                    && !is_option_word(&words[0].name);
                if continues_list {
                    let last = out.last_mut().unwrap();
                    last.words.extend(words);
                    last.span = last.span.to(span);
                } else {
                    out.push(Modifier { words, span });
                }
                if !self.eat(T::Comma) {
                    break;
                }
            }
            self.expect(T::RParen, "to close the list of options")?;
        }
        Ok(out)
    }

    /// `(name: Type, …)` after an action or `def` name.
    fn params(&mut self) -> PResult<Vec<Param>> {
        self.expect(T::LParen, "")?;
        let mut params = Vec::new();
        if !self.at(T::RParen) {
            loop {
                let name = self.ident("a parameter name")?;
                self.expect(
                    T::Colon,
                    "and a type after the parameter name, like `amount: 1..5`",
                )?;
                let ty = self.type_expr()?;
                params.push(Param { name, ty });
                if !self.eat(T::Comma) || self.at(T::RParen) {
                    break;
                }
            }
        }
        self.expect(T::RParen, "to close the parameter list")?;
        Ok(params)
    }

    /// Whether a `(` starts a parameter list (`(amount: 1..5)`) rather than
    /// modifiers (`(unfair)`).
    fn at_params(&self) -> bool {
        self.at(T::LParen) && self.nth(1) == T::Ident && self.nth(2) == T::Colon
    }

    pub(super) fn var_decl(&mut self) -> PResult<VarDecl> {
        let start = self.start();
        self.expect(T::Var, "")?;
        let name = self.ident("a variable name")?;
        if !self.at(T::Colon) {
            let span = self.span();
            return Err(self.error_help(
                span,
                format!("expected ':' and a type after `{}`", name.name),
                format!("for example `var {}: 0..10 = 0`", name.name),
            ));
        }
        self.bump();
        let ty = self.type_expr()?;
        let init = if self.eat(T::Assign) {
            Some(if self.at(T::Any) {
                let any = self.bump();
                if self.eat(T::Of) {
                    Init::AnyOf(self.expr()?)
                } else {
                    Init::Any(any.span)
                }
            } else {
                Init::Value(self.expr()?)
            })
        } else {
            None
        };
        self.end_line()?;
        Ok(VarDecl {
            name,
            ty,
            init,
            span: self.since(start),
        })
    }

    pub(super) fn def_decl(&mut self) -> PResult<DefDecl> {
        let start = self.start();
        self.expect(T::Def, "")?;
        let name = self.ident("a name for the helper")?;
        let params = if self.at(T::LParen) {
            self.params()?
        } else {
            Vec::new()
        };
        self.expect(
            T::Assign,
            "and an expression, like `def total = alice + bob`",
        )?;
        let body = self.expr()?;
        self.end_line()?;
        Ok(DefDecl {
            name,
            params,
            body,
            span: self.since(start),
        })
    }

    pub(super) fn action_decl(&mut self) -> PResult<ActionDecl> {
        let start = self.start();
        self.expect(T::Action, "")?;
        let name = self.ident("a name for the action")?;
        let params = if self.at_params() {
            self.params()?
        } else {
            Vec::new()
        };
        let modifiers = self.modifiers()?;
        self.expect(T::Colon, "after the action's name")?;
        let body = self.block("action", Self::stmt)?;
        Ok(ActionDecl {
            name,
            params,
            modifiers,
            body,
            span: self.since(start),
        })
    }

    /// A count, capacity or collection after `count`, `in`, `pool` or `max`:
    /// `3`, `2 * N`, `Names`, `{a, b}`. A `(` after it starts a list of
    /// options (`max 3 (lossy)`), so calls are only allowed inside brackets.
    pub(super) fn bound(&mut self) -> PResult<Expr> {
        if !self.at_expr_start() {
            return Err(self.unexpected("a number, a constant or a set"));
        }
        let saved = std::mem::replace(&mut self.no_calls, true);
        let e = self.additive();
        self.no_calls = saved;
        e
    }

    fn actor_decl(&mut self) -> PResult<ActorDecl> {
        let start = self.start();
        self.expect(T::Actor, "")?;
        let name = self.ident("a name for the actor")?;
        let multiplicity = if self.eat_word("count") {
            Multiplicity::Count(self.bound()?)
        } else if self.eat(T::In) {
            Multiplicity::In(self.bound()?)
        } else if self.eat_word("pool") {
            Multiplicity::Pool(self.bound()?)
        } else {
            Multiplicity::Single
        };
        let is = if self.eat(T::Is) {
            // As in `bound`, a `(` starts a list of options.
            let saved = std::mem::replace(&mut self.no_calls, true);
            let role = self.postfix();
            self.no_calls = saved;
            Some(role?)
        } else {
            None
        };
        let modifiers = self.modifiers()?;
        let items = if self.eat(T::Colon) {
            self.block("actor", Self::actor_item)?
        } else {
            self.end_line()?;
            Vec::new()
        };
        Ok(ActorDecl {
            name,
            multiplicity,
            is,
            modifiers,
            items,
            span: self.since(start),
        })
    }

    fn actor_item(&mut self) -> PResult<ActorItem> {
        self.annotations()?;
        let start = self.start();
        Ok(match self.kind() {
            T::Var => ActorItem::Var(self.var_decl()?),
            T::Def => ActorItem::Def(self.def_decl()?),
            T::Action => ActorItem::Action(self.action_decl()?),
            T::Process => {
                self.bump();
                let modifiers = self.modifiers()?;
                self.expect(T::Colon, "after 'process'")?;
                let body = self.block("process", Self::stmt)?;
                ActorItem::Process {
                    modifiers,
                    body,
                    span: self.since(start),
                }
            }
            T::On => ActorItem::Handler(self.handler()?),
            T::Ident if self.at_word("timer") && self.nth(1) == T::Ident => {
                self.bump();
                let name = self.ident("a timer name")?;
                self.expect(
                    T::Colon,
                    "and a range after the timer's name, like `timer t: 0..5`",
                )?;
                let ty = self.type_expr()?;
                self.end_line()?;
                ActorItem::Timer {
                    name,
                    ty,
                    span: self.since(start),
                }
            }
            T::Ident if self.at_word("ignore") || self.at_word("defer") => {
                let ignore = self.at_word("ignore");
                self.bump();
                let mut messages = vec![self.postfix()?];
                while self.eat(T::Comma) {
                    messages.push(self.postfix()?);
                }
                self.end_line()?;
                let span = self.since(start);
                if ignore {
                    ActorItem::Ignore { messages, span }
                } else {
                    ActorItem::Defer { messages, span }
                }
            }
            _ => return Err(self.unexpected(
                "`var`, `action`, `process`, `on`, `timer`, `ignore` or `defer` inside an actor",
            )),
        })
    }

    /// `on Pattern from channel:` (actor) or `on Event:` (monitor).
    fn handler(&mut self) -> PResult<Handler> {
        let start = self.start();
        self.expect(T::On, "")?;
        let event = self.expr()?;
        let channel = if self.eat(T::From) {
            Some(self.expr()?)
        } else {
            None
        };
        self.expect(T::Colon, "after the message or event")?;
        let body = self.block("on", Self::stmt)?;
        Ok(Handler {
            event,
            channel,
            body,
            span: self.since(start),
        })
    }

    fn channel_decl(&mut self) -> PResult<ChannelDecl> {
        let start = self.start();
        self.expect(T::Channel, "")?;
        let name = self.ident("a name for the channel")?;
        let per = if self.eat_word("per") {
            let mut per = self.ident("an actor name after 'per'")?;
            while self.eat(T::Dot) {
                let part = self.ident("an actor name after '.'")?;
                per.name = format!("{}.{}", per.name, part.name);
                per.span = per.span.to(part.span);
            }
            Some(per)
        } else {
            None
        };
        self.expect(
            T::Colon,
            "and a message type, like `channel net: Msg max 3`",
        )?;
        let message = self.type_expr()?;
        self.expect_word("max", "and a capacity, like `Msg max 3`")?;
        let capacity = self.bound()?;
        let modifiers = self.modifiers()?;
        self.end_line()?;
        Ok(ChannelDecl {
            name,
            per,
            message,
            capacity,
            modifiers,
            span: self.since(start),
        })
    }

    fn monitor_decl(&mut self) -> PResult<MonitorDecl> {
        let start = self.start();
        self.expect(T::Monitor, "")?;
        let name = self.string("naming the monitor")?;
        self.expect(T::Colon, "after the monitor's name")?;
        let items = self.block("monitor", Self::monitor_item)?;
        Ok(MonitorDecl {
            name,
            items,
            span: self.since(start),
        })
    }

    fn monitor_item(&mut self) -> PResult<MonitorItem> {
        let start = self.start();
        Ok(match self.kind() {
            T::Var => MonitorItem::Var(self.var_decl()?),
            T::On => MonitorItem::Handler(self.handler()?),
            T::Ident if self.at_word("pending") && self.nth(1) == T::When => {
                self.bump();
                self.bump();
                let e = self.expr()?;
                self.end_line()?;
                MonitorItem::Pending(e)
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
                MonitorItem::Assert {
                    cond,
                    message,
                    span: self.since(start),
                }
            }
            _ => {
                return Err(
                    self.unexpected("`var`, `on`, `pending when` or `assert` inside a monitor")
                )
            }
        })
    }

    fn view_item(&mut self) -> PResult<ViewItem> {
        let start = self.start();
        if self.at_word("state") && self.nth(1) == T::When {
            self.bump();
            self.bump();
            let condition = self.expr()?;
            self.expect(T::As, "before colour")?;
            self.expect_word("colour", "after as")?;
            let colour = self.string("after colour")?;
            self.end_line()?;
            return Ok(ViewItem::StateColour {
                condition,
                colour,
                span: self.since(start),
            });
        }
        if self.at_word("group") && self.nth(1) == T::Ident && self.nth(2) == T::Assign {
            self.bump();
            let name = self.ident("a group name")?;
            self.bump();
            let mut levels = vec![self.expr()?];
            while self.eat(T::Comma) {
                levels.push(self.expr()?);
            }
            self.end_line()?;
            return Ok(ViewItem::Group {
                name,
                levels,
                actor: None,
                span: self.since(start),
            });
        }
        if self.at_word("show") && self.nth(1) == T::Ident && self.nth(2) == T::Assign {
            self.bump();
            let name = self.ident("a name")?;
            self.bump();
            let value = self.expr()?;
            self.end_line()?;
            return Ok(ViewItem::Show {
                name,
                value,
                span: self.since(start),
            });
        }
        let mut targets = vec![self.postfix()?];
        while self.eat(T::Comma) {
            targets.push(self.postfix()?);
        }
        self.expect(T::As, "and a widget, like `alice as bar`")?;
        let mut widget = Vec::new();
        while self.at_name_like() {
            widget.push(self.name_like("a widget")?);
        }
        if widget.is_empty() {
            return Err(self.unexpected("a widget such as `chip`, `bar` or `ring`"));
        }
        let options = if self.at(T::LBrace) {
            Some(self.primary()?)
        } else {
            None
        };
        self.end_line()?;
        Ok(ViewItem::Layout {
            targets,
            widget,
            options,
            span: self.since(start),
        })
    }

    fn check_item(&mut self) -> PResult<CheckItem> {
        let start = self.start();
        if self.at(T::Ident) && self.nth(1) == T::In {
            let name = self.ident("a constant")?;
            self.bump();
            let domain = self.expr()?;
            self.end_line()?;
            return Ok(CheckItem::Sweep {
                name,
                domain,
                span: self.since(start),
            });
        }
        // The setting's name is one or more words; whatever follows the last
        // word is its value: `max depth 40`, `max depth N + 1`, `symmetry auto`,
        // `explore only where P`.
        if !self.at_name_like() {
            return Err(self.unexpected("a setting such as `max depth 40` or `N in 2..4`"));
        }
        let mut words = vec![self.name_like("a setting")?];
        while self.at_name_like() && words.last().is_some_and(|w| w.name != "where") {
            let next_starts_value = self.nth(1) == T::Ident
                || self.nth(1).is_keyword()
                || matches!(
                    self.nth(1),
                    T::Int | T::Str | T::LParen | T::LBracket | T::LBrace | T::Minus
                );
            if !next_starts_value && self.at_expr_start() {
                break;
            }
            words.push(self.name_like("a setting")?);
        }
        let value = if self.at(T::Newline) || self.at(T::Eof) {
            None
        } else {
            Some(self.expr()?)
        };
        self.end_line()?;
        Ok(CheckItem::Setting {
            words,
            value,
            span: self.since(start),
        })
    }

    fn use_decl(&mut self) -> PResult<ItemKind> {
        self.expect(T::Use, "")?;
        let path = self.string("with the file to use, like use \"lock.qed\" as Lock")?;
        let alias = if self.eat(T::As) {
            Some(self.ident("a name for the module")?)
        } else {
            None
        };
        let mut with = Vec::new();
        if self.eat_word("with") {
            loop {
                let name = self.ident("a constant name")?;
                self.expect(T::Assign, "after the constant's name")?;
                with.push((name, self.expr()?));
                if !self.eat(T::Comma) {
                    break;
                }
            }
        }
        self.end_line()?;
        Ok(ItemKind::Use { path, alias, with })
    }

    /// `refines "bank.qed" where money means alice + bob`, or `where:` and
    /// one meaning on each line below.
    fn refines(&mut self) -> PResult<ItemKind> {
        self.bump();
        let path = self.string("with the file of the simpler model")?;
        let options = self.modifiers()?;
        if let Some(other) = options.iter().find(|m| m.text() != "progress") {
            let message = format!("unknown option `{}`; expected progress", other.text());
            return Err(self.error(other.span, message));
        }
        let progress = !options.is_empty();
        let mut means = Vec::new();
        if self.eat(T::Where) {
            if self.eat(T::Colon) {
                means = self.block("where", |p| {
                    let meaning = p.meaning()?;
                    p.end_line()?;
                    Ok(meaning)
                })?;
                return Ok(ItemKind::Refines {
                    path,
                    progress,
                    means,
                    within: None,
                });
            }
            means.push(self.meaning()?);
            while self.eat(T::Comma) {
                means.push(self.meaning()?);
            }
        }
        self.end_line()?;
        Ok(ItemKind::Refines {
            path,
            progress,
            means,
            within: None,
        })
    }

    fn meaning(&mut self) -> PResult<(Ident, Expr)> {
        let start = self.start();
        let mut name = self.ident("a variable of the simpler model")?;
        while self.eat(T::Dot) {
            let field = self.ident("a variable of the actor")?;
            name.name = format!("{}.{}", name.name, field.name);
        }
        if self.eat(T::Is) {
            if self.eat_word("done") {
                name.name.push_str(" is done");
            } else {
                self.expect_word("at", "or 'done' after 'is'")?;
                let step = self.ident("a step of the process")?;
                name.name = format!("{} is at {}", name.name, step.name);
            }
        }
        name.span = self.since(start);
        if !self.eat_word("means") {
            return Err(self.unexpected("`means`, like `money means alice + bob`"));
        }
        Ok((name, self.expr()?))
    }
}

/// Words that start a new option inside `( … )`, used to tell
/// `(restart resetting x, y)` from `(restart resetting x, lossy)`.
fn is_option_word(w: &str) -> bool {
    matches!(
        w,
        "unfair"
            | "strongly"
            | "fair"
            | "progress"
            | "urgent"
            | "impossible"
            | "lossy"
            | "reorder"
            | "duplicate"
            | "sync"
            | "drop"
            | "may"
            | "restart"
    )
}
