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
//!   `--max-depth` replace the model's own limits. `--disk DIR` keeps
//!   explored states in DIR instead of memory and writes a checkpoint there
//!   every `--checkpoint-every` (default 10m) and when the time limit
//!   stops the search; `--resume` continues from it.
//! - `lucid verify [--model NAME] [--json] [--gap N] model.lucid log…` checks logged runs of
//!   real code against a model (trace checking, §8.5 of the spec).
//! - `lucid schedules model --action Actor.action` emits bounded actor schedules.
//! - `lucid extract source [-o model.lucid]` emits a model from inline contracts.
//! - `lucid instrument [model.lucid] source [--write|--check]` refreshes commit events.
//! - `lucid bind [model.lucid] source [-o file]` generates a typed test adapter.
//! - `lucid tests [--negative] [--cover steps|states|transitions] [--max N] [-o file]
//!   model.lucid` writes test cases generated from a model.

use lucid_checker::conform::{events, schedules, testgen, verify};
use std::process::ExitCode;

const USAGE: &str = "usage: lucid check [--json] [--workers N] [--time-limit T] [--progress]
                   [--max-states N] [--max-depth N] [--no-symmetry]
                   [--disk DIR [--resume] [--checkpoint-every T]]
                   [--simulate [--runs N] [--seed N]] <model>...
                   [--all | --model PATTERN ...] [--exclude-model PATTERN ...]
       lucid models <source>... [--json] [--model PATTERN ...] [--exclude-model PATTERN ...]
       lucid schedules <model> [--model NAME] --action <Actor.action> [--points N] [--max N] [--sample N --seed S | --replay <ids>]
       lucid resolve <source> [--model NAME] --impl <type> --action <Actor.action>
       lucid prove <source|model.lucid> [--compiler] [--model NAME|--attach file.attach.yaml] --impl <type> --action <Actor.action> [--solver z3|cvc5] [--timeout-ms N] [--smt-out <dir>] [--studio <file>]
       lucid extract <source> [--model NAME] [-o <model.lucid>]
       lucid instrument <model.lucid> [--attach file.attach.yaml] --impl TYPE --action KEY [--actor-id NAME] -o NEW_FILE
       lucid instrument [model] <source> [--model NAME] [--impl <type> --action <Actor.action>] [--write|--check]
       lucid bind [model] <source> [--model NAME] [-o <file>]
       lucid attach <model.lucid> --to <source> [--host TYPE] [--reset NAME] [--observe NAME] [--package NAME] [--inline] [-o file]
       lucid bind <model.lucid> [--attach file.attach.yaml] [-o file]
       lucid locations <model.lucid>
       lucid bindings <model.lucid> [--resolve]
       lucid service <model.lucid> [--attach file.attach.yaml] --base-url ORIGIN [--max N]
       lucid verify [--model NAME] [--json] [--gap N] [--studio <file> [--impl <type>]] <model> <log>...
       lucid tests [--negative] [--cover steps|states|transitions] [--max N] [-o <file>] <model> [--model NAME]";

fn usage() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::from(2)
}

