//! A debugger for models. It walks along the run that breaks a rule, forwards
//! and back. At any state the run can go on another way, by hand.
//!
//! [`Debugger`] speaks the Debug Adapter Protocol. It does no I/O, starts no
//! thread and reads no clock, so that the same code works in the `qedo`
//! command and in a browser: whoever runs it is its [`Host`], passes it the
//! requests, sends its messages and does its checks.
use crate::{
    explore::{initial_states, LoadFn},
    ir::Model,
    render, walk, Report, Verdict,
};
use expressions::{compile, constants, fits};
use serde_json::{json, Map, Value};
use session::{Program, Session, Stop};
use std::path::PathBuf;

pub mod expressions;
mod session;

/// The only thread of a model.
const THREAD: u64 = 1;

/// How many seconds a check may take if the editor does not say.
const LIMIT: u64 = 60;

/// Where the debugger finds the files that an editor names.
pub trait Host {
    /// The full path of a model and its text.
    fn open(&self, program: &str) -> Result<(String, String), String>;
    /// The same for every way to write the path of one file, or nothing if
    /// there is no such file.
    fn real(&self, path: &str) -> Option<PathBuf>;
    /// Reads the files that a model names, as in
    /// [`Options::load`](crate::explore::Options::load).
    fn loader(&self, program: &str) -> Option<LoadFn>;
}

/// A check that the debugger waits for.
pub struct Check {
    /// Comes back with the answer. That of an earlier launch is ignored.
    pub id: usize,
    pub source: String,
    pub load: Option<LoadFn>,
    /// How many seconds it may take.
    pub seconds: u64,
}

/// What the editor asked to debug.
struct Launch {
    program: Program,
    /// The rule whose run to follow. Otherwise the first that fails.
    property: Option<String>,
    /// Values for constants that the model checks several of.
    constants: Map<String, Value>,
    /// Which combination of constants, by its place in the list of reports.
    model: Option<usize>,
    /// The result whose run to follow, by its place in that report.
    result: Option<usize>,
    /// Walk by hand, without a check.
    walk: bool,
    /// Which initial state a walk begins in.
    start: usize,
    /// Only check, as "Run without Debugging" does.
    only_check: bool,
    stop_on_entry: bool,
    seconds: u64,
}

/// One session with an editor. After each request, send the
/// [`messages`](Self::messages) and run the [`work`](Self::work).
pub struct Debugger {
    host: Box<dyn Host>,
    /// What to send, oldest first.
    out: Vec<Value>,
    seq: u64,
    work: Option<Check>,
    /// Lines are counted from 1 unless the editor says otherwise.
    first_line: u64,
    shows_progress: bool,
    launch: Option<Launch>,
    /// The last check, whose answer counts.
    checks: usize,
    /// The editor shows that it runs.
    checking: bool,
    /// The file of the model, and the first and last line of everything that
    /// its steps do.
    program: Option<PathBuf>,
    places: Vec<(usize, usize)>,
    /// The editor has sent its breakpoints.
    configured: bool,
    /// What the check found, until the breakpoints are there too.
    checked: Option<Result<Vec<Report>, String>>,
    shows_results: bool,
    session: Option<Session>,
    /// How many numbers of values the sessions before gave out.
    gone: usize,
    breakpoints: Vec<usize>,
    /// Where the run stopped last, for the editor to ask.
    stop: Option<String>,
}

impl Debugger {
    pub fn new(host: Box<dyn Host>) -> Debugger {
        Debugger {
            host,
            out: vec![],
            seq: 0,
            work: None,
            first_line: 1,
            shows_progress: false,
            launch: None,
            checks: 0,
            checking: false,
            program: None,
            places: vec![],
            configured: false,
            checked: None,
            shows_results: true,
            session: None,
            gone: 0,
            breakpoints: vec![],
            stop: None,
        }
    }

