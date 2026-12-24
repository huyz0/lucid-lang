//! Random models: what the prover says against what the checker finds.
//!
//! `QEDO_RANDOM_MODELS=2000 cargo test --test random` tries more of them, and
//! `QEDO_RANDOM_SEED=17` starts at another one.
#![cfg(unix)]

use qedo_checker::explore::{Options, Rng};
use qedo_checker::witness::Starts;
use qedo_checker::Verdict as Checked;
use qedo_induct::{find, prove, Bounds, Example, Found, Limits, Named, Run, Setting, Verdict, Z3};
use std::collections::BTreeMap;
use std::time::Duration;

/// Writes a model from random parts. Many of the rules are wrong, and some
/// expressions have a runtime error for some values.
struct Writer {
    rng: Rng,
    /// The names that `some`, `all`, `count`, `sum` and `for` give to numbers.
    bound: Vec<String>,
    /// How to write a copy of the actor.
    copies: [&'static str; 2],
    /// Whether the actor is the only one of its kind.
    single: bool,
    process: bool,
    /// Only rules can look at the messages in a channel.
    rules: bool,
}

/// The types and the constant of every model.
const HEAD: &str = "type Color = red | green
type Msg = Hi(n: 0..2, who: Color) | Bye
type Pair = {a: 0..1, b: bool}
const N = 2
";

impl Writer {
    fn new(seed: u64) -> Writer {
        Writer {
            rng: Rng::new(seed),
            bound: vec![],
            copies: ["P[1]", "P[N]"],
            single: false,
            process: false,
            rules: false,
        }
    }

    fn one_in(&mut self, n: usize) -> bool {
        self.rng.below(n) == 0
    }

