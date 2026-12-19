//! Temporal properties under fairness.
//!
//! The negation of the property becomes a generalized Büchi automaton (the
//! tableau construction of Gerth, Peled, Vardi and Wolper). Its product with
//! the state graph is searched for a strongly connected component that is
//! accepting and fair: such a component holds a run that breaks the property
//! while giving every fairness unit its due. The run is returned as a lasso.

use crate::eval::EvalError;
use crate::explore::{holds, Edge, Exploration, Graph, Trace, TraceStep, Verdict, STUTTER};
use crate::fxhash::FxHashMap;
use crate::ir::*;
use std::collections::{BTreeSet, VecDeque};

/// A formula in negation normal form, stored in an arena.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum F {
    True,
    False,
    Atom(u32),
    NotAtom(u32),
    And(u32, u32),
    Or(u32, u32),
    Next(u32),
    U(u32, u32),
    R(u32, u32),
}

#[derive(Default)]
struct Arena {
    nodes: Vec<F>,
    index: FxHashMap<F, u32>,
}

impl Arena {
    fn add(&mut self, f: F) -> u32 {
        if let Some(&i) = self.index.get(&f) {
            return i;
        }
        let i = self.nodes.len() as u32;
        self.nodes.push(f);
        self.index.insert(f, i);
        i
    }
}

/// Converts `f` (negated when `neg`) to negation normal form.
fn nnf(a: &mut Arena, atoms: &mut Vec<E>, f: &Formula, neg: bool) -> u32 {
    match f {
        Formula::Atom(e) => {
            if let K::Lit(crate::value::Value::Bool(b)) = e.k {
                return a.add(if b != neg { F::True } else { F::False });
            }
            let i = atoms.len() as u32;
            atoms.push(e.clone());
            a.add(if neg { F::NotAtom(i) } else { F::Atom(i) })
        }
        Formula::Not(x) => nnf(a, atoms, x, !neg),
        Formula::And(x, y) => {
            let l = nnf(a, atoms, x, neg);
            let r = nnf(a, atoms, y, neg);
            a.add(if neg { F::Or(l, r) } else { F::And(l, r) })
        }
        Formula::Or(x, y) => {
            let l = nnf(a, atoms, x, neg);
            let r = nnf(a, atoms, y, neg);
            a.add(if neg { F::And(l, r) } else { F::Or(l, r) })
        }
        Formula::Next(x) => {
            let i = nnf(a, atoms, x, neg);
            a.add(F::Next(i))
        }
        Formula::Always(x) => {
            // always x = false R x; not always x = true U not x
            let i = nnf(a, atoms, x, neg);
            if neg {
                let t = a.add(F::True);
                a.add(F::U(t, i))
            } else {
                let fl = a.add(F::False);
                a.add(F::R(fl, i))
            }
        }
        Formula::Eventually(x) => {
            let i = nnf(a, atoms, x, neg);
            if neg {
                let fl = a.add(F::False);
                a.add(F::R(fl, i))
            } else {
                let t = a.add(F::True);
                a.add(F::U(t, i))
            }
        }
        Formula::Until(x, y) => {
            let l = nnf(a, atoms, x, neg);
            let r = nnf(a, atoms, y, neg);
            // not (x U y) = (not x) R (not y)
            a.add(if neg { F::R(l, r) } else { F::U(l, r) })
        }
    }
}

/// A state of the Büchi automaton: the literals its incoming letter must
/// satisfy, and its predecessors.
#[derive(Clone, Debug)]
pub struct BNode {
    pub pos: Vec<u32>,
    pub neg: Vec<u32>,
    pub incoming: BTreeSet<u32>,
    old: BTreeSet<u32>,
    next: BTreeSet<u32>,
}

pub struct Buchi {
    pub nodes: Vec<BNode>,
    /// For each acceptance set, membership per node.
    pub accept: Vec<Vec<bool>>,
    pub atoms: Vec<E>,
}

const INIT: u32 = u32::MAX;