    /// Takes the messages to send to the editor, oldest first.
    pub fn messages(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.out)
    }

    /// Takes the check to run, if there is a new one. Its answer goes to
    /// [`checked`](Self::checked) or [`known`](Self::known).
    pub fn work(&mut self) -> Option<Check> {
        self.work.take()
    }

    /// Tells the editor how far the check is.
    pub fn progress(&mut self, id: usize, line: &str) {
        if id == self.checks {
            self.report_progress("progressUpdate", line);
        }
    }

    /// What the check found, or the mistakes in the model.
    pub fn checked(&mut self, id: usize, result: Result<Vec<Report>, String>) {
        self.found(id, result, true);
    }

    /// [`checked`](Self::checked), but does not print results that the person
    /// has already seen.
    pub fn known(&mut self, id: usize, reports: Vec<Report>) {
        self.found(id, Ok(reports), false);
    }

    fn found(&mut self, id: usize, result: Result<Vec<Report>, String>, shows: bool) {
        if id != self.checks {
            return;
        }
        self.shows_results = shows;
        self.end_progress();
        self.checked = Some(result);
        self.begin();
    }

    fn send(&mut self, mut message: Value) {
        self.seq += 1;
        message["seq"] = json!(self.seq);
        self.out.push(message);
    }

    fn event(&mut self, name: &str, body: Value) {
        self.send(json!({"type": "event", "event": name, "body": body}));
    }

    fn say(&mut self, text: &str) {
        let output = format!("{}\n", text.trim_end());
        self.event("output", json!({"category": "stdout", "output": output}));
    }

    fn end_progress(&mut self) {
        if std::mem::take(&mut self.checking) {
            self.report_progress("progressEnd", "");
        }
    }

    fn report_progress(&mut self, event: &str, message: &str) {
        if self.shows_progress {
            let body =
                json!({"progressId": "check", "title": "Checking the model", "message": message});
            self.event(event, body);
        }
    }

    /// Answers a request. Says whether to go on: not after the editor leaves,
    /// though there are still messages to send.
    pub fn receive(&mut self, request: &Value) -> bool {
        let command = request["command"].as_str().unwrap_or_default();
        let nothing = json!({});
        let arguments = match &request["arguments"] {
            Value::Null => &nothing,
            arguments => arguments,
        };
        let mut moved = None;
        let result = self.answer(command, arguments, &mut moved);
        let mut response = json!({
            "type": "response",
            "request_seq": request["seq"],
            "command": command,
            "success": result.is_ok(),
        });
        match result {
            Ok(body) => response["body"] = body,
            Err(why) => {
                response["message"] = json!(why);
                let shown = command == "launch";
                response["body"] = json!({"error": {"id": 1, "format": "{why}", "variables": {"why": why}, "showUser": shown}});
            }
        }
        let worked = response["success"] == true;
        self.send(response);
        match command {
            "launch" if worked => {
                self.event("initialized", json!({}));
                self.check();
            }
            "configurationDone" => {
                self.configured = true;
                self.begin();
            }
            "disconnect" => return false,
            "terminate" => {
                // A check that is still running leads to nothing.
                self.launch = None;
                self.event("terminated", json!({}));
            }
            _ => {}
        }
        if let Some(stop) = moved {
            self.stopped(stop, "step");
        }
        true
    }

    fn answer(
        &mut self,
        command: &str,
        arguments: &Value,
        moved: &mut Option<Stop>,
    ) -> Result<Value, String> {
        match command {
            "initialize" => {
                self.first_line = u64::from(arguments["linesStartAt1"] != false);
                self.shows_progress = arguments["supportsProgressReporting"] == true;
                return Ok(json!({
                    "supportsConfigurationDoneRequest": true,
                    "supportsEvaluateForHovers": true,
                    "supportsExceptionInfoRequest": true,
                    "supportsRestartFrame": true,
                    "supportsStepBack": true,
                    "supportsStepInTargetsRequest": true,
                    "supportsTerminateRequest": true,
                }));
            }
            "launch" => {
                let (launch, models) = self.launching(arguments)?;
                self.program = self.host.real(&launch.program.path);
                self.places = places(&launch.program.source, &models);
                self.launch = Some(launch);
                // Nothing of the launch before is left, and the answer of a
                // check that still runs is for no one.
                if let Some(session) = self.session.take() {
                    self.gone = session.numbers();
                }
                self.end_progress();
                // The first launch may come after `configurationDone`.
                if self.checks > 0 {
                    self.configured = false;
                }
                self.checks += 1;
                self.work = None;
                self.checked = None;
                self.breakpoints.clear();
                self.stop = None;
                return Ok(json!({}));
            }
            // For an editor that offers the ways to begin a walk.
            "qedo/starts" => return self.starts(arguments),
            "setBreakpoints" => return Ok(self.set_breakpoints(arguments)),
            "threads" => return Ok(json!({"threads": [{"id": THREAD, "name": "Run"}]})),
            "configurationDone"
            | "setExceptionBreakpoints"
            | "pause"
            | "disconnect"
            | "terminate" => return Ok(json!({})),
            _ => {}
        }
        let breakpoints = &self.breakpoints;
        let first_line = self.first_line;
        let session = self.session.as_mut().ok_or("nothing runs yet")?;
        let frame = || session.step(arguments["frameId"].as_u64());
        let reference = position(arguments["variablesReference"].as_u64().unwrap_or(0));
        Ok(match command {
            "stackTrace" => {
                let all = session.frames();
                let from = position(arguments["startFrame"].as_u64().unwrap_or(0));
                let most = match arguments["levels"].as_u64() {
                    None | Some(0) => all.len(),
                    Some(n) => position(n),
                };
                let total = all.len();
                let mut frames: Vec<_> = all.into_iter().skip(from).take(most).collect();
                for frame in &mut frames {
                    let line = frame["line"].as_u64().unwrap_or(0);
                    frame["line"] = json!((line + first_line).saturating_sub(1));
                }
                json!({"stackFrames": frames, "totalFrames": total})
            }
            "scopes" => {
                let step = frame()?;
                json!({"scopes": session.scopes(step)})
            }
            "variables" => json!({"variables": session.variables(reference)?}),
            "evaluate" => {
                let step = frame()?;
                let expression = arguments["expression"].as_str().unwrap_or_default();
                session.evaluate(expression, step)?
            }
            "exceptionInfo" => json!({
                "exceptionId": "Problem found",
                "description": self.stop,
                "breakMode": "always",
            }),
            "stepInTargets" => {
                let steps = session.steps(session.at());
                let target = |step: Value| {
                    let label = [&step["text"], &step["error"]].map(|t| t.as_str().unwrap_or(""));
                    let label = label.join(" ");
                    json!({"id": step["id"], "label": label.trim_end()})
                };
                let targets: Vec<_> = steps.into_iter().map(target).collect();
                json!({"targets": targets})
            }
            "next" | "stepOut" => {
                *moved = Some(session.next());
                json!({})
            }
            "stepIn" => {
                *moved = Some(match arguments["targetId"].as_u64() {
                    Some(n) => session.take(position(n)),
                    None => session.next(),
                });
                json!({})
            }
            "stepBack" => {
                *moved = Some(session.back());
                json!({})
            }
            "continue" => {
                *moved = Some(session.go(true, breakpoints));
                json!({"allThreadsContinued": true})
            }
            "reverseContinue" => {
                *moved = Some(session.go(false, breakpoints));
                json!({})
            }
            "restartFrame" => {
                let step = frame()?;
                *moved = Some(session.jump(step));
                json!({})
            }
            // For the editor's own ways to choose a step and to draw the run.
            "qedo/steps" => json!({"at": session.at(), "steps": session.steps(session.at())}),
            "qedo/take" => {
                let step = arguments["step"]
                    .as_u64()
                    .ok_or("expected `step`, a number")?;
                *moved = Some(session.take(position(step)));
                json!({})
            }
            "qedo/view" => json!({"at": session.at(), "document": session.view()}),
            _ => return Err(format!("`{command}` is not supported")),
        })
    }

    fn set_breakpoints(&mut self, arguments: &Value) -> Value {
        let none = vec![];
        let asked = arguments["breakpoints"].as_array().unwrap_or(&none);
        let path = arguments["source"]["path"].as_str().unwrap_or_default();
        let here = self
            .host
            .real(path)
            .is_some_and(|path| self.program == Some(path));
        let snap = |line: u64| {
            let line = position(line.saturating_add(1) - self.first_line);
            let steps = self.places.iter().filter(|_| here);
            // Lines without a step, such as `else:`, stand for the next one.
            let after = steps.filter(|(_, last)| *last >= line);
            after.map(|(first, _)| line.max(*first)).min()
        };
        let found: Vec<_> = asked
            .iter()
            .map(|b| snap(b["line"].as_u64().unwrap_or(0)))
            .collect();
        if here {
            self.breakpoints = found.iter().flatten().copied().collect();
        }
        let answers = found.iter().map(|line| match line {
            Some(line) => json!({"verified": true, "line": *line as u64 + self.first_line - 1}),
            None => json!({"verified": false, "message": "No step of the model is here."}),
        });
        json!({"breakpoints": answers.collect::<Vec<_>>()})
    }

    /// Asks the host for a check, unless the person walks by hand.
    fn check(&mut self) {
        let launch = self.launch.as_ref().expect("launched");
        if launch.walk {
            self.checked = Some(Ok(vec![]));
            return self.begin();
        }
        self.work = Some(Check {
            id: self.checks,
            source: launch.program.source.clone(),
            load: launch.program.load.clone(),
            seconds: launch.seconds,
        });
        self.checking = true;
        self.report_progress("progressStart", "");
    }

    /// Shows the first state, once the check and the editor are ready.
    fn begin(&mut self) {
        if !self.configured {
            return;
        }
        let Some(checked) = self.checked.take() else {
            return;
        };
        let Some(launch) = self.launch.take() else {
            return;
        };
        let stop_on_entry = launch.stop_on_entry;
        match self.choose(launch, checked) {
            Ok(Some(mut session)) => {
                session.follow(self.gone);
                let session = self.session.insert(session);
                let stop = match stop_on_entry {
                    true => session.jump(0),
                    false => session.begin(&self.breakpoints),
                };
                self.stopped(stop, "entry");
            }
            Ok(None) => self.event("terminated", json!({})),
            Err(why) => {
                let output = format!("{}\n", why.trim_end());
                self.event("output", json!({"category": "stderr", "output": output}));
                self.event("exited", json!({"exitCode": 2}));
                self.event("terminated", json!({}));
            }
        }
    }

    /// The run to walk along, if there is something to walk along.
    fn choose(
        &mut self,
        launch: Launch,
        checked: Result<Vec<Report>, String>,
    ) -> Result<Option<Session>, String> {
        let reports = checked?;
        if self.shows_results {
            for report in &reports {
                self.say(&render(report));
            }
        }
        if launch.only_check {
            let code = match () {
                () if reports.iter().any(Report::breaks) => 1,
                () if reports.iter().any(Report::cut_short) => 3,
                () => 0,
            };
            self.event("exited", json!({"exitCode": code}));
            return Ok(None);
        }
        let program = launch.program;
        let wanted = |name: &str| {
            let plain = name.strip_prefix("scenario: ");
            let property = launch.property.as_deref();
            property.is_none_or(|p| p == name || Some(p) == plain)
        };
        let mut runs = Vec::new();
        let mut known = reports.is_empty();
        for (index, report) in reports.iter().enumerate() {
            if !asked(launch.model, index) || !fits(&report.model, &launch.constants) {
                continue;
            }
            let results = report.results.iter().enumerate();
            let results = results.filter(|(n, r)| asked(launch.result, *n) && wanted(&r.name));
            for (_, result) in results {
                known = true;
                match &result.verdict {
                    Verdict::Fails(trace) if !trace.steps.is_empty() => {
                        runs.push((0, index, trace, &result.name));
                    }
                    Verdict::Witnessed(trace)
                        if launch.property.is_some() || launch.result.is_some() =>
                    {
                        runs.push((1, index, trace, &result.name));
                    }
                    _ => {}
                }
            }
        }
        if !known {
            let fitting = reports.iter().enumerate().filter(|(index, r)| {
                asked(launch.model, *index) && fits(&r.model, &launch.constants)
            });
            let error = fitting.map(|(_, r)| r).find_map(|r| r.error.clone());
            if let Some(why) = error {
                return Err(why);
            }
            if launch.result.is_some() {
                return Err("the check has no such result".into());
            }
            return Err(match &launch.property {
                Some(name) => format!("the model has no rule \"{name}\" for these constants"),
                None => "the model does not check these constants".into(),
            });
        }
        // Never another run than the one that was asked for.
        if launch.result.is_some() && !launch.walk && runs.is_empty() {
            return Err("this result has no run to follow".into());
        }
        // A run that breaks the rule rather than one that shows it.
        if let Some(&(kind, index, trace, name)) = runs.iter().min_by_key(|run| run.0) {
            let what = ["breaks", "shows"][kind];
            let model = reports[index].model.clone();
            let with = match constants(&model).as_str() {
                "" => String::new(),
                values => format!(" with {values}"),
            };
            self.say(&format!("This run {what} \"{name}\"{with}."));
            let run = walk::replay(&model, trace);
            return Ok(Some(Session::new(program, index, model, run, Some(trace))));
        }
        let run = self.walk(program, launch.model, &launch.constants, launch.start);
        run.map(Some)
    }

    /// A run that has not left its initial state.
    fn walk(
        &mut self,
        program: Program,
        model: Option<usize>,
        chosen: &Map<String, Value>,
        start: usize,
    ) -> Result<Session, String> {
        let models = compile(&program.source, program.load.as_ref())
            .map_err(|d| mistakes(&program.source, &d))?;
        let mut count = None;
        for (index, m) in models.into_iter().enumerate() {
            if !asked(model, index) || !fits(&m, chosen) {
                continue;
            }
            let starts = initial_states(&m).map_err(|e| e.0.message)?;
            let all = starts.len();
            count = Some(all);
            if let Some(state) = starts.into_iter().nth(start) {
                let with = match constants(&m).as_str() {
                    "" => String::new(),
                    values => format!(" with {values}"),
                };
                self.say(&format!("This run{with} is yours: each step takes the first possible one, or choose another."));
                if all > 1 {
                    self.say(&format!(
                        "It begins in initial state {start} of 0..{}.",
                        all - 1
                    ));
                }
                let run = vec![walk::start(state)];
                return Ok(Session::new(program, index, m, run, None));
            }
        }
        Err(match count {
            None => "the model does not check these constants".into(),
            Some(0) => "the model has no initial state for these constants".into(),
            Some(count) => format!(
                "`start` is {start}, but the initial states are 0 to {}",
                count - 1
            ),
        })
    }

    fn stopped(&mut self, stop: Stop, reason: &str) {
        let mut body = json!({
            "reason": reason,
            "threadId": THREAD,
            "allThreadsStopped": true,
        });
        self.stop = None;
        match stop {
            Stop::Step => {}
            Stop::Breakpoint => body["reason"] = json!("breakpoint"),
            Stop::Stays(why) => self.say(&why),
            Stop::Trouble(why) => {
                self.say(&why);
                body["reason"] = json!("exception");
                body["description"] = json!("Paused on a problem");
                body["text"] = json!(why);
                self.stop = Some(why);
            }
        }
        self.event("stopped", body);
    }
}

