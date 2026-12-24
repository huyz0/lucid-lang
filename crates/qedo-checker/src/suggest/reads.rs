//! Which parts of a state an expression can look at.

use crate::ir::{Local, Model, E, K};
use crate::value::Value;
use crate::visit::walk;
use std::collections::{BTreeSet, HashMap};

/// Definitions inside of each other are followed this far.
const DEEPEST: usize = 20;

/// The parts of the state that `e` can look at, or more than those, if these
/// names have these values.
pub fn reads(m: &Model, e: &E, known: &HashMap<Local, Value>) -> BTreeSet<usize> {
    let mut found = BTreeSet::new();
    Reader {
        m,
        found: &mut found,
    }
    .expr(e, known, DEEPEST);
    found
}

struct Reader<'a> {
    m: &'a Model,
    found: &'a mut BTreeSet<usize>,
}

impl Reader<'_> {
    fn expr(&mut self, e: &E, known: &HashMap<Local, Value>, depth: usize) {
        let m = self.m;
        if depth == 0 {
            self.found.extend(0..m.slots.len());
            return;
        }
        let mut calls = vec![];
        let value = |e: &E| match &e.k {
            K::Local(l) => known.get(l).cloned(),
            _ => None,
        };
        // The copies that an expression can stand for.
        let copies = |of: &E| match value(of) {
            Some(Value::Actor(a, c)) => vec![(a, c)],
            _ => {
                let all = (0..).zip(&m.actors);
                let all = all.flat_map(|(a, actor)| (0..actor.copies).map(move |c| (a, c)));
                all.collect()
            }
        };
        walk(e, &mut |e| match &e.k {
            K::Global(slot) => {
                self.found.insert(*slot as usize);
            }
            K::Field(of, field) => {
                for (a, c) in copies(of) {
                    let actor = &m.actors[a as usize];
                    let var = actor.var_index.get(field);
                    self.found.extend(var.map(|var| actor.slot(c, *var)));
                }
            }
            K::Queue(channel, copy) => {
                let channel = &m.channels[*channel as usize];
                let base = channel.base as usize;
                match copy.as_ref().and_then(|copy| value(copy)) {
                    Some(Value::Actor(_, c)) => {
                        self.found.insert(base + c as usize);
                    }
                    _ => self.found.extend(base..base + channel.instances as usize),
                }
            }
            K::IsAt(of, _) | K::IsDone(of) => {
                for (a, c) in copies(of) {
                    let actor = &m.actors[a as usize];
                    let parts = actor.pc.iter().chain(&actor.alive);
                    self.found.extend(parts.map(|part| actor.slot(c, *part)));
                }
            }
            K::Call(def, args) => {
                let args = (0..).zip(args.iter().map(value));
                let args = args.filter_map(|(i, arg)| Some((i, arg?)));
                calls.push((*def as usize, args.collect::<HashMap<_, _>>()));
            }
            K::Own { .. } | K::Me | K::Was(_) | K::LastStep(_) | K::Enabled(_) => {
                self.found.extend(0..m.slots.len());
            }
            _ => {}
        });
        for (def, args) in calls {
            self.expr(&m.defs[def].body, &args, depth - 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compile::compile;

    #[test]
    fn only_the_parts_that_count() {
        let mut src = "type M = Go | Stop\nvar x: 0..3 = 0\nvar y: 0..3 = 0\n\
                       channel box per P: M max 1\n\
                       actor P count 3:\n    var n: 0..3 = 0\n    var m: 0..3 = 0\n    \
                       process:\n        n = 1\n        then late\n        n = 2\n\
                       def a() = x\n\
                       def b(p: P) = p.n\n\
                       def c() = P[2].m\n\
                       def d(p: P) = len(box[p])\n\
                       def e() = len(box[P[2]])\n\
                       def f(p: P) = p is at late\n\
                       def g(p: P) = b(p) + y\n\
                       def h(p: P) = some q in P: q.n == 1\n\
                       def i(p: P) = p is done\n\
                       def z0() = x\n"
            .to_owned();
        for i in 1..=DEEPEST {
            src += &format!("def z{i}() = z{}()\n", i - 1);
        }
        src += "expect \"r\": always x >= 0\nexpect \"was\": always x >= was x\n";
        let parsed = qedo_core::parse(&src);
        let m = &compile(&src, &parsed.model).unwrap()[0];
        let of = |def: &str| {
            let def = m.defs.iter().find(|one| one.name == def).unwrap();
            let known = HashMap::from([(0, Value::Actor(0, 1))]);
            let parts = reads(m, &def.body, &known);
            let names = parts.iter().map(|&part| m.slots[part].name.as_str());
            names.collect::<Vec<_>>()
        };
        let want: [(&str, &[&str]); 9] = [
            ("a", &["x"]),
            ("b", &["P[2].n"]),
            ("c", &["P[1].m", "P[2].m", "P[3].m"]),
            ("d", &["box[P[2]]"]),
            ("e", &["box[P[1]]", "box[P[2]]", "box[P[3]]"]),
            ("f", &["P[2] step"]),
            ("g", &["y", "P[2].n"]),
            ("h", &["P[1].n", "P[2].n", "P[3].n"]),
            ("i", &["P[2] step"]),
        ];
        for (def, parts) in want {
            assert_eq!(of(def), parts, "{def}");
        }
        let all = m.slots.len();
        let [near, deep] = [DEEPEST - 1, DEEPEST].map(|i| of(&format!("z{i}")).len());
        assert_eq!([near, deep], [1, all]);
        let was = m.properties.iter().find(|p| p.name == "was").unwrap();
        let crate::ir::Check::Invariant(was) = &was.instances[0].check else {
            panic!("a rule about states");
        };
        assert_eq!(reads(m, was, &HashMap::new()).len(), all);
    }
}
