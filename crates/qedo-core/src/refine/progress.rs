//! `refines "simple.qed" (progress)`: what must happen in the simpler model
//! happens in the detailed one too.
//!
//! In the simpler model, an action that stays possible happens at some point.
//! So in the detailed model, again and again, the action is not possible or a
//! step is a step of it. Then every run is one of the simpler model.

use super::{Env, Not, Path, Res, Simple};
use crate::ast::*;

/// Whether a formula is about what happens later.
pub(super) fn temporal(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Unary { op, operand } => {
            let later = matches!(op, UnaryOp::Eventually | UnaryOp::Next);
            later || temporal(operand)
        }
        ExprKind::Binary { op, lhs, rhs } => {
            let later = matches!(op, BinaryOp::Until | BinaryOp::LeadsTo);
            later || temporal(lhs) || temporal(rhs)
        }
        _ => false,
    }
}

#[derive(PartialEq)]
enum Fair {
    No,
    Weakly,
    Strongly,
}

fn fair(modifiers: &[Modifier]) -> Fair {
    let last = modifiers
        .iter()
        .rev()
        .find_map(|m| match m.text().as_str() {
            "unfair" => Some(Fair::No),
            "strongly fair" => Some(Fair::Strongly),
            "weakly fair" | "fair" => Some(Fair::Weakly),
            _ => None,
        });
    last.unwrap_or(Fair::Weakly)
}

impl Simple<'_> {
    /// One rule for each fair action and process.
    pub(super) fn progress(&mut self, model: &Model) -> Res<Vec<(String, Expr)>> {
        let mut all = vec![];
        for item in &model.items {
            match &item.kind {
                ItemKind::Fair { .. } => {
                    return self.unsupported(item.span, "`(progress)` with a `fair` line")
                }
                ItemKind::Action(a) => {
                    let unit = ActorItem::Action(a.clone());
                    all.extend(self.happens(None, &unit)?);
                }
                ItemKind::Actor(a) => {
                    if a.modifiers.iter().any(|m| m.text() == "may crash") {
                        return self.unsupported(a.span, "progress of an actor that can crash");
                    }
                    if a.modifiers.iter().any(|m| m.text() == "may pause") {
                        continue;
                    }
                    for unit in &a.items {
                        all.extend(self.happens(Some(&a.name.name), unit)?);
                    }
                }
                _ => {}
            }
        }
        Ok(all)
    }

    fn happens(&mut self, actor: Option<&str>, unit: &ActorItem) -> Res<Option<(String, Expr)>> {
        let (name, modifiers) = match (unit, actor) {
            (ActorItem::Action(a), Some(actor)) => {
                (format!("{actor}.{}", a.name.name), &a.modifiers)
            }
            (ActorItem::Action(a), None) => (a.name.name.clone(), &a.modifiers),
            (ActorItem::Process { modifiers, .. }, Some(actor)) => (actor.to_owned(), modifiers),
            _ => return Ok(None),
        };
        let fair = fair(modifiers);
        if fair == Fair::No {
            return Ok(None);
        }
        let now = self.state(|_, meaning| meaning);
        let before = self.state(|s, meaning| s.unary(UnaryOp::Was, meaning));
        let (copy, now) = match actor {
            Some(actor) => self.copy(actor, &now),
            None => (None, now),
        };
        let before = Env {
            me: now.me.clone(),
            ..before
        };
        self.before = true;
        let possible = self.any_way(actor, unit, now.into(), false);
        self.before = false;
        let possible = possible?;
        let step = self.any_way(actor, unit, before.into(), true)?;
        let not = self.unary(UnaryOp::Not, possible);
        let formula = match fair {
            Fair::Strongly => {
                let stops = self.unary(UnaryOp::Always, not);
                let stops = self.unary(UnaryOp::Eventually, stops);
                let again = self.unary(UnaryOp::Eventually, step);
                let again = self.unary(UnaryOp::Always, again);
                self.binary(BinaryOp::Or, stops, again)
            }
            _ => {
                let either = self.binary(BinaryOp::Or, not, step);
                let again = self.unary(UnaryOp::Eventually, either);
                self.unary(UnaryOp::Always, again)
            }
        };
        let formula = match copy {
            Some((me, set)) => self.over(QuantKind::ForEach, me, set, formula),
            None => formula,
        };
        let name = name.to_string() + &ends(self.file);
        Ok(Some((name, formula)))
    }

    fn any_way(
        &mut self,
        actor: Option<&str>,
        unit: &ActorItem,
        path: Path,
        step: bool,
    ) -> Res<Expr> {
        let ways = match (unit, actor) {
            (ActorItem::Action(a), None) => self.action(a, path, step)?,
            (_, actor) => self.unit(actor.unwrap_or_default(), unit, &path, step)?,
        };
        let any = ways
            .into_iter()
            .reduce(|a, b| self.binary(BinaryOp::Or, a, b));
        Ok(any.unwrap_or_else(|| self.mk(ExprKind::Bool(false))))
    }

    /// A rule about what happens later. `next` and `was` are left out: a step
    /// that changes nothing in the simpler model can come between.
    pub(super) fn formula(&mut self, e: &Expr, env: &Env) -> Res<Expr> {
        let formula = self.later(e, env)?;
        match self.detailed.finds(&formula, Not::Steps) {
            Some(what) => self.unsupported(e.span, &what),
            None => Ok(formula),
        }
    }

    fn later(&mut self, e: &Expr, env: &Env) -> Res<Expr> {
        if !temporal(e) {
            return match &e.kind {
                ExprKind::Unary {
                    op: op @ (UnaryOp::Always | UnaryOp::Never),
                    operand,
                } => {
                    let operand = self.expr(operand, env)?;
                    Ok(self.unary(*op, operand))
                }
                _ => self.expr(e, env),
            };
        }
        match &e.kind {
            ExprKind::Unary { op, operand } if *op != UnaryOp::Next => {
                let operand = self.later(operand, env)?;
                Ok(self.unary(*op, operand))
            }
            ExprKind::Binary { op, lhs, rhs } => {
                let (lhs, rhs) = (self.later(lhs, env)?, self.later(rhs, env)?);
                Ok(self.binary(*op, lhs, rhs))
            }
            _ => self.unsupported(e.span, "this rule"),
        }
    }
}

/// How the names of the rules about progress end.
pub(super) fn ends(file: &StrLit) -> String {
    format!(" happens as in {}", file.value)
}
