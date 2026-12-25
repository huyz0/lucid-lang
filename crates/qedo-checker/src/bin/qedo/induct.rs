//! `qedo induct`: proves the rules of a model for every size.

use super::summary::{self, count_steps, Helped};
use super::{loader, parse_args, read, usage};
use qedo_checker::cli::parse_duration;
use qedo_checker::suggest::{self, Question, Task};
use qedo_checker::value::Value;
use qedo_checker::witness::Starts;
use qedo_induct::{
    find, prove, Ask, Bounds, Example, Found, Limits, Named, Outcome, Run, Searched, Setting,
    Verdict, Z3,
};
use std::collections::{BTreeMap, BTreeSet};
use std::io::IsTerminal;
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant};

/// The time for a first question about helper rules, if one can take this many
/// milliseconds. Most answers that come at all come soon.
fn quick(ms: u32) -> u32 {
    (ms / 30).max(1)
}

/// How much of all the time the first proof has. A search or another proof can
/// still follow.
fn for_proof(time: Duration) -> Duration {
    time / 2
}

/// The part of the time that a search for helper rules can have. The last proof
/// needs time too.
fn for_search(left: Duration) -> Duration {
    left / 4 * 3
}

fn export(dir: &Path, first: usize, scripts: &[String]) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for (i, script) in scripts.iter().enumerate() {
        std::fs::write(dir.join(format!("{:04}.smt2", first + i)), script)?;
    }
    Ok(())
}

/// The numbers among the values that `check:` gives to constants.
fn sizes(sweep: &[(String, Value)]) -> BTreeMap<String, i64> {
    let number = |(name, value): &(String, Value)| match value {
        Value::Int(n) => Some((name.clone(), *n)),
        _ => None,
    };
    sweep.iter().filter_map(number).collect()
}

fn setting(m: &qedo_checker::ir::Model) -> Setting {
    Setting {
        constants: sizes(&m.sweep),
        int: m.settings.int_bound,
    }
}

