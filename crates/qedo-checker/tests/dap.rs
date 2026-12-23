//! `qedo dap`, as an editor speaks to it.
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};

struct Editor {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    seq: u64,
    /// Events that came before an answer.
    events: Vec<Value>,
}

impl Editor {
    fn new(about: Value) -> Editor {
        let mut child = Command::new(env!("CARGO_BIN_EXE_qedo"))
            .arg("dap")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut editor = Editor {
            input: child.stdin.take(),
            output: BufReader::new(child.stdout.take().unwrap()),
            child,
            seq: 0,
            events: vec![],
        };
        let can = editor.ask("initialize", about).unwrap();
        assert_eq!(can["supportsStepBack"], true);
        assert_eq!(can["supportsConfigurationDoneRequest"], true);
        editor
    }

    /// Begins to debug, up to the first stop.
    fn debug(arguments: Value) -> Editor {
        let mut editor = Editor::new(json!({}));
        editor.ask("launch", arguments).unwrap();
        editor.wait("initialized");
        editor.ask("configurationDone", Value::Null).unwrap();
        assert_eq!(editor.wait("stopped")["reason"], "entry");
        editor
    }

    fn read(&mut self) -> Value {
        let mut length = 0;
        loop {
            let mut line = String::new();
            self.output.read_line(&mut line).unwrap();
            assert!(line.ends_with("\r\n"), "{line:?}");
            match line.trim().strip_prefix("Content-Length: ") {
                Some(n) => length = n.parse().unwrap(),
                None => break,
            }
        }
        let mut body = vec![0; length];
        self.output.read_exact(&mut body).unwrap();
        let message: Value = serde_json::from_slice(&body).unwrap();
        assert!(message["seq"].as_u64().unwrap() > 0);
        message
    }

    fn ask(&mut self, command: &str, arguments: Value) -> Result<Value, String> {
        self.seq += 1;
        let request = json!({
            "seq": self.seq, "type": "request", "command": command, "arguments": arguments,
        });
        let text = request.to_string();
        let input = self.input.as_mut().unwrap();
        write!(input, "Content-Length: {}\r\n\r\n{text}", text.len()).unwrap();
        loop {
            let mut message = self.read();
            if message["type"] == "event" {
                self.events.push(message);
                continue;
            }
            assert_eq!(message["request_seq"], self.seq);
            assert_eq!(message["command"], command);
            return match message["success"].as_bool().unwrap() {
                true => Ok(message["body"].take()),
                false => {
                    let why = message["message"].as_str().unwrap();
                    let error = &message["body"]["error"];
                    assert_eq!(error["variables"]["why"], why);
                    // Only a debugger that cannot begin interrupts the person.
                    assert_eq!(error["showUser"], command == "launch");
                    Err(why.to_string())
                }
            };
        }
    }

    /// The next event of a kind. What was said before it is kept.
    fn wait(&mut self, event: &str) -> Value {
        loop {
            if let Some(at) = self.events.iter().position(|e| e["event"] == event) {
                return self.events.remove(at)["body"].take();
            }
            let message = self.read();
            assert_eq!(message["type"], "event", "{message}");
            self.events.push(message);
        }
    }

    fn said(&mut self) -> String {
        let (said, other) = self
            .events
            .drain(..)
            .partition::<Vec<_>, _>(|e| e["event"] == "output");
        self.events = other;
        let texts = said.iter().map(|e| e["body"]["output"].as_str().unwrap());
        texts.collect()
    }

    /// Moves, and returns why and on which line it stopped, with the step.
    fn go(&mut self, command: &str) -> (String, u64, String) {
        self.go_with(command, json!({"threadId": 1}))
    }

    fn go_with(&mut self, command: &str, arguments: Value) -> (String, u64, String) {
        self.ask(command, arguments).unwrap();
        let reason = self.wait("stopped")["reason"].as_str().unwrap().to_string();
        let top = &self.frames()[0];
        (
            reason,
            top["line"].as_u64().unwrap(),
            top["name"].as_str().unwrap().to_string(),
        )
    }

    fn frames(&mut self) -> Vec<Value> {
        let mut trace = self.ask("stackTrace", json!({"threadId": 1})).unwrap();
        let frames = trace["stackFrames"].take();
        let frames = frames.as_array().unwrap().clone();
        assert_eq!(trace["totalFrames"], frames.len());
        frames
    }

