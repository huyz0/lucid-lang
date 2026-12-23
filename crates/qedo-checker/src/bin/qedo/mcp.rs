//! `qedo mcp`: a server that lets AI agents check and explore models, over
//! the Model Context Protocol on standard input and output.
//!
//! It speaks the current revision, in which every request says its protocol
//! version, and the earlier ones that begin with `initialize`. Each tool runs
//! on its own thread, so a long check blocks nothing and can be cancelled.
use serde_json::{json, Map, Value};
use std::{
    collections::{hash_map::Entry, HashMap},
    io::{BufRead, Write},
    process::ExitCode,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{channel, Sender},
        Arc, LazyLock, Mutex,
    },
    time::Duration,
};

#[path = "mcp/guide.rs"]
mod guide;
#[path = "mcp/tools.rs"]
mod tools;

/// The revision without a handshake.
const MODERN: &str = "2026-07-28";
/// Revisions that begin with `initialize`, newest first.
const LEGACY: [&str; 2] = ["2025-11-25", "2025-06-18"];

const VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";
const CAPABILITIES_KEY: &str = "io.modelcontextprotocol/clientCapabilities";
const SERVER_KEY: &str = "io.modelcontextprotocol/serverInfo";

const INVALID_REQUEST: i32 = -32600;
const NO_METHOD: i32 = -32601;
const INVALID_PARAMS: i32 = -32602;
const PARSE: i32 = -32700;
const UNSUPPORTED_VERSION: i32 = -32022;
/// A missing resource, in the earlier revisions.
const NOT_FOUND: i32 = -32002;

const INSTRUCTIONS: &str = "Qedo checks models of concurrent and distributed designs. \
Its language is new, so call `guide` before you write a model. Then call `check`, and \
`explore` to follow single runs. A rule that fails comes with the shortest run that breaks it.";

/// How long calls may still take when the client has closed the input, in
/// hundredths of a second.
const GRACE: usize = 200;

/// `qedo mcp --child …`: another command of `qedo`, run for the server.
pub(super) const CHILD: &str = "--child";

/// Tools read a large model with deep expressions, as the command does on
/// its main thread.
const STACK: usize = 8 << 20;

struct Failure {
    code: i32,
    message: String,
    data: Option<Value>,
}

fn failure(code: i32, message: impl Into<String>) -> Failure {
    Failure {
        code,
        message: message.into(),
        data: None,
    }
}

/// Calls that are still running, by request id, and how to stop them.
type Running = Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>;

/// Messages that the client has not taken yet.
static UNREAD: AtomicUsize = AtomicUsize::new(0);

/// The thread that writes, so that a client that reads slowly holds up
/// nothing else.
static WRITER: LazyLock<Sender<String>> = LazyLock::new(|| {
    let (sender, messages) = channel::<String>();
    std::thread::spawn(move || {
        let mut out = std::io::stdout();
        for message in messages {
            // A client that has gone also closes standard input, which ends
            // the server.
            let _ = writeln!(out, "{message}").and_then(|()| out.flush());
            UNREAD.fetch_sub(1, Ordering::SeqCst);
        }
    });
    sender
});

fn send(message: &Value) {
    UNREAD.fetch_add(1, Ordering::SeqCst);
    WRITER
        .send(message.to_string())
        .expect("the thread runs as long as the server");
}

fn answer(id: &Value, result: Result<Value, Failure>) {
    let mut message = json!({"jsonrpc": "2.0"});
    if !id.is_null() {
        message["id"] = id.clone();
    }
    match result {
        Ok(result) => message["result"] = result,
        Err(e) => {
            message["error"] = json!({"code": e.code, "message": e.message});
            if let Some(data) = e.data {
                message["error"]["data"] = data;
            }
        }
    }
    send(&message);
}

fn server() -> Value {
    json!({"name": "qedo", "title": "Qedo", "version": env!("CARGO_PKG_VERSION")})
}

fn capabilities() -> Value {
    json!({"tools": {}, "resources": {}})
}