pub(super) fn run(rest: &[String]) -> ExitCode {
    let options = [
        "--timeout-ms",
        "--max-size",
        "--smt-out",
        "--steps",
        "--time-limit",
    ];
    let Some(args) = parse_args(rest, &["--suggest"], &options) else {
        return usage();
    };
    let steps = args.value("--steps").map(str::parse::<usize>);
    let suggest = args.flag("--suggest");
    let (time, timeout) = match suggest {
        true => (summary::LONG_TIME, summary::LONG_TIMEOUT),
        false => (summary::TIME, summary::TIMEOUT),
    };
    let limit = args.value("--time-limit").map(parse_duration);
    let time = limit.unwrap_or(Some(Duration::from_secs(time)));
    // The clock ends some time after this.
    let time = time.map(|time| time.min(Duration::from_secs(4_000_000_000)));
    let (Ok(steps), Some(time)) = (steps.transpose(), time) else {
        return usage();
    };
    // The options of a search say nothing for a proof.
    let other = match steps.is_some() || suggest {
        true => "--max-size",
        false => "--time-limit",
    };
    if args.value(other).is_some() || steps.is_some() && suggest {
        return usage();
    }
    let ms = args.value("--timeout-ms").map(str::parse::<u32>);
    let ms = ms.unwrap_or(Ok(timeout));
    let size = args.value("--max-size").unwrap_or("3").parse::<i64>();
    let ([path], Ok(ms @ 1..), Ok(size @ 1..=8)) = (args.files.as_slice(), ms, size) else {
        return usage();
    };
    let src = match read(path) {
        Ok(src) => src,
        Err(code) => return code,
    };
    let begun = Instant::now();
    let err = ExitCode::from(2);
    // The checker finds mistakes in the model with better messages.
    let parsed = qedo_core::refine::parse(&src, Some(&loader(path)));
    let models = match parsed.has_errors() {
        true => Err(parsed.diagnostics.clone()),
        false => qedo_checker::compile::compile(&src, &parsed.model),
    };
    let models = match models {
        Ok(models) => models,
        Err(errors) => {
            for d in &errors {
                eprintln!("{}", d.render(&src));
            }
            return err;
        }
    };
    let named: Vec<_> = models.iter().map(|m| sizes(&m.sweep)).collect();
    let asked = summary::Asked {
        path,
        sizes: summary::sizes(&src, &parsed.model),
        timeout: ms,
        within: summary::within(&parsed.model),
        max_size: args.value("--max-size").map(|_| size),
        suggest: suggest.then_some(time.as_secs()),
        helped: suggest::helped(&models),
    };
    let mut sent = 0;
    let mut ask_for = |scripts: &[String], ms: u32, time: Duration| {
        let z3 = Z3 {
            program: "z3".into(),
            timeout: ms,
        };
        if let Some(dir) = args.value("--smt-out") {
            export(Path::new(dir), sent, scripts)?;
        }
        sent += scripts.len();
        z3.ask_within(scripts, time)
    };
    // Everything takes this much time together.
    let end = suggest.then(|| begun + time);
    let left = || {
        end.map_or(Duration::MAX, |end| {
            end.saturating_duration_since(Instant::now())
        })
    };
    let mut starts = Starts::new(&src, &parsed.model);
    if let Some(steps) = steps {
        let mut ask = |scripts: &[String], time| ask_for(scripts, ms, time);
        let bounds = Bounds {
            steps,
            sizes: models.iter().map(setting).collect(),
            time,
        };
        return search(&asked, &src, &parsed.model, &bounds, &mut ask, &mut starts);
    }
    let limits = Limits {
        size,
        // `--max-size` says where to stop. Otherwise the sizes of the check count.
        named: match args.value("--max-size") {
            Some(_) => vec![],
            None => named,
        },
        writing: Duration::from_millis(ms.into()),
        text: Limits::default().text,
        together: None,
    };
    let live = suggest && std::io::stderr().is_terminal();
    let mut say = |text: String| {
        if live {
            eprintln!("{:>4}s {text}", begun.elapsed().as_secs());
        }
    };
    let mut confirm = |rule: Named, found: &Example| starts.break_rule(rule, found);
    let stopped = |stop: Stopped| {
        eprintln!("{}", stop.text(&asked));
        err
    };
    say("asking the solver for a proof without helper rules".into());
    // Before a search, hard questions must not take the time for it.
    let (first, until) = match suggest {
        true => (ms.div_ceil(4), Some(begun + for_proof(time))),
        false => (ms, None),
    };
    let mut ask = |scripts: &[String]| {
        let left = until.map(|until| until.saturating_duration_since(Instant::now()));
        ask_for(scripts, first, left.unwrap_or(Duration::MAX))
    };
    let proved = prove(&src, &parsed.model, limits.clone(), &mut ask, &mut confirm);
    let mut report = match unpacked(proved) {
        Ok(report) => report,
        Err(stop) => return stopped(stop),
    };
    let mut helped = match suggest {
        true => Helped::NotNeeded,
        false => Helped::NotAsked,
    };
    let first = report.rules.clone();
    let own = summary::first_built_in(&report.rules);
    let open = |o: &Outcome| asked.hopes(o);
    if let Some(end) = end.filter(|_| report.rules[..own].iter().any(open)) {
        let skip = report.rules[..own]
            .iter()
            .filter(|o| matches!(o.verdict, Verdict::Skipped(_)));
        let task = Task {
            src: &src,
            parse: &|text| qedo_core::refine::parse(text, Some(&loader(path))),
            workers: std::thread::available_parallelism().map_or(1, |n| n.get()),
            seed: 1,
            skip: &skip.map(|o| o.name.clone()).collect(),
            end: Instant::now() + for_search(left()),
        };
        let mut prove = |q: Question| {
            let ms = if q.quick { quick(ms) } else { ms };
            // Only the last question is not about all rules together.
            let end = if q.together.is_some() { task.end } else { end };
            let parsed = (task.parse)(q.text);
            let limits = Limits {
                size: Limits::default().size,
                named: q.sizes.to_vec(),
                writing: Duration::from_millis(ms.into()),
                text: Limits::default().text,
                together: q.together,
            };
            let mut ask = |scripts: &[String]| {
                let left = end.saturating_duration_since(Instant::now());
                ask_for(scripts, ms, left)
            };
            unpacked(prove(
                q.text,
                &parsed.model,
                limits,
                &mut ask,
                &mut |_, _| true,
            ))
        };
        match suggest::suggest(&task, &mut prove, &mut say) {
            Ok(mut found) => {
                if let Some(better) = &found.report {
                    improve(&mut report.rules, &better.rules, false);
                }
                // Its last question can take all that is left.
                if left().is_zero() {
                    found.late = true;
                }
                helped = Helped::Searched(found);
            }
            Err(stop) => return stopped(stop),
        }
    }
    // Helper rules can also make a question harder, and what breaks a start is only
    // confirmed here.
    let again = match suggest {
        true => can_be_better(&first, &report.rules, left()),
        false => false,
    };
    if again {
        say("asking the solver again, with more time for each question".into());
        let mut ask = |scripts: &[String]| ask_for(scripts, ms, left());
        match unpacked(prove(&src, &parsed.model, limits, &mut ask, &mut confirm)) {
            Ok(better) => improve(&mut report.rules, &better.rules, true),
            Err(stop) => return stopped(stop),
        }
    }
    match report.swept.as_slice() {
        [] => println!("{path}, for this size"),
        swept => println!("{path}, for every {}", swept.join(" and ")),
    }
    let failing = summary::failing(&report.rules[..own], &helped);
    let mut broken = !failing.is_empty();
    for (i, rule) in report.rules.iter().enumerate() {
        let name = &rule.name;
        let more = |example: &Example| example.to_string().replace('\n', "\n    ");
        match &rule.verdict {
            Verdict::Proved => println!("PROVED {name}"),
            Verdict::Broken(state) => {
                broken = true;
                println!("BROKEN {name}: not true at the start\n    {}", more(state));
            }
            _ if failing.contains(&i) => {
                println!("BROKEN {name}: not true in a state that a run gets to");
            }
            Verdict::NotInductive(step) => {
                println!("NOT PROVED {name}\n    {}", more(step));
            }
            Verdict::Unknown(why) => println!("UNKNOWN {name}: {why}"),
            Verdict::Skipped(why) => println!("not covered: {name}: {why}"),
        }
    }
    if let Helped::Searched(found) = &helped {
        if !found.rules.is_empty() {
            println!("\nHelper rules, each of them proved:");
        }
        for (name, rule) in &found.rules {
            println!("expect \"{name}\": {rule}");
        }
    }
    let constant = summary::constant(&parsed.model);
    let (rules, swept) = (&report.rules, &report.swept);
    print!(
        "{}",
        summary::proof(&asked, rules, swept, constant, &helped)
    );
    if report.proved() {
        ExitCode::SUCCESS
    } else if broken {
        ExitCode::FAILURE
    } else {
        err
    }
}

