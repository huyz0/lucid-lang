//! `qedo induct`: proves the rules of a model for every size.

use super::summary::{self, count_steps};
use super::{loader, parse_args, read, usage};
use qedo_checker::cli::parse_duration;
use qedo_checker::value::Value;
use qedo_checker::witness::Starts;
use qedo_core::ast::{ExprKind, ItemKind};
use qedo_induct::{
    find, prove, Ask, Bounds, Example, Found, Limits, Named, Run, Searched, Setting, Verdict, Z3,
};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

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
    let Some(args) = parse_args(rest, &[], &options) else {
        return usage();
    };
    let steps = args.value("--steps").map(str::parse::<usize>);
    let time = parse_duration(args.value("--time-limit").unwrap_or("60s"));
    let (Ok(steps), Some(time)) = (steps.transpose(), time) else {
        return usage();
    };
    // The options of one kind of search say nothing for the other.
    let other = if steps.is_some() {
        "--max-size"
    } else {
        "--time-limit"
    };
    if args.value(other).is_some() {
        return usage();
    }
    let ms = args.value("--timeout-ms").unwrap_or("10000").parse::<u32>();
    let size = args.value("--max-size").unwrap_or("3").parse::<i64>();
    let ([path], Ok(ms @ 1..), Ok(size @ 1..=summary::LARGEST)) = (args.files.as_slice(), ms, size)
    else {
        return usage();
    };
    let src = match read(path) {
        Ok(src) => src,
        Err(code) => return code,
    };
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
    let z3 = Z3 {
        program: "z3".into(),
        timeout: ms,
    };
    let asked = summary::Asked {
        path,
        sizes: summary::sizes(&src, &parsed.model),
        timeout: ms,
    };
    let mut sent = 0;
    let mut ask = |scripts: &[String], time: Duration| {
        if let Some(dir) = args.value("--smt-out") {
            export(Path::new(dir), sent, scripts)?;
        }
        sent += scripts.len();
        z3.ask_within(scripts, time)
    };
    let mut starts = Starts::new(&src, &parsed.model);
    if let Some(steps) = steps {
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
    let mut ask = |scripts: &[String]| ask(scripts, Duration::MAX);
    let mut confirm = |rule: Named, found: &Example| starts.break_rule(rule, found);
    let report = match prove(&src, &parsed.model, limits, &mut ask, &mut confirm) {
        Ok(Ok(report)) => report,
        Ok(Err((why, line))) => {
            eprintln!(
                "UNSUPPORTED {path}:{line}: {why}\n{}",
                summary::nothing(&asked)
            );
            return err;
        }
        Err(e) => {
            eprintln!("{}", summary::failed(&e));
            return err;
        }
    };
    match report.swept.as_slice() {
        [] => println!("{path}, for this size"),
        swept => println!("{path}, for every {}", swept.join(" and ")),
    }
    let mut broken = false;
    for rule in &report.rules {
        let name = &rule.name;
        let more = |example: &Example| example.to_string().replace('\n', "\n    ");
        match &rule.verdict {
            Verdict::Proved => println!("PROVED {name}"),
            Verdict::Broken(state) => {
                broken = true;
                println!("BROKEN {name}: not true at the start\n    {}", more(state));
            }
            Verdict::NotInductive(step) => {
                println!("NOT PROVED {name}\n    {}", more(step));
            }
            Verdict::Unknown(why) => println!("UNKNOWN {name}: {why}"),
            Verdict::Skipped(why) => println!("not covered: {name}: {why}"),
        }
    }
    let constant = parsed.model.items.iter().find_map(|item| match &item.kind {
        ItemKind::Const { name, value } if matches!(value.kind, ExprKind::Int(_)) => {
            Some(name.name.as_str())
        }
        _ => None,
    });
    let (rules, swept) = (&report.rules, &report.swept);
    print!("{}", summary::proof(&asked, rules, swept, size, constant));
    if report.proved() {
        ExitCode::SUCCESS
    } else if broken {
        ExitCode::FAILURE
    } else {
        err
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
    let rules = match find(src, ast, bounds, ask, &mut confirm) {
        Ok(Ok(rules)) => rules,
        Ok(Err((why, line))) => {
            eprintln!(
                "UNSUPPORTED {path}:{line}: {why}\n{}",
                summary::nothing(asked)
            );
            return err;
        }
        Err(e) => {
            eprintln!("{}", summary::failed(&e));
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
        summary::search(asked, &rules, bounds.steps, bounds.time)
    );
    match (broken, unknown, held) {
        (true, ..) => ExitCode::FAILURE,
        (_, false, true) => ExitCode::from(3),
        _ => err,
    }
}
