//! Worker-owned compact graphs. Only a bounded projection crosses the WASM boundary.
use qedo_checker::{
    debug::{Debugger, Host},
    eval::{eval, Env},
    explore::{Graph, LoadFn, STUTTER},
    ir::{Model, SlotInit},
    json, report, store,
    value::Value,
    Report, Verdict,
};
use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

enum Key {
    Field(usize),
    Actor(u32, u32),
    Rule(usize, usize),
}
impl Key {
    fn resolve(m: &Model, target: &str) -> Option<Self> {
        if let Some(name) = target.strip_prefix('@') {
            return m
                .view_groups
                .iter()
                .position(|(n, _)| n == name)
                .map(|i| Self::Rule(i, 0));
        }
        if let Some(slot) = m
            .slots
            .iter()
            .position(|s| matches!(s.init, SlotInit::Var(_, None)) && s.name == target)
        {
            return Some(Self::Field(slot));
        }
        for (ai, a) in m.actors.iter().enumerate() {
            for c in 0..a.copies {
                let name = m.actor_copy_name(ai as u32, c);
                if name == target {
                    return Some(Self::Actor(ai as u32, c));
                }
                if let Some(field) = target.strip_prefix(&name).and_then(|s| s.strip_prefix('.')) {
                    if let Some(v) = a.vars.iter().position(|v| m.syms.name(v.name) == field) {
                        return Some(Self::Field(a.slot(c, v as u32)));
                    }
                }
            }
        }
        None
    }
    fn raw(&self, m: &Model, s: &[Value]) -> Option<Value> {
        match *self {
            Self::Field(i) => Some(s[i].clone()),
            Self::Actor(a, c) => Some(Value::Actor(a, c)),
            Self::Rule(i, level) => {
                eval(&Env::new(m, s), &m.view_groups[i].1[level], &mut Vec::new()).ok()
            }
        }
    }
    fn label(&self, m: &Model, s: &[Value]) -> String {
        let Some(value) = self.raw(m, s) else {
            return "Undefined".into();
        };
        if !matches!(self, Self::Field(_)) {
            if let Value::Actor(ai, c) = value {
                let a = &m.actors[ai as usize];
                if c >= a.copies {
                    return "Undefined".into();
                }
                let mut fields = Vec::new();
                if let Some(pc) = a.pc {
                    if let Value::Int(pos) = s[a.slot(c, pc)] {
                        let name = if pos == -1 {
                            "done".into()
                        } else {
                            a.process
                                .as_ref()
                                .and_then(|p| p.label_at.get(&(pos as usize)))
                                .map_or_else(
                                    || {
                                        if pos == 0 {
                                            "start".into()
                                        } else {
                                            format!("step {pos}")
                                        }
                                    },
                                    |sym| m.syms.name(*sym).to_string(),
                                )
                        };
                        fields.push(name);
                    }
                }
                for (i, v) in a.vars.iter().enumerate() {
                    let text = m.show(&s[a.slot(c, i as u32)]);
                    fields.push(if a.vars.len() == 1 && a.pc.is_none() {
                        text
                    } else {
                        format!("{}={text}", m.syms.name(v.name))
                    });
                }
                if a.crashed
                    .is_some_and(|x| s[a.slot(c, x)] == Value::Bool(true))
                {
                    fields.push("crashed".into());
                }
                if a.alive
                    .is_some_and(|x| s[a.slot(c, x)] == Value::Bool(false))
                {
                    fields.push("inactive".into());
                }
                if fields.is_empty() {
                    return "active".into();
                }
                return fields.join(" · ");
            }
        }
        m.show(&value)
    }
    fn value(&self, m: &Model, s: &[Value]) -> Option<Value> {
        let v = self.raw(m, s)?;
        if matches!(self, Self::Field(_)) {
            return Some(v);
        }
        if let Value::Actor(ai, c) = v {
            let a = m.actors.get(ai as usize)?;
            if c >= a.copies {
                return None;
            }
            let mut fields: Vec<Value> = (0..a.vars.len())
                .map(|i| s[a.slot(c, i as u32)].clone())
                .collect();
            for slot in [a.pc, a.alive, a.crashed].into_iter().flatten() {
                fields.push(s[a.slot(c, slot)].clone())
            }
            return if fields.len() == 1 {
                fields.pop()
            } else {
                Some(Value::tuple(fields))
            };
        }
        Some(v)
    }
}

