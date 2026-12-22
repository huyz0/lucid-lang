//! What an agent can do: check a model, walk through it, prove it for every
//! size, compare logs with it and read about the language.
use super::guide;
use qedo_checker::{
    cli::{progress_line, Gate},
    explore::{self, Options},
    report::{changes, render},
    walk, Report, Verdict,
};
use serde_json::{json, Map, Value};
use std::{
    io::Read,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

/// One call of a tool.
pub(super) struct Job {
    pub(super) arguments: Map<String, Value>,
    /// Set when the client no longer wants the answer.
    pub(super) stop: Arc<AtomicBool>,
    /// Names the call in progress messages, if the client wants them.
    pub(super) token: Option<Value>,
}

/// The text for the agent, or what it should correct.
type Outcome = Result<String, String>;

pub(super) fn find(name: &str) -> Option<fn(&Job) -> Outcome> {
    Some(match name {
        "check" => check,
        "explore" => explore,
        "prove" => prove,
        "verify" => verify,
        "guide" => guide,
        _ => return None,
    })
}

pub(super) fn list() -> Value {
    let path = json!({"type": "string", "description": "A .qed file"});
    let source = json!({"type": "string", "description": "The text of a model, instead of `path`"});
    let count = |about: &str| json!({"type": "integer", "minimum": 1, "description": about});
    let tool = |name: &str, title: &str, about: &str, required: &[&str], properties: Value| {
        json!({
            "name": name,
            "title": title,
            "description": about,
            "inputSchema": {
                "type": "object",
                "properties": properties,
                "required": required,
                "additionalProperties": false,
            },
            "annotations": {"readOnlyHint": true, "openWorldHint": false},
        })
    };
    json!([
        tool(
            "check",
            "Check a model",
            "Explores every reachable state of a Qedo model and says which rules hold. \
             A rule that fails comes with the shortest run that breaks it. \
             The first line is the verdict. Mistakes in the model come back with their line. \
             Read `guide` before you write a model.",
            &[],
            json!({
                "path": path,
                "source": source,
                "time_limit": count("Stop after this many seconds and report what was found. 60 if left out."),
                "max_states": count("Stop after this many states, instead of the model's own limit"),
                "simulate": count("Follow this many random runs instead of every state. For models that are too large: a pass proves nothing."),
                "seed": {"type": "integer", "minimum": 0, "description": "Picks the random runs of `simulate`"},
                "witnesses": {"type": "boolean", "description": "Also show the run that reaches each `possible` rule and scenario"},
            }),
        ),
        tool(
            "explore",
            "Walk through a model",
            "Follows one run of a Qedo model, step by step. Shows the state after `steps`, the rules \
             that the run has just broken, and a numbered list of the steps that are possible next. \
             Call it again with one more number to go on. Use it to understand a model, to try \
             an idea, or to see why a step is not possible.",
            &[],
            json!({
                "path": path,
                "source": source,
                "steps": {
                    "type": "array",
                    "items": {"type": "integer", "minimum": 0},
                    "description": "The number chosen at each step so far. Empty for the initial state.",
                },
                "start": {"type": "integer", "minimum": 0, "description": "Which initial state, if there are several. 0 if left out."},
                "show": {
                    "type": "array",
                    "items": {"type": "string"},
                    "description": "Expressions of the model to work out in the last state, such as `len(queue)`",
                },
            }),
        ),
        tool(
            "prove",
            "Prove rules for every size",
            "Tries to prove the rules of a model for any number of actors, not only the number that it \
             names. Needs the solver z3. NOT PROVED does not mean that a rule is wrong: it shows a \
             state that needs another rule to exclude it.",
            &["path"],
            json!({
                "path": path,
                "timeout": count("Seconds for each question to the solver. 10 if left out."),
            }),
        ),
        tool(
            "verify",
            "Check logs of real code",
            "Checks that logged runs of a program follow a model. The logs hold one JSON record for \
             each step. The page `conformance` of `guide` describes them.",
            &["path", "logs"],
            json!({
                "path": path,
                "logs": {"type": "array", "items": {"type": "string"}, "minItems": 1, "description": "Log files"},
                "gap": {"type": "integer", "minimum": 0, "description": "How many steps the logs may leave out between two records. 0 if left out."},
            }),
        ),
        tool(
            "guide",
            "Learn the Qedo language",
            "Pages about the Qedo language, with examples. Without `page`, gives the first page and a \
             list of the others. Qedo is new, so do not guess its syntax.",
            &[],
            json!({
                "page": {"type": "string", "description": "A name from the list, such as `properties` or `examples/peterson`"},
            }),
        ),
    ])
}

/// Refuses arguments that the tool does not have, so that a wrong name is
/// not mistaken for a setting that took effect.
fn known(job: &Job, names: &[&str]) -> Result<(), String> {
    match job.arguments.keys().find(|k| !names.contains(&k.as_str())) {
        Some(other) => Err(format!(
            "there is no argument `{other}`; expected {}",
            names.join(", ")
        )),
        None => Ok(()),
    }
}

impl Job {
    /// An argument, if it is there and of the right kind.
    fn get<T>(
        &self,
        name: &str,
        kind: &str,
        read: impl Fn(&Value) -> Option<T>,
    ) -> Result<Option<T>, String> {
        match self.arguments.get(name) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => match read(v) {
                Some(v) => Ok(Some(v)),
                None => Err(format!("`{name}` must be {kind}, not {v}")),
            },
        }
    }

    fn text(&self, name: &str) -> Result<Option<String>, String> {
        self.get(name, "text", |v| v.as_str().map(str::to_string))
    }

    fn number(&self, name: &str, least: u64) -> Result<Option<u64>, String> {
        self.get(name, &format!("a whole number from {least}"), |v| {
            v.as_u64().filter(|n| *n >= least)
        })
    }

    fn list<T>(
        &self,
        name: &str,
        kind: &str,
        read: impl Fn(&Value) -> Option<T>,
    ) -> Result<Vec<T>, String> {
        let list = self.get(name, kind, |v| v.as_array()?.iter().map(&read).collect())?;
        Ok(list.unwrap_or_default())
    }

    fn texts(&self, name: &str) -> Result<Vec<String>, String> {
        self.list(name, "a list of texts", |v| v.as_str().map(str::to_string))
    }

    fn path(&self) -> Result<String, String> {
        let path = self.text("path")?;
        path.ok_or_else(|| "expected `path`, a .qed file".into())
    }

    /// The path of the model, empty for a text, and its source.
    fn model(&self) -> Result<(String, String), String> {
        match (self.text("path")?, self.text("source")?) {
            (Some(path), None) => match std::fs::read_to_string(&path) {
                Ok(source) => Ok((path, source)),
                Err(e) => Err(format!("{path}: {e}")),
            },
            (None, Some(source)) => Ok((String::new(), source)),
            _ => Err("expected either `path` or `source`".into()),
        }
    }

    fn cancelled(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

fn mistakes(source: &str, diagnostics: &[qedo_core::Diagnostic]) -> String {
    let all: Vec<_> = diagnostics.iter().map(|d| d.render(source)).collect();
    format!("The model has mistakes.\n\n{}", all.join("\n\n"))
}

fn check(job: &Job) -> Outcome {
    known(
        job,
        &[
            "path",
            "source",
            "time_limit",
            "max_states",
            "simulate",
            "seed",
            "witnesses",
        ],
    )?;
    let (path, source) = job.model()?;
    let start = Instant::now();
    let limit = Duration::from_secs(job.number("time_limit", 1)?.unwrap_or(60));
    let runs = job.number("simulate", 1)?;
    let stop = job.stop.clone();
    let mut options = Options {
        engine: runs.map(|_| qedo_checker::ir::Engine::Simulate),
        runs: runs.map(|n| n as usize),
        seed: job.number("seed", 0)?,
        max_states: job.number("max_states", 1)?.map(|n| n as usize),
        load: Some(Arc::new(crate::loader(&path))),
        stop: Some(Arc::new(move || {
            start.elapsed() >= limit || stop.load(Ordering::Relaxed)
        })),
        ..Options::all_cores()
    };
    if let Some(token) = job.token.clone() {
        let second = Duration::from_secs(1);
        let gate = Mutex::new(Gate::new(start, second, second));
        options.progress = Some(Arc::new(move |p| {
            let now = Instant::now();
            if gate.lock().expect("not poisoned").due(now) {
                super::send(&json!({
                    "jsonrpc": "2.0",
                    "method": "notifications/progress",
                    "params": {
                        "progressToken": token,
                        "progress": p.states,
                        "message": progress_line(p, now - start).trim(),
                    },
                }));
            }
        }));
    }
    let witnesses = job.get("witnesses", "true or false", Value::as_bool)?;
    let mut reports = qedo_checker::check_with(&source, &options)
        .map_err(|diagnostics| mistakes(&source, &diagnostics))?;
    let mut out = format!("{}\n", verdict(&reports));
    for report in &mut reports {
        if witnesses != Some(true) {
            for result in &mut report.results {
                if let Verdict::Witnessed(_) = result.verdict {
                    result.verdict = Verdict::Holds;
                }
            }
        }
        out.push('\n');
        out.push_str(&render(report));
    }
    Ok(shorten(&out))
}

/// The answer in one line, so that a pass is never read out of an
/// incomplete check.
fn verdict(reports: &[Report]) -> &'static str {
    let failed = |r: &Report| {
        let mut verdicts = r.results.iter().map(|x| &x.verdict);
        r.error.is_some() || verdicts.any(|v| matches!(v, Verdict::Fails(_)))
    };
    if reports.iter().any(failed) {
        "FAILS: at least one rule is broken."
    } else if reports.iter().all(|r| r.all_hold() && !r.limits.any()) {
        "HOLDS: every rule holds in every reachable state."
    } else {
        "NOT DECIDED: nothing failed, but not everything was checked. This proves nothing."
    }
}

/// Leaves out the middle of a very long answer.
fn shorten(text: &str) -> String {
    const KEEP: usize = 150;
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() <= 2 * KEEP {
        return text.to_string();
    }
    let cut = lines.len() - 2 * KEEP;
    format!(
        "{}\n    … {cut} lines left out …\n{}\n",
        lines[..KEEP].join("\n"),
        lines[KEEP + cut..].join("\n")
    )
}

/// The name of the view group that holds the expressions to show.
const SHOWN: &str = "QedoShown";

fn explore(job: &Job) -> Outcome {
    known(job, &["path", "source", "steps", "start", "show"])?;
    let (path, source) = job.model()?;
    let steps = job.list("steps", "a list of whole numbers", |v| {
        v.as_u64().map(|n| n as usize)
    })?;
    let show = job.texts("show")?;
    let index = job.number("start", 0)?.unwrap_or(0) as usize;
    let compiled = |source: &str| {
        let parsed = qedo_core::refine::parse(source, Some(&crate::loader(&path)));
        match parsed.has_errors() {
            true => Err(mistakes(source, &parsed.diagnostics)),
            false => qedo_checker::compile::compile(source, &parsed.model)
                .map_err(|diagnostics| mistakes(source, &diagnostics)),
        }
    };
    let mut models = compiled(&source)?;
    if !show.is_empty() {
        // The model itself is right, so a mistake is in the expressions.
        let mut more = source.clone();
        more.push_str("\nview:\n");
        for (i, e) in show.iter().enumerate() {
            if e.contains(['\n', '\r', '#']) || e.trim().is_empty() {
                return Err(format!("`show` takes expressions of one line, not `{e}`"));
            }
            more.push_str(&format!("    group {SHOWN}{i} = ({e})\n"));
        }
        models = compiled(&more).map_err(|e| e.replacen("The model", "`show`", 1))?;
    }
    let m = models.swap_remove(0);
    let starts = explore::initial_states(&m).map_err(|e| e.0.message)?;
    let count = starts.len();
    let Some(state) = starts.into_iter().nth(index) else {
        return Err(format!(
            "`start` is {index}, but the model has {count} initial states"
        ));
    };
    let mut out = String::new();
    if !m.sweep.is_empty() {
        let constants = m.sweep.iter().map(|(n, v)| format!("{n} = {}", m.show(v)));
        let constants: Vec<_> = constants.collect();
        out.push_str(&format!("This run uses {}.\n", constants.join(", ")));
    }
    if count > 1 {
        out.push_str(&format!("Initial state {index} of 0..{}.\n", count - 1));
    }
    out.push_str("The run so far:\n  initial state\n");
    let mut run = vec![walk::start(state)];
    let mut choices = walk::choices(&m, &run[0].state);
    for (i, &n) in steps.iter().enumerate() {
        let possible = choices.len();
        let Some(choice) = choices.into_iter().nth(n) else {
            let last = match possible {
                0 => "no step is possible".into(),
                n => format!("the possible steps are 0 to {}", n - 1),
            };
            return Err(format!("step {i} of `steps` is {n}, but there {last}"));
        };
        let taken = choice
            .result
            .map_err(|why| format!("step {i} of `steps`, {}, goes wrong: {why}", choice.text))?;
        let change = changes(&m, Some(&run[i].state), &taken.state);
        out.push_str(&format!("  [{n}] {}{}\n", choice.text, after(&change)));
        run.push(taken);
        choices = walk::choices(&m, &run[i + 1].state);
    }
    let state = &run[steps.len()].state;
    out.push_str("\nState now:\n");
    for line in changes(&m, None, state) {
        out.push_str(&format!("  {line}\n"));
    }
    for (e, i) in show.iter().zip(0..) {
        let group = format!("{SHOWN}{i}");
        let (_, levels) = m
            .view_groups
            .iter()
            .find(|(n, _)| *n == group)
            .expect("added");
        let env = qedo_checker::eval::Env::new(&m, state);
        let value = match qedo_checker::eval::eval(&env, &levels[0], &mut vec![]) {
            Ok(v) => m.show(&v),
            Err(e) => format!("error: {}", e.message),
        };
        out.push_str(&format!("  {e} is {value}\n"));
    }
    let broken = walk::broken(&m, &run);
    if !broken.is_empty() {
        out.push_str(&format!("\nBroken here: {}\n", broken.join("; ")));
    }
    if choices.is_empty() {
        out.push_str(match explore::legit_end(&m, state) {
            true => "\nThe run ends here, in a finished state.\n",
            false => "\nNo step is possible, and this is not a finished state (a deadlock).\n",
        });
        return Ok(out);
    }
    out.push_str("\nPossible next steps:\n");
    for (n, choice) in choices.iter().enumerate() {
        let effect = match &choice.result {
            Ok(taken) => after(&changes(&m, Some(state), &taken.state)),
            Err(why) => format!(" goes wrong: {why}"),
        };
        out.push_str(&format!("  [{n}] {}{effect}\n", choice.text));
    }
    Ok(out)
}

fn after(changes: &[String]) -> String {
    match changes {
        [] => String::new(),
        _ => format!(": {}", changes.join(", ")),
    }
}

/// Runs another command of `qedo`, so that a call that is cancelled ends at
/// once. The exit code says what was found, and 2 that nothing was.
fn command(job: &Job, args: &[String]) -> Outcome {
    let program = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut out = child.stdout.take().expect("piped");
    let mut err = child.stderr.take().expect("piped");
    let errors = std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = err.read_to_end(&mut text);
        text
    });
    let output = std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = out.read_to_end(&mut text);
        text
    });
    let status = loop {
        if job.cancelled() {
            let _ = child.kill();
        }
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let read = |t: std::thread::JoinHandle<Vec<u8>>| {
        String::from_utf8_lossy(&t.join().unwrap_or_default()).into_owned()
    };
    let (output, errors) = (read(output), read(errors));
    let text = shorten(&format!("{output}{errors}"));
    match status.code() {
        Some(0..=1) => Ok(text),
        // Rules that were not proved are an answer too.
        Some(2) if errors.is_empty() => Ok(text),
        Some(2) => Err(text),
        _ => Err(format!("qedo {}: {status}\n{text}", args[0])),
    }
}

