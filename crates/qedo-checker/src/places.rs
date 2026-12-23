//! Where the steps of a model are written, for coverage and the debugger.

use crate::ir::*;
use crate::value::Value;
use qedo_core::{LineIndex, Span};

/// A step as it is written: all copies of an actor share it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// An action or a message handler, by its program.
    Program(u32),
    /// The step of an actor's process that starts at this position.
    Step(u32, usize),
}

#[derive(Clone, Debug)]
pub struct Place {
    pub key: Key,
    /// `Transfer`, `Server.on Request` or `Worker.critical`.
    pub name: String,
    pub span: Span,
}

impl Place {
    /// The first and last line, from 1.
    pub fn lines(&self, src: &str, lines: &LineIndex) -> (usize, usize) {
        let text = src[self.span.range()].trim_end();
        let line = |offset: usize| lines.line_col(src, offset as u32).0;
        let start = self.span.start as usize;
        (line(start), line(start + text.len()))
    }
}

/// Every action, handler and process step of a model, in the order of its
/// units and positions. Steps that the checker adds, such as a lost message,
/// are not written anywhere.
pub fn places(m: &Model) -> Vec<Place> {
    let mut out: Vec<Place> = Vec::new();
    for unit in &m.units {
        let owner = unit.owner.map(|(a, _)| a);
        match &unit.kind {
            UnitKind::Program { prog, .. } => {
                let code = &m.programs[*prog as usize].code;
                // The end of a program stands for all of it.
                let (Some(end), None) = (code.last(), find(&out, Key::Program(*prog))) else {
                    continue;
                };
                let copy = unit.owner.map(|(a, c)| m.actor_copy_name(a, c));
                let name = copy.and_then(|copy| unit.name.strip_prefix(&copy));
                out.push(Place {
                    key: Key::Program(*prog),
                    name: match (owner, name) {
                        (Some(a), Some(rest)) => format!("{}{rest}", m.actors[a as usize].name),
                        _ => unit.name.clone(),
                    },
                    span: end.span,
                });
            }
            UnitKind::Process => {
                let a = owner.expect("a process has an owner");
                let actor = &m.actors[a as usize];
                let process = actor.process.as_ref().expect("its unit exists");
                let code = &m.programs[process.prog as usize].code;
                let mut starts: Vec<usize> = process.label_at.keys().copied().collect();
                starts.sort_unstable();
                for at in starts {
                    // The end of the process is no step.
                    if matches!(code[at].i, I::End) || find(&out, Key::Step(a, at)).is_some() {
                        continue;
                    }
                    let label = m.syms.name(process.label_at[&at]);
                    out.push(Place {
                        key: Key::Step(a, at),
                        name: format!("{}.{label}", actor.name),
                        span: step_span(code, at),
                    });
                }
            }
            _ => {}
        }
    }
    out
}

/// The place of a step.
pub fn find(places: &[Place], key: Key) -> Option<&Place> {
    places.iter().find(|p| p.key == key)
}

/// Which written step `unit` takes in a state, if it is one.
pub fn key(m: &Model, state: &[Value], unit: u32) -> Option<Key> {
    let unit = &m.units[unit as usize];
    match unit.kind {
        UnitKind::Program { prog, .. } => Some(Key::Program(prog)),
        UnitKind::Process => {
            let (a, c) = unit.owner?;
            let actor = &m.actors[a as usize];
            match state[actor.slot(c, actor.pc?)] {
                Value::Int(at) => Some(Key::Step(a, usize::try_from(at).ok()?)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// From the start of a process step to the last thing it may do.
fn step_span(code: &[Ins], at: usize) -> Span {
    let mut span = code[at].span;
    for pc in crate::json::step_code(code, at) {
        if !matches!(code[pc].i, I::End) {
            span.end = span.end.max(code[pc].span.end);
        }
    }
    span
}

/// A step, and whether any run that was looked at takes it.
#[derive(Clone, Debug)]
pub struct Covered {
    pub place: Place,
    pub happened: bool,
}

/// Which steps happened, given how often each unit took one and the kinds of
/// events that were seen. Two steps with one label count as one.
pub(crate) fn coverage(m: &Model, fired: &[u64], events: &[(Vec<Event>, bool)]) -> Vec<Covered> {
    let covered = |place: Place| {
        let happened = match place.key {
            Key::Program(p) => m.units.iter().zip(fired).any(|(unit, &n)| {
                n > 0 && matches!(unit.kind, UnitKind::Program { prog, .. } if prog == p)
            }),
            Key::Step(a, at) => {
                let process = m.actors[a as usize].process.as_ref();
                let label = process.map(|p| p.label_at[&at]);
                events.iter().flat_map(|(all, _)| all).any(|event| {
                    matches!(event, Event::Step { who: Some((actor, _)), name }
                        if *actor == a && Some(*name) == label)
                })
            }
        };
        Covered { place, happened }
    };
    places(m).into_iter().map(covered).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = "\
type M = Ping | Pong
channel c: M max 1
var x: 0..3 = 0

action Up:
    when x < 1
    x += 1

action Never:
    when x == 3
    x = 0

actor W count 2:
    process:
        loop:
            when x == 1
            if x == 1:
                x = 2
            then rest
            when x == 9
            x = 1
    on Ping from c:
        x = 0
";

    #[test]
    fn steps_are_found_where_they_are_written() {
        let report = crate::check(SRC).unwrap().remove(0);
        let text = |c: &Covered| {
            let (first, last) = c.place.lines(SRC, &LineIndex::new(SRC));
            (c.place.name.clone(), first, last, c.happened)
        };
        let all: Vec<_> = report.coverage.iter().map(text).collect();
        let expected = [
            ("Up", 5, 7, true),
            ("Never", 9, 11, false),
            ("W.start", 16, 19, true),
            ("W.rest", 20, 21, false),
            ("W.on Ping", 22, 23, false),
        ];
        let expected =
            expected.map(|(name, first, last, yes)| (name.to_string(), first, last, yes));
        assert_eq!(all, expected);
    }

    #[test]
    fn a_step_leads_to_its_place() {
        let parsed = qedo_core::parse(SRC);
        let m = crate::compile::compile(SRC, &parsed.model)
            .unwrap()
            .remove(0);
        let state = crate::explore::initial_states(&m).unwrap().remove(0);
        let all = places(&m);
        let name = |unit: u32| Some(find(&all, key(&m, &state, unit)?)?.name.as_str());
        let names: Vec<_> = (0..m.units.len() as u32).map(name).collect();
        let copy = [Some("W.start"), Some("W.on Ping")];
        assert_eq!(names[..2], [Some("Up"), Some("Never")]);
        assert_eq!(names[2..4], copy);
        assert_eq!(names[4..], copy);
    }
}