/// The mistakes in a model as text.
pub fn mistakes(source: &str, diagnostics: &[qedo_core::Diagnostic]) -> String {
    let all: Vec<_> = diagnostics.iter().map(|d| d.render(source)).collect();
    format!("The model has mistakes.\n\n{}", all.join("\n\n"))
}

/// Whether something is the one that was asked for, if one was.
fn asked(place: Option<usize>, index: usize) -> bool {
    place.is_none_or(|place| place == index)
}

/// A number too large for this machine stands for no position at all, and
/// never for another one, as cutting it to 32 bits would.
fn position(n: u64) -> usize {
    usize::try_from(n).unwrap_or(usize::MAX)
}

/// A place in a list, if there is one. Something else is not taken for none.
fn place(arguments: &Value, name: &str) -> Result<Option<usize>, String> {
    match &arguments[name] {
        Value::Null => Ok(None),
        n => match n.as_u64() {
            Some(n) => Ok(Some(position(n))),
            None => Err(format!("`{name}` must be a whole number from 0, not {n}")),
        },
    }
}

impl Debugger {
    /// Opens the model that a request names. One with mistakes is refused.
    fn open(&self, arguments: &Value) -> Result<(Program, Vec<Model>), String> {
        let program = arguments["program"].as_str();
        let program = program.ok_or("expected `program`, a .qed file")?;
        let (path, source) = self.host.open(program)?;
        let load = self.host.loader(&path);
        let models = compile(&source, load.as_ref()).map_err(|d| mistakes(&source, &d))?;
        Ok((Program { path, source, load }, models))
    }