/// Builds an automaton accepting the runs that violate `f`.
pub fn negated_automaton(f: &Formula) -> Buchi {
    let mut a = Arena::default();
    let mut atoms = Vec::new();
    let root = nnf(&mut a, &mut atoms, f, true);
    let mut nodes: Vec<BNode> = Vec::new();
    // Work list of (incoming, new, old, next).
    struct Pending {
        incoming: BTreeSet<u32>,
        new: BTreeSet<u32>,
        old: BTreeSet<u32>,
        next: BTreeSet<u32>,
    }
    let mut stack = vec![Pending {
        incoming: [INIT].into_iter().collect(),
        new: [root].into_iter().collect(),
        old: BTreeSet::new(),
        next: BTreeSet::new(),
    }];
    while let Some(mut p) = stack.pop() {
        let Some(&eta) = p.new.iter().next() else {
            if let Some(q) = nodes
                .iter_mut()
                .find(|q| q.old == p.old && q.next == p.next)
            {
                q.incoming.extend(p.incoming);
                continue;
            }
            let id = nodes.len() as u32;
            let mut pos = Vec::new();
            let mut neg = Vec::new();
            for &f in &p.old {
                match a.nodes[f as usize] {
                    F::Atom(i) => pos.push(i),
                    F::NotAtom(i) => neg.push(i),
                    _ => {}
                }
            }
            nodes.push(BNode {
                pos,
                neg,
                incoming: p.incoming,
                old: p.old,
                next: p.next.clone(),
            });
            stack.push(Pending {
                incoming: [id].into_iter().collect(),
                new: p.next,
                old: BTreeSet::new(),
                next: BTreeSet::new(),
            });
            continue;
        };
        p.new.remove(&eta);
        if p.old.contains(&eta) {
            stack.push(p);
            continue;
        }
        let f = a.nodes[eta as usize];
        match f {
            F::False => {}
            F::True => {
                p.old.insert(eta);
                stack.push(p);
            }
            F::Atom(i) | F::NotAtom(i) => {
                let opposite = if matches!(f, F::Atom(_)) {
                    F::NotAtom(i)
                } else {
                    F::Atom(i)
                };
                let clash = a.index.get(&opposite).is_some_and(|o| p.old.contains(o));
                if !clash {
                    p.old.insert(eta);
                    stack.push(p);
                }
            }
            F::And(x, y) => {
                for c in [x, y] {
                    if !p.old.contains(&c) {
                        p.new.insert(c);
                    }
                }
                p.old.insert(eta);
                stack.push(p);
            }
            F::Next(x) => {
                p.next.insert(x);
                p.old.insert(eta);
                stack.push(p);
            }
            F::Or(x, y) | F::U(x, y) | F::R(x, y) => {
                // Two ways to satisfy eta.
                let (new1, next1, new2): (Vec<u32>, Vec<u32>, Vec<u32>) = match f {
                    F::Or(..) => (vec![x], vec![], vec![y]),
                    F::U(..) => (vec![x], vec![eta], vec![y]),
                    _ => (vec![y], vec![eta], vec![x, y]),
                };
                let mut old = p.old.clone();
                old.insert(eta);
                let mut n1 = p.new.clone();
                n1.extend(new1.into_iter().filter(|c| !old.contains(c)));
                let mut nx1 = p.next.clone();
                nx1.extend(next1);
                let mut n2 = p.new;
                n2.extend(new2.into_iter().filter(|c| !old.contains(c)));
                stack.push(Pending {
                    incoming: p.incoming.clone(),
                    new: n1,
                    old: old.clone(),
                    next: nx1,
                });
                stack.push(Pending {
                    incoming: p.incoming,
                    new: n2,
                    old,
                    next: p.next,
                });
            }
        }
    }
    let mut accept = Vec::new();
    for (i, f) in a.nodes.iter().enumerate() {
        if let F::U(_, y) = f {
            accept.push(
                nodes
                    .iter()
                    .map(|n| !n.old.contains(&(i as u32)) || n.old.contains(y))
                    .collect(),
            );
        }
    }
    Buchi {
        nodes,
        accept,
        atoms,
    }
}

/// The product of the state graph and an automaton.
struct Product {
    /// (graph state, automaton node)
    nodes: Vec<(u32, u32)>,
    /// Edges: target product node and graph edge index (or `u32::MAX` for the
    /// edge into an initial node).
    succ: Vec<Vec<(u32, u32)>>,
    /// Breadth-first parent, for the shortest prefix.
    parent: Vec<(u32, u32)>,
    init_count: usize,
}

fn letter_ok(b: &Buchi, node: u32, mask: u64) -> bool {
    let n = &b.nodes[node as usize];
    n.pos.iter().all(|&i| mask & (1 << i) != 0) && n.neg.iter().all(|&i| mask & (1 << i) == 0)
}