pub(super) fn run() -> ExitCode {
    let mut input = std::io::stdin().lock();
    let running = Running::default();
    let mut greeted = false;
    let mut line = Vec::new();
    loop {
        line.clear();
        match input.read_until(b'\n', &mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(e) => {
                eprintln!("qedo mcp: {e}");
                return ExitCode::FAILURE;
            }
        }
        if line.trim_ascii().is_empty() {
            continue;
        }
        let Ok(message) = serde_json::from_slice::<Value>(&line) else {
            answer(
                &Value::Null,
                Err(failure(PARSE, "expected one JSON message per line")),
            );
            continue;
        };
        receive(message, &mut greeted, &running);
    }
    // Quick calls may still answer. The process ends without waiting for the
    // others, and with it the commands they started.
    finished(&running);
    ExitCode::SUCCESS
}

/// Waits until every call is answered, but not long.
fn finished(running: &Running) {
    for _ in 0..GRACE {
        let idle = running.lock().expect("not poisoned").is_empty();
        if idle && UNREAD.load(Ordering::SeqCst) == 0 {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Ends this process, with the solvers that it started, once its standard
/// input ends. The server holds the other end, so that happens when it stops
/// the call and also when it is killed.
pub(super) fn end_with_parent() {
    std::thread::spawn(|| {
        let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
        // The process leads its own group.
        #[cfg(unix)]
        let _ = std::process::Command::new("kill")
            .args(["-KILL", "--", &format!("-{}", std::process::id())])
            .status();
        std::process::exit(1);
    });
}

/// Handles one message. A tool call goes on in its own thread.
fn receive(message: Value, greeted: &mut bool, running: &Running) {
    let mut message = match message {
        Value::Object(message) => message,
        _ => Map::new(),
    };
    let params = match message.remove("params") {
        Some(Value::Object(params)) => params,
        _ => Map::new(),
    };
    let id = message.remove("id");
    let valid = id.as_ref().is_none_or(|id| id.is_string() || id.is_i64());
    let method = message.get("method").and_then(Value::as_str);
    let (Some(method), true) = (method, valid) else {
        let error = "expected a `method`, and an `id` that is text or a whole number";
        let id = id.filter(|_| valid).unwrap_or_default();
        return answer(&id, Err(failure(INVALID_REQUEST, error)));
    };
    let Some(id) = id else {
        if method == "notifications/cancelled" {
            let key = params.get("requestId").unwrap_or(&Value::Null).to_string();
            if let Some(stop) = running.lock().expect("not poisoned").get(&key) {
                stop.store(true, Ordering::Relaxed);
            }
        }
        return;
    };
    let modern = match era(method, &params, *greeted) {
        Ok(modern) => modern,
        Err(e) => return answer(&id, Err(e)),
    };
    if method == "tools/call" {
        return call(id, params, modern, running);
    }
    *greeted |= method == "initialize" && !modern;
    answer(
        &id,
        respond(method, &params, modern).map(|r| finish(r, modern)),
    );
}

/// Whether a request is of the current revision. Older clients say their
/// version once, in `initialize`.
fn era(method: &str, params: &Map<String, Value>, greeted: bool) -> Result<bool, Failure> {
    let meta = params.get("_meta").unwrap_or(&Value::Null);
    match meta[VERSION_KEY].as_str() {
        Some(MODERN) if meta[CAPABILITIES_KEY].is_object() => Ok(true),
        Some(MODERN) => Err(failure(
            INVALID_PARAMS,
            format!("`_meta` needs `{CAPABILITIES_KEY}`"),
        )),
        Some(other) => Err(Failure {
            // The earlier revisions cannot be asked for in a request.
            data: Some(json!({"supported": [MODERN], "requested": other})),
            ..failure(UNSUPPORTED_VERSION, "Unsupported protocol version")
        }),
        None if greeted || matches!(method, "initialize" | "ping") => Ok(false),
        None => Err(failure(
            INVALID_PARAMS,
            format!("`_meta` needs `{VERSION_KEY}`, or begin with `initialize`"),
        )),
    }
}

/// Adds what every result of the current revision carries.
fn finish(mut result: Value, modern: bool) -> Value {
    if modern {
        result["resultType"] = json!("complete");
        result["_meta"] = json!({SERVER_KEY: server()});
    }
    result
}

/// Requests other than tool calls. They take no time.
fn respond(method: &str, params: &Map<String, Value>, modern: bool) -> Result<Value, Failure> {
    let mut result = match (method, modern) {
        ("server/discover", true) => json!({
            "supportedVersions": [MODERN],
            "capabilities": capabilities(),
            "instructions": INSTRUCTIONS,
        }),
        ("initialize", false) => {
            let asked = params.get("protocolVersion").and_then(Value::as_str);
            let version = LEGACY.into_iter().find(|v| Some(*v) == asked);
            return Ok(json!({
                "protocolVersion": version.unwrap_or(LEGACY[0]),
                "capabilities": capabilities(),
                "serverInfo": server(),
                "instructions": INSTRUCTIONS,
            }));
        }
        ("ping", false) => return Ok(json!({})),
        ("tools/list", _) => json!({"tools": tools::list()}),
        ("resources/list", _) => json!({"resources": guide::resources()}),
        ("resources/templates/list", _) => json!({"resourceTemplates": []}),
        ("resources/read", _) => {
            let uri = params
                .get("uri")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let Some(contents) = guide::read(uri) else {
                let code = if modern { INVALID_PARAMS } else { NOT_FOUND };
                return Err(Failure {
                    data: Some(json!({"uri": uri})),
                    ..failure(code, "Resource not found")
                });
            };
            json!({"contents": [contents]})
        }
        _ => return Err(failure(NO_METHOD, format!("unknown method `{method}`"))),
    };
    if modern {
        // Nothing here changes while the server runs.
        result["ttlMs"] = json!(3_600_000);
        result["cacheScope"] = json!("public");
    }
    Ok(result)
}

/// Runs a tool on its own thread.
fn call(id: Value, mut params: Map<String, Value>, modern: bool, running: &Running) {
    let name = params.get("name").and_then(Value::as_str);
    let name = name.unwrap_or_default().to_string();
    let Some(tool) = tools::find(&name) else {
        let error = failure(INVALID_PARAMS, format!("unknown tool `{name}`"));
        return answer(&id, Err(error));
    };
    let token = params
        .get("_meta")
        .map(|meta| meta["progressToken"].clone());
    let arguments = match params.remove("arguments") {
        Some(Value::Object(arguments)) => arguments,
        None | Some(Value::Null) => Map::new(),
        Some(_) => {
            let error = failure(INVALID_PARAMS, "`arguments` must be an object");
            return answer(&id, Err(error));
        }
    };
    let stop = Arc::new(AtomicBool::new(false));
    let key = id.to_string();
    let calls = running.clone();
    match calls.lock().expect("not poisoned").entry(key.clone()) {
        Entry::Occupied(_) => {
            let error = failure(INVALID_REQUEST, "a request with this `id` is still running");
            return answer(&id, Err(error));
        }
        Entry::Vacant(place) => place.insert(stop.clone()),
    };
    let job = tools::Job {
        arguments,
        stop: stop.clone(),
        token: token.filter(|t| !t.is_null()),
    };
    let work = move || {
        let run = std::panic::AssertUnwindSafe(|| tool(&job));
        let outcome = std::panic::catch_unwind(run)
            .unwrap_or_else(|_| Err(format!("`{name}` stopped unexpectedly")));
        let (text, error) = match outcome {
            Ok(text) => (text, false),
            Err(text) => (text, true),
        };
        let content = json!([{"type": "text", "text": text}]);
        let result = json!({"content": content, "isError": error});
        // The client may use the id again as soon as it reads the answer.
        let mut calls = calls.lock().expect("not poisoned");
        // Nobody waits for the answer of a cancelled call.
        if !stop.load(Ordering::Relaxed) {
            answer(&id, Ok(finish(result, modern)));
        }
        calls.remove(&key);
    };
    let thread = std::thread::Builder::new().stack_size(STACK).spawn(work);
    thread.expect("the system allows another thread");
}