/// Keeps a path from being read as an option.
fn file(path: String) -> String {
    match path.starts_with('-') {
        true => format!("./{path}"),
        false => path,
    }
}

fn prove(job: &Job) -> Outcome {
    known(job, &["path", "timeout"])?;
    let mut args = vec!["induct".to_string(), file(job.path()?)];
    if let Some(seconds) = job.number("timeout", 1)? {
        args.extend([
            "--timeout-ms".into(),
            seconds.saturating_mul(1000).to_string(),
        ]);
    }
    command(job, &args)
}

fn verify(job: &Job) -> Outcome {
    known(job, &["path", "logs", "gap"])?;
    let mut args = vec!["verify".to_string(), file(job.path()?)];
    let logs = job.texts("logs")?;
    if logs.is_empty() {
        return Err("expected `logs`, a list of log files".into());
    }
    args.extend(logs.into_iter().map(file));
    if let Some(gap) = job.number("gap", 0)? {
        args.extend(["--gap".into(), gap.to_string()]);
    }
    command(job, &args)
}

fn guide(job: &Job) -> Outcome {
    known(job, &["page"])?;
    let Some(name) = job.text("page")? else {
        let first = guide::page("start").expect("the first page");
        return Ok(format!(
            "{first}\n## Pages of this guide\n\n{}",
            guide::contents()
        ));
    };
    match guide::page(&name) {
        Some(text) => Ok(text.to_string()),
        None => Err(format!(
            "there is no page `{name}`\n\n{}",
            guide::contents()
        )),
    }
}
