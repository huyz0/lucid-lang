//! Check real Rust code against a [Qedo](https://github.com/huyz0/qedo)
//! model.
//!
//! - **Trace checking:** call [`Tracer::step`] where the code takes a step the
//!   model describes. Events go to your logger (with the `tracing` feature,
//!   through [`TracingSink`]); `qedo verify model.qed app.log` then checks
//!   every logged run against the model.
//! - **Finding a race:** [`explore::explore`] runs calls in every order and
//!   checks each run against the model.
//! - **Generated tests:** `qedo tests model.qed -o tests.json` writes test
//!   cases; [`testing::run`] drives your code through them with an
//!   [`testing::Adapter`] and reports the first difference in each.
//!
//! ```
//! use qedo_trace::{Memory, Tracer};
//! use std::sync::Arc;
//!
//! let log = Arc::new(Memory::default());
//! let tracer = Tracer::new(log.clone());
//! tracer
//!     .step("transfer")
//!     .actor("Teller", 1)
//!     .state("alice", 20)
//!     .state("bob", 10)
//!     .emit();
//! assert_eq!(
//!     log.lines(),
//!     r#"{"qedo":{"actor":"Teller","id":1,"seq":0,"state":{"alice":20,"bob":10},"step":"transfer"}}
//! "#
//! );
//! ```
//!
//! The event format is §8.5 of the Qedo spec.

#![forbid(unsafe_code)]

pub mod explore;
pub mod schedule;
pub mod testing;

use serde::Serialize;
use serde_json::{json, Map, Value};
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Where step events go. Each event is the object stored under `qedo`.
pub trait Sink: Send + Sync {
    fn emit(&self, event: &Value);
}

impl<S: Sink + ?Sized> Sink for Arc<S> {
    fn emit(&self, event: &Value) {
        (**self).emit(event)
    }
}

/// Any function can be a sink, e.g. one that adds an OpenTelemetry span event
/// with the attribute `qedo` set to `event.to_string()`.
impl<F: Fn(&Value) + Send + Sync> Sink for F {
    fn emit(&self, event: &Value) {
        self(event)
    }
}

/// Writes one JSON record per line, `{"qedo": {…}}`, to any writer.
pub struct JsonLines<W: Write + Send>(Mutex<W>);

impl<W: Write + Send> JsonLines<W> {
    pub fn new(w: W) -> Self {
        JsonLines(Mutex::new(w))
    }

    /// The writer back.
    pub fn into_inner(self) -> W {
        self.0.into_inner().unwrap_or_else(|e| e.into_inner())
    }
}

impl<W: Write + Send> Sink for JsonLines<W> {
    fn emit(&self, event: &Value) {
        let mut w = self.0.lock().unwrap_or_else(|e| e.into_inner());
        // A failed write must not stop the program being traced.
        let _ = writeln!(w, "{}", json!({ "qedo": event }));
    }
}

/// Keeps events in memory, for tests.
#[derive(Default)]
pub struct Memory(Mutex<Vec<Value>>);

impl Memory {
    pub fn events(&self) -> Vec<Value> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// The events as a log that `qedo verify` reads.
    pub fn lines(&self) -> String {
        self.events()
            .iter()
            .map(|e| format!("{}\n", json!({ "qedo": e })))
            .collect()
    }
}

impl Sink for Memory {
    fn emit(&self, event: &Value) {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(event.clone());
    }
}

/// Writes events through `tracing` as `info` events with target `qedo` and
/// a field `qedo` holding the event's JSON. With `tracing-subscriber`'s JSON
/// format the lines look like
/// `{"level":"INFO","fields":{"message":"qedo step","qedo":"{…}"},"target":"qedo"}`,
/// which `qedo verify` reads.
#[cfg(feature = "tracing")]
pub struct TracingSink;