    fn pick<'t>(&mut self, all: &[&'t str]) -> &'t str {
        all[self.rng.below(all.len())]
    }

    fn color(&mut self) -> &'static str {
        self.pick(&["red", "green"])
    }

    fn copy(&mut self) -> &'static str {
        self.copies[self.rng.below(2)]
    }

    /// Some numbers to go through, a few of them more than once.
    fn numbers(&mut self) -> &'static str {
        self.pick(&["0..2", "1..N", "s", "{2, 1, 1}", "{1, x}", "l", "[1, 0, 1]"])
    }

    /// An expression about each of some numbers.
    fn each(&mut self, head: &str, depth: usize) -> String {
        let name = format!("i{}", self.bound.len());
        let of = self.numbers();
        self.bound.push(name.clone());
        let body = match head {
            "sum" => self.number(depth - 1),
            _ => self.condition(depth - 1),
        };
        self.bound.pop();
        format!("({head} {name} in {of}: {body})")
    }

    fn number(&mut self, depth: usize) -> String {
        if depth == 0 || self.one_in(3) {
            if !self.bound.is_empty() && self.one_in(2) {
                return self.bound[self.rng.below(self.bound.len())].clone();
            }
            let copy = self.copy();
            return match self.rng.below(8) {
                0 => format!("{copy}.n"),
                1 => format!("f[{}]", self.color()),
                2 => "t[0]".into(),
                3 => "len(l)".into(),
                4 if self.rules => "len(net)".into(),
                5 => "x".into(),
                6 if self.rules => format!("was {}", self.pick(&["x", "t[0]"])),
                n => (n % 4).to_string(),
            };
        }
        let depth = depth - 1;
        match self.rng.below(9) {
            0 => self.each("sum", depth + 1),
            1 => self.each("count", depth + 1),
            2 => format!("l[{}]", self.number(depth)),
            3 => format!("({} / {})", self.number(depth), self.number(depth)),
            4 => format!("min({}, {})", self.number(depth), self.number(depth)),
            5 => format!(
                "({} if {} else {})",
                self.number(depth),
                self.condition(depth),
                self.number(depth)
            ),
            6 => format!("({} - {})", self.number(depth), self.number(depth)),
            _ => format!("({} + {})", self.number(depth), self.number(depth)),
        }
    }

    fn condition(&mut self, depth: usize) -> String {
        if depth == 0 || self.one_in(4) {
            let (color, copy) = (self.color(), self.copy());
            return match self.rng.below(11) {
                0 => format!("c == {color}"),
                1 => "c == none".into(),
                2 => format!("p == {copy}"),
                3 => format!("t == (1, {color})"),
                4 if self.rules => "Bye in net".into(),
                5 if self.rules => format!("Hi(n: 1, who: {color}) in net"),
                6 => format!("{copy}.w == none"),
                7 => format!("{copy}.w expired"),
                8 if self.process => format!("{copy} is at busy"),
                9 => format!("{} in s", self.number(0)),
                _ => format!("{} < {}", self.number(0), self.number(0)),
            };
        }
        let depth = depth - 1;
        match self.rng.below(10) {
            9 => {
                let (head, sign) = (self.pick(&["some", "all"]), self.pick(&["==", "<"]));
                format!("({head} e in k: e.b or e.a {sign} {})", self.number(depth))
            }
            0 => self.each("some", depth + 1),
            1 => self.each("all", depth + 1),
            2 => format!("(not {})", self.condition(depth)),
            3 => format!("({} and {})", self.condition(depth), self.condition(depth)),
            4 => format!("({} or {})", self.condition(depth), self.condition(depth)),
            5 => format!(
                "({} implies {})",
                self.condition(depth),
                self.condition(depth)
            ),
            6 if !self.single => {
                let (head, n) = (self.pick(&["some", "all"]), self.number(depth));
                format!("({head} q in P: q.n < {n})")
            }
            n => {
                let sign = ["==", "<=", "!="][n % 3];
                format!("({} {sign} {})", self.number(depth), self.number(depth))
            }
        }
    }

    /// A number of a range from 0, but for a few mistakes.
    fn fitting(&mut self, most: usize) -> String {
        let n = self.number(1);
        match self.one_in(12) {
            true => n,
            false => format!("({n} if {n} in 0..{most} else 0)"),
        }
    }

    /// Statements at some depth, in the code of the actor if `own`.
    fn statements(&mut self, indent: usize, own: bool, out: &mut String) {
        let pad = "    ".repeat(indent);
        for _ in 0..1 + self.rng.below(2) {
            let color = self.color();
            let line = match self.rng.below(if own { 13 } else { 10 }) {
                0 => format!("c = {}", self.pick(&["red", "green", "none"])),
                1 => format!("s = with(s, {})", self.fitting(2)),
                2 => format!("f[{color}] = {}", self.fitting(2)),
                3 => format!("l = [{}]", self.fitting(2)),
                4 => format!("p = {}", if own { "me" } else { "none" }),
                5 => format!("send Hi(n: {}, who: {color}) on net", self.fitting(2)),
                6 => self.pick(&["send Bye on net", "k = {}"]).into(),
                7 if indent < 3 => {
                    let (name, of) = (format!("i{}", self.bound.len()), self.numbers());
                    out.push_str(&format!("{pad}for {name} in {of}:\n"));
                    self.bound.push(name);
                    self.statements(indent + 1, own, out);
                    self.bound.pop();
                    continue;
                }
                8 if indent < 3 => {
                    out.push_str(&format!("{pad}if {}:\n", self.condition(1)));
                    self.statements(indent + 1, own, out);
                    continue;
                }
                10 => format!("n = {}", self.fitting(2)),
                11 => format!("start w for {}", self.pick(&["1", "2", "n"])),
                12 => "w = none".into(),
                _ => format!("x = {}", self.fitting(3)),
            };
            out.push_str(&format!("{pad}{line}\n"));
        }
    }

    fn guard(&mut self, indent: usize, out: &mut String) {
        if !self.one_in(3) {
            let pad = "    ".repeat(indent);
            out.push_str(&format!("{pad}when {}\n", self.condition(1)));
        }
    }

    fn model(&mut self) -> String {
        let mut out = HEAD.to_owned();
        // Few of them are free, because each doubles the initial states.
        for (name, ty, first) in [
            ("x", "0..3", "1"),
            ("c", "Color or none", "red"),
            ("s", "set of 0..2", "{0, 2}"),
            ("f", "map Color to 0..2", "{red: 0, green: 2}"),
            ("l", "list of 0..2 max 2", "[2]"),
            ("k", "set of Pair", "{Pair {a: 1, b: true}}"),
            ("t", "(0..1, Color)", "(1, green)"),
        ] {
            let first = if self.one_in(3) { "any" } else { first };
            out.push_str(&format!("var {name}: {ty} = {first}\n"));
        }
        let per = self.pick(&["count N", "count 2", "in {red, green}", ""]);
        self.copies = match per {
            "in {red, green}" => ["P[red]", "P[green]"],
            "" => ["P", "P"],
            _ => ["P[1]", "P[N]"],
        };
        self.single = per.is_empty();
        let crash = self.pick(&["", "", " (may crash)", " (may crash, restart resetting n)"]);
        let first = self.pick(&["0", "1", "any"]);
        let options = self.pick(&[
            "",
            " (lossy)",
            " (duplicate)",
            " (reorder)",
            " (drop when full)",
        ]);
        let holder = self.pick(&["none", "any"]);
        out.push_str(&format!(
            "var p: P or none = {holder}\nchannel net: Msg max 2{options}\n\
             actor P {per}{crash}:\n    var n: 0..2 = {first}\n    timer w: 0..2\n"
        ));
        self.process = self.one_in(2);
        if self.process {
            out.push_str("    process:\n");
            let depth = 2 + self.rng.below(2);
            if depth == 3 {
                out.push_str("        loop:\n");
            }
            self.guard(depth, &mut out);
            self.statements(depth, true, &mut out);
            out.push_str(&format!("{}then busy\n", "    ".repeat(depth)));
            self.statements(depth, true, &mut out);
        }
        if self.one_in(2) {
            out.push_str("    on Hi(n: got) from net:\n");
            self.bound.push("got".into());
            self.statements(2, true, &mut out);
            self.bound.pop();
        }
        for (indent, name) in [(1, "Own"), (0, "Do"), (0, "Other")] {
            if !self.one_in(4) {
                out.push_str(&format!("{}action {name}:\n", "    ".repeat(indent)));
                self.guard(indent + 1, &mut out);
                self.statements(indent + 1, indent == 1, &mut out);
            }
        }
        if self.one_in(3) {
            out.push_str(&format!("assume {}\n", self.condition(2)));
        }
        self.rules = true;
        for k in 0..3 {
            let rule = match self.rng.below(8) {
                0 => format!("conserved {}", self.number(2)),
                1 if !self.single => {
                    let rule = self.condition(2);
                    format!("for each q in P: always (q.n > 0 or {rule})")
                }
                n => format!(
                    "{}{}",
                    ["", "never ", "always "][n.min(4) / 2],
                    self.condition(3)
                ),
            };
            out.push_str(&format!("expect \"r{k}\": {rule}\n"));
        }
        out.push_str("check:\n    N in 1..2\n    max states 20000\n");
        if self.one_in(2) {
            out.push_str("    deadlock off\n");
        }
        out
    }
}

