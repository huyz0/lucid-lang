//! `qedo dap`: the [debugger](qedo_checker::debug) over the Debug Adapter
//! Protocol on standard input and output, with checks on another thread.
use qedo_checker::{
    cli::{progress_line, Gate},
    debug::{Check, Debugger, Host},
    explore::{LoadFn, Options},
    Report,
};
use serde_json::Value;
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

enum Message {
    Client(Value),
    /// The editor closed the input.
    End,
    /// How far the check is.
    Progress(usize, String),
    /// What the check found.
    Checked(usize, Result<Vec<Report>, String>),
}

/// The files of this computer.
struct Disk;

impl Host for Disk {
    fn open(&self, program: &str) -> Result<(String, String), String> {
        let source = std::fs::read_to_string(program).map_err(|e| format!("{program}: {e}"))?;
        // The editor may run in another folder.
        let path = match std::path::absolute(program) {
            Ok(path) => path.to_string_lossy().into_owned(),
            Err(_) => program.to_string(),
        };
        Ok((path, source))
    }

    fn real(&self, path: &str) -> Option<PathBuf> {
        std::fs::canonicalize(path).ok()
    }

    fn loader(&self, program: &str) -> Option<LoadFn> {
        Some(Arc::new(crate::loader(program)))
    }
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
    let mut debugger = Debugger::new(Box::new(Disk));
    for message in inbox {
        let more = match message {
            Message::Client(request) => debugger.receive(&request),
            Message::End => false,
            Message::Progress(id, line) => {
                debugger.progress(id, &line);
                true
            }
            Message::Checked(id, result) => {
                debugger.checked(id, result);
                true
            }
        };
        debugger.messages().iter().for_each(send);
        if let Some(work) = debugger.work() {
            check(work, messages.clone());
        }
        if !more {
            break;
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

fn send(message: &Value) {
    let text = message.to_string();
    let mut out = std::io::stdout();
    // An editor that has gone also closes the input.
    let _ = write!(out, "Content-Length: {}\r\n\r\n{text}", text.len()).and_then(|()| out.flush());
}

/// Checks a model on another thread, so that the editor gets answers.
fn check(work: Check, messages: SyncSender<Message>) {
    let id = work.id;
    let start = Instant::now();
    let limit = Duration::from_secs(work.seconds);
    let news = Mutex::new(messages.clone());
    let second = Duration::from_secs(1);
    let gate = Mutex::new(Gate::new(start, second, second));
    let options = Options {
        load: work.load,
        stop: Some(Arc::new(move || start.elapsed() >= limit)),
        progress: Some(Arc::new(move |p| {
            if gate.lock().expect("not poisoned").due(Instant::now()) {
                let line = progress_line(p, start.elapsed()).trim().to_string();
                let news = news.lock().expect("not poisoned");
                let _ = news.send(Message::Progress(id, line));
            }
        })),
        ..Options::all_cores()
    };
    let work = move || {
        let checked = qedo_checker::check_with(&work.source, &options)
            .map_err(|diagnostics| qedo_checker::debug::mistakes(&work.source, &diagnostics));
        let _ = messages.send(Message::Checked(id, checked));
    };
    let thread = std::thread::Builder::new().stack_size(8 << 20).spawn(work);
    thread.expect("the system allows another thread");
}