/// Why the prover has no report.
enum Stopped {
    /// It cannot read the model, for a reason at a line.
    Unsupported(String, usize),
    Failed(std::io::Error),
}

impl Stopped {
    fn text(&self, asked: &summary::Asked) -> String {
        match self {
            Stopped::Unsupported(why, line) => {
                let nothing = summary::nothing(asked);
                format!("UNSUPPORTED {}:{line}: {why}\n{nothing}", asked.path)
            }
            Stopped::Failed(e) => summary::failed(e),
        }
    }
}

fn unpacked<T>(found: std::io::Result<Result<T, (String, usize)>>) -> Result<T, Stopped> {
    match found {
        Ok(Ok(found)) => Ok(found),
        Ok(Err((why, line))) => Err(Stopped::Unsupported(why, line)),
        Err(e) => Err(Stopped::Failed(e)),
    }
}

/// Whether the usual proof with all its time can say more than a short first one
/// and a search did.
fn can_be_better(first: &[Outcome], now: &[Outcome], left: Duration) -> bool {
    let unknown = |o: &Outcome| matches!(o.verdict, Verdict::Unknown(_));
    let unproved = |o: &Outcome| unknown(o) || matches!(o.verdict, Verdict::NotInductive(_));
    first.iter().any(unknown) && now.iter().any(unproved) && !left.is_zero()
}