/// The sizes at which each rule fails, with the lengths of the runs.
type Fails = BTreeMap<String, BTreeMap<i64, usize>>;

/// What the checker finds in all sizes: for each rule that fails, the sizes
/// with the lengths of the runs that show it. Then whether it has seen all
/// states. Nothing for a model with an error in itself.
fn checked(src: &str) -> Option<(Fails, bool)> {
    let reports = qedo_checker::check_with(src, &Options::default()).ok()?;
    let mut fails: Fails = BTreeMap::new();
    for (n, report) in (1..).zip(&reports) {
        if report.error.is_some() {
            return None;
        }
        for result in &report.results {
            if let Checked::Fails(trace) = &result.verdict {
                let sizes = fails.entry(result.name.clone()).or_default();
                sizes.insert(n, trace.steps.len() - 1);
            }
        }
    }
    let all = reports.iter().all(|report| !report.limits.any());
    Some((fails, all))
}

#[derive(Debug, Default)]
struct Seen {
    models: usize,
    proved: usize,
    broken: usize,
    /// Rules that are broken at the start, without an example for it.
    missed: usize,
}

fn compare(src: &str, seen: &mut Seen) {
    let parsed = qedo_core::parse(src);
    assert!(!parsed.has_errors(), "{:?}\n{src}", parsed.diagnostics);
    let Some((fails, _)) = checked(src) else {
        return;
    };
    let z3 = Z3 {
        program: "z3".into(),
        timeout: 2000,
    };
    let limits = Limits {
        size: 2,
        ..Limits::default()
    };
    let mut ask = |scripts: &[String]| z3.ask(scripts);
    let mut starts = Starts::new(src, &parsed.model);
    let mut confirm = |rule: Named, found: &Example| starts.break_rule(rule, found);
    let Ok(report) = prove(src, &parsed.model, limits, &mut ask, &mut confirm).unwrap() else {
        return;
    };
    seen.models += 1;
    let none = BTreeMap::new();
    for rule in &report.rules {
        let name = match rule.name.as_str() {
            "no step fails" => "no runtime errors",
            "a step is always possible" => "no deadlock",
            name => name,
        };
        let fails = fails.get(name).unwrap_or(&none);
        // The start does not count for `conserved`.
        let about_start = src.contains(&format!("\"{name}\""))
            && !src.contains(&format!("\"{name}\": conserved"));
        let at_start = about_start && fails.values().any(|steps| *steps == 0);
        match &rule.verdict {
            Verdict::Proved => {
                assert!(fails.is_empty(), "{name} is not true: {fails:?}\n{src}");
                seen.proved += 1;
            }
            Verdict::Broken(example) => {
                let n = example.sizes["N"];
                let found = n == 0 || fails.get(&n) == Some(&0);
                assert!(found, "{name} is true at the start:\n{example}\n{src}");
                seen.broken += 1;
            }
            Verdict::Skipped(_) => {}
            _ => seen.missed += usize::from(at_start),
        }
    }
}

