//! `qedo dap`: a debugger for models, over the Debug Adapter Protocol on
//! standard input and output. It checks a model and walks along the run that
//! breaks a rule, forwards and back. At any state the run can go on another
//! way, by hand.
use crate::expressions::{compile, constants, fits};
use qedo_checker::{
    cli::{progress_line, Gate},
    explore::{initial_states, Options},
    render, walk, Report, Verdict,
};
use serde_json::{json, Map, Value};
use session::{Program, Session, Stop};
use std::{
    io::{BufRead, Read, Write},
    path::PathBuf,
    process::ExitCode,
    sync::{
        mpsc::{sync_channel, SyncSender},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

#[path = "dap/session.rs"]
mod session;

/// The only thread of a model.
const THREAD: u64 = 1;

/// How many seconds a check may take if the editor does not say.
const LIMIT: u64 = 60;

enum Message {
    Client(Value),
    /// The editor closed the input.
    End,
    /// How far the check is.
    Progress(String),
    /// What the check found.
    Checked(Result<Vec<Report>, String>),
}

/// What the editor asked to debug.
struct Launch {
    program: String,
    source: String,
    /// The rule whose run to follow. Otherwise the first that fails.
    property: Option<String>,
    /// Values for constants that the model checks several of.
    constants: Map<String, Value>,
    /// Walk by hand, without a check.
    walk: bool,
    /// Which initial state a walk begins in.
    start: usize,
    /// Only check, as "Run without Debugging" does.
    only_check: bool,
    stop_on_entry: bool,
    seconds: u64,
}

struct Server {
    out: std::io::Stdout,
    seq: u64,
    messages: SyncSender<Message>,
    /// Lines are counted from 1 unless the editor says otherwise.
    first_line: u64,
    shows_progress: bool,
    launch: Option<Launch>,
    /// The file of the model, and the first and last line of everything that
    /// its steps do.
    program: Option<PathBuf>,
    places: Vec<(usize, usize)>,
    /// The editor has sent its breakpoints.
    configured: bool,
    /// What the check found, until the breakpoints are there too.
    checked: Option<Result<Vec<Report>, String>>,
    session: Option<Session>,
    breakpoints: Vec<usize>,
    /// Where the run stopped last, for the editor to ask.
    stop: Option<String>,
}

pub(super) fn run() -> ExitCode {
    // An editor that asks faster than it gets answers has to wait.
    let (messages, inbox) = sync_channel(64);
    let input = messages.clone();
    std::thread::spawn(move || {
        let mut stdin = std::io::stdin().lock();
        while let Some(message) = read(&mut stdin) {
            if input.send(Message::Client(message)).is_err() {
                return;
            }
        }
        let _ = input.send(Message::End);
    });
    let mut server = Server {
        out: std::io::stdout(),
        seq: 0,
        messages,
        first_line: 1,
        shows_progress: false,
        launch: None,
        program: None,
        places: vec![],
        configured: false,
        checked: None,
        session: None,
        breakpoints: vec![],
        stop: None,
    };
    for message in inbox {
        match message {
            Message::Client(request) => {
                if !server.receive(&request) {
                    break;
                }
            }
            Message::End => break,
            Message::Progress(line) => server.progress("progressUpdate", &line),
            Message::Checked(result) => {
                server.progress("progressEnd", "");
                server.checked = Some(result);
                server.begin();
            }
        }
    }
    // A check that is still running ends with the process.
    ExitCode::SUCCESS
}

/// One message: headers, an empty line and that many bytes of JSON.
fn read(input: &mut impl BufRead) -> Option<Value> {
    let mut length = 0;
    loop {
        let mut line = String::new();
        if input.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let line = line.trim();
        if line.is_empty() {
            break;
        }
        if let Some(n) = line.strip_prefix("Content-Length:") {
            length = n.trim().parse().ok()?;
        }
    }
    let mut body = Vec::new();
    input.take(length).read_to_end(&mut body).ok()?;
    serde_json::from_slice(&body).ok()
}

impl Server {
    fn send(&mut self, mut message: Value) {
        self.seq += 1;
        message["seq"] = json!(self.seq);
        let text = message.to_string();
        // An editor that has gone also closes the input.
        let _ = write!(self.out, "Content-Length: {}\r\n\r\n{text}", text.len())
            .and_then(|()| self.out.flush());
    }

    fn event(&mut self, name: &str, body: Value) {
        self.send(json!({"type": "event", "event": name, "body": body}));
    }

    fn say(&mut self, text: &str) {
        let output = format!("{}\n", text.trim_end());
        self.event("output", json!({"category": "console", "output": output}));
    }

    fn progress(&mut self, event: &str, message: &str) {
        if self.shows_progress {
            let body =
                json!({"progressId": "check", "title": "Checking the model", "message": message});
            self.event(event, body);
        }
    }

    /// Answers a request. Says whether to go on.
    fn receive(&mut self, request: &Value) -> bool {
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
                let launch = launch(arguments)?;
                self.program = full(&launch.program);
                self.places = places(&launch);
                self.launch = Some(launch);
                return Ok(json!({}));
            }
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
        let reference = arguments["variablesReference"].as_u64().unwrap_or(0) as usize;
        Ok(match command {
            "stackTrace" => {
                let all = session.frames();
                let from = arguments["startFrame"].as_u64().unwrap_or(0) as usize;
                let most = match arguments["levels"].as_u64() {
                    None | Some(0) => all.len(),
                    Some(n) => n as usize,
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
                    Some(n) => session.take(n as usize),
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
                *moved = Some(session.take(step as usize));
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
        let here = full(path).is_some_and(|path| self.program == Some(path));
        let snap = |line: u64| {
            let line = (line + 1 - self.first_line) as usize;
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

    /// Checks the model on another thread, so that the editor gets answers.
    fn check(&mut self) {
        let launch = self.launch.as_ref().expect("launched");
        if launch.walk {
            self.checked = Some(Ok(vec![]));
            return self.begin();
        }
        let source = launch.source.clone();
        let start = Instant::now();
        let limit = Duration::from_secs(launch.seconds);
        let news = Mutex::new(self.messages.clone());
        let second = Duration::from_secs(1);
        let gate = Mutex::new(Gate::new(start, second, second));
        let options = Options {
            load: Some(Arc::new(crate::loader(&launch.program))),
            stop: Some(Arc::new(move || start.elapsed() >= limit)),
            progress: Some(Arc::new(move |p| {
                if gate.lock().expect("not poisoned").due(Instant::now()) {
                    let line = progress_line(p, start.elapsed()).trim().to_string();
                    let news = news.lock().expect("not poisoned");
                    let _ = news.send(Message::Progress(line));
                }
            })),
            ..Options::all_cores()
        };
        let messages = self.messages.clone();
        self.progress("progressStart", "");
        let work = move || {
            let checked = qedo_checker::check_with(&source, &options)
                .map_err(|diagnostics| mistakes(&source, &diagnostics));
            let _ = messages.send(Message::Checked(checked));
        };
        let thread = std::thread::Builder::new().stack_size(8 << 20).spawn(work);
        thread.expect("the system allows another thread");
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
            Ok(Some(session)) => {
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
        for report in &reports {
            self.say(&render(report));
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
        let program = Program {
            path: launch.program,
            source: launch.source,
        };
        let wanted = |name: &str| {
            let plain = name.strip_prefix("scenario: ");
            let property = launch.property.as_deref();
            property.is_none_or(|p| p == name || Some(p) == plain)
        };
        let mut runs = Vec::new();
        let mut known = reports.is_empty();
        for (index, report) in reports.iter().enumerate() {
            if !fits(&report.model, &launch.constants) {
                continue;
            }
            for result in report.results.iter().filter(|r| wanted(&r.name)) {
                known = true;
                match &result.verdict {
                    Verdict::Fails(trace) if !trace.steps.is_empty() => {
                        runs.push((0, index, trace, &result.name));
                    }
                    Verdict::Witnessed(trace) if launch.property.is_some() => {
                        runs.push((1, index, trace, &result.name));
                    }
                    _ => {}
                }
            }
        }
        if !known {
            let fitting = |r: &&Report| fits(&r.model, &launch.constants);
            let error = reports.iter().filter(fitting).find_map(|r| r.error.clone());
            if let Some(why) = error {
                return Err(why);
            }
            return Err(match &launch.property {
                Some(name) => format!("the model has no rule \"{name}\" for these constants"),
                None => "the model does not check these constants".into(),
            });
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
        self.walk(program, &launch.constants, launch.start)
            .map(Some)
    }

    /// A run that has not left its initial state.
    fn walk(
        &mut self,
        program: Program,
        chosen: &Map<String, Value>,
        start: usize,
    ) -> Result<Session, String> {
        let models =
            compile(&program.path, &program.source).map_err(|d| mistakes(&program.source, &d))?;
        let mut count = 0;
        for (index, m) in models.into_iter().enumerate() {
            if !fits(&m, chosen) {
                continue;
            }
            let starts = initial_states(&m).map_err(|e| e.0.message)?;
            count = starts.len();
            if let Some(state) = starts.into_iter().nth(start) {
                let with = match constants(&m).as_str() {
                    "" => String::new(),
                    values => format!(" with {values}"),
                };
                self.say(&format!("This run{with} is yours: each step takes the first possible one, or choose another."));
                if count > 1 {
                    self.say(&format!(
                        "It begins in initial state {start} of 0..{}.",
                        count - 1
                    ));
                }
                let run = vec![walk::start(state)];
                return Ok(Session::new(program, index, m, run, None));
            }
        }
        Err(match count {
            0 => "the model has no initial state for these constants".into(),
            _ => format!(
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

fn mistakes(source: &str, diagnostics: &[qedo_core::Diagnostic]) -> String {
    let all: Vec<_> = diagnostics.iter().map(|d| d.render(source)).collect();
    format!("The model has mistakes.\n\n{}", all.join("\n\n"))
}

/// Reads what to debug. A model with mistakes is refused at once.
fn launch(arguments: &Value) -> Result<Launch, String> {
    let program = arguments["program"].as_str();
    let program = program
        .ok_or("expected `program`, a .qed file")?
        .to_string();
    let source = std::fs::read_to_string(&program).map_err(|e| format!("{program}: {e}"))?;
    compile(&program, &source).map_err(|d| mistakes(&source, &d))?;
    // The editor may run in another folder.
    let program = match std::path::absolute(&program) {
        Ok(path) => path.to_string_lossy().into_owned(),
        Err(_) => program,
    };
    Ok(Launch {
        source,
        property: arguments["property"].as_str().map(str::to_string),
        constants: arguments["constants"]
            .as_object()
            .cloned()
            .unwrap_or_default(),
        walk: arguments["walk"] == true,
        start: arguments["start"].as_u64().unwrap_or(0) as usize,
        only_check: arguments["noDebug"] == true,
        stop_on_entry: arguments["stopOnEntry"] != false,
        seconds: arguments["timeLimit"].as_u64().unwrap_or(LIMIT),
        program,
    })
}

fn full(path: &str) -> Option<PathBuf> {
    std::fs::canonicalize(path).ok()
}

/// The first and last line of everything that the steps of the model do.
fn places(launch: &Launch) -> Vec<(usize, usize)> {
    let lines = qedo_core::LineIndex::new(&launch.source);
    let models = compile(&launch.program, &launch.source).unwrap_or_default();
    let places = models.first().map(qedo_checker::places::places);
    let places = places.unwrap_or_default();
    let ranges = places.iter().flat_map(|p| p.lines(&launch.source, &lines));
    ranges.collect()
}