// Positions in the view can change, but graph edges and traces always use the original IDs.
struct Order {
    model: usize,
    keys: Vec<Key>,
    bounds: Vec<Vec<u32>>,
    ids: Vec<u32>,
    rank: Vec<u32>,
}

#[derive(Default)]
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub struct Explorer {
    reports: Vec<Report>,
    graphs: Vec<Option<Graph>>,
    order: Option<Order>,
    /// What `use` and `refines` may read. `None` leaves files that it names unchecked.
    files: Option<Files>,
    /// What the last check read, for the debugger.
    checked: Option<Program>,
    debugger: Option<Debugger>,
}

type Files = BTreeMap<String, Result<String, String>>;

/// A model and the files that it may read.
#[derive(Clone)]
struct Program {
    source: String,
    load: Option<LoadFn>,
}

impl Program {
    fn new(source: &str, files: Option<Files>) -> Program {
        let load = files.map(|files| -> LoadFn {
            Arc::new(move |name| {
                let file = files.get(name).cloned();
                file.unwrap_or_else(|| Err("it was not loaded".into()))
            })
        });
        Program {
            source: source.into(),
            load,
        }
    }
}

/// The debugger knows one model here, whatever its name.
impl Host for Program {
    fn open(&self, program: &str) -> Result<(String, String), String> {
        Ok((program.into(), self.source.clone()))
    }

    fn real(&self, path: &str) -> Option<PathBuf> {
        Some(path.into())
    }

