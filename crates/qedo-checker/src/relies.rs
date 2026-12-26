//! Which fairness a rule about whole runs relies on, if it holds.

use crate::explore::Exploration;
use crate::ir::*;
use crate::live::{needed_fairness, Rule};
use crate::waiting::list;

/// So many names are written out.
const NAMES: usize = 3;

/// `Eat happens some day if it is possible again and again, and Bake and Ana
/// process happen some day if they stay possible`, for a rule that holds
/// with these instances. `None` if it holds without any, or if it is too much
/// to find out.
pub(crate) fn relies(
    m: &Model,
    ex: &Exploration,
    rules: &[Rule<'_>],
    workers: usize,
    left: &mut u64,
) -> Option<String> {
    if rules.is_empty() {
        return None;
    }
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for (u, unit) in m.units.iter().enumerate() {
        if unit.fairness == Fairness::Unfair {
            continue;
        }
        let first = |v: &usize| together(&m.units[*v], unit);
        match groups.iter_mut().find(|(_, all)| first(&all[0])) {
            Some((_, all)) => all.push(u),
            None => groups.extend(name(m, unit).map(|name| (name, vec![u]))),
        }
    }
    for (i, promise) in (m.units.len()..).zip(&m.promises) {
        let first = |&v: &usize| {
            let other = v.checked_sub(m.units.len()).map(|v| &m.promises[v]);
            other.is_some_and(|other| other.line == promise.line)
        };
        match groups.iter_mut().find(|(_, all)| first(&all[0])) {
            Some((_, all)) => all.push(i),
            None => {
                let (steps, place) = (m.promised(promise), &promise.place);
                groups.push((format!("a change by {steps} ({place})"), vec![i]));
            }
        }
    }
    let units: Vec<Vec<usize>> = groups.iter().map(|(_, all)| all.clone()).collect();
    let fair = needed_fairness(m, ex, rules, &units, workers, left)?;
    let of = |wanted: Fairness| {
        let with = groups.iter().filter(|(_, all)| fair[all[0]] == wanted);
        let mut names: Vec<String> = with.map(|(name, _)| name.clone()).collect();
        let one = names.len() == 1;
        if names.len() > NAMES {
            let more = names.len() - NAMES;
            names.truncate(NAMES);
            names.push(format!("{more} more"));
        }
        let when = match (wanted, one) {
            (Fairness::Strong, true) => "happens some day if it is possible again and again",
            (Fairness::Strong, false) => "happen some day if they are possible again and again",
            (_, true) => "happens some day if it stays possible",
            (_, false) => "happen some day if they stay possible",
        };
        Some(format!("{} {when}", list(&names, "and")?))
    };
    match (of(Fairness::Strong), of(Fairness::Weak)) {
        (Some(strong), Some(weak)) => Some(format!("{strong}, and {weak}")),
        (strong, weak) => strong.or(weak),
    }
}

/// Whether two units are written as one, so that they have one fairness.
fn together(a: &Unit, b: &Unit) -> bool {
    let actor = |unit: &Unit| unit.owner.map(|(actor, _)| actor);
    actor(a) == actor(b)
        && match (&a.kind, &b.kind) {
            (UnitKind::Process, UnitKind::Process) => true,
            (UnitKind::Program { prog: a, .. }, UnitKind::Program { prog: b, .. }) => a == b,
            _ => false,
        }
}

/// `Phil.Take` for the action of all copies. `None` for steps that nobody has
/// written.
fn name(m: &Model, unit: &Unit) -> Option<String> {
    if !matches!(unit.kind, UnitKind::Process | UnitKind::Program { .. }) {
        return None;
    }
    let name = crate::unforced::name(m, unit);
    let Some((actor, copy)) = unit.owner else {
        return Some(name);
    };
    let step = name.strip_prefix(&m.actor_copy_name(actor, copy))?;
    Some(format!("{}{step}", m.actors[actor as usize].name))
}

#[cfg(test)]
mod tests {
    /// Whether there is a line for each of `rules`, for `n` states with one
    /// step each.
    fn relies(n: usize, rules: &[&str]) -> Vec<bool> {
        let last = n - 1;
        let mut src = format!("var x: 0..{last} = 0\naction Up:\n    x = (x + 1) mod {n}\n");
        for (i, rule) in rules.iter().enumerate() {
            src += &format!("expect \"r{i}\": {rule}\n");
        }
        let report = crate::check(&src).unwrap().remove(0);
        let results = report.results.iter().take(rules.len());
        results.map(|r| r.relies.is_some()).collect()
    }

    #[test]
    fn too_much_to_look_at() {
        let all = |n, rule, lines: &[bool]| assert_eq!(relies(n, &vec![rule; lines.len()]), lines);
        // The most states for one rule, and for each of two.
        for (one, two, rule) in [
            (134, 67, "always eventually x == 0"),
            (75, 38, "for each k in 0..1: always eventually x == k"),
            // It needs both ends of a step.
            (40, 20, "always eventually x < was x"),
        ] {
            all(one, rule, &[true]);
            all(one + 1, rule, &[false]);
            all(two, rule, &[true, true]);
            all(two + 1, rule, &[true, false]);
        }
    }

    /// Only the state in the middle is large.
    #[test]
    fn a_large_state_costs_more() {
        let line = |size: usize| {
            let src = format!(
                "var x: 0..9 = 0\nvar s: set of 1..{size} = {{}}\n\
                 action Up:\n    when x != 4\n    x = (x + 1) mod 10\n    s = {{}}\n\
                 action Fill:\n    when x == 4\n    x = 5\n    s = {{i for i in 1..{size}}}\n\
                 expect \"r\": always eventually x < was x\n"
            );
            let report = crate::check(&src).unwrap().remove(0);
            report.results[0].relies.is_some()
        };
        assert!(line(10));
        assert!(!line(1000));
    }

    /// It looks at one bit of each step, which costs next to nothing.
    #[test]
    fn a_progress_rule_is_cheap() {
        let line = |n: usize| {
            let src = format!(
                "var x: 0..{} = 0\naction Up (progress):\n    x = (x + 1) mod {n}\n\
                 action Idle:\n    when x == 0\n    x = 0\n",
                n - 1
            );
            let report = crate::check(&src).unwrap().remove(0);
            let mut relies = report.results.into_iter().filter_map(|r| r.relies);
            relies.next()
        };
        let up = "Up happens some day if it stays possible";
        assert_eq!(line(100).as_deref(), Some(up));
    }

    #[test]
    fn all_models_of_a_sweep_share_the_limit() {
        let lines = |sizes: &str| -> Vec<bool> {
            let src = format!(
                "const N = 2\nvar x: 0..99 = 0\naction Up:\n    x = (x + 1) mod N\n\
                 expect \"r\": always eventually x == 0\ncheck:\n    N in {sizes}\n"
            );
            let reports = crate::check(&src).unwrap();
            let lines = reports.iter().map(|r| r.results[0].relies.is_some());
            lines.collect()
        };
        assert_eq!(lines("66..67"), [true, true]);
        assert_eq!(lines("68..69"), [true, false]);
    }
}