    /// `name = value` for each value in a scope of the top frame, or in
    /// something with parts.
    fn list(&mut self, reference: &Value) -> Vec<(String, Value)> {
        let all = json!({"variablesReference": reference});
        let all = self.ask("variables", all).unwrap()["variables"].take();
        let all = all.as_array().unwrap().iter();
        all.map(|v| {
            let [name, value] = [&v["name"], &v["value"]].map(|t| t.as_str().unwrap());
            (format!("{name} = {value}"), v["variablesReference"].clone())
        })
        .collect()
    }

    fn scope(&mut self, name: &str) -> Vec<(String, Value)> {
        let top = self.frames()[0]["id"].clone();
        let scopes = self.ask("scopes", json!({"frameId": top})).unwrap()["scopes"].take();
        let scopes = scopes.as_array().unwrap().iter();
        let scope = scopes.clone().find(|s| s["name"] == name);
        let scope = scope.unwrap_or_else(|| panic!("no scope {name}"));
        self.list(&scope["variablesReference"])
    }

    fn texts(&mut self, scope: &str) -> Vec<String> {
        self.scope(scope)
            .into_iter()
            .map(|(text, _)| text)
            .collect()
    }

    fn close(mut self) {
        self.ask("disconnect", json!({})).unwrap();
        assert!(self.child.wait().unwrap().success());
    }
}

/// A test that fails leaves no debugger behind.
impl Drop for Editor {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn example(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    path.join(name).to_str().unwrap().to_string()
}

struct Model(PathBuf);

impl Model {
    fn new(name: &str, text: &str) -> Model {
        let file = format!("qedo dap {name} {}.qed", std::process::id());
        let path = std::env::temp_dir().join(file);
        std::fs::write(&path, text).unwrap();
        Model(path)
    }

