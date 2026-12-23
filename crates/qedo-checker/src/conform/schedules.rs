//! A bounded cooperative schedule is an ordered list of actor resumptions.
//! One invocation per counted copy, with the same number of checkpoints.
use super::bind::action_ids;
use crate::ir::Model;

/// Exhaustive by default. Sampling counts draws, omitting duplicate orders.
pub enum Mode<'a> {
    All,
    Replay(&'a str),
    Sample { draws: usize, seed: u64 },
}

fn encode(ids: &[u32]) -> String {
    ids.iter().map(u32::to_string).collect::<Vec<_>>().join(",")
}

/// Produce deterministic replay tokens. Refuse incomplete coverage instead of
/// quietly truncating a large permutation space.
pub fn plans(
    m: &Model,
    action: &str,
    points: usize,
    max: usize,
    mode: Mode<'_>,
) -> Result<Vec<String>, String> {
    if action_ids(m)?.get(action) != Some(&true) {
        return Err(format!("expected a counted actor action, found {action}"));
    }
    let owner = action.rsplit_once('.').unwrap().0;
    let copies = m.actors.iter().find(|a| a.name == owner).unwrap().copies;
    let len = points
        .checked_add(1)
        .and_then(|n| n.checked_mul(copies as usize))
        .ok_or("schedule too large")?;
    if len > 256 || max == 0 {
        return Err("expected at most 256 segments and a positive --max".into());
    }
    let mut order: Vec<_> = (1..=copies)
        .flat_map(|id| std::iter::repeat_n(id, points + 1))
        .collect();
    if let Mode::Replay(token) = mode {
        let mut ids = token
            .split(',')
            .map(|s| s.parse::<u32>())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| "invalid replay ID")?;
        if encode(&ids) != token {
            return Err("expected canonical actor IDs".into());
        }
        ids.sort_unstable();
        if ids != order {
            return Err("replay does not match actor count and checkpoints".into());
        }
        return Ok(vec![token.into()]);
    }
    let mut result = Vec::new();
    if let Mode::Sample { draws, seed } = mode {
        if draws == 0 || draws > max {
            return Err("expected 1..--max sample draws".into());
        }
        let mut rng = crate::explore::Rng::new(seed);
        let mut seen = std::collections::HashSet::new();
        for _ in 0..draws {
            for i in (1..order.len()).rev() {
                order.swap(i, rng.below(i + 1));
            }
            if seen.insert(order.clone()) {
                result.push(encode(&order))
            }
        }
        return Ok(result);
    }
    loop {
        if result.len() == max {
            return Err(format!(
                "more than {max} schedules; raise --max or reduce the bounds"
            ));
        }
        result.push(encode(&order));
        // Next lexicographic multiset permutation, without duplicate schedules.
        let Some(i) = order.windows(2).rposition(|w| w[0] < w[1]) else {
            break;
        };
        let j = order.iter().rposition(|&id| id > order[i]).unwrap();
        order.swap(i, j);
        order[i + 1..].reverse();
    }
    Ok(result)
}