#[cfg(feature = "tracing")]
impl Sink for TracingSink {
    fn emit(&self, event: &Value) {
        tracing::info!(target: "qedo", qedo = %event, "qedo step");
    }
}

/// Writes step events. Cheap to share between threads.
pub struct Tracer {
    checkpoint: Option<Box<dyn Fn(u32) + Send + Sync>>,
    sink: Box<dyn Sink>,
    run: Option<String>,
    seq: AtomicU64,
}

impl Tracer {
    pub fn new(sink: impl Sink + 'static) -> Self {
        Tracer {
            checkpoint: None,
            sink: Box::new(sink),
            run: None,
            seq: AtomicU64::new(0),
        }
    }

    /// Lets another call come in between under [`explore::explore`] and
    /// [`schedule::replay`]. With other tracers it does nothing. `replay`
    /// needs the number of the call as `actor`. `explore` ignores it, so any
    /// number will do.
    pub fn checkpoint(&self, actor: u32) {
        if let Some(f) = &self.checkpoint {
            f(actor);
        }
    }

    /// Marks every event with a run name, so one log can hold several runs.
    /// Make one tracer per run and share it, since each counts on its own.
    pub fn with_run(mut self, run: impl Into<String>) -> Self {
        self.run = Some(run.into());
        self
    }

    /// Starts an event for step `name`: an action, a process step's label or
    /// a message handler (`on Reply`). Emit it while still holding any lock
    /// that protects the state it reports, so events come out in the order
    /// the steps happened.
    pub fn step(&self, name: &str) -> Event<'_> {
        let mut fields = Map::new();
        fields.insert("step".into(), Value::String(name.into()));
        Event {
            tracer: self,
            fields,
        }
    }

    /// Starts an event giving the initial state.
    pub fn init(&self) -> Event<'_> {
        self.boundary("init")
    }

    /// Starts an event giving the final state. Emit it once all threads of
    /// the run are done.
    pub fn end(&self) -> Event<'_> {
        self.boundary("end")
    }

    fn boundary(&self, name: &str) -> Event<'_> {
        let mut fields = Map::new();
        fields.insert(name.into(), Value::Bool(true));
        Event {
            tracer: self,
            fields,
        }
    }
}

/// A step event being built; [`Event::emit`] writes it.
#[must_use = "an event is written only by `emit`"]
pub struct Event<'a> {
    tracer: &'a Tracer,
    fields: Map<String, Value>,
}

impl Event<'_> {
    /// The actor copy taking the step: `actor("Teller", 1)` is `Teller[1]`.
    /// The id is the copy's number, or its key for `actor A in S`.
    pub fn actor(mut self, name: &str, id: impl Serialize) -> Self {
        self.fields
            .insert("actor".into(), Value::String(name.into()));
        self.fields.insert("id".into(), to_value(id));
        self
    }

    /// A single actor (declared without `count` or `in`).
    pub fn single(mut self, name: &str) -> Self {
        self.fields
            .insert("actor".into(), Value::String(name.into()));
        self
    }

    /// A variable's value right after the step, by its model name (`alice`,
    /// `Transfer[1].a`, or `a` for the acting copy's own variable).
    pub fn state(mut self, name: &str, value: impl Serialize) -> Self {
        let state = self
            .fields
            .entry("state")
            .or_insert_with(|| Value::Object(Map::new()));
        if let Value::Object(m) = state {
            m.insert(name.into(), to_value(value));
        }
        self
    }

    /// The event as JSON, without writing it. It takes the next `seq`, so
    /// `qedo verify` sees a number left out unless you write it yourself.
    pub fn to_json(mut self) -> Value {
        if let Some(run) = &self.tracer.run {
            self.fields.insert("run".into(), Value::String(run.clone()));
        }
        let seq = self.tracer.seq.fetch_add(1, Ordering::SeqCst);
        self.fields.insert("seq".into(), Value::from(seq));
        Value::Object(self.fields)
    }

    /// Writes the event.
    pub fn emit(self) {
        let tracer = self.tracer;
        let event = self.to_json();
        tracer.sink.emit(&event);
    }
}