fn build_product(m: &Model, g: &Graph, b: &Buchi, frame: usize) -> Result<Product, EvalError> {
    let mut index: FxHashMap<(u32, u32), u32> = FxHashMap::default();
    let mut p = Product {
        nodes: vec![],
        succ: vec![],
        parent: vec![],
        init_count: 0,
    };
    // Atoms are evaluated once per edge (letters are read on edges).
    let mut edge_mask: Vec<u64> = vec![u64::MAX; g.edges.len()];
    let eval_mask = |prev: &[crate::value::Value],
                     s: &[crate::value::Value],
                     ev: u32|
     -> Result<u64, EvalError> {
        let (events, progress) = &g.events[ev as usize];
        let mut mask = 0u64;
        for (i, a) in b.atoms.iter().enumerate() {
            if holds(m, a, frame, prev, s, events, *progress)? {
                mask |= 1 << i;
            }
        }
        Ok(mask)
    };
    let successors_of = |q: u32| -> Vec<u32> {
        b.nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.incoming.contains(&q))
            .map(|(i, _)| i as u32)
            .collect()
    };
    let init_nodes = successors_of(INIT);
    let mut queue = VecDeque::new();
    for &s in &g.init {
        let st = &g.states[s as usize];
        let mask = eval_mask(st, st, 0)?;
        for &q in &init_nodes {
            if letter_ok(b, q, mask) && !index.contains_key(&(s, q)) {
                let id = p.nodes.len() as u32;
                index.insert((s, q), id);
                p.nodes.push((s, q));
                p.succ.push(vec![]);
                p.parent.push((u32::MAX, u32::MAX));
                queue.push_back(id);
            }
        }
    }
    p.init_count = p.nodes.len();
    let next_of: Vec<Vec<u32>> = (0..b.nodes.len() as u32).map(successors_of).collect();
    while let Some(id) = queue.pop_front() {
        let (s, q) = p.nodes[id as usize];
        let start = g.edge_start[s as usize] as usize;
        for (k, e) in g.out(s).iter().enumerate() {
            let ei = start + k;
            if edge_mask[ei] == u64::MAX {
                edge_mask[ei] = eval_mask(&g.states[s as usize], &g.states[e.to as usize], e.ev)?;
            }
            let mask = edge_mask[ei];
            for &q2 in &next_of[q as usize] {
                if !letter_ok(b, q2, mask) {
                    continue;
                }
                let t = match index.get(&(e.to, q2)) {
                    Some(&t) => t,
                    None => {
                        let t = p.nodes.len() as u32;
                        index.insert((e.to, q2), t);
                        p.nodes.push((e.to, q2));
                        p.succ.push(vec![]);
                        p.parent.push((id, ei as u32));
                        queue.push_back(t);
                        t
                    }
                };
                p.succ[id as usize].push((t, ei as u32));
            }
        }
    }
    Ok(p)
}

/// Strongly connected components of the product restricted to `alive`
/// nodes (iterative Tarjan). Only components with at least one internal edge.
fn sccs(p: &Product, alive: &[bool]) -> Vec<Vec<u32>> {
    let n = p.nodes.len();
    let mut index = vec![u32::MAX; n];
    let mut low = vec![0u32; n];
    let mut on_stack = vec![false; n];
    let mut stack: Vec<u32> = Vec::new();
    let mut out = Vec::new();
    let mut counter = 0u32;
    for root in 0..n {
        if !alive[root] || index[root] != u32::MAX {
            continue;
        }
        let mut call: Vec<(u32, usize)> = vec![(root as u32, 0)];
        index[root] = counter;
        low[root] = counter;
        counter += 1;
        stack.push(root as u32);
        on_stack[root] = true;
        while let Some(&mut (v, ref mut i)) = call.last_mut() {
            let succ = &p.succ[v as usize];
            if *i < succ.len() {
                let (w, _) = succ[*i];
                *i += 1;
                let w = w as usize;
                if !alive[w] {
                    continue;
                }
                if index[w] == u32::MAX {
                    index[w] = counter;
                    low[w] = counter;
                    counter += 1;
                    stack.push(w as u32);
                    on_stack[w] = true;
                    call.push((w as u32, 0));
                } else if on_stack[w] {
                    low[v as usize] = low[v as usize].min(index[w]);
                }
            } else {
                call.pop();
                if let Some(&(parent, _)) = call.last() {
                    low[parent as usize] = low[parent as usize].min(low[v as usize]);
                }
                if low[v as usize] == index[v as usize] {
                    let mut comp = Vec::new();
                    loop {
                        let w = stack.pop().expect("tarjan stack");
                        on_stack[w as usize] = false;
                        comp.push(w);
                        if w == v {
                            break;
                        }
                    }
                    let internal = if comp.len() > 1 {
                        true
                    } else {
                        p.succ[v as usize].iter().any(|(w, _)| *w == v)
                    };
                    if internal {
                        out.push(comp);
                    }
                }
            }
        }
    }
    out
}