    fn path(&self) -> &str {
        self.0.to_str().unwrap()
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        std::fs::remove_file(&self.0).unwrap();
    }
}

#[test]
fn step_through_a_failure() {
    let path = example("transfer.qed");
    let mut e = Editor::debug(json!({"program": path}));
    let said = e.said();
    let fails = "✗ \"money is conserved\" fails after 6 steps";
    assert!(said.contains(fails), "{said}");
    assert!(said.ends_with("This run breaks \"money is conserved\".\n"));
    let start = e.frames();
    assert_eq!(start.len(), 1);
    let scopes = e.ask("scopes", json!({"frameId": 1})).unwrap()["scopes"].take();
    assert_eq!(scopes[0]["name"], "Variables", "nothing changed yet");
    assert_eq!(start[0]["name"], "0. initial state");
    assert_eq!(start[0]["presentationHint"], "label");
    assert_eq!(start[0]["source"], Value::Null);
    let threads = e.ask("threads", Value::Null).unwrap();
    assert_eq!(threads, json!({"threads": [{"id": 1, "name": "Run"}]}));

    let step = |reason: &str, line, name: &str| (reason.to_string(), line, name.to_string());
    let first = step("step", 12, "1. Transfer[1] ran step start");
    assert_eq!(e.go("next"), first);
    let top = &e.frames()[0];
    assert_eq!(top["source"], json!({"name": "transfer.qed", "path": path}));
    assert_eq!(top["column"], 1);
    let changed = e.texts("Changed by this step");
    assert_eq!(changed, ["Transfer[1].a = 50", "Transfer[1] = at read_bob"]);
    assert_eq!(e.texts("Variables"), ["alice = 50", "bob = 50"]);
    let rules = [
        "money is conserved = holds here",
        "both transfers can finish = only a check can tell",
    ];
    assert_eq!(e.texts("Rules"), rules);
    let copies = e.scope("Actors");
    assert_eq!(copies[0].0, "Transfer[1] = at read_bob");
    assert_eq!(copies[1].0, "Transfer[2] = at start");
    // The actor that took the step needs no name.
    let own = |e: &mut Editor, name: &str| e.ask("evaluate", json!({"expression": name}));
    assert_eq!(own(&mut e, "a").unwrap()["result"], "50");
    assert!(own(&mut e, "c").is_err());
    for (expression, value) in [
        ("a + alice", "100"),
        ("me.b", "0"),
        ("some a in {1}: a == 1", "true"),
        ("all a, t in {1}: a == t and t == 1", "true"),
        ("(count a in {1, 2}: a > 1) + a", "51"),
        ("all t in {a}: t == 50", "true"),
        ("{a: b}", "{50: 0}"),
        ("{a: a for a in 1..2}[1] + a", "51"),
        ("(all b in {a}: (b == 50)) and b == 0", "true"),
        ("me is at read_bob", "true"),
        ("alice", "50"),
        ("Transfer[2] is done", "false"),
        ("(all t in {1}: t == 1, a) == (true, 50)", "true"),
    ] {
        assert_eq!(
            own(&mut e, expression).unwrap()["result"],
            value,
            "{expression}"
        );
    }
    let parts: Vec<_> = e.list(&copies[0].1).into_iter().map(|v| v.0).collect();
    assert_eq!(parts, ["a = 50", "b = 0"]);

    // To the end, where the rule breaks, and back.
    let last = step("exception", 16, "6. Transfer[2] ran step write");
    assert_eq!(e.go("continue"), last);
    let broken = "Broken here: \"money is conserved\"";
    assert_eq!(e.said(), format!("{broken}\n"));
    assert_eq!(e.texts("Rules")[0], "money is conserved = broken here");
    let info = e.ask("exceptionInfo", json!({"threadId": 1})).unwrap();
    assert_eq!(info["description"], broken);
    assert_eq!(e.go("continue").0, "step");
    assert!(e.said().starts_with("The run ends here."));
    assert_eq!(
        e.go("stepBack"),
        step("step", 14, "5. Transfer[2] ran step read_bob")
    );
    let gone = json!({"variablesReference": 1});
    let gone = e.ask("variables", gone).unwrap_err();
    assert_eq!(gone, "these values are from an earlier step");
    // A frame is a state of the run: it can be looked at and gone back to.
    let frames = e.frames();
    assert_eq!(frames.len(), 6);
    let second = frames[3]["id"].clone();
    let asked = json!({"expression": "alice + Transfer[1].a", "frameId": second});
    assert_eq!(e.ask("evaluate", asked).unwrap()["result"], "100");
    let (_, line, name) = e.go_with("restartFrame", json!({"frameId": second}));
    assert_eq!((line, name.as_str()), (12, "2. Transfer[2] ran step start"));
    assert_eq!(e.go("reverseContinue"), step("step", 0, "0. initial state"));
    assert_eq!(e.said(), "");
    for back in ["reverseContinue", "stepBack"] {
        assert_eq!(e.go(back).1, 0);
        assert_eq!(e.said(), "This is where the run starts.\n");
    }
    e.close();
}

#[test]
fn breakpoints_stop_at_the_step_around_a_line() {
    let path = example("transfer.qed");
    // Most editors count lines from 1.
    let mut e = Editor::debug(json!({"program": path, "walk": true}));
    let one = json!({"source": {"path": path}, "breakpoints": [{"line": 17}]});
    let one = e.ask("setBreakpoints", one).unwrap();
    assert_eq!(one["breakpoints"][0]["line"], 17);
    e.close();
    // This editor counts them from 0.
    let mut e = Editor::new(json!({"linesStartAt1": false}));
    let set = |e: &mut Editor, path: &str, lines: &[u64]| {
        let lines: Vec<_> = lines.iter().map(|l| json!({"line": l})).collect();
        let all = json!({"source": {"path": path}, "breakpoints": lines});
        let all = e.ask("setBreakpoints", all).unwrap()["breakpoints"].take();
        let all = all.as_array().unwrap().iter();
        all.map(|b| (b["verified"] == true).then(|| b["line"].as_u64().unwrap()))
            .collect::<Vec<_>>()
    };
    assert_eq!(set(&mut e, &path, &[16]), [None], "no model yet");
    assert_eq!(e.ask("next", json!({})), Err("nothing runs yet".into()));
    let launch = json!({"program": path, "stopOnEntry": false});
    e.ask("launch", launch).unwrap();
    assert_eq!(set(&mut e, &path, &[16, 30]), [Some(16), None]);
    // The next line with a step stands for one without.
    assert_eq!(set(&mut e, &path, &[4, 16]), [Some(11), Some(16)]);
    assert_eq!(set(&mut e, &path, &[16]), [Some(16)]);
    assert_eq!(set(&mut e, &example("bank.qed"), &[16]), [None]);
    e.ask("configurationDone", json!({})).unwrap();
    assert_eq!(e.wait("stopped")["reason"], "breakpoint");
    let frames = e.frames();
    assert_eq!(frames[0]["line"], 15);
    assert_eq!(frames.last().unwrap()["line"], 0);
    let some = json!({"threadId": 1, "startFrame": 1, "levels": 2});
    let some = e.ask("stackTrace", some).unwrap();
    assert_eq!(some["totalFrames"], frames.len());
    assert_eq!(some["stackFrames"], json!(frames[1..3]));
    assert_eq!(
        e.go("continue").0,
        "exception",
        "the last step breaks a rule"
    );
    // Breakpoints can change while the run stands still.
    assert_eq!(set(&mut e, &path, &[12]), [Some(12)]);
    assert_eq!(e.go("reverseContinue").0, "breakpoint");
    e.close();
}

#[test]
fn a_run_that_repeats_goes_round() {
    let model = Model::new(
        "round",
        "var x: 0..3 = 0\naction Up:\n    when x < 3\n    x += 1\naction Down:\n    \
         when x == 3\n    x = 1\nexpect \"back\": eventually always x == 0\n",
    );
    let mut e = Editor::debug(json!({"program": model.path(), "property": "back"}));
    while !e.go("next").2.contains("repeats forever") {}
    let end = e.frames();
    let name = end[0]["name"].as_str().unwrap();
    let start = name.split_once("(back to step ").unwrap().1;
    let start: usize = start.split_once(';').unwrap().0.parse().unwrap();
    let (_, _, again) = e.go("next");
    assert!(again.starts_with(&format!("{}. ", start + 1)), "{again}");
    e.said();
    assert_eq!(e.go("continue").2, name);
    assert_eq!(e.go("continue").2, name, "once around");
    assert_eq!(e.said(), "", "it does not end");
    e.close();
}

/// Has a step of every kind and a value of every shape.
const RICH: &str = "\
type Msg = Data(n: 0..2) | Stop
type Point = { left: 0..2, right: bool }
channel spare: Msg max 1
channel net: Msg max 2 (lossy)
var pair: (0..2, bool) = (1, true)
var seen: set of 0..2 = {2}
var log: list of 0..2 max 2 = [1]
var owner: map 0..1 to bool = {i: false for i in 0..1}
var point: Point = Point { left: 1, right: false }
var last: Msg = Data(2)
var free: bool or none = none

action Push:
    send Data(1) on net

actor Idle:
    var on_time: bool = true

actor Node count 2 (may crash):
    timer wait: 0..1
    var got: 0..2 = 0
    var left: 0..2 = 2
    var pair: 0..2 = 2
    var last: 0..2 = 2
    def twice = left + left
    on Data(n) from net:
        got = n
";

#[test]
fn walk_by_hand_and_open_every_value() {
    let model = Model::new("rich", RICH);
    let mut e = Editor::debug(json!({"program": model.path(), "walk": true}));
    let said = e.said();
    assert!(said.starts_with("This run is yours: "), "{said}");
    let all = e.scope("Variables");
    let mut open = Vec::new();
    for (text, reference) in &all {
        open.push(text.clone());
        if *reference != 0 {
            let parts = e.list(reference).into_iter();
            open.extend(parts.map(|(part, _)| format!("  {part}")));
        }
    }
    let expected = [
        "pair = (1, true)",
        "  [0] = 1",
        "  [1] = true",
        "seen = {2}",
        "  [0] = 2",
        "log = [1]",
        "  [0] = 1",
        "owner = {0: false, 1: false}",
        "  [0] = false",
        "  [1] = false",
        "point = { left: 1, right: false }",
        "  left = 1",
        "  right = false",
        "last = Data(n: 2)",
        "  n = 2",
        "free = none",
    ];
    assert_eq!(open, expected);

    let steps = e.ask("qedo/steps", json!({})).unwrap();
    let names = [
        "Push, sent Data(n: 1)",
        "Node[1] crashes",
        "Node[2] crashes",
    ];
    let listed = |n: usize, changes: &str| json!({"id": n, "text": names[n], "changes": [changes], "error": null});
    let all = [
        listed(0, "net = [Data(n: 1)]"),
        listed(1, "Node[1] crashed = true"),
        listed(2, "Node[2] crashed = true"),
    ];
    assert_eq!(steps, json!({"at": 0, "steps": all}));
    let targets = e.ask("stepInTargets", json!({"frameId": 1})).unwrap();
    let all: Vec<_> = (0..3)
        .map(|n| json!({"id": n, "label": names[n]}))
        .collect();
    assert_eq!(targets, json!({"targets": all}));

    // Each step leads to the line that writes it, or brings it about.
    let line = |text: &str| RICH.lines().position(|l| l.contains(text)).unwrap() as u64 + 1;
    let at = |line, name: &str| ("step".to_string(), line, name.to_string());
    let push = at(line("action Push"), "1. Push, sent Data(n: 1)");
    assert_eq!(e.go("next"), push);
    assert_eq!(e.texts("Channels"), ["spare = []", "net = [Data(n: 1)]"]);
    let take = |e: &mut Editor, text: &str| {
        let steps = e.ask("qedo/steps", json!({})).unwrap()["steps"].take();
        let steps = steps.as_array().unwrap().iter();
        let step = steps.clone().find(|s| s["text"] == text);
        let step = step.unwrap_or_else(|| panic!("{steps:#?}"))["id"].clone();
        e.go_with("qedo/take", json!({"step": step}))
    };
    let (_, lost, _) = take(&mut e, "lose a message from net");
    assert_eq!(lost, line("channel net"));
    let (_, crashed, _) = take(&mut e, "Node[1] crashes");
    assert_eq!(crashed, line("actor Node"));
    assert_eq!(
        e.texts("Actors"),
        ["Idle = ", "Node[1] = crashed", "Node[2] = "]
    );
    // Another way from an earlier state: the steps after it are forgotten.
    e.go("stepBack");
    e.go("stepBack");
    let target = json!({"threadId": 1, "targetId": 1});
    let received = e.go_with("stepIn", target);
    assert!(received.2.starts_with("2. "), "{received:?}");
    assert_eq!(e.go("continue"), received, "nothing comes after it");
    // The same step again keeps what comes after it.
    e.go("reverseContinue");
    assert_eq!(take(&mut e, names[0]), push);
    assert_eq!(e.go("continue").2, received.2);

    let ask =
        |e: &mut Editor, expression: &str| e.ask("evaluate", json!({"expression": expression}));
    let value = ask(&mut e, "Point { left: left, right: true }").unwrap();
    assert_eq!(value["result"], "{ left: 2, right: true }");
    // The actor's names come before those of the model.
    for (expression, value) in [
        ("pair + 0", "2"),
        ("last(log)", "1"),
        ("last in {2}", "true"),
        ("twice", "4"),
        ("map left in 1..2: left + 1", "{1: 2, 2: 3}"),
    ] {
        let result = ask(&mut e, expression).unwrap();
        assert_eq!(result["result"], value, "{expression}");
    }
    // A name that nothing has does not get in the way later.
    let value = ask(&mut e, "true or point.nothing == 1").unwrap();
    assert_eq!(value["result"], "true");
    assert_eq!(ask(&mut e, "point.left + 1").unwrap()["result"], "2");
    let value = ask(&mut e, "(last, owner)").unwrap();
    assert_eq!(e.list(&value["variablesReference"]).len(), 2);
    assert!(ask(&mut e, "nothing").unwrap_err().contains("not defined"));
    assert_eq!(ask(&mut e, "1 / 0").unwrap_err(), "division by zero");
    let view = e.ask("qedo/view", json!({})).unwrap();
    assert_eq!(view["at"], 2);
    let document: Value = serde_json::from_str(view["document"].as_str().unwrap()).unwrap();
    let check = &document["models"][0]["check"];
    assert_eq!((&check["states"], &check["steps"]), (&json!(3), &json!(2)));
    let run = &check["results"][0]["trace"]["steps"];
    assert_eq!(run.as_array().unwrap().len(), 3);
    let missing = e.go_with("qedo/take", json!({"step": 99}));
    assert_eq!(missing.2, received.2);
    assert_eq!(e.said().lines().last(), Some("There is no step 99 here."));
    e.close();
}

#[test]
fn a_model_that_refines_another_has_the_same_names() {
    let simple = Model::new(
        "simple",
        "var s: 0..9 = 0\naction Up:\n    when s < 2\n    s += 1\n",
    );
    let file = simple.0.file_name().unwrap().to_str().unwrap();
    let source = format!(
        "var x: 0..5 = 5\nactor W count 2:\n    var x: 0..5 = 0\n    action Go:\n        \
         when x < 1\n        x += 1\nrefines \"{file}\" where s means W[1].x + W[2].x\n\
         view:\n    group Mine = x\n"
    );
    let model = Model::new("detailed", &source);
    let mut e = Editor::debug(json!({"program": model.path(), "walk": true}));
    let mut x = || e.ask("evaluate", json!({"expression": "x"})).unwrap()["result"].take();
    assert_eq!(x(), "5");
    e.go("next");
    let mut x = || e.ask("evaluate", json!({"expression": "x"})).unwrap()["result"].take();
    assert_eq!(x(), "1");
    e.close();
}

#[test]
fn steps_of_a_module_have_the_line_that_names_it() {
    let net = Model::new(
        "net",
        "type M = Ping | Pong\nchannel c: M max 1 (lossy)\nvar got: 0..9 = 0\naction Send:\n    \
         when got == 0\n    send Ping on c\n    got = 1\n",
    );
    let file = net.0.file_name().unwrap().to_str().unwrap();
    let source = format!(
        "var x: 0..9 = 7\nuse \"{file}\" as Net\naction Own:\n    x = 1\n\
         expect \"sent\": possible Net.got == 1\n"
    );
    let model = Model::new("around", &source);
    let mut e = Editor::debug(json!({"program": model.path(), "walk": true}));
    let steps = e.ask("qedo/steps", json!({})).unwrap();
    let texts = steps["steps"].as_array().unwrap().iter();
    let texts: Vec<_> = texts.map(|s| s["text"].as_str().unwrap()).collect();
    assert_eq!(texts, ["Own", "Net.Send, sent Net.Ping"]);
    let sent = e.go_with("qedo/take", json!({"step": 1}));
    assert_eq!((sent.1, sent.2.as_str()), (2, "1. Net.Send, sent Net.Ping"));
    let sum = e
        .ask("evaluate", json!({"expression": "Net.got + x"}))
        .unwrap();
    assert_eq!(sum["result"], "8");
    let lost = e.ask("qedo/steps", json!({})).unwrap();
    let lost = lost["steps"].as_array().unwrap().iter();
    let mut lost = lost.filter(|s| s["text"].as_str().unwrap().contains("lose"));
    let id = lost.next_back().unwrap()["id"].clone();
    assert_eq!(e.go_with("qedo/take", json!({"step": id})).1, 2);
    e.close();
    let mut e = Editor::debug(json!({"program": model.path(), "property": "sent"}));
    assert!(e.said().ends_with("This run shows \"sent\".\n"));
    e.close();
    // Nothing is broken, and nobody asked for the run of a rule.
    let mut e = Editor::debug(json!({"program": model.path()}));
    assert!(e.said().contains("This run is yours"));
    e.close();
}

#[test]
fn time_and_new_actors_have_lines_too() {
    let source = "actor Boss:\n    timer wait: 0..1\n    action Hire:\n        \
        start wait for 1\n        spawn Worker()\nactor Worker pool 1:\n    process:\n        stop\n";
    let model = Model::new("pool", source);
    let mut e = Editor::debug(json!({"program": model.path(), "walk": true}));
    assert_eq!(e.texts("Actors"), ["Boss = ", "Worker[1] = not there"]);
    assert_eq!(e.go("next").1, 3);
    assert_eq!(e.texts("Actors"), ["Boss = ", "Worker[1] = at start"]);
    let tick = e.go_with("qedo/take", json!({"step": 1}));
    assert_eq!((tick.1, tick.2.as_str()), (2, "2. time passes"));
    e.close();
    let model = Model::new(
        "ends",
        "var x: 0..1 = 0\naction Up:\n    when x == 0\n    x = 1\n",
    );
    let mut e = Editor::debug(json!({"program": model.path(), "walk": true}));
    e.go("next");
    e.said();
    assert_eq!(e.go("next").2, "1. Up");
    assert_eq!(e.said(), "No step is possible here.\n");
    e.close();
}

#[test]
fn a_step_that_goes_wrong_is_trouble() {
    let model = Model::new("wrong", "var x: 0..1 = 0\naction Up:\n    x += 1\n");
    let path = model.path();
    let mut e = Editor::debug(json!({"program": path, "property": "no runtime errors"}));
    assert_eq!(e.go("continue").0, "exception");
    let why = "Up tried a step and hit an error: `x` would become 2; its type is 0..1\n";
    assert!(e.said().ends_with(why));
    let (reason, _, name) = e.go("next");
    assert_eq!((reason.as_str(), name.as_str()), ("exception", "1. Up"));
    assert_eq!(
        e.said(),
        "Up goes wrong: `x` would become 2; its type is 0..1\n"
    );
    e.close();
    let model = Model::new(
        "starts",
        "var x: 0..1 = any\naction Up:\n    x = 0\nexpect \"zero\": x == 0\n",
    );
    let path = model.path();
    let walk = |start: u64| json!({"program": path, "walk": true, "start": start});
    let mut e = Editor::new(json!({}));
    e.ask("launch", walk(1)).unwrap();
    e.ask("configurationDone", json!({})).unwrap();
    assert_eq!(
        e.wait("stopped")["reason"],
        "exception",
        "a rule about the start"
    );
    assert!(e.said().contains("initial state 1 of 0..1."));
    e.close();
    let bad = Model::new(
        "bad start",
        "var x: 0..5 = 5\naction Up:\n    when x < 5\n    x += 1\nexpect \"less\": always x < 5\n",
    );
    let mut e = Editor::new(json!({}));
    let launch = json!({"program": bad.path(), "stopOnEntry": false});
    e.ask("launch", launch).unwrap();
    e.ask("configurationDone", json!({})).unwrap();
    assert_eq!(e.wait("stopped")["reason"], "exception");
    e.close();
}

#[test]
fn it_takes_no_arguments() {
    let mut command = Command::new(env!("CARGO_BIN_EXE_qedo"));
    let out = command.args(["dap", "x.qed"]).stdin(Stdio::null()).output();
    assert_eq!(out.unwrap().status.code(), Some(2));
}

/// What a debugger that cannot begin says, and its exit code.
fn refused(arguments: Value) -> (String, Value) {
    let mut e = Editor::new(json!({}));
    e.ask("launch", arguments).unwrap();
    e.ask("configurationDone", json!({})).unwrap();
    let code = e.wait("exited")["exitCode"].take();
    e.wait("terminated");
    let said = e.said();
    e.close();
    (said, code)
}

#[test]
fn what_to_debug() {
    let swept = Model::new(
        "swept",
        "const N = 1\nvar x: 0..5 = 0\naction Up:\n    when x < N\n    x += 1\n\
         done when x == N\nexpect \"small\": always x < 3\nexpect \"two\": possible x == 2\n\
         expect \"start\": x == 0\ncheck:\n    N in 1..4\n",
    );
    let path = swept.path();
    let last = |more: Value| {
        let mut arguments = json!({"program": path});
        let more = more.as_object().unwrap().clone();
        arguments.as_object_mut().unwrap().extend(more);
        let mut e = Editor::debug(arguments);
        let said = e.said();
        let x = e.go("continue").2;
        let value = e.ask("evaluate", json!({"expression": "(N, x)"})).unwrap();
        e.close();
        let said = said.lines().last().unwrap().to_string();
        (said, x, value["result"].as_str().unwrap().to_string())
    };
    let (said, name, value) = last(json!({}));
    assert_eq!(said, "This run breaks \"small\" with N = 3.");
    assert_eq!((name.as_str(), value.as_str()), ("3. Up", "(3, 3)"));
    let (said, _, value) = last(json!({"constants": {"N": 4.0}}));
    assert_eq!(said, "This run breaks \"small\" with N = 4.");
    assert_eq!(value, "(4, 3)");
    // The first combination fails it, but a run that reaches it is asked for.
    let (said, _, value) = last(json!({"property": "two", "constants": {"N": 2}}));
    assert_eq!(said, "This run shows \"two\" with N = 2.");
    assert_eq!(value, "(2, 2)");
    // Nothing to see: a walk instead.
    let (said, name, _) = last(json!({"property": "start"}));
    assert!(said.starts_with("This run with N = 1 is yours: "), "{said}");
    assert_eq!(name, "0. initial state");

    let (said, code) = refused(json!({"program": path, "property": "none"}));
    let why = "the model has no rule \"none\" for these constants\n";
    assert!(said.ends_with(why), "{said}");
    assert_eq!(code, 2);
    let (said, _) = refused(json!({"program": path, "constants": {"N": 9}}));
    assert!(said.ends_with("the model does not check these constants\n"));
    let (said, _) = refused(json!({"program": path, "walk": true, "constants": {"N": 9}}));
    assert_eq!(said, "the model has no initial state for these constants\n");
    let (said, _) = refused(json!({"program": path, "walk": true, "start": 1}));
    assert_eq!(said, "`start` is 1, but the initial states are 0 to 0\n");
    // Running without the debugger only checks.
    let (said, code) = refused(json!({"program": path, "noDebug": true}));
    assert!(said.contains("\"small\" fails after 3 steps"));
    assert_eq!(code, 1);
    let fine = example("lock.qed");
    assert_eq!(refused(json!({"program": fine, "noDebug": true})).1, 0);

    let (_, code) = refused(json!({"program": fine, "noDebug": true, "timeLimit": 0}));
    assert_eq!(code, 3, "not finished");
    let served = example("request_reply.qed");
    let mut e = Editor::debug(json!({"program": served, "property": "both are served"}));
    assert!(e
        .said()
        .ends_with("This run shows \"scenario: both are served\".\n"));
    e.close();
    let odd = Model::new("odd start", "var x: 0..1 = 7\naction Up:\n    x = 1\n");
    let (said, code) = refused(json!({"program": odd.path()}));
    assert!(said.contains("`x` is 7"), "{said}");
    assert!(!said.contains("constants"), "{said}");
    assert_eq!(code, 2);

    let mut e = Editor::new(json!({}));
    let missing = e.ask("launch", json!({})).unwrap_err();
    assert_eq!(missing, "expected `program`, a .qed file");
    let missing = e.ask("launch", json!({"program": "none.qed"})).unwrap_err();
    assert!(missing.starts_with("none.qed: "), "{missing}");
    let wrong = Model::new("mistake", "var x: 0..1 = y\n");
    let wrong = e.ask("launch", json!({"program": wrong.path()}));
    assert!(wrong.unwrap_err().contains("--> 1:15"));
    let odd = e.ask("cook", json!({})).unwrap_err();
    assert_eq!(odd, "nothing runs yet");
    e.close();
}

#[test]
fn a_long_check_shows_progress_and_can_end() {
    // Steps that take long, so that the time runs out before the limit of states
    // on a fast machine too.
    let huge = "var a: 0..5000 = 0\nvar b: 0..5000 = 0\n\
        action A:\n    when a < 5000 and (all i in 0..2000: i * i >= 0)\n    a += 1\n\
        action B:\n    when b < 5000\n    b += 1\n";
    let huge = Model::new("huge", huge);
    let mut e = Editor::new(json!({"supportsProgressReporting": true}));
    e.ask("launch", json!({"program": huge.path(), "timeLimit": 3}))
        .unwrap();
    e.ask("configurationDone", json!({})).unwrap();
    let begun = e.wait("progressStart");
    assert_eq!(begun["title"], "Checking the model");
    let news = e.wait("progressUpdate");
    assert_eq!(news["progressId"], begun["progressId"]);
    assert!(news["message"].as_str().unwrap().contains(" states "));
    e.wait("progressEnd");
    e.wait("stopped");
    assert!(e.said().contains("the time limit"));
    let odd = e.ask("cook", json!({})).unwrap_err();
    assert_eq!(odd, "`cook` is not supported");
    e.ask("terminate", json!({})).unwrap();
    e.wait("terminated");
    e.close();
    // A check that nobody waits for does not start a run.
    let mut e = Editor::new(json!({}));
    let launch = json!({"program": huge.path(), "timeLimit": 1});
    e.ask("launch", launch).unwrap();
    e.ask("configurationDone", json!({})).unwrap();
    e.ask("terminate", json!({})).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1500));
    e.ask("threads", json!({})).unwrap();
    assert_eq!(e.events.last().unwrap()["event"], "terminated");
    e.close();
    // Leaving does not wait for the check, with or without a word.
    for polite in [true, false] {
        let mut e = Editor::new(json!({}));
        e.ask("launch", json!({"program": huge.path()})).unwrap();
        match polite {
            true => e.close(),
            false => {
                drop(e.input.take());
                assert!(e.child.wait().unwrap().success());
            }
        }
    }
}