/// Values that do not serialize (a map with non-string keys that serde_json
/// refuses) are written as `null`, which the checker reports clearly.
fn to_value(v: impl Serialize) -> Value {
    serde_json::to_value(v).unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    #[test]
    fn builds_events() {
        let log = Arc::new(Memory::default());
        let t = Tracer::new(log.clone()).with_run("r1");
        t.init().state("x", 0).emit();
        t.step("go")
            .single("Server")
            .state("x", 1)
            .state("x", 2)
            .emit();
        t.step("on Ping").actor("Node", "ana").emit();
        let set: BTreeSet<i32> = [2, 1].into();
        let map: BTreeMap<i32, bool> = [(1, true)].into();
        t.step("s")
            .state("e", set)
            .state("m", map)
            .state("bad", BTreeMap::from([((1, 2), 3)]))
            .emit();
        t.end().state("x", 2).emit();
        assert_eq!(
            log.lines(),
            concat!(
                r#"{"qedo":{"init":true,"run":"r1","seq":0,"state":{"x":0}}}"#,
                "\n",
                r#"{"qedo":{"actor":"Server","run":"r1","seq":1,"state":{"x":2},"step":"go"}}"#,
                "\n",
                r#"{"qedo":{"actor":"Node","id":"ana","run":"r1","seq":2,"step":"on Ping"}}"#,
                "\n",
                r#"{"qedo":{"run":"r1","seq":3,"state":{"bad":null,"e":[1,2],"m":{"1":true}},"step":"s"}}"#,
                "\n",
                r#"{"qedo":{"end":true,"run":"r1","seq":4,"state":{"x":2}}}"#,
                "\n",
            )
        );
        assert_eq!(log.events().len(), 5);
    }

    #[test]
    fn json_lines_and_functions() {
        let t = Tracer::new(JsonLines::new(Vec::new()));
        t.step("a").emit();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let s2 = seen.clone();
        let f = Tracer::new(move |e: &Value| s2.lock().unwrap().push(e.to_string()));
        f.step("b").emit();
        assert_eq!(
            *seen.lock().unwrap(),
            vec![r#"{"seq":0,"step":"b"}"#.to_string()]
        );
        let json = t.step("c").to_json();
        assert_eq!(json.to_string(), r#"{"seq":1,"step":"c"}"#);
    }

    #[test]
    fn json_lines_writes_records() {
        let sink = JsonLines::new(Vec::new());
        sink.emit(&json!({"step": "a"}));
        sink.emit(&json!({"step": "b"}));
        assert_eq!(
            String::from_utf8(sink.into_inner()).unwrap(),
            "{\"qedo\":{\"step\":\"a\"}}\n{\"qedo\":{\"step\":\"b\"}}\n"
        );
    }

    #[cfg(feature = "tracing")]
    #[test]
    fn tracing_sink_writes_json_logs() {
        use std::io;
        #[derive(Clone, Default)]
        struct Buf(Arc<Mutex<Vec<u8>>>);
        impl io::Write for Buf {
            fn write(&mut self, b: &[u8]) -> io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(b);
                Ok(b.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let buf = Buf::default();
        let b2 = buf.clone();
        let sub = tracing_subscriber::fmt()
            .json()
            .with_writer(move || b2.clone())
            .finish();
        tracing::subscriber::with_default(sub, || {
            Tracer::new(TracingSink).step("go").state("x", 1).emit();
        });
        let out = String::from_utf8(buf.0.lock().unwrap().clone()).unwrap();
        assert!(
            out.contains(r#""qedo":"{\"seq\":0,\"state\":{\"x\":1},\"step\":\"go\"}""#),
            "{out}"
        );
        assert!(out.contains(r#""target":"qedo""#), "{out}");
    }
}