/// Units with a step from a graph state (its enabled units).
fn enabled(g: &Graph, s: u32, units: usize) -> Vec<bool> {
    let mut v = vec![false; units];
    for e in g.out(s) {
        if e.unit != STUTTER {
            v[e.unit as usize] = true;
        }
    }
    v
}

/// What a fair accepting cycle must visit.
struct Need {
    accept: Vec<usize>,
    /// Units that must take a step on the cycle.
    take: Vec<u32>,
    /// Units for which the cycle must pass a state where they are disabled.
    disabled_at: Vec<u32>,
}

/// Looks for a fair accepting component among `alive` nodes.
fn fair_component(
    m: &Model,
    g: &Graph,
    b: &Buchi,
    p: &Product,
    alive: &[bool],
) -> Option<(Vec<u32>, Need)> {
    let units = m.units.len();
    for comp in sccs(p, alive) {
        let in_comp: Vec<bool> = {
            let mut v = vec![false; p.nodes.len()];
            for &x in &comp {
                v[x as usize] = true;
            }
            v
        };
        // Acceptance: every set meets the component.
        let accept_ok = b
            .accept
            .iter()
            .all(|set| comp.iter().any(|&x| set[p.nodes[x as usize].1 as usize]));
        if !accept_ok {
            continue;
        }
        let mut taken = vec![false; units];
        for &x in &comp {
            for &(t, ei) in &p.succ[x as usize] {
                if in_comp[t as usize] {
                    let u = g.edges[ei as usize].unit;
                    if u != STUTTER {
                        taken[u as usize] = true;
                    }
                }
            }
        }
        let mut everywhere = vec![true; units];
        let mut somewhere = vec![false; units];
        let mut states = BTreeSet::new();
        for &x in &comp {
            states.insert(p.nodes[x as usize].0);
        }
        for &s in &states {
            let en = enabled(g, s, units);
            for u in 0..units {
                everywhere[u] &= en[u];
                somewhere[u] |= en[u];
            }
        }
        let weak_bad =
            (0..units).any(|u| m.units[u].fairness == Fairness::Weak && everywhere[u] && !taken[u]);
        if weak_bad {
            continue;
        }
        let strong_bad: Vec<usize> = (0..units)
            .filter(|&u| m.units[u].fairness == Fairness::Strong && somewhere[u] && !taken[u])
            .collect();
        if strong_bad.is_empty() {
            let need = Need {
                accept: (0..b.accept.len()).collect(),
                take: (0..units as u32)
                    .filter(|&u| {
                        let f = m.units[u as usize].fairness;
                        (f == Fairness::Weak && everywhere[u as usize])
                            || (f == Fairness::Strong && somewhere[u as usize])
                    })
                    .collect(),
                disabled_at: (0..units as u32)
                    .filter(|&u| {
                        m.units[u as usize].fairness == Fairness::Weak
                            && !everywhere[u as usize]
                            && somewhere[u as usize]
                    })
                    .collect(),
            };
            return Some((comp, need));
        }
        // Drop states where a starved strongly fair unit is enabled, and look
        // again inside what remains.
        let mut sub = vec![false; p.nodes.len()];
        for &x in &comp {
            let s = p.nodes[x as usize].0;
            let en = enabled(g, s, units);
            sub[x as usize] = !strong_bad.iter().any(|&u| en[u]);
        }
        if let Some(found) = fair_component(m, g, b, p, &sub) {
            return Some(found);
        }
    }
    None
}

/// Shortest path inside `comp` from `from` to a node satisfying `goal`,
/// as (node, edge) steps (not including `from`).
fn path_within(
    p: &Product,
    in_comp: &[bool],
    from: u32,
    goal: &dyn Fn(u32, Option<u32>) -> bool,
) -> Option<Vec<(u32, u32)>> {
    let mut prev: FxHashMap<u32, (u32, u32)> = FxHashMap::default();
    let mut queue = VecDeque::new();
    queue.push_back(from);
    let mut seen = FxHashMap::default();
    seen.insert(from, ());
    while let Some(x) = queue.pop_front() {
        for &(t, ei) in &p.succ[x as usize] {
            if !in_comp[t as usize] {
                continue;
            }
            if goal(t, Some(ei)) {
                let mut path = vec![(t, ei)];
                let mut cur = x;
                while cur != from {
                    let (pp, pe) = prev[&cur];
                    path.push((cur, pe));
                    cur = pp;
                }
                path.reverse();
                return Some(path);
            }
            if seen.insert(t, ()).is_none() {
                prev.insert(t, (x, ei));
                queue.push_back(t);
            }
        }
    }
    None
}

