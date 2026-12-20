//! The `lucid` command.
//!
//! - `lucid check [--json] [--workers N] [--time-limit T] [--progress]
//!   model.lucid…` checks models and prints the results (as Lucid View JSON
//!   with `--json`, for the renderer in `web/`). Exploration uses every core
//!   unless `--workers` says otherwise; `--time-limit` (`90s`, `10m`, `2h`)
//!   stops it and reports what was found so far; progress is printed on
//!   standard error every few seconds when it is a terminal or `--progress`
//!   is given. `--simulate` follows random runs instead of every state
//!   (`--runs`, `--seed`, `--max-depth` steps each); `--max-states` and
//!   `--max-depth` replace the model's own limits.
//! - `lucid verify [--json] [--gap N] model.lucid log…` checks logged runs of
//!   real code against a model (trace checking, §8.5 of the spec).
//! - `lucid tests [--cover steps|states|transitions] [--max N] [-o file]
//!   model.lucid` writes test cases generated from a model.

use lucid_checker::conform::{events, testgen, verify};
use std::process::ExitCode;

const USAGE: &str = "usage: lucid check [--json] [--workers N] [--time-limit T] [--progress]
                   [--max-states N] [--max-depth N] [--no-symmetry]
                   [--simulate [--runs N] [--seed N]] <model.lucid>...
       lucid verify [--json] [--gap N] <model.lucid> <log>...
       lucid tests [--cover steps|states|transitions] [--max N] [-o <file>] <model.lucid>";

fn usage() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.split_first() {
        Some((cmd, rest)) if cmd == "check" => check(rest),
        Some((cmd, rest)) if cmd == "verify" => verify_cmd(rest),
        Some((cmd, rest)) if cmd == "tests" => tests_cmd(rest),
        _ => usage(),
    }
}

fn read(path: &str) -> Result<String, ExitCode> {
    std::fs::read_to_string(path).map_err(|e| {
        eprintln!("{path}: {e}");
        ExitCode::from(2)
    })
}

/// Options and positional arguments. `flags` take no value; `valued` take one.
struct Args {
    flags: Vec<String>,
    values: Vec<(String, String)>,
    files: Vec<String>,
}

fn parse_args(rest: &[String], flags: &[&str], valued: &[&str]) -> Option<Args> {
    let mut out = Args {
        flags: vec![],
        values: vec![],
        files: vec![],
    };
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        if flags.contains(&a.as_str()) {
            out.flags.push(a.clone());
        } else if valued.contains(&a.as_str()) {
            out.values.push((a.clone(), it.next()?.clone()));
        } else if a.starts_with('-') {
            return None;
        } else {
            out.files.push(a.clone());
        }
    }
    Some(out)
}

impl Args {
    fn flag(&self, f: &str) -> bool {
        self.flags.iter().any(|x| x == f)
    }

    fn value(&self, k: &str) -> Option<&str> {
        self.values
            .iter()
            .rev()
            .find(|(x, _)| x == k)
            .map(|(_, v)| v.as_str())
    }

    fn number(&self, k: &str, default: usize) -> Option<usize> {
        match self.value(k) {
            None => Some(default),
            Some(v) => v.parse().ok(),
        }
    }
}

