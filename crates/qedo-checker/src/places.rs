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
    /// Where it starts.
    pub start: Span,
    /// Everything that it may do. An empty one stands for its line.
    pub parts: Vec<Span>,
}

impl Place {
    /// The line where it starts, from 1.
    pub fn line(&self, src: &str, lines: &LineIndex) -> usize {
        lines.line_col(src, self.start.start).0
    }

    /// The first and last line of each part, in order. Steps can share lines:
    /// what follows an `if` is a part of every step that gets there.
    pub fn lines(&self, src: &str, lines: &LineIndex) -> Vec<(usize, usize)> {
        let line = |offset: usize| lines.line_col(src, offset as u32).0;
        let ends = |part: &Span| {
            let start = part.start as usize;
            let text = src[part.range()].trim_end();
            (line(start), line(start + text.len()))
        };
        let mut all: Vec<_> = self.parts.iter().map(ends).collect();
        all.sort_unstable();
        let mut out: Vec<(usize, usize)> = Vec::new();
        for (first, last) in all {
            match out.last_mut() {
                Some(before) if first <= before.1 + 1 => before.1 = before.1.max(last),
                _ => out.push((first, last)),
            }
        }
        out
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
                    start: end.span,
                    parts: vec![end.span],
                });
            }
            UnitKind::Process => {
                let a = owner.expect("a process has an owner");
                let actor = &m.actors[a as usize];
                let process = actor.process.as_ref().expect("its unit exists");
                let code = code(m, a);
                let mut starts: Vec<usize> = process.label_at.keys().copied().collect();
                starts.sort_unstable();
                for at in starts {
                    // The end of the process is no step.
                    let begin = &code[lands(code, at)];
                    if matches!(begin.i, I::End) || find(&out, Key::Step(a, at)).is_some() {
                        continue;
                    }
                    let label = m.syms.name(process.label_at[&at]);
                    out.push(Place {
                        key: Key::Step(a, at),
                        name: format!("{}.{label}", actor.name),
                        start: begin.span,
                        parts: parts(code, at),
                    });
                }
            }
            _ => {}
        }
    }
    out
}