/// Takes what a later proof says where that is more. It can also have results of
/// helper rules, at any place: the rules from other files come after them.
/// `confirmed` is whether the checker was asked about each start that breaks a
/// rule.
fn improve(rules: &mut [Outcome], later: &[Outcome], confirmed: bool) {
    let names: BTreeSet<&str> = rules.iter().map(|o| o.name.as_str()).collect();
    let later = later.iter().filter(|o| names.contains(o.name.as_str()));
    let later: Vec<Outcome> = later.cloned().collect();
    // Two rules can have the same name, so the order counts too.
    let same = rules
        .iter()
        .map(|o| &o.name)
        .eq(later.iter().map(|o| &o.name));
    if !same {
        return;
    }
    for (rule, later) in rules.iter_mut().zip(later) {
        let more = match (&rule.verdict, &later.verdict) {
            (Verdict::NotInductive(_), Verdict::Proved) => true,
            // The state that a search shows also follows the helper rules.
            (Verdict::NotInductive(_), Verdict::NotInductive(_)) => !confirmed,
            (Verdict::Unknown(_), Verdict::Proved | Verdict::NotInductive(_)) => true,
            (Verdict::Unknown(_), Verdict::Broken(_)) => confirmed,
            _ => false,
        };
        if more {
            *rule = later;
        }
    }
}

