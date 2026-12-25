//! The `qedo` command.
//!
//! - `qedo check [--json] [--workers N] [--time-limit T] [--progress]
//!   model.qed…` checks models and prints the results (as Qedo View JSON
//!   with `--json`, for the renderer in `web/`). Exploration uses every core
//!   unless `--workers` says otherwise; `--time-limit` (`90s`, `10m`, `2h`)
//!   stops it and reports what was found so far; progress is printed on
//!   standard error every few seconds when it is a terminal or `--progress`
//!   is given. `--simulate` follows random runs instead of every state
//!   (`--runs`, `--seed`, `--max-depth` steps each); `--max-states` and
//!   `--max-depth` replace the model's own limits. `--skip-orders`
//!   skips orders of steps that cannot matter. `--disk DIR` keeps
//!   states and steps in DIR instead of memory and writes a checkpoint there
//!   at the start, every `--checkpoint-every` (default 10m) and when the
//!   time limit stops the search; `--resume` continues from it. The exit code is 0 when
//!   every property holds, 1 when one fails, 2 for a mistake in the model or
//!   the command, and 3 when nothing failed but the check ran out of states
//!   or time before it was finished, or did not find what a `possible` rule
//!   asks for in the part that it explored.
//! - `qedo verify [--model NAME] [--json] [--gap N | --complete] model.qed log…` checks logged runs of
//!   real code against a model (trace checking, §8.5 of the spec).
//! - `qedo schedules model --action Actor.action` emits bounded actor schedules.
//! - `qedo extract source [-o model.qed]` emits a model from inline contracts.
//! - `qedo instrument [model.qed] source [--write|--check]` refreshes commit events.
//! - `qedo bind [model.qed] source [-o file [--check]]` generates a typed test
//!   adapter, or checks that the one in the file is up to date.
//! - `qedo tests [--negative] [--cover steps|states|transitions] [--max N] [-o file]
//!   [--bind file] [--check] model.qed [-- command]` writes test cases
//!   generated from a model. `--bind` also writes the adapter, and the command
//!   after `--` then runs the tests of the project. It exits 1 when the command
//!   fails, or when `--check` finds a file that is missing or old, and 2 when the
//!   command succeeds but a generated test did not pass in it.

use qedo_checker::conform::{events, schedules, testgen, verify};
use std::process::ExitCode;

/// The macros of the standard library panic when nobody reads the output any
/// more, as in `qedo check model.qed | head -3`. These go on without output, so
/// that the exit code is still right.
macro_rules! print {
    ($($text:tt)*) => { crate::say(std::io::stdout(), format_args!($($text)*)) };
}
macro_rules! println {
    ($($text:tt)*) => { print!("{}\n", format_args!($($text)*)) };
}
macro_rules! eprint {
    ($($text:tt)*) => { crate::say(std::io::stderr(), format_args!($($text)*)) };
}
macro_rules! eprintln {
    ($($text:tt)*) => { eprint!("{}\n", format_args!($($text)*)) };
}

#[path = "qedo/args.rs"]
mod args;
use args::{binding_inputs, host_source, parse_args, usage, Args};

#[cfg(not(target_family = "wasm"))]
#[path = "qedo/attach.rs"]
mod attach;
#[cfg(not(target_family = "wasm"))]
#[path = "qedo/dap.rs"]
mod dap;
#[cfg(not(target_family = "wasm"))]
#[path = "qedo/export.rs"]
mod export;
#[cfg(not(target_family = "wasm"))]
#[path = "qedo/flow.rs"]
mod flow;
#[cfg(not(target_family = "wasm"))]
#[path = "qedo/induct.rs"]
mod induct;
#[cfg(not(target_family = "wasm"))]
#[path = "qedo/lsp.rs"]
mod lsp;
#[cfg(not(target_family = "wasm"))]
#[path = "qedo/mcp.rs"]
mod mcp;
#[cfg(not(target_family = "wasm"))]
#[path = "qedo/models.rs"]
mod models;
#[cfg(not(target_family = "wasm"))]
#[path = "qedo/prove.rs"]
mod prove;
#[cfg(not(target_family = "wasm"))]
#[path = "qedo/resolve.rs"]
mod resolve;
#[cfg(not(target_family = "wasm"))]
#[path = "qedo/service.rs"]
mod service;
#[cfg(not(target_family = "wasm"))]
#[path = "qedo/studio.rs"]
mod studio;
#[cfg(not(target_family = "wasm"))]
#[path = "qedo/summary.rs"]
mod summary;