#[derive(Debug, Default)]
struct Searched {
    models: usize,
    broken: usize,
    holds: usize,
    unknown: usize,
}

/// The search for runs against the checker, which visits the states in the
/// order of their distance from the start.
fn compare_runs(src: &str, seen: &mut Searched) {
    let parsed = qedo_core::parse(src);
    let Some((fails, all)) = checked(src) else {
        return;
    };
    let z3 = Z3 {
        program: "z3".into(),
        timeout: 2000,
    };
    let size = |n| Setting {
        constants: [("N".into(), n)].into(),
        int: (-8, 8),
    };
    let bounds = Bounds {
        steps: 3,
        sizes: vec![size(1), size(2)],
        time: Duration::from_secs(20),
    };
    let mut ask = |scripts: &[String], _| z3.ask(scripts);
    let mut starts = Starts::new(src, &parsed.model);
    let mut lens = BTreeMap::new();
    let mut confirm = |rule: Named, run: &Run| {
        let found = starts.run(rule, run);
        lens.extend(
            found
                .iter()
                .map(|(steps, _)| (rule.name.to_owned(), *steps)),
        );
        found.is_some()
    };
    let Ok(rules) = find(src, &parsed.model, &bounds, &mut ask, &mut confirm).unwrap() else {
        return;
    };
    seen.models += 1;
    for rule in rules {
        let name = &rule.name;
        let shortest = fails.get(name).and_then(|sizes| sizes.values().min());
        match rule.found {
            Found::Broken { run, doubt } => {
                let steps = lens[name];
                let known = doubt.is_none_or(|(n, _)| n >= steps);
                let missed = !all && shortest.is_none_or(|n| *n > steps);
                let longer = !known && shortest.is_some_and(|n| *n < steps);
                assert!(
                    missed || longer || shortest == Some(&steps),
                    "{name}\n{run:?}\n{src}"
                );
                seen.broken += 1;
            }
            Found::Nothing => {
                let longer = shortest.is_none_or(|steps| *steps > bounds.steps);
                assert!(longer, "{name} breaks after {shortest:?}\n{src}");
                seen.holds += 1;
            }
            Found::Unknown { steps, why } => {
                let longer = shortest.is_none_or(|n| steps.is_none_or(|steps| *n > steps));
                assert!(longer, "{name} breaks after {shortest:?}: {why}\n{src}");
                seen.unknown += 1;
            }
            Found::Skipped(_) => {}
        }
    }
}

fn setting(name: &str, default: u64) -> u64 {
    let text = std::env::var(name).ok();
    text.map_or(default, |text| text.parse().expect("a number"))
}

#[test]
fn the_checker_agrees_with_the_prover() {
    // Too slow for each mutant. The check job runs it.
    if std::env::var_os("QEDO_TEST_SOLVER").is_some() {
        return;
    }
    let first = setting("QEDO_RANDOM_SEED", 1);
    let models = setting("QEDO_RANDOM_MODELS", 40);
    let mut seen = Seen::default();
    for seed in first..first + models {
        compare(&Writer::new(seed).model(), &mut seen);
    }
    println!("{seen:?}");
    assert!(seen.missed * 10 <= seen.broken, "{seen:?}");
    // The two agree about nothing if no model gets this far.
    let enough = |n: usize| n * 2 >= seen.models;
    assert!(models < 40 || seen.models as u64 * 2 >= models, "{seen:?}");
    assert!(
        models < 40 || enough(seen.proved) && enough(seen.broken),
        "{seen:?}"
    );
}

#[test]
fn the_checker_agrees_with_the_search_for_runs() {
    if std::env::var_os("QEDO_TEST_SOLVER").is_some() {
        return;
    }
    let first = setting("QEDO_RANDOM_SEED", 1);
    let models = setting("QEDO_RANDOM_MODELS", 40);
    let mut seen = Searched::default();
    for seed in first..first + models {
        compare_runs(&Writer::new(seed).model(), &mut seen);
    }
    println!("{seen:?}");
    assert!(seen.unknown * 10 <= seen.broken + seen.holds, "{seen:?}");
    let enough = |n: usize| n * 2 >= seen.models;
    assert!(models < 40 || seen.models as u64 * 2 >= models, "{seen:?}");
    assert!(
        models < 40 || enough(seen.holds) && enough(seen.broken),
        "{seen:?}"
    );
}