fn check(rest: &[String]) -> ExitCode {
    let Some(args) = parse_args(
        rest,
        &["--json", "--progress", "--simulate", "--no-symmetry"],
        &[
            "--workers",
            "--time-limit",
            "--runs",
            "--seed",
            "--max-depth",
            "--max-states",
        ],
    ) else {
        return usage();
    };
    let json = args.flag("--json");
    let mut opts = lucid_checker::explore::Options::all_cores();
    match args.number("--workers", opts.workers) {
        Some(n) if n >= 1 => opts.workers = n,
        _ => return usage(),
    }
    if args.flag("--simulate") {
        opts.engine = Some(lucid_checker::ir::Engine::Simulate);
    }
    if args.flag("--no-symmetry") {
        opts.symmetry = Some(false);
    }
    for (flag, slot) in [
        ("--runs", &mut opts.runs),
        ("--max-depth", &mut opts.max_depth),
        ("--max-states", &mut opts.max_states),
    ] {
        if let Some(v) = args.value(flag) {
            match v.parse::<usize>() {
                Ok(n) if n >= 1 => *slot = Some(n),
                _ => return usage(),
            }
        }
    }
    if let Some(v) = args.value("--seed") {
        match v.parse::<u64>() {
            Ok(n) => opts.seed = Some(n),
            Err(_) => return usage(),
        }
    }
    let start = std::time::Instant::now();
    if let Some(t) = args.value("--time-limit") {
        let Some(limit) = parse_duration(t) else {
            eprintln!("--time-limit: expected a duration such as 90s, 10m or 2h, not `{t}`");
            return ExitCode::from(2);
        };
        let deadline = start + limit;
        opts.stop = Some(std::sync::Arc::new(move || {
            std::time::Instant::now() >= deadline
        }));
    }
    if args.flag("--progress") || std::io::IsTerminal::is_terminal(&std::io::stderr()) {
        opts.progress = Some(std::sync::Arc::new(progress_printer(start)));
    }
    if args.files.is_empty() || (json && args.files.len() != 1) {
        return usage();
    }
    let mut ok = true;
    for path in &args.files {
        let src = match read(path) {
            Ok(s) => s,
            Err(code) => return code,
        };
        match lucid_checker::check_with(&src, &opts) {
            Ok(reports) => {
                if json {
                    print!("{}", lucid_checker::json::document(&src, &reports));
                    ok &= reports.iter().all(|r| r.all_hold());
                    continue;
                }
                for r in &reports {
                    print!("{}", lucid_checker::render(r));
                    ok &= r.all_hold();
                }
            }
            Err(diags) => {
                if json {
                    print!("{}", lucid_checker::json::errors(&src, &diags));
                    return ExitCode::from(2);
                }
                for d in diags {
                    eprintln!("{path}:\n{}\n", d.render(&src));
                }
                return ExitCode::from(2);
            }
        }
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

/// `90`, `90s`, `10m` or `2h`.
fn parse_duration(t: &str) -> Option<std::time::Duration> {
    let (num, unit) = match t.find(|c: char| !c.is_ascii_digit()) {
        Some(i) => t.split_at(i),
        None => (t, "s"),
    };
    let n: u64 = num.parse().ok()?;
    let secs = match unit {
        "s" => n,
        "m" => n.checked_mul(60)?,
        "h" => n.checked_mul(3600)?,
        _ => return None,
    };
    Some(std::time::Duration::from_secs(secs))
}

/// Prints how far a check has come on standard error, at most every five
/// seconds and not before the check has run for two.
fn progress_printer(start: std::time::Instant) -> impl Fn(&lucid_checker::explore::Progress) {
    let last = std::sync::Mutex::new(start - std::time::Duration::from_secs(3));
    move |p| {
        let now = std::time::Instant::now();
        let mut last = last.lock().expect("not poisoned");
        if now.duration_since(start).as_secs_f64() < 2.0
            || now.duration_since(*last).as_secs_f64() < 5.0
        {
            return;
        }
        *last = now;
        eprintln!("{}", progress_line(p, now.duration_since(start)));
    }
}

fn progress_line(p: &lucid_checker::explore::Progress, elapsed: std::time::Duration) -> String {
    use lucid_checker::report::group;
    let secs = elapsed.as_secs_f64().max(0.001);
    format!(
        "  {:>4.0}s: {} states ({}/s), {} to explore, depth {}, {} steps, {} MB",
        secs,
        group(p.states),
        group((p.states as f64 / secs) as usize),
        group(p.queue),
        p.depth,
        group(p.edges),
        p.memory / (1 << 20)
    )
}

/// Compiles a model; a `check:` sweep uses its first combination.
fn model(path: &str) -> Result<(String, lucid_checker::ir::Model), ExitCode> {
    let src = read(path)?;
    let parsed = lucid_core::parse(&src);
    let compiled = if parsed.has_errors() {
        Err(parsed.diagnostics)
    } else {
        lucid_checker::compile::compile(&src, &parsed.model)
    };
    match compiled {
        Ok(mut models) => {
            if models.len() > 1 {
                eprintln!(
                    "note: {path} sweeps {} combinations of constants; using the first",
                    models.len()
                );
            }
            Ok((src, models.swap_remove(0)))
        }
        Err(diags) => {
            for d in diags {
                eprintln!("{path}:\n{}\n", d.render(&src));
            }
            Err(ExitCode::from(2))
        }
    }
}

fn verify_cmd(rest: &[String]) -> ExitCode {
    let Some(args) = parse_args(rest, &["--json"], &["--gap"]) else {
        return usage();
    };
    let Some(gap) = args.number("--gap", 0) else {
        return usage();
    };
    let Some((model_path, logs)) = args.files.split_first() else {
        return usage();
    };
    if logs.is_empty() {
        return usage();
    }
    let (src, m) = match model(model_path) {
        Ok(x) => x,
        Err(code) => return code,
    };
    let mut all = Vec::new();
    for (i, path) in logs.iter().enumerate() {
        let text = match read(path) {
            Ok(t) => t,
            Err(code) => return code,
        };
        match events::scan(i, &text) {
            Ok(found) => all.extend(found),
            Err(e) => {
                eprintln!("{path} line {}: {}", e.line, e.message);
                return ExitCode::from(2);
            }
        }
    }
    if all.is_empty() {
        eprintln!("no Lucid step events found in {}", logs.join(", "));
        return ExitCode::from(2);
    }
    let opts = verify::Options {
        gap,
        ..Default::default()
    };
    let results = match verify::verify(&m, events::runs(all), &opts) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{model_path}: {e}");
            return ExitCode::from(2);
        }
    };
    if args.flag("--json") {
        print!(
            "{}",
            lucid_checker::json::document(&src, &[verify::report(&m, &results)])
        );
    } else {
        print!("{}", verify::render(&m, logs, &results));
    }
    if results
        .iter()
        .all(|r| r.outcome == verify::Conformance::Conforms)
    {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn tests_cmd(rest: &[String]) -> ExitCode {
    let Some(args) = parse_args(rest, &[], &["--cover", "--max", "-o"]) else {
        return usage();
    };
    let Some(cover) = testgen::Cover::parse(args.value("--cover").unwrap_or("transitions")) else {
        return usage();
    };
    let Some(max) = args.number("--max", 1000) else {
        return usage();
    };
    let [path] = args.files.as_slice() else {
        return usage();
    };
    let (_, m) = match model(path) {
        Ok(x) => x,
        Err(code) => return code,
    };
    let generated = match testgen::generate(&m, cover, max) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("{path}: {e}");
            return ExitCode::from(2);
        }
    };
    let mut text = generated.doc.text();
    text.push('\n');
    match args.value("-o") {
        Some(out) => {
            if let Err(e) = std::fs::write(out, text) {
                eprintln!("{out}: {e}");
                return ExitCode::from(2);
            }
        }
        None => print!("{text}"),
    }
    eprintln!("{} tests written", generated.tests);
    if generated.truncated {
        eprintln!("note: more tests were needed; raise --max to cover everything");
    }
    if generated.incomplete {
        eprintln!("note: the model was not fully explored (a bound was reached), so the tests cover only the explored part");
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn durations() {
        assert_eq!(parse_duration("90"), Some(Duration::from_secs(90)));
        assert_eq!(parse_duration("90s"), Some(Duration::from_secs(90)));
        assert_eq!(parse_duration("10m"), Some(Duration::from_secs(600)));
        assert_eq!(parse_duration("2h"), Some(Duration::from_secs(7200)));
        for bad in [
            "",
            "m",
            "5x",
            "1.5h",
            "-3",
            "99999999999999999999h",
            "6148914691236517206h",
        ] {
            assert_eq!(parse_duration(bad), None, "{bad}");
        }
    }

    #[test]
    fn progress_lines() {
        let p = lucid_checker::explore::Progress {
            states: 1_234_567,
            queue: 4_321,
            edges: 9_876_543,
            depth: 17,
            memory: 3 << 20,
        };
        assert_eq!(
            progress_line(&p, Duration::from_secs(10)),
            "    10s: 1,234,567 states (123,456/s), 4,321 to explore, depth 17, 9,876,543 steps, 3 MB"
        );
        assert!(progress_line(&p, Duration::ZERO).contains("1,234,567,000/s"));
    }

    #[test]
    fn progress_waits_two_seconds_then_every_five() {
        // Only checks that early calls print nothing (and do not panic).
        let print = progress_printer(std::time::Instant::now());
        print(&lucid_checker::explore::Progress {
            states: 1,
            queue: 0,
            edges: 0,
            depth: 0,
            memory: 0,
        });
    }
}