/// Checks one temporal formula. `frame` is the number of locals its atoms use.
pub fn check_ltl(m: &Model, ex: &Exploration, f: &Formula, frame: usize) -> Verdict {
    let g = &ex.graph;
    let b = negated_automaton(f);
    if b.atoms.len() > 63 {
        return Verdict::Unknown("this formula has too many conditions (at most 63)".into());
    }
    let p = match build_product(m, g, &b, frame) {
        Ok(p) => p,
        Err(e) => {
            return Verdict::Unknown(format!("a condition could not be evaluated: {}", e.message))
        }
    };
    let alive = vec![true; p.nodes.len()];
    let Some((comp, need)) = fair_component(m, g, &b, &p, &alive) else {
        return Verdict::Holds;
    };
    let mut in_comp = vec![false; p.nodes.len()];
    for &x in &comp {
        in_comp[x as usize] = true;
    }
    // Prefix: the closest node of the component.
    let entry = *comp.iter().min().expect("non-empty component");
    let mut prefix: Vec<(u32, Option<u32>)> = Vec::new();
    let mut cur = entry;
    loop {
        let (par, ei) = p.parent[cur as usize];
        prefix.push((cur, (ei != u32::MAX).then_some(ei)));
        if par == u32::MAX {
            break;
        }
        cur = par;
    }
    prefix.reverse();
    // Cycle: visit every requirement, then come back.
    let mut cycle: Vec<(u32, u32)> = Vec::new();
    let mut at = entry;
    let units = m.units.len();
    for set in &need.accept {
        let set = &b.accept[*set];
        let visited = |n: u32| set[p.nodes[n as usize].1 as usize];
        if !cycle.is_empty() && (visited(at) || cycle.iter().any(|&(n, _)| visited(n))) {
            continue;
        }
        if let Some(path) = path_within(&p, &in_comp, at, &|t, _| {
            set[p.nodes[t as usize].1 as usize]
        }) {
            at = path.last().expect("non-empty").0;
            cycle.extend(path);
        }
    }
    for &u in &need.take {
        if cycle.iter().any(|&(_, ei)| g.edges[ei as usize].unit == u) {
            continue;
        }
        let goal = |_: u32, e: Option<u32>| e.is_some_and(|ei| g.edges[ei as usize].unit == u);
        if let Some(path) = path_within(&p, &in_comp, at, &goal) {
            at = path.last().expect("non-empty").0;
            cycle.extend(path);
        }
    }
    for &u in &need.disabled_at {
        let goal = |t: u32, _: Option<u32>| !enabled(g, p.nodes[t as usize].0, units)[u as usize];
        if !goal(at, None) {
            if let Some(path) = path_within(&p, &in_comp, at, &goal) {
                at = path.last().expect("non-empty").0;
                cycle.extend(path);
            }
        }
    }
    if at != entry || cycle.is_empty() {
        if let Some(path) = path_within(&p, &in_comp, at, &|t, _| t == entry) {
            cycle.extend(path);
        }
    }
    // Turn product nodes into a trace.
    let mut steps = Vec::new();
    let step = |node: u32, ei: Option<u32>| -> TraceStep {
        let s = p.nodes[node as usize].0;
        let (unit, events) = match ei {
            Some(ei) => {
                let e: Edge = g.edges[ei as usize];
                (
                    (e.unit != STUTTER).then_some(e.unit),
                    g.events[e.ev as usize].0.clone(),
                )
            }
            None => (None, vec![]),
        };
        TraceStep {
            unit,
            events,
            state: g.states[s as usize].clone(),
        }
    };
    for (node, ei) in &prefix {
        steps.push(step(*node, *ei));
    }
    let loop_start = steps.len() - 1;
    // The cycle ends where it began; drop the repeated last state.
    let cycle_len = cycle.len();
    for (k, (node, ei)) in cycle.into_iter().enumerate() {
        if k + 1 == cycle_len && node == entry {
            let s = step(node, Some(ei));
            // Record the closing step's action on a marker without repeating the state.
            steps.push(TraceStep {
                unit: s.unit,
                events: s.events,
                state: s.state,
            });
            break;
        }
        steps.push(step(node, Some(ei)));
    }
    Verdict::Fails(Trace {
        steps,
        loop_start: Some(loop_start),
        failure: None,
    })
}
