//! `qedo mcp`: a server that lets AI agents check and explore models, over
//! the Model Context Protocol on standard input and output.
//!
//! It speaks the current revision, in which every request says its protocol
//! version, and the earlier ones that begin with `initialize`. Each tool runs
//! on its own thread, so a long check blocks nothing and can be cancelled.
use serde_json::{json, Map, Value};
use std::{
    collections::HashMap,
    io::{BufRead, Write},
    process::ExitCode,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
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
const INTERNAL: i32 = -32603;
const PARSE: i32 = -32700;
const UNSUPPORTED_VERSION: i32 = -32022;

const INSTRUCTIONS: &str = "Qedo checks models of concurrent and distributed designs. \
Its language is new, so call `guide` before you write a model. Then call `check`, and \
`explore` to follow single runs. A rule that fails comes with the shortest run that breaks it.";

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

fn send(message: &Value) {
    let mut out = std::io::stdout().lock();
    // A client that has gone also closes standard input, which ends the server.
    let _ = writeln!(out, "{message}").and_then(|()| out.flush());
}

fn answer(id: &Value, result: Result<Value, Failure>) {
    let mut message = json!({"jsonrpc": "2.0", "id": id});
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
    let mut threads = Vec::new();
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
        if let Some(call) = receive(message, &mut greeted, &running) {
            threads.retain(|t: &std::thread::JoinHandle<()>| !t.is_finished());
            threads.push(call);
        }
    }
    // Nobody reads the answers any more.
    for stop in running.lock().expect("not poisoned").values() {
        stop.store(true, Ordering::Relaxed);
    }
    for thread in threads {
        let _ = thread.join();
    }
    ExitCode::SUCCESS
}

/// Handles one message. A tool call goes on in the thread that is returned.
fn receive(
    message: Value,
    greeted: &mut bool,
    running: &Running,
) -> Option<std::thread::JoinHandle<()>> {
    let mut message = match message {
        Value::Object(message) => message,
        _ => Map::new(),
    };
    let params = match message.remove("params") {
        Some(Value::Object(params)) => params,
        _ => Map::new(),
    };
    let id = message.remove("id").unwrap_or_default();
    let Some(method) = message.get("method").and_then(Value::as_str) else {
        let error = failure(INVALID_REQUEST, "expected a request with a `method`");
        answer(&Value::Null, Err(error));
        return None;
    };
    if id.is_null() {
        if method == "notifications/cancelled" {
            let key = params.get("requestId").unwrap_or(&Value::Null).to_string();
            if let Some(stop) = running.lock().expect("not poisoned").get(&key) {
                stop.store(true, Ordering::Relaxed);
            }
        }
        return None;
    }
    let modern = match era(method, &params, *greeted) {
        Ok(modern) => modern,
        Err(e) => {
            answer(&id, Err(e));
            return None;
        }
    };
    if method == "tools/call" {
        return call(id, params, modern, running);
    }
    *greeted |= method == "initialize";
    answer(
        &id,
        respond(method, &params, modern).map(|r| finish(r, modern)),
    );
    None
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
            data: Some(json!({"supported": versions(), "requested": other})),
            ..failure(UNSUPPORTED_VERSION, "Unsupported protocol version")
        }),
        None if greeted || matches!(method, "initialize" | "ping") => Ok(false),
        None => Err(failure(
            INVALID_PARAMS,
            format!("`_meta` needs `{VERSION_KEY}`, or begin with `initialize`"),
        )),
    }
}

fn versions() -> Vec<&'static str> {
    [&[MODERN][..], &LEGACY].concat()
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
            "supportedVersions": versions(),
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
                return Err(Failure {
                    data: Some(json!({"uri": uri})),
                    ..failure(INVALID_PARAMS, "Resource not found")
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
fn call(
    id: Value,
    mut params: Map<String, Value>,
    modern: bool,
    running: &Running,
) -> Option<std::thread::JoinHandle<()>> {
    let name = params.get("name").and_then(Value::as_str);
    let name = name.unwrap_or_default().to_string();
    let Some(tool) = tools::find(&name) else {
        let error = failure(INVALID_PARAMS, format!("unknown tool `{name}`"));
        answer(&id, Err(error));
        return None;
    };
    let token = params
        .get("_meta")
        .map(|meta| meta["progressToken"].clone());
    let arguments = match params.remove("arguments") {
        Some(Value::Object(arguments)) => arguments,
        _ => Map::new(),
    };
    let stop = Arc::new(AtomicBool::new(false));
    let key = id.to_string();
    let calls = running.clone();
    calls
        .lock()
        .expect("not poisoned")
        .insert(key.clone(), stop.clone());
    let job = tools::Job {
        arguments,
        stop: stop.clone(),
        token: token.filter(|t| !t.is_null()),
    };
    let work = move || {
        let run = std::panic::AssertUnwindSafe(|| tool(&job));
        let result = match std::panic::catch_unwind(run) {
            Ok(outcome) => {
                let (text, error) = match outcome {
                    Ok(text) => (text, false),
                    Err(text) => (text, true),
                };
                let content = json!([{"type": "text", "text": text}]);
                Ok(finish(
                    json!({"content": content, "isError": error}),
                    modern,
                ))
            }
            Err(_) => Err(failure(INTERNAL, format!("`{name}` stopped unexpectedly"))),
        };
        calls.lock().expect("not poisoned").remove(&key);
        // Nobody waits for the answer of a cancelled call.
        if !stop.load(Ordering::Relaxed) {
            answer(&id, result);
        }
    };
    let thread = std::thread::Builder::new().stack_size(STACK).spawn(work);
    Some(thread.expect("the system allows another thread"))
}