/// Writes `text`. Text that could not be written, for example because the disk is
/// full, ends the command with exit code 2, unless nobody reads it.
fn say(mut out: impl std::io::Write, text: std::fmt::Arguments) {
    let written = out.write_fmt(text).and_then(|()| out.flush());
    let failed = written
        .err()
        .filter(|e| e.kind() != std::io::ErrorKind::BrokenPipe);
    if let Some(e) = failed {
        let text = format!("qedo: cannot write the output: {e}\n");
        let _ = std::io::Write::write_all(&mut std::io::stderr(), text.as_bytes());
        std::process::exit(2);
    }
}

fn main() -> ExitCode {
    run(&std::env::args().skip(1).collect::<Vec<_>>())
}

fn run(args: &[String]) -> ExitCode {
    let Some((cmd, rest)) = args.split_first() else {
        return usage();
    };
    match cmd.as_str() {
        "--version" | "-V" if rest.is_empty() => {
            println!("qedo {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        "schedules" => schedules_cmd(rest),
        "extract" => extract_cmd(rest),
        "check" => check(rest),
        "verify" => verify_cmd(rest),
        "tests" => tests_cmd(rest),
        "instrument" => instrument_cmd(rest),
        "bind" => bind_cmd(rest),
        #[cfg(not(target_family = "wasm"))]
        other => native_command(other, rest),
        #[cfg(target_family = "wasm")]
        _ => usage(),
    }
}

#[cfg(not(target_family = "wasm"))]
fn native_command(cmd: &str, rest: &[String]) -> ExitCode {
    match cmd {
        "models" => models::list(rest),
        "resolve" => resolve::run(rest, false),
        "prove" => prove::run(rest),
        "induct" => induct::run(rest),
        "export" => export::run(rest),
        "patterns" => built_in("pattern", "patterns", &qedo_core::patterns::ALL, rest),
        "library" => built_in("library", "library", &qedo_core::library::ALL, rest),
        "locations" => attach::locations(rest),
        "lsp" if rest.is_empty() => lsp::run(),
        "dap" if rest.is_empty() => dap::run(),
        "mcp" => match rest {
            [] => mcp::run(),
            [first, command @ ..] if first == mcp::CHILD => {
                mcp::end_with_parent();
                run(command)
            }
            _ => usage(),
        },
        "bindings" => attach::bindings(rest),
        "service" => service::run(rest),
        "attach" => attach::discover(rest),
        _ => usage(),
    }
}

fn read(path: &str) -> Result<String, ExitCode> {
    std::fs::read_to_string(path).map_err(|e| {
        eprintln!("{path}: {e}");
        ExitCode::from(2)
    })
}

/// Lists the built-in models of `folder`, or prints one.
fn built_in(kind: &str, folder: &str, all: &[(&str, &'static str)], rest: &[String]) -> ExitCode {
    use qedo_core::patterns::{about, find};
    match rest {
        [] => {
            for (name, source) in all {
                println!("{folder}/{name}: {}", about(source));
            }
        }
        [name] => {
            let short = name.strip_prefix(&format!("{folder}/")).unwrap_or(name);
            let Some(source) = find(all, short) else {
                eprintln!("there is no {kind} `{short}`; `qedo {folder}` lists them");
                return ExitCode::from(2);
            };
            print!("{source}");
        }
        _ => return usage(),
    }
    ExitCode::SUCCESS
}

fn check(rest: &[String]) -> ExitCode {
    let Some(args) = parse_args(
        rest,
        &[
            "--json",
            "--progress",
            "--simulate",
            "--no-symmetry",
            "--skip-orders",
            "--resume",
            "--all",
        ],
        &[
            "--model",
            "--exclude-model",
            "--workers",
            "--time-limit",
            "--runs",
            "--seed",
            "--max-depth",
            "--max-states",
            "--disk",
            "--checkpoint-every",
        ],
    ) else {
        return usage();
    };
    let json = args.flag("--json");
    let mut opts = qedo_checker::explore::Options::all_cores();
    match args.number("--workers", opts.workers) {
        Some(n) if n >= 1 => opts.workers = n,
        _ => return usage(),
    }
    if args.flag("--simulate") {
        opts.engine = Some(qedo_checker::ir::Engine::Simulate);
    }
    if args.flag("--no-symmetry") {
        opts.symmetry = Some(false);
    }
    if args.flag("--skip-orders") {
        opts.skip_orders = Some(true);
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
    match qedo_checker::cli::disk_options(
        args.value("--disk"),
        args.flag("--resume"),
        args.value("--checkpoint-every"),
        args.files.len(),
    ) {
        Ok(d) => opts.disk = d,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    }
    let start = std::time::Instant::now();
    if let Some(t) = args.value("--time-limit") {
        let Some(limit) = qedo_checker::cli::parse_duration(t) else {
            eprintln!("--time-limit: expected a duration such as 90s, 10m or 2h, not `{t}`");
            return ExitCode::from(2);
        };
        let deadline = start + limit;
        opts.stop = Some(std::sync::Arc::new(move || {
            std::time::Instant::now() >= deadline
        }));
    }
    // Asked for, progress is printed from the start; in a terminal, only
    // for checks that take more than two seconds.
    let delay = if args.flag("--progress") {
        Some(std::time::Duration::ZERO)
    } else if std::io::IsTerminal::is_terminal(&std::io::stderr()) {
        Some(std::time::Duration::from_secs(2))
    } else {
        None
    };
    if let Some(delay) = delay {
        let gate = std::sync::Mutex::new(qedo_checker::cli::Gate::new(
            start,
            delay,
            std::time::Duration::from_secs(5),
        ));
        opts.progress = Some(std::sync::Arc::new(move |p| {
            let now = std::time::Instant::now();
            if gate.lock().expect("not poisoned").due(now) {
                eprintln!("{}", qedo_checker::cli::progress_line(p, now - start));
            }
        }));
    }
    if args.files.is_empty() || (json && args.files.len() != 1) {
        return usage();
    }
    let bulk = args.flag("--all")
        || args.value("--model").is_some()
        || args.value("--exclude-model").is_some();
    #[cfg(target_family = "wasm")]
    let selected: Vec<(String, String, String)> = if bulk { return usage() } else { vec![] };
    #[cfg(not(target_family = "wasm"))]
    let selected = if bulk {
        match models::sources(&args) {
            Ok(v) => v.into_iter().map(|s| (s.label, s.path, s.text)).collect(),
            Err(code) => return code,
        }
    } else {
        vec![]
    };
    if selected.len() > 1 && opts.disk.is_some() {
        eprintln!("--disk requires exactly one selected model");
        return ExitCode::from(2);
    }
    let batch = json && selected.len() > 1;
    let mut docs = vec![];
    let mut broken = false;
    let mut unfinished = false;
    let inputs = selected.into_iter().map(Ok).chain(
        args.files
            .iter()
            .filter(|_| !bulk)
            .map(|path| model_source(path, None).map(|src| (path.clone(), path.clone(), src))),
    );
    for input in inputs {
        let (label, path, src) = match input {
            Ok(v) => v,
            Err(code) => return code,
        };
        opts.load = Some(std::sync::Arc::new(loader(&path)));
        #[cfg(not(target_family = "wasm"))]
        {
            opts.made = host_source(&path) || std::path::Path::new(&path).is_dir();
        }
        match qedo_checker::check_with(&src, &opts) {
            Ok(reports) => {
                broken |= reports.iter().any(|r| r.breaks());
                unfinished |= reports.iter().any(|r| r.cut_short() || !r.all_hold());
                if json {
                    docs.push(qedo_checker::json::document(&src, &reports));
                    continue;
                }
                for r in &reports {
                    print!("{}", qedo_checker::render(r));
                }
            }
            Err(diags) => {
                if json {
                    docs.push(qedo_checker::json::errors(&src, &diags));
                    print_documents(&docs, batch);
                    return ExitCode::from(2);
                }
                for d in diags {
                    eprintln!("{label}:\n{}\n", d.render(&src));
                }
                return ExitCode::from(2);
            }
        }
    }
    if json {
        print_documents(&docs, batch)
    }
    match (broken, unfinished) {
        (true, _) => ExitCode::from(1),
        (false, true) => ExitCode::from(3),
        (false, false) => ExitCode::SUCCESS,
    }
}

fn print_documents(docs: &[String], batch: bool) {
    if batch {
        println!("[{}]", docs.join(","))
    } else {
        print!("{}", docs[0])
    }
}

/// Compiles a model; a `check:` sweep uses its first combination.
fn model(
    path: &str,
    selected: Option<&str>,
) -> Result<(String, qedo_checker::ir::Model), ExitCode> {
    compile_source(path, model_source(path, selected)?)
}

/// Reads the files that a model names, relative to its own place.
fn loader(model: &str) -> impl Fn(&str) -> Result<String, String> {
    let dir = std::path::Path::new(model).parent();
    let dir = dir.unwrap_or(std::path::Path::new("")).to_owned();
    move |path| std::fs::read_to_string(dir.join(path)).map_err(|e| e.to_string())
}

fn compile_source(path: &str, src: String) -> Result<(String, qedo_checker::ir::Model), ExitCode> {
    let parsed = qedo_core::refine::parse(&src, Some(&loader(path)));
    let compiled = if parsed.has_errors() {
        Err(parsed.diagnostics)
    } else {
        qedo_checker::compile::compile(&src, &parsed.model)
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
    let Some(args) = parse_args(
        rest,
        &["--json", "--complete"],
        &["--gap", "--studio", "--impl", "--model"],
    ) else {
        return usage();
    };
    let Some(gap) = args.number("--gap", 0) else {
        return usage();
    };
    let Some((model_path, logs)) = args.files.split_first() else {
        return usage();
    };
    if logs.is_empty() || (args.value("--impl").is_some() && args.value("--studio").is_none()) {
        return usage();
    }
    if args.flag("--complete") && gap > 0 {
        eprintln!("--complete asks for every step in the log, and --gap allows some to be missing");
        return ExitCode::from(2);
    }
    // Use the same bytes for verification and the report, even if the file
    // changes while the logs are being checked.
    #[cfg(not(target_family = "wasm"))]
    let snapshot = if args.value("--studio").is_some() {
        match project(model_path, args.value("--model")) {
            Ok(p) => Some(p),
            Err(code) => return code,
        }
    } else {
        None
    };
    #[cfg(not(target_family = "wasm"))]
    let compiled = match &snapshot {
        Some(p) => compile_source(model_path, p.model.clone()),
        None => model(model_path, args.value("--model")),
    };
    #[cfg(target_family = "wasm")]
    let compiled = model(model_path, None);
    let (src, m) = match compiled {
        Ok(x) => x,
        Err(code) => return code,
    };
    let mut all = Vec::new();
    let mut unread: Option<(&str, events::Unread)> = None;
    for (i, path) in logs.iter().enumerate() {
        let text = match read(path) {
            Ok(t) => t,
            Err(code) => return code,
        };
        match events::read(i, &text) {
            Ok(log) => {
                all.extend(log.events);
                match (&mut unread, log.unread) {
                    (Some((_, first)), Some(u)) => first.more += u.more + 1,
                    (none, Some(u)) => *none = Some((path, u)),
                    (_, None) => {}
                }
            }
            Err(e) => {
                eprintln!("{path} line {}: {}", e.line, e.message);
                return ExitCode::from(2);
            }
        }
    }
    if let Some((path, first)) = unread {
        let why = match &first.why {
            Some(why) => format!(": {why}"),
            None => String::new(),
        };
        let more = match first.more {
            0 => String::new(),
            n => format!(" ({n} more like it)"),
        };
        let what = format!(
            "{path} line {}: cannot read the record of this event{why}{more}",
            first.line
        );
        if args.flag("--complete") {
            eprintln!("{what}");
            return ExitCode::from(2);
        }
        eprintln!("note: {what}. It is skipped, so a wrong step may not show; `--complete` makes this an error");
    }
    if all.is_empty() {
        eprintln!("no Qedo step events found in {}", logs.join(", "));
        return ExitCode::from(2);
    }
    let opts = verify::Options {
        gap,
        complete: args.flag("--complete"),
        ..Default::default()
    };
    let runs = match events::runs(all) {
        Ok(runs) => runs,
        Err(e) => {
            let [first, second] = e
                .places
                .map(|(file, line)| format!("{} line {line}", logs[file]));
            eprintln!("{first} and {second}: {}", e.message);
            return ExitCode::from(2);
        }
    };
    if events::ordered_by_files(&runs) {
        eprintln!("note: events without `seq` are in several files, so they are checked in the order in which the files are given");
    }
    // With --gap the caller knows that steps are missing.
    if !opts.complete && gap == 0 {
        let mut holes = runs
            .iter()
            .filter_map(|(run, list)| Some((run, events::hole(list)?)));
        if let Some((run, hole)) = holes.next() {
            let name = run
                .as_ref()
                .map_or("the run".into(), |r| format!("run \"{r}\""));
            let more = match holes.count() {
                0 => String::new(),
                n => format!(" (and {n} more like it)"),
            };
            eprintln!("note: in {name} no event has the `seq` {hole}{more}, so the log may lack steps; `--complete` makes this a failure");
        }
    }
    #[cfg(not(target_family = "wasm"))]
    let export = args.value("--studio").map(|path| (path, runs.clone()));
    let results = match verify::verify(&m, runs, &opts) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{model_path}: {e}");
            return ExitCode::from(2);
        }
    };
    if let Some(steps) = verify::blind_steps(&results) {
        eprintln!("note: {steps} without any of the shared variables that the step changes, so a lost update may not show. Log their values with the step");
    }
    #[cfg(not(target_family = "wasm"))]
    if let (Some((out, events)), Some(source)) = (export, snapshot) {
        if let Err(e) = studio::logs(out, &source, args.value("--impl"), &events, &results) {
            eprintln!("ERROR {e}");
            return ExitCode::from(2);
        }
    }
    if args.flag("--json") {
        print!(
            "{}",
            qedo_checker::json::document(&src, &[verify::report(&m, &results)])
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
    write_tests(rest).err().unwrap_or(ExitCode::SUCCESS)
}

fn write_tests(rest: &[String]) -> Result<(), ExitCode> {
    // What follows `--` is the project's own test command.
    let mut parts = rest.splitn(2, |a| a == "--");
    let own = parts.next().unwrap_or_default();
    let command = parts.next();
    let args = parse_args(
        own,
        &["--negative", "--check"],
        &["--cover", "--max", "-o", "--model", "--bind", "--attach"],
    )
    .ok_or_else(usage)?;
    let cover = args.value("--cover").unwrap_or("transitions");
    let cover = testgen::Cover::parse(cover).ok_or_else(usage)?;
    let max = args.number("--max", 1000).ok_or_else(usage)?;
    let check = args.flag("--check");
    let (out, bind) = (args.value("-o"), args.value("--bind"));
    let path = match args.files.as_slice() {
        [path] => path,
        [path, _] if bind.is_some() => path,
        _ => return Err(usage()),
    };
    if command.is_some_and(|c| c.is_empty())
        || (out.is_none() && (check || command.is_some()))
        || (bind.is_none() && args.value("--attach").is_some())
    {
        return Err(usage());
    }
    let mistake = |e: String| {
        eprintln!("{path}: {e}");
        ExitCode::from(2)
    };
    let (_, m) = model(path, args.value("--model"))?;
    let generated =
        testgen::generate_cases(&m, cover, max, args.flag("--negative")).map_err(mistake)?;
    if let (Some(e), Some(_)) = (&generated.error, command) {
        return Err(mistake(format!(
            "the model has an error in {e}; qedo check shows how it happens"
        )));
    }
    if generated.truncated && command.is_some() {
        return Err(mistake(format!(
            "more than {max} tests are needed, and a pass without them would mean little; \
             raise --max or use --cover steps"
        )));
    }
    let adapter = bind.map(|_| adapter(&args)).transpose()?;
    let mut text = generated.doc.text();
    text.push('\n');
    let mut outputs = vec![];
    if let Some(path) = out {
        let kind = output::Kind::Tests;
        outputs.push(output::Output {
            path,
            text: &text,
            kind,
        });
    }
    if let (Some(path), Some(text)) = (bind, &adapter) {
        let kind = output::Kind::Adapter;
        outputs.push(output::Output { path, text, kind });
    }
    output::finish(&outputs, check)?;
    if out.is_none() {
        print!("{text}");
    }
    if !check {
        eprintln!("{} tests written", generated.names.len());
    }
    if let Some(e) = &generated.error {
        eprintln!("note: the model has an error in {e}; no test takes that step");
    }
    if generated.truncated {
        eprintln!("note: more tests were needed; raise --max to cover everything");
    }
    let explored = || {
        if generated.incomplete {
            eprintln!("note: the model was not fully explored (a bound was reached), so the tests cover only the explored part");
        }
    };
    explored();
    let (Some(command), Some(out)) = (command, out) else {
        return Ok(());
    };
    let unknown = |e: String| {
        eprintln!("{e}");
        ExitCode::from(2)
    };
    let receipt = receipt::Receipt::new().map_err(unknown)?;
    if !run::run(command, receipt.path()).map_err(unknown)? {
        return Err(ExitCode::FAILURE);
    }
    let passed = receipt
        .verdict(&generated.id, &generated.names, out, &command[0])
        .map_err(|e| unknown(format!("{} succeeded, but {e}", command[0])))?;
    // The output of the command may have hidden the first note.
    explored();
    eprintln!("{passed}");
    Ok(())
}

#[path = "qedo/bind.rs"]
mod bind;
#[path = "qedo/output.rs"]
mod output;
#[path = "qedo/receipt.rs"]
mod receipt;
#[path = "qedo/run.rs"]
mod run;

fn bind_cmd(rest: &[String]) -> ExitCode {
    let Some(args) = parse_args(rest, &["--check"], &["-o", "--model", "--attach"]) else {
        return usage();
    };
    let out = args.value("-o");
    if args.flag("--check") && out.is_none() {
        return usage();
    }
    let text = match adapter(&args) {
        Ok(text) => text,
        Err(code) => return code,
    };
    match out {
        Some(path) => {
            let kind = output::Kind::Adapter;
            let output = output::Output {
                path,
                text: &text,
                kind,
            };
            output::finish(&[output], args.flag("--check"))
                .err()
                .unwrap_or(ExitCode::SUCCESS)
        }
        None => {
            print!("{text}");
            ExitCode::SUCCESS
        }
    }
}

/// The adapter between generated tests and the code of a model.
fn adapter(args: &Args) -> Result<String, ExitCode> {
    #[cfg(not(target_family = "wasm"))]
    if args.model_path().is_some() {
        return attach::generated(args, false);
    }
    if args.value("--attach").is_some() {
        return Err(usage());
    }
    match args.files.as_slice() {
        [path] => bind::adapter(args, path, path),
        [path, source] => bind::adapter(args, path, source),
        _ => Err(usage()),
    }
}

fn instrument_cmd(rest: &[String]) -> ExitCode {
    #[cfg(not(target_family = "wasm"))]
    if rest
        .iter()
        .any(|a| matches!(a.as_str(), "-o" | "--attach" | "--actor-id"))
    {
        return attach::instrument(rest);
    }
    #[cfg(not(target_family = "wasm"))]
    if rest.iter().any(|a| a == "--impl" || a == "--action") {
        return resolve::run(rest, true);
    }
    let Some(args) = parse_args(rest, &["--write", "--check"], &["--model"]) else {
        return usage();
    };
    let Some((path, source)) = binding_inputs(&args) else {
        return usage();
    };
    if args.flag("--write") && args.flag("--check") {
        return usage();
    }
    let (_, m) = match model(path, args.value("--model")) {
        Ok(x) => x,
        Err(code) => return code,
    };
    let input = match read(source) {
        Ok(x) => x,
        Err(code) => return code,
    };
    let ext = source.rsplit('.').next().unwrap_or_default();
    let output = match qedo_checker::conform::instrument::generate(&m, ext, &input) {
        Ok(value) => value,
        Err(e) => {
            eprintln!("{source}: {e}");
            return ExitCode::from(2);
        }
    };
    if args.flag("--check") {
        if output != input {
            eprintln!(
                "{source}: stale instrumentation, run qedo instrument {path} {source} --write"
            );
            return ExitCode::FAILURE;
        }
    } else if args.flag("--write") {
        if output != input {
            if let Err(e) = replace_source(source, &input, &output) {
                eprintln!("{source}: {e}");
                return ExitCode::from(2);
            }
        }
    } else {
        print!("{output}")
    }
    ExitCode::SUCCESS
}

// Never truncate a source file on a failed write.
fn replace_source(path: &str, input: &str, output: &str) -> std::io::Result<()> {
    use std::fs;
    use std::io::{Error, Write};
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.permissions().readonly() {
        return Err(Error::other("expected a writable regular file"));
    }
    let tmp = format!("{path}.qed-{}.tmp", std::process::id());
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)?;
    let result = (|| {
        file.set_permissions(meta.permissions())?;
        file.write_all(output.as_bytes())?;
        file.sync_all()?;
        drop(file);
        if fs::read_to_string(path)? != input {
            return Err(Error::other("source changed during instrumentation"));
        }
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        if let Err(err) = fs::remove_file(&tmp) {
            eprintln!("could not remove temporary file {tmp}: {err}");
        }
    }
    result
}

#[cfg(not(target_family = "wasm"))]
fn project(
    path: &str,
    selected: Option<&str>,
) -> Result<qedo_checker::conform::project::Project, ExitCode> {
    qedo_checker::conform::project::load(std::path::Path::new(path), selected).map_err(|e| {
        eprintln!("{path}: {e}");
        ExitCode::from(2)
    })
}
fn model_source(path: &str, selected: Option<&str>) -> Result<String, ExitCode> {
    #[cfg(not(target_family = "wasm"))]
    if host_source(path) || std::path::Path::new(path).is_dir() {
        return project(path, selected).map(|p| p.model);
    }
    #[cfg(not(target_family = "wasm"))]
    if let Some(name) = selected {
        return models::exact(path, name);
    }
    #[cfg(target_family = "wasm")]
    if selected.is_some() {
        return Err(usage());
    }
    read(path)
}

fn extract_cmd(rest: &[String]) -> ExitCode {
    let Some(args) = parse_args(rest, &[], &["-o", "--model"]) else {
        return usage();
    };
    let [source] = args.files.as_slice() else {
        return usage();
    };
    if !host_source(source) && !std::path::Path::new(source).is_dir() {
        return usage();
    }
    let code = match model_source(source, args.value("--model")) {
        Ok(text) => text,
        Err(code) => return code,
    };
    if let Some(out) = args.value("-o") {
        if !out.ends_with(".qed")
            || std::fs::canonicalize(out)
                .is_ok_and(|p| std::fs::canonicalize(source).ok() == Some(p))
        {
            eprintln!("expected a separate .qed output file");
            return ExitCode::from(2);
        }
        if let Err(e) = std::fs::write(out, code) {
            eprintln!("{out}: {e}");
            return ExitCode::from(2);
        }
    } else {
        print!("{code}")
    }
    ExitCode::SUCCESS
}

fn schedules_cmd(rest: &[String]) -> ExitCode {
    let Some(args) = parse_args(
        rest,
        &[],
        &[
            "--model", "--action", "--points", "--max", "--replay", "--sample", "--seed",
        ],
    ) else {
        return usage();
    };
    let ([path], Some(action), Some(points), Some(max)) = (
        args.files.as_slice(),
        args.value("--action"),
        args.number("--points", 1),
        args.number("--max", 1000),
    ) else {
        return usage();
    };
    let (_, m) = match model(path, args.value("--model")) {
        Ok(x) => x,
        Err(code) => return code,
    };
    let mode = match (
        args.value("--replay"),
        args.value("--sample"),
        args.value("--seed"),
    ) {
        (None, None, None) => schedules::Mode::All,
        (Some(token), None, None) => schedules::Mode::Replay(token),
        (None, Some(draws), Some(seed)) => {
            let (Ok(draws), Ok(seed)) = (draws.parse(), seed.parse()) else {
                return usage();
            };
            schedules::Mode::Sample { draws, seed }
        }
        _ => return usage(),
    };
    match schedules::plans(&m, action, points, max, mode) {
        Ok(plans) => {
            for plan in plans {
                println!("{plan}")
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{path}: {e}");
            ExitCode::from(2)
        }
    }
}