    fn loader(&self, _: &str) -> Option<LoadFn> {
        self.load.clone()
    }
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
impl Explorer {
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(constructor))]
    pub fn new() -> Self {
        Self::default()
    }

    /// Gives the text of a file that the model names, for the next check.
    pub fn provide(&mut self, name: String, source: String) {
        self.files.get_or_insert_default().insert(name, Ok(source));
    }

    /// Says why a file that the model names cannot be read.
    pub fn unavailable(&mut self, name: String, why: String) {
        self.files.get_or_insert_default().insert(name, Err(why));
    }

    /// Checks a model with the files given for it. Returns the results as
    /// JSON. Ends the debugger, because its results are gone.
    pub fn check(&mut self, src: &str) -> String {
        let files = self.files.take();
        *self = Self::default();
        let program = Program::new(src, files);
        let load = program.load.as_ref();
        let parsed = qedo_core::refine::parse(src, load.map(|load| &**load as _));
        self.checked = Some(program);
        if parsed.has_errors() {
            return json::editor_errors(src, &parsed.diagnostics);
        }
        let models = match qedo_checker::compile::compile(src, &parsed.model) {
            Ok(m) => m,
            Err(e) => return json::editor_errors(src, &e),
        };
        let mut left = report::EFFORT;
        let check = |m| report::run_interactive(m, &mut left);
        (self.reports, self.graphs) = models.into_iter().map(check).unzip();
        json::editor_document(src, &self.reports)
    }

    /// Begins to debug a model. The results of the last check are used if it
    /// was of the same text. With another text, or with files given since
    /// then, those results and their graphs are dropped.
    pub fn debug(&mut self, src: &str) {
        let same = |program: &Program| self.files.is_none() && program.source == src;
        let program = match self.checked.take().filter(same) {
            Some(program) => program,
            None => {
                let files = self.files.take();
                *self = Self::default();
                Program::new(src, files)
            }
        };
        self.checked = Some(program.clone());
        self.debugger = Some(Debugger::new(Box::new(program)));
    }

    /// Passes a request of the Debug Adapter Protocol, as JSON, to the
    /// debugger. Returns its messages, as a JSON list, which is empty if no
    /// debugger runs.
    pub fn request(&mut self, request: &str) -> String {
        let Some(debugger) = &mut self.debugger else {
            return "[]".into();
        };
        let request = serde_json::from_str(request).unwrap_or_default();
        let more = debugger.receive(&request);
        if let Some(work) = debugger.work() {
            match self.reports.is_empty() {
                true => debugger.checked(work.id, Err("Check the model first.".into())),
                false => debugger.known(work.id, self.reports.clone()),
            }
        }
        let messages = serde_json::Value::from(debugger.messages()).to_string();
        if !more {
            self.debugger = None;
        }
        messages
    }

    /// Build one reusable value index, returning only the run boundaries to the worker.
    pub fn group(&mut self, model: usize, target: &str) -> Vec<u32> {
        self.order = None;
        let Some(g) = self.graph(model) else {
            return vec![];
        };
        let m = &self.reports[model].model;
        let Some(key) = Key::resolve(m, target) else {
            return vec![];
        };
        let n = g.states.len();
        let keys: Vec<Key> = match key {
            Key::Rule(i, _) => (0..m.view_groups[i].1.len())
                .map(|level| Key::Rule(i, level))
                .collect(),
            other => vec![other],
        };
        // Refine each parent separately so a child value never merges
        // across siblings. Equal values retain checker ID order.
        let mut ids: Vec<u32> = (0..n as u32).collect();
        let mut bounds = Vec::new();
        let root = vec![0, n as u32];
        for key in &keys {
            let parents: &Vec<u32> = bounds.last().unwrap_or(&root);
            let mut cuts = Vec::new();
            for pair in parents.windows(2) {
                let lo = pair[0] as usize;
                let slice = &mut ids[lo..pair[1] as usize];
                cuts.push(pair[0]);
                if slice.len() < 2 {
                    continue;
                }
                let mut sorted: Vec<_> = slice
                    .iter()
                    .map(|&id| (key.value(m, &g.state(id)), id))
                    .collect();
                sorted.sort_unstable();
                for (j, (value, id)) in sorted.iter().enumerate() {
                    if j > 0 && *value != sorted[j - 1].0 {
                        cuts.push((lo + j) as u32);
                    }
                    slice[j] = *id;
                }
            }
            cuts.push(n as u32);
            bounds.push(cuts);
        }
        let mut rank = vec![0; n];
        for (pos, id) in ids.iter().enumerate() {
            rank[*id as usize] = pos as u32;
        }
        self.order = Some(Order {
            model,
            keys,
            bounds,
            ids,
            rank,
        });
        self.level_bounds(model, 0)
    }
    pub fn level_bounds(&self, model: usize, level: usize) -> Vec<u32> {
        self.order
            .as_ref()
            .filter(|o| o.model == model)
            .and_then(|o| o.bounds.get(level))
            .cloned()
            .unwrap_or_default()
    }
    pub fn rank(&self, model: usize, id: u32) -> u32 {
        self.order
            .as_ref()
            .filter(|o| o.model == model)
            .and_then(|o| o.rank.get(id as usize))
            .copied()
            .unwrap_or(id)
    }
    pub fn group_label(&self, model: usize, pos: usize) -> Option<String> {
        self.level_label(model, pos, 0)
    }
    pub fn level_label(&self, model: usize, pos: usize, level: usize) -> Option<String> {
        let order = self.order.as_ref().filter(|o| o.model == model)?;
        let m = &self.reports[model].model;
        let state = self.graph(model)?.state(*order.ids.get(pos)?);
        Some(order.keys.get(level)?.label(m, &state))
    }
    pub fn initial(&self, model: usize) -> Option<u32> {
        self.graph(model)?.init.first().copied()
    }

    pub fn state(&self, model: usize, id: u32) -> Option<String> {
        let g = self.graph(model)?;
        if id as usize >= g.states.len() {
            return None;
        }
        Some(json::editor_state(&self.reports[model].model, &g.state(id)))
    }

    pub fn trace_ids(&self, model: usize, result: usize) -> Vec<u32> {
        let Some(g) = self.graph(model) else {
            return vec![];
        };
        let Some(r) = self.reports[model].results.get(result) else {
            return vec![];
        };
        let (Verdict::Witnessed(t) | Verdict::Fails(t)) = &r.verdict else {
            return vec![];
        };
        let mut bytes = Vec::new();
        t.steps
            .iter()
            .map(|step| {
                bytes.clear();
                let view = store::encode(&step.state, g.states.layout(), &mut bytes);
                g.states
                    .find(&bytes, view, store::hash(&bytes[..view]))
                    .unwrap_or(u32::MAX)
            })
            .collect()
    }

    /// Page of outgoing transitions, with total count followed by (target, unit) pairs.
    pub fn outgoing(&self, model: usize, id: u32, offset: usize, unit: Option<u32>) -> Vec<u32> {
        let Some(g) = self.graph(model) else {
            return vec![];
        };
        if id as usize >= g.states.len() {
            return vec![];
        }
        let mut out = vec![0];
        for e in g
            .out(id)
            .iter()
            .filter(|e| e.unit != STUTTER && unit.is_none_or(|u| e.unit == u))
        {
            if out[0] as usize >= offset && out.len() < 101 {
                out.extend([e.to, e.unit]);
            }
            out[0] += 1;
        }
        out
    }

    /// Each half-open interval contributes (size, first ID, initial count,
    /// internal transitions). Then each occupied matrix cell contributes
    /// (source interval, destination interval, common unit or MAX, count).
    pub fn project(&self, model: usize, cuts: &[u32], unit: Option<u32>, kind: &str) -> Vec<u32> {
        let Some(g) = self.graph(model) else {
            return vec![];
        };
        let n = g.states.len();
        if !(2..=17).contains(&cuts.len())
            || cuts.windows(2).any(|w| w[0] >= w[1])
            || cuts.last().copied().unwrap() as usize > n
        {
            return vec![];
        }
        let order = self.order.as_ref().filter(|o| o.model == model);
        let id_at = |i: u32| order.map_or(i, |o| o.ids[i as usize]);
        let k = cuts.len() - 1;
        let mut out = vec![0; k * 4];
        let mut cells = vec![(0, 0u32); k * k];
        let mut groups = vec![u8::MAX; n];
        let mut matched = vec![false; n];
        if let Some(unit) = unit {
            for i in 0..n as u32 {
                for e in g
                    .out(i)
                    .iter()
                    .filter(|e| e.unit == unit && e.unit != STUTTER)
                {
                    matched[i as usize] = true;
                    matched[e.to as usize] = true;
                }
            }
        }
        let mut initial = vec![false; n];
        for &i in &g.init {
            initial[i as usize] = true;
        }
        for (b, w) in cuts.windows(2).enumerate() {
            for pos in w[0]..w[1] {
                let i = id_at(pos);
                let index = i as usize;
                if unit.is_some() && !matched[index] {
                    continue;
                }
                let keep = match kind {
                    "initial" => initial[index],
                    "terminal" => {
                        g.expanded.get(index) == Some(&true)
                            && g.out(i).iter().all(|e| e.unit == STUTTER)
                    }
                    "branch" => g
                        .out(i)
                        .iter()
                        .filter(|e| e.unit != STUTTER)
                        .nth(1)
                        .is_some(),
                    _ => true,
                };
                if !keep {
                    continue;
                }
                groups[index] = b as u8;
                if out[4 * b] == 0 {
                    out[4 * b + 1] = i;
                }
                out[4 * b] += 1;
                out[4 * b + 2] += u32::from(initial[index]);
            }
        }
        for pos in cuts[0]..cuts[k] {
            let i = id_at(pos);
            let a = groups[i as usize] as usize;
            if a >= k {
                continue;
            }
            for e in g.out(i) {
                if e.unit == STUTTER || unit.is_some_and(|u| u != e.unit) {
                    continue;
                }
                let b = groups[e.to as usize] as usize;
                if b >= k {
                    continue;
                }
                if a == b && out[4 * a] > 1 {
                    out[4 * a + 3] += 1;
                    continue;
                }
                let (common, count) = &mut cells[a * k + b];
                if *count == 0 {
                    *common = e.unit;
                } else if *common != e.unit {
                    *common = u32::MAX;
                }
                *count += 1;
            }
        }
        for (i, (common, count)) in cells.into_iter().enumerate() {
            if count > 0 {
                out.extend([(i / k) as u32, (i % k) as u32, common, count]);
            }
        }
        out
    }
}
impl Explorer {
    fn graph(&self, model: usize) -> Option<&Graph> {
        self.graphs.get(model)?.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Asks the debugger something. Returns its messages.
    fn ask(session: &mut Explorer, command: &str, arguments: serde_json::Value) -> String {
        let request = serde_json::json!({"seq": 1, "command": command, "arguments": arguments});
        session.request(&request.to_string())
    }

    #[test]
    fn debugs_what_was_checked() {
        use serde_json::json;
        let src = "use \"lib/m.qed\" as M\nexpect \"low\": always M.x < 2\n";
        let module = "var x: 0..3 = 0\naction Up:\n    when x < 3\n    x += 1\n";
        let mut session = Explorer::new();
        assert_eq!(ask(&mut session, "initialize", json!({})), "[]");
        session.provide("lib/m.qed".into(), module.into());
        let document = session.check(src);
        assert!(document.contains("\"name\":\"low\""), "{document}");
        for _ in 0..2 {
            session.debug(src);
            ask(&mut session, "initialize", json!({}));
            ask(&mut session, "launch", json!({"program": "a.qed"}));
            let begun = ask(&mut session, "configurationDone", json!({}));
            assert!(begun.contains("This run breaks"), "{begun}");
            assert!(!begun.contains("states"), "no results again: {begun}");
            let end = ask(&mut session, "continue", json!({}));
            assert!(end.contains("Broken here"), "{end}");
            let value = ask(&mut session, "evaluate", json!({"expression": "M.x + 5"}));
            assert!(value.contains("\"result\":\"7\""), "{value}");
            let bye = ask(&mut session, "disconnect", json!({}));
            assert!(bye.contains("\"success\":true"), "{bye}");
            assert_eq!(ask(&mut session, "threads", json!({})), "[]");
        }
        // The graph is still there.
        assert!(session.state(0, 1).is_some());

        // Another text needs its own check, but not to choose every step.
        let launch = |session: &mut Explorer, walk: bool| {
            ask(session, "launch", json!({"program": "a.qed", "walk": walk}));
            ask(session, "configurationDone", json!({}))
        };
        session.provide("lib/m.qed".into(), module.replace("0..3", "0..9"));
        session.debug(src);
        let begun = launch(&mut session, false);
        assert!(begun.contains("Check the model first."), "{begun}");
        session.debug(src);
        let begun = launch(&mut session, true);
        assert!(begun.contains("This run is yours"), "{begun}");
        let mut session = Explorer::new();
        session.unavailable("lib/m.qed".into(), "it is too large".into());
        session.debug(src);
        let refused = ask(&mut session, "launch", json!({"program": "a.qed"}));
        assert!(refused.contains("it is too large"), "{refused}");
    }

    #[test]
    fn nested_partition_is_scoped_to_each_parent() {
        let mut session = Explorer::new();
        let src="var n: 0..99 = 0\naction Up:\n    when n < 99\n    n += 1\nview:\n    group Levels = n < 50, n < 20 or n >= 80, (n, n)\n    group Pair = (n, n)";
        let doc = session.check(src);
        assert!(doc.contains("\"states\":100"), "{doc}");
        assert_eq!(session.group(0, "@Levels"), vec![0, 50, 100]);
        assert_eq!(session.level_bounds(0, 1), vec![0, 30, 50, 80, 100]);
        assert_eq!(session.level_bounds(0, 2).len(), 101);
        assert_eq!(session.rank(0, 0), 80);
        assert_eq!(session.rank(0, 50), 0);
        let view = session.project(0, &[0, 30, 50, 100], None, "all");
        assert_eq!(view[..12].chunks(4).map(|s| s[0]).sum::<u32>(), 100);
        assert_eq!(view.chunks(4).map(|s| s[3]).sum::<u32>(), 99);
        assert_eq!(session.group(0, "@Pair").len(), 101);
        assert!(session.level_bounds(0, 1).is_empty());
    }

    #[test]
    fn refines_reads_the_files_it_is_given() {
        let simple = "model \"simple\"\nvar n: 0..2 = 0\naction Up:\n    when n < 2\n    n += 1\nexpect \"small\": always n <= 2";
        let detailed = "model \"detailed\"\nvar n: 0..2 = 0\naction Up:\n    when n < 2\n    n += STEP\nrefines \"simple.qed\"";
        let good = detailed.replace("STEP", "1");
        let mut session = Explorer::new();
        assert!(session.check(&good).contains("is not checked here"));

        session.provide("simple.qed".into(), simple.into());
        let doc = session.check(&good);
        let step = r#""name":"each step is a step of simple.qed","binding":"","verdict":"#;
        assert!(doc.contains(&format!("{step}\"holds\"")), "{doc}");
        // One check uses them. The next starts without files again.
        assert!(session.check(&good).contains("is not checked here"));

        session.provide("simple.qed".into(), simple.into());
        let doc = session.check(&detailed.replace("STEP", "2 - n"));
        assert!(doc.contains(&format!("{step}\"fails\"")), "{doc}");

        session.unavailable("simple.qed".into(), "no such file".into());
        let doc = session.check(&good);
        assert!(doc.contains("cannot read this file: no such file"), "{doc}");
        session.provide("other.qed".into(), simple.into());
        assert!(session.check(&good).contains("it was not loaded"));
    }

    #[test]
    fn semantic_groups_preserve_edges_and_ids() {
        let mut session = Explorer::new();
        let src="var n: 0..100 = 0\naction Up:\n    when n < 100\n    n += 1\nview:\n    group Small = n < 20";
        session.check(src);
        assert_eq!(session.group(0, "@Small"), vec![0, 81, 101]);
        assert_eq!(session.group_label(0, 0).as_deref(), Some("false"));
        assert_eq!(session.rank(0, 0), 81);
        assert_eq!(
            session.project(0, &[0, 81, 101], None, "all"),
            vec![81, 20, 0, 80, 20, 0, 1, 19, 1, 0, 0, 1]
        );
        assert_eq!(session.group(0, "n").len(), 102);
        assert_eq!(session.rank(0, 0), 0);
        assert!(session
            .check(&format!("{src}\n    group Small = true"))
            .contains("duplicate view group"));
    }

    #[test]
    fn compact_graph_keeps_real_ids_and_filters_edges() {
        let mut session = Explorer::new();
        let doc = session.check("var n: 0..256 = 0\naction Up:\n    when n < 256\n    n += 1\nexpect \"done\": possible n == 256");
        assert!(doc.contains("\"states\":257"));
        assert!(doc.contains("\"graph\":null"));
        assert_eq!(session.initial(0), Some(0));
        assert_eq!(session.trace_ids(0, 0).last(), Some(&256));
        assert_eq!(
            session.project(0, &[0, 128, 257], None, "all"),
            vec![128, 0, 1, 127, 129, 128, 0, 128, 0, 1, 0, 1]
        );
        assert_eq!(
            session.project(0, &[0, 257], None, "terminal"),
            vec![1, 256, 0, 0]
        );
        assert_eq!(session.project(0, &[0, 257], None, "branch"), vec![0; 4]);
        assert_eq!(session.project(0, &[0, 257], Some(9), "all"), vec![0; 4]);
        assert!(session.project(0, &[0, 258], None, "all").is_empty());
        assert_eq!(session.outgoing(0, 255, 0, None), vec![1, 256, 0]);
        assert_eq!(session.outgoing(0, 256, 0, None), vec![0]);
        assert!(session.state(0, 257).is_none());
        session.check("var x: bool = false");
        assert_eq!(session.initial(0), Some(0));
    }
}