    /// Reads what to debug.
    fn launching(&self, arguments: &Value) -> Result<(Launch, Vec<Model>), String> {
        let (program, models) = self.open(arguments)?;
        let launch = Launch {
            program,
            property: arguments["property"].as_str().map(str::to_string),
            constants: arguments["constants"]
                .as_object()
                .cloned()
                .unwrap_or_default(),
            model: place(arguments, "model")?,
            result: place(arguments, "result")?,
            walk: arguments["walk"] == true,
            start: position(arguments["start"].as_u64().unwrap_or(0)),
            only_check: arguments["noDebug"] == true,
            stop_on_entry: arguments["stopOnEntry"] != false,
            seconds: arguments["timeLimit"].as_u64().unwrap_or(LIMIT),
        };
        Ok((launch, models))
    }

    /// The constants of each combination, and how many states a walk can
    /// begin in.
    fn starts(&self, arguments: &Value) -> Result<Value, String> {
        let (_, models) = self.open(arguments)?;
        let start = |m: &Model| {
            let count = initial_states(m).map_or(0, |states| states.len());
            json!({"constants": constants(m), "starts": count})
        };
        Ok(json!({"models": models.iter().map(start).collect::<Vec<_>>()}))
    }
}

/// The first and last line of everything that the steps of the model do.
fn places(source: &str, models: &[Model]) -> Vec<(usize, usize)> {
    let lines = qedo_core::LineIndex::new(source);
    let places = models.first().map(crate::places::places);
    let places = places.unwrap_or_default();
    let ranges = places.iter().flat_map(|p| p.lines(source, &lines));
    ranges.collect()
}