/// The program of an actor's process.
fn code(m: &Model, actor: u32) -> &[Ins] {
    let process = m.actors[actor as usize].process.as_ref();
    &m.programs[process.expect("it has steps").prog as usize].code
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

/// Everything that a process step may do.
fn parts(code: &[Ins], at: usize) -> Vec<Span> {
    let at = lands(code, at);
    let first = code[at].span;
    let mut out = vec![Span::new(first.start as usize, first.start as usize)];
    for pc in crate::json::step_code(code, at) {
        let span = code[pc].span;
        match code[pc].i {
            I::Jump(_) | I::End => {}
            // These have the span of the whole loop.
            I::Then { .. } | I::ForInit(..) | I::ForNext { .. } => {
                out.push(Span::new(span.start as usize, span.start as usize));
            }
            _ => out.push(span),
        }
    }
    out
}

/// A step, and whether any run that was looked at takes it.
#[derive(Clone, Debug)]
pub struct Covered {
    pub place: Place,
    pub happened: bool,
    /// Where it starts in the program, if that can be in more than one way.
    pub(crate) keys: Vec<Key>,
    /// For a step that never happened, what stops it every time: `always waits
    /// for …` or `is never reached`.
    pub why: Option<String>,
    /// ` (line 11)` for a step with a reason whose name another step has too.
    pub(crate) at: String,
}

/// Which steps happened, given how often each unit took one and the kinds of
/// events that were seen.
pub(crate) fn coverage(m: &Model, fired: &[u64], events: &[(Vec<Event>, bool)]) -> Vec<Covered> {
    let mut out: Vec<Covered> = Vec::new();
    for place in places(m) {
        let happened = match place.key {
            Key::Program(p) => m.units.iter().zip(fired).any(|(unit, &n)| {
                n > 0 && matches!(unit.kind, UnitKind::Program { prog, .. } if prog == p)
            }),
            Key::Step(a, wanted) => events.iter().flat_map(|(all, _)| all).any(|event| {
                matches!(event, Event::Step { who: Some((actor, _)), at, .. }
                    if (*actor, *at as usize) == (a, wanted))
            }),
        };
        // A step before a `for` and one at the end of its body both start at
        // the `for`. The end comes first when a loop leads back to the `for`.
        let round = |c: &&mut Covered| match (c.place.key, place.key) {
            (Key::Step(a, one), Key::Step(b, other)) => {
                let code = code(m, a);
                a == b && c.place.name == place.name && {
                    let (one, other) = (lands(code, one), lands(code, other));
                    let first = one.min(other);
                    first + 1 == one.max(other) && matches!(code[first].i, I::ForInit(..))
                }
            }
            _ => false,
        };
        match out.iter_mut().find(round) {
            Some(known) => {
                known.happened |= happened;
                known.keys.push(place.key);
            }
            None => out.push(Covered {
                keys: vec![place.key],
                place,
                happened,
                why: None,
                at: String::new(),
            }),
        }
    }
    out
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
            let index = LineIndex::new(SRC);
            let lines = c.place.lines(SRC, &index);
            let line = c.place.line(SRC, &index);
            format!("{} {line} {lines:?} {}", c.place.name, c.happened)
        };
        let all: Vec<_> = report.coverage.iter().map(text).collect();
        let expected = [
            "Up 5 [(5, 7)] true",
            "Never 9 [(9, 11)] false",
            "W.start 16 [(16, 19)] true",
            "W.rest 20 [(15, 15), (20, 21)] false",
            "W.on Ping 22 [(22, 23)] false",
        ];
        assert_eq!(all, expected);
    }

    #[test]
    fn steps_with_one_label_or_line_are_told_apart() {
        let src = "\
var x: 0..9 = 0
actor W:
    process:
        if x == 1:
            x = 2
            then again
            x = 3
        else:
            x = 4
        then work
        x = 5
        then again
        when x == 9
        x = 6
        then work
        for i in 1..2:
            x = 7
            then work
";
        let report = crate::check(src).unwrap().remove(0);
        let index = LineIndex::new(src);
        let text = |c: &Covered| {
            let lines = c.place.lines(src, &index);
            let line = c.place.line(src, &index);
            format!("{} {line} {lines:?} {}", c.place.name, c.happened)
        };
        let all: Vec<_> = report.coverage.iter().map(text).collect();
        let expected = [
            "W.start 4 [(4, 6), (9, 10)] true",
            "W.again 7 [(7, 7), (10, 10)] false",
            "W.work 11 [(11, 12)] true",
            "W.again 13 [(13, 15)] false",
            "W.work 16 [(16, 18)] false",
        ];
        assert_eq!(all, expected);
    }

    #[test]
    fn the_end_of_a_pass_is_not_the_whole_loop() {
        let src = "\
var x: 0..9 = 0
var s: set of 1..2 = {1}
actor W:
    process:
        loop:
            x = 1
            then a
            x = 2
            then b
            x = 3
            for q in s:
                then c
";
        let report = crate::check(src).unwrap().remove(0);
        let index = LineIndex::new(src);
        let text = |c: &Covered| format!("{} {:?}", c.place.name, c.place.lines(src, &index));
        let all: Vec<_> = report.coverage.iter().map(text).collect();
        let expected = [
            "W.start [(6, 7)]",
            "W.a [(8, 9)]",
            "W.b [(5, 5), (10, 12)]",
            "W.c [(5, 5), (11, 12)]",
        ];
        assert_eq!(all, expected);
    }

    #[test]
    fn steps_that_share_a_loop_are_listed_once_for_each_name() {
        // The names lead to the `for` before it, from the end of its body, or
        // only from the end and from the next pass.
        let before = "\
var s: set of 1..2 = {1}
var y: 0..1 = 0
actor W:
    process:
        if y == 0:
            y = 1
            then a
        else:
            then b
        for x in s:
            if x == 1:
                then b
            else:
                then a
";
        let after = "\
var s: set of 1..2 = {1}
var y: 0..1 = 0
actor W:
    process:
        loop:
            for x in s:
                if x == 2:
                    then b
                else:
                    then a
            y = 1 - y
            then c
            if y == 1:
                then a
            else:
                then b
";
        // `then start` is the first step itself.
        let start = "\
var y: 0..1 = 0
actor W:
    process:
        loop:
            y = 1 - y
            if y == 1:
                then start
            else:
                then b
";
        let names = |src| {
            let report = crate::check(src).unwrap().remove(0);
            let text = |c: &Covered| format!("{} {}", c.place.name, c.happened);
            let mut all: Vec<_> = report.coverage.iter().map(text).collect();
            all.sort();
            all
        };
        assert_eq!(names(start), ["W.b true", "W.start true"]);
        assert_eq!(names(before), ["W.a true", "W.b true", "W.start true"]);
        let all = ["W.a true", "W.b true", "W.c true", "W.start true"];
        assert_eq!(names(after), all);
    }

    #[test]
    fn a_step_happened_if_it_did_before_the_loop() {
        let src = "\
var x: 0..9 = 0
actor W:
    process:
        x = 1
        then work
        for i in 1..2:
            when i == 1
            x = 7
            then work
        then work
        x = 2
        then other
        for i in 1..2:
            x = 3
            then again
";
        let report = crate::check(src).unwrap().remove(0);
        let all = report.coverage.iter();
        let all: Vec<_> = all.map(|c| (c.place.name.as_str(), c.happened)).collect();
        let expected = [
            ("W.start", true),
            ("W.work", true),
            ("W.work", false),
            ("W.other", false),
            ("W.again", false),
        ];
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
        // Copies of an actor share their places.
        let once: Vec<_> = all.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(once, ["Up", "Never", "W.start", "W.rest", "W.on Ping"]);
    }
}