/// Looks for short runs that break a rule.
fn search(
    asked: &summary::Asked,
    src: &str,
    ast: &qedo_core::ast::Model,
    bounds: &Bounds,
    ask: Ask,
    starts: &mut Starts,
) -> ExitCode {
    let path = asked.path;
    let err = ExitCode::from(2);
    // The runs as the checker makes them.
    let mut runs = vec![];
    let mut confirm = |rule: Named, run: &Run| {
        let found = starts.run(rule, run);
        let real = found.is_some();
        runs.extend(found.map(|shown| ((rule.name.to_owned(), rule.span), shown)));
        real
    };
    let rules = match unpacked(find(src, ast, bounds, ask, &mut confirm)) {
        Ok(rules) => rules,
        Err(stop) => {
            eprintln!("{}", stop.text(asked));
            return err;
        }
    };
    println!("{path}, runs of at most {}", count_steps(bounds.steps));
    let (mut broken, mut held, mut unknown) = (false, false, false);
    for Searched { name, span, found } in &rules {
        match found {
            Found::Broken { run, doubt } => {
                broken = true;
                let shown = runs.iter().find(|((of, at), _)| (of, at) == (name, span));
                let Some((_, (steps, text))) = shown else {
                    continue;
                };
                println!("BROKEN {name}: not true after {}", count_steps(*steps));
                if !run.sizes.is_empty() {
                    let sizes = run.sizes.iter().map(|(name, n)| format!("{name} = {n}"));
                    println!("    with {}", sizes.collect::<Vec<_>>().join(", "));
                }
                print!("{text}");
                if let Some((_, why)) = doubt.as_ref().filter(|(n, _)| n < steps) {
                    println!("    A shorter run may break it too: {why}");
                }
            }
            Found::Nothing => {
                held = true;
                println!("HOLDS for {}: {name}", count_steps(bounds.steps));
            }
            Found::Unknown { steps, why } => {
                unknown = true;
                let known =
                    steps.map(|n| format!("; no run of at most {} breaks it", count_steps(n)));
                println!("UNKNOWN {name}: {why}{}", known.unwrap_or_default());
            }
            Found::Skipped(why) => println!("not covered: {name}: {why}"),
        }
    }
    print!(
        "{}",
        summary::search(asked, &rules, bounds.steps, bounds.time.as_secs())
    );
    match (broken, unknown, held) {
        (true, ..) => ExitCode::FAILURE,
        (_, false, true) => ExitCode::from(3),
        _ => err,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_of_the_time() {
        assert_eq!([1, 29, 30, 20_000].map(quick), [1, 1, 1, 666]);
        let parts = [0, 8, 600].map(|s| for_search(Duration::from_secs(s)).as_secs());
        assert_eq!(parts, [0, 6, 450]);
        assert_eq!(for_proof(Duration::from_secs(600)).as_secs(), 300);
    }

    fn example() -> Example {
        Example {
            sizes: BTreeMap::new(),
            before: vec![],
            step: None,
            error: None,
        }
    }

    #[test]
    fn which_state_is_shown() {
        let rule = |n: i64| {
            let mut found = example();
            found.sizes.insert("N".into(), n);
            vec![Outcome {
                name: "a".into(),
                verdict: Verdict::NotInductive(found),
            }]
        };
        for (confirmed, want) in [(false, 2), (true, 1)] {
            let mut rules = rule(1);
            improve(&mut rules, &rule(2), confirmed);
            assert_eq!(rules[0].verdict, rule(want)[0].verdict);
        }
    }

    #[test]
    fn when_to_ask_again() {
        let rules = |all: &[Verdict]| -> Vec<Outcome> {
            let all = all.iter().map(|verdict| Outcome {
                name: "a".into(),
                verdict: verdict.clone(),
            });
            all.collect()
        };
        let yes = || Verdict::Proved;
        let no = || Verdict::NotInductive(example());
        let unknown = || Verdict::Unknown("no time".into());
        let better = |first: [Verdict; 2], now: [Verdict; 2], left: u64| {
            can_be_better(&rules(&first), &rules(&now), Duration::from_secs(left))
        };
        assert!(better([yes(), unknown()], [yes(), unknown()], 1));
        assert!(better([no(), unknown()], [no(), yes()], 1));
        assert!(!better([no(), unknown()], [yes(), yes()], 1));
        assert!(!better([yes(), no()], [yes(), no()], 1));
        assert!(!better([yes(), unknown()], [yes(), unknown()], 0));
    }

    #[test]
    fn results_of_a_later_proof() {
        let state = example;
        let no = || Verdict::NotInductive(state());
        let unknown = || Verdict::Unknown("no time".into());
        let list = |all: Vec<(&str, Verdict)>| -> Vec<Outcome> {
            let all = all.into_iter().map(|(name, verdict)| Outcome {
                name: name.into(),
                verdict,
            });
            all.collect()
        };
        let improved = |later: Vec<Outcome>, confirmed: bool| {
            let mut rules = list(vec![
                ("a", no()),
                ("b", unknown()),
                ("b", unknown()),
                ("of a file", no()),
                ("built in", Verdict::Proved),
            ]);
            improve(&mut rules, &later, confirmed);
            let kinds = rules.iter().map(|o| match o.verdict {
                Verdict::Proved => "yes",
                Verdict::Broken(_) => "broken",
                Verdict::NotInductive(_) => "no",
                _ => "?",
            });
            assert_eq!(rules[3].name, "of a file");
            kinds.collect::<Vec<_>>().join(" ")
        };
        // The helper rules are in the middle.
        let later = || {
            list(vec![
                ("a", Verdict::Proved),
                ("b", no()),
                ("b", Verdict::Broken(state())),
                ("helper 1", Verdict::Proved),
                ("helper 2", Verdict::Proved),
                ("of a file", unknown()),
                ("built in", unknown()),
            ])
        };
        assert_eq!(improved(later(), false), "yes no ? no yes");
        assert_eq!(improved(later(), true), "yes no broken no yes");
        // Nothing is taken if the rules are not the same.
        let mut other = later();
        other.swap(2, 5);
        assert_eq!(improved(other, true), "no ? ? no yes");
        assert_eq!(improved(later()[..4].to_vec(), true), "no ? ? no yes");
    }
}
