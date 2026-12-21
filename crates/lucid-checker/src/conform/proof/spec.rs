//! Lower only the typed subset emitted by inline contract extraction.
use super::{number, State};
use crate::{ir::Model, ty::Ty, value::Value};
use lucid_core::ast::{
    ActorItem, AssignOp, BinaryOp as B, Expr, ExprKind as E, ItemKind, StmtKind, UnaryOp as U,
};

pub(super) struct Spec {
    pub initial: State,
    pub bounds: Vec<(String, i64, i64)>,
    pub guard: Expr,
    writes: Vec<(String, Expr, Option<AssignOp>)>,
    pub invariants: Vec<Expr>,
}

fn term(x: &Expr, state: &State) -> Result<String, String> {
    match &x.kind {
        E::Name(n) => state
            .get(&n.name)
            .cloned()
            .ok_or_else(|| format!("unbound {}", n.name)),
        E::Int(i) if i32::try_from(*i).is_ok() => Ok(number(*i)),
        E::Bool(b) => Ok(b.to_string()),
        E::Unary { op, operand } => {
            let symbol = match op {
                U::Not => "not",
                U::Neg => "-",
                _ => return Err("unsupported unary operator".into()),
            };
            Ok(format!("({symbol} {})", term(operand, state)?))
        }
        E::Binary { op, lhs, rhs } => {
            let symbol = match op {
                B::Add => "+",
                B::Sub => "-",
                B::Eq => "=",
                B::Ne => "distinct",
                B::Lt => "<",
                B::Le => "<=",
                B::Gt => ">",
                B::Ge => ">=",
                B::And => "and",
                B::Or => "or",
                B::Implies => "=>",
                _ => return Err(format!("unsupported contract operator {op:?}")),
            };
            Ok(format!(
                "({symbol} {} {})",
                term(lhs, state)?,
                term(rhs, state)?
            ))
        }
        _ => Err("expected linear integer or Boolean expression".into()),
    }
}

impl Spec {
    pub fn read(m: &Model, model_text: &str, key: &str, attached: bool) -> Result<Self, String> {
        let parsed = lucid_core::parse(model_text);
        let mut bounds = vec![];
        let mut initial = State::new();
        let values = crate::explore::initial_states(m).map_err(|e| e.0.message.clone())?;
        if values.len() != 1 {
            return Err("requires one initial state".into());
        }
        for (slot, v) in m.slots.iter().zip(&values[0]) {
            let (Ty::Range(lo, hi), Value::Int(n)) = (&slot.ty, v) else {
                return Err("expected bounded integer state".into());
            };
            bounds.push((slot.name.clone(), *lo, *hi));
            initial.insert(slot.name.clone(), number(*n));
        }
        let mut invariants = vec![];
        let mut body = None;
        for item in &parsed.model.items {
            match &item.kind {
                ItemKind::Expect { formula, .. } => match &formula.kind {
                    E::Unary {
                        op: U::Always,
                        operand,
                    } => invariants.push(*operand.clone()),
                    E::Unary {
                        op: U::Possible, ..
                    } => {}
                    _ => return Err("unsupported property".into()),
                },
                ItemKind::Actor(a) => {
                    for member in &a.items {
                        if let ActorItem::Action(act) = member {
                            if format!("{}.{}", a.name.name, act.name.name) == key {
                                body = Some(&act.body)
                            }
                        }
                    }
                }
                ItemKind::Action(a) if a.name.name == key => body = Some(&a.body),
                _ => {}
            }
        }
        let mut guard = None;
        let mut locals = std::collections::BTreeMap::new();
        let mut writes = vec![];
        let mut written = std::collections::BTreeSet::new();
        for stmt in body.ok_or("missing action")? {
            match &stmt.kind {
                StmtKind::When(e) if guard.is_none() => guard = Some(e.clone()),
                StmtKind::Assign { target, op, value } if attached => {
                    let E::Name(to) = &target.kind else {
                        return Err("expected scalar assignment".into());
                    };
                    if guard.is_none() {
                        return Err("expected a leading guard".into());
                    }
                    // Final field bounds cover every write only when no
                    // intermediate value can be overwritten.
                    if !written.insert(&to.name) {
                        return Err(format!("repeated assignment to {}", to.name));
                    }
                    writes.push((to.name.clone(), value.clone(), Some(*op)));
                }
                StmtKind::Let { names, value } if !attached => {
                    locals.insert(names[0].name.clone(), value.clone());
                }
                StmtKind::Assign { target, value, .. } => {
                    let (E::Name(to), E::Name(from)) = (&target.kind, &value.kind) else {
                        return Err("expected lowered assignment".into());
                    };
                    writes.push((
                        to.name.clone(),
                        locals
                            .get(&from.name)
                            .ok_or("missing pre-state expression")?
                            .clone(),
                        None,
                    ));
                }
                _ => return Err("unsupported action".into()),
            }
        }
        Ok(Self {
            initial,
            bounds,
            guard: guard.ok_or("missing guard")?,
            writes,
            invariants,
        })
    }

    pub fn domain(&self, state: &State) -> Result<String, String> {
        let mut terms = vec![];
        for (name, lo, hi) in &self.bounds {
            terms.push(format!(
                "(<= {} {} {})",
                number(*lo),
                state[name],
                number(*hi)
            ));
        }
        for e in &self.invariants {
            terms.push(term(e, state)?)
        }
        Ok(format!("(and {})", terms.join(" ")))
    }

    pub fn step(&self, state: &State) -> Result<(String, State), String> {
        let mut after = state.clone();
        for (name, e, op) in &self.writes {
            // Extracted contracts snapshot RHS values in locals. Standalone
            // Lucid actions instead see every preceding assignment.
            let rhs = term(e, if op.is_some() { &after } else { state })?;
            let value = match op {
                Some(AssignOp::Add) => format!("(+ {} {rhs})", after[name]),
                Some(AssignOp::Sub) => format!("(- {} {rhs})", after[name]),
                _ => rhs,
            };
            after.insert(name.clone(), value);
        }
        Ok((term(&self.guard, state)?, after))
    }
}
#[cfg(test)]
mod tests {
    use super::{term, State};

    #[test]
    fn lower_linear_and_boolean_operators() {
        let state = State::from([("x".to_owned(), "pre_x".to_owned())]);
        let lower = |src: &str| {
            let (expr, errors) = lucid_core::parse_expr(src);
            assert!(errors.is_empty(), "{errors:?}");
            term(&expr.unwrap(), &state)
        };
        for (src, smt) in [
            ("not true", "(not true)"),
            ("-x", "(- pre_x)"),
            ("x != 0", "(distinct pre_x 0)"),
            ("x < 1", "(< pre_x 1)"),
            ("x <= 1", "(<= pre_x 1)"),
            ("x > 0", "(> pre_x 0)"),
            ("true and false", "(and true false)"),
            ("false or true", "(or false true)"),
            ("true implies false", "(=> true false)"),
            ("2147483647", "2147483647"),
        ] {
            assert_eq!(lower(src).unwrap(), smt);
        }
        for src in ["2147483648", "x * x", "missing"] {
            assert!(lower(src).is_err());
        }
    }
}