#[cfg(not(target_family = "wasm"))]
#[path = "lucid/attach.rs"]
mod attach;
#[cfg(not(target_family = "wasm"))]
#[path = "lucid/models.rs"]
mod models;
#[cfg(not(target_family = "wasm"))]
#[path = "lucid/prove.rs"]
mod prove;
#[cfg(not(target_family = "wasm"))]
#[path = "lucid/resolve.rs"]
mod resolve;
#[cfg(not(target_family = "wasm"))]
#[path = "lucid/service.rs"]
mod service;
#[cfg(not(target_family = "wasm"))]
#[path = "lucid/studio.rs"]
mod studio;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.split_first() {
        Some((cmd, rest)) if cmd == "schedules" => schedules_cmd(rest),
        #[cfg(not(target_family = "wasm"))]
        Some((cmd, rest)) if cmd == "models" => models::list(rest),
        #[cfg(not(target_family = "wasm"))]
        Some((cmd, rest)) if cmd == "resolve" => resolve::run(rest, false),
        #[cfg(not(target_family = "wasm"))]
        Some((cmd, rest)) if cmd == "prove" => prove::run(rest),
        #[cfg(not(target_family = "wasm"))]
        Some((cmd, rest)) if cmd == "service" => service::run(rest),
        #[cfg(not(target_family = "wasm"))]
        Some((cmd, rest)) if cmd == "bindings" => attach::bindings(rest),
        #[cfg(not(target_family = "wasm"))]
        Some((cmd, rest)) if cmd == "locations" => attach::locations(rest),
        Some((cmd, rest)) if cmd == "extract" => extract_cmd(rest),
        Some((cmd, rest)) if cmd == "check" => check(rest),
        Some((cmd, rest)) if cmd == "verify" => verify_cmd(rest),
        Some((cmd, rest)) if cmd == "tests" => tests_cmd(rest),
        Some((cmd, rest)) if cmd == "instrument" => instrument_cmd(rest),
        #[cfg(not(target_family = "wasm"))]
        Some((cmd, rest)) if cmd == "attach" => attach::discover(rest),
        Some((cmd, rest)) if cmd == "bind" => bind_cmd(rest),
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
            if a == "--model" && !flags.contains(&"--all") && out.value(a).is_some() {
                return None;
            }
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
        &[
            "--json",
            "--progress",
            "--simulate",
            "--no-symmetry",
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
    match lucid_checker::cli::disk_options(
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
        let Some(limit) = lucid_checker::cli::parse_duration(t) else {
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
        let gate = std::sync::Mutex::new(lucid_checker::cli::Gate::new(
            start,
            delay,
            std::time::Duration::from_secs(5),
        ));
        opts.progress = Some(std::sync::Arc::new(move |p| {
            let now = std::time::Instant::now();
            if gate.lock().expect("not poisoned").due(now) {
                eprintln!("{}", lucid_checker::cli::progress_line(p, now - start));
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
    let selected: Vec<(String, String)> = if bulk { return usage() } else { vec![] };
    #[cfg(not(target_family = "wasm"))]
    let selected = if bulk {
        match models::sources(&args) {
            Ok(v) => v,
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
    let mut ok = true;
    let inputs = selected.into_iter().map(Ok).chain(
        args.files
            .iter()
            .filter(|_| !bulk)
            .map(|path| model_source(path, None).map(|src| (path.clone(), src))),
    );
    for input in inputs {
        let (path, src) = match input {
            Ok(v) => v,
            Err(code) => return code,
        };
        match lucid_checker::check_with(&src, &opts) {
            Ok(reports) => {
                if json {
                    docs.push(lucid_checker::json::document(&src, &reports));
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
                    docs.push(lucid_checker::json::errors(&src, &diags));
                    print_documents(&docs, batch);
                    return ExitCode::from(2);
                }
                for d in diags {
                    eprintln!("{path}:\n{}\n", d.render(&src));
                }
                return ExitCode::from(2);
            }
        }
    }
    if json {
        print_documents(&docs, batch)
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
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
) -> Result<(String, lucid_checker::ir::Model), ExitCode> {
    compile_source(path, model_source(path, selected)?)
}

fn compile_source(path: &str, src: String) -> Result<(String, lucid_checker::ir::Model), ExitCode> {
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
    let Some(args) = parse_args(
        rest,
        &["--json"],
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
    let runs = events::runs(all);
    #[cfg(not(target_family = "wasm"))]
    let export = args.value("--studio").map(|path| (path, runs.clone()));
    let results = match verify::verify(&m, runs, &opts) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{model_path}: {e}");
            return ExitCode::from(2);
        }
    };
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
    let Some(args) = parse_args(
        rest,
        &["--negative"],
        &["--cover", "--max", "-o", "--model"],
    ) else {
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
    let (_, m) = match model(path, args.value("--model")) {
        Ok(x) => x,
        Err(code) => return code,
    };
    let generated = match testgen::generate_cases(&m, cover, max, args.flag("--negative")) {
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

/// A single host file can describe both the model and the implementation.
fn binding_inputs(args: &Args) -> Option<(&String, &String)> {
    match args.files.as_slice() {
        [source] if host_source(source) => Some((source, source)),
        [path, source] => Some((path, source)),
        _ => None,
    }
}

fn bind_cmd(rest: &[String]) -> ExitCode {
    let Some(args) = parse_args(rest, &[], &["-o", "--model", "--attach"]) else {
        return usage();
    };
    #[cfg(not(target_family = "wasm"))]
    if matches!(args.files.as_slice(), [path] if path.ends_with(".lucid")) {
        return attach::run(args, false);
    }
    if args.value("--attach").is_some() {
        return usage();
    }
    let (path, source) = match args.files.as_slice() {
        [path] => (path, path),
        [path, source] => (path, source),
        _ => return usage(),
    };
    let mut inputs = vec![
        std::path::PathBuf::from(source),
        std::path::PathBuf::from(path),
    ];
    #[cfg(not(target_family = "wasm"))]
    let project = if host_source(path) || std::path::Path::new(path).is_dir() {
        match project(path, args.value("--model")) {
            Ok(p) => Some(p),
            Err(code) => return code,
        }
    } else {
        None
    };
    #[cfg(not(target_family = "wasm"))]
    let merged = project.and_then(|p| {
        inputs.extend(p.files);
        let use_root = path == source
            || std::fs::canonicalize(source)
                .is_ok_and(|s| std::fs::canonicalize(&p.path).ok() == Some(s));
        use_root.then_some((p.model, p.bindings, p.path))
    });
    #[cfg(target_family = "wasm")]
    let merged: Option<(String, String, std::path::PathBuf)> = None;
    let (compiled, text, host) = if let Some((model, bindings, root)) = merged {
        (compile_source(path, model), bindings, root)
    } else {
        let text = match read(source) {
            Ok(t) => t,
            Err(code) => return code,
        };
        (model(path, args.value("--model")), text, source.into())
    };
    let (_, m) = match compiled {
        Ok(x) => x,
        Err(code) => return code,
    };
    let ext = host
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    match lucid_checker::conform::bind::generate(&m, ext, &text) {
        Err(e) => {
            eprintln!("{source}: {e}");
            ExitCode::from(2)
        }
        Ok(code) => {
            if let Some(out) = args.value("-o") {
                if std::fs::canonicalize(out).is_ok_and(|dest| {
                    inputs
                        .iter()
                        .any(|p| std::fs::canonicalize(p).as_ref().ok() == Some(&dest))
                }) {
                    eprintln!("binding output must differ from both input files");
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
    let output = match lucid_checker::conform::instrument::generate(&m, ext, &input) {
        Ok(value) => value,
        Err(e) => {
            eprintln!("{source}: {e}");
            return ExitCode::from(2);
        }
    };
    if args.flag("--check") {
        if output != input {
            eprintln!(
                "{source}: stale instrumentation, run lucid instrument {path} {source} --write"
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
    let tmp = format!("{path}.lucid-{}.tmp", std::process::id());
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

fn host_source(path: &str) -> bool {
    matches!(
        std::path::Path::new(path)
            .extension()
            .and_then(|s| s.to_str()),
        Some("java" | "kt" | "rs" | "ts" | "go")
    )
}

#[cfg(not(target_family = "wasm"))]
fn project(
    path: &str,
    selected: Option<&str>,
) -> Result<lucid_checker::conform::project::Project, ExitCode> {
    lucid_checker::conform::project::load(std::path::Path::new(path), selected).map_err(|e| {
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
        if !out.ends_with(".lucid")
            || std::fs::canonicalize(out)
                .is_ok_and(|p| std::fs::canonicalize(source).ok() == Some(p))
        {
            eprintln!("expected a separate .lucid output file");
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
