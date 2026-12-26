//! `qedo mcp`, as an agent's client speaks to it.
use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    time::{Duration, Instant},
};

const VERSION: &str = "2026-07-28";

struct Client {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    id: i32,
}

impl Client {
    fn new() -> Client {
        Client::with(vec![])
    }

    /// With commands from these directories.
    fn with(mut dirs: Vec<PathBuf>) -> Client {
        // The mutation job keeps the solver off `PATH`, and names its directory.
        dirs.extend(std::env::var_os("QEDO_TEST_SOLVER").map(PathBuf::from));
        dirs.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap()));
        let mut child = Command::new(env!("CARGO_BIN_EXE_qedo"))
            .arg("mcp")
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .env("PATH", std::env::join_paths(dirs).unwrap())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        Client {
            input: child.stdin.take(),
            output: BufReader::new(child.stdout.take().unwrap()),
            child,
            id: 0,
        }
    }

    fn write(&mut self, line: &str) {
        writeln!(self.input.as_mut().unwrap(), "{line}").unwrap();
    }

    fn read(&mut self) -> Value {
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        let message: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(message["jsonrpc"], "2.0");
        message
    }

    /// Sends a request as it is and returns the whole answer.
    fn raw(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        let id = self.id;
        self.write(
            &json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string(),
        );
        let answer = self.read();
        assert_eq!(answer["id"], id, "{answer}");
        answer
    }

    /// A request of the current revision, which must succeed.
    fn ask(&mut self, method: &str, mut params: Value) -> Value {
        params["_meta"] = meta();
        let mut answer = self.raw(method, params);
        let result = answer["result"].take();
        assert_eq!(result["resultType"], "complete", "{answer}");
        let server = &result["_meta"]["io.modelcontextprotocol/serverInfo"];
        assert_eq!(server["name"], "qedo");
        assert_eq!(server["version"], env!("CARGO_PKG_VERSION"));
        result
    }

    fn call(&mut self, tool: &str, arguments: Value) -> Result<String, String> {
        let result = self.ask("tools/call", json!({"name": tool, "arguments": arguments}));
        let content = result["content"].as_array().unwrap();
        assert_eq!((content.len(), &content[0]["type"]), (1, &json!("text")));
        let text = content[0]["text"].as_str().unwrap().to_string();
        match result["isError"].as_bool().unwrap() {
            true => Err(text),
            false => Ok(text),
        }
    }

    /// Closes the input and waits for the server to end by itself.
    fn close(mut self) {
        drop(self.input.take());
        let start = Instant::now();
        let status = loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                break status;
            }
            if start.elapsed() > Duration::from_secs(20) {
                self.child.kill().unwrap();
                panic!("the server goes on without a client");
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        assert!(status.success());
        let mut rest = String::new();
        self.output.read_line(&mut rest).unwrap();
        assert_eq!(rest, "", "an answer that nobody asked for");
    }
}

fn meta() -> Value {
    json!({
        "io.modelcontextprotocol/protocolVersion": VERSION,
        "io.modelcontextprotocol/clientCapabilities": {},
    })
}

fn error(answer: &Value) -> (i64, String) {
    assert!(answer["result"].is_null(), "{answer}");
    let e = &answer["error"];
    let message = e["message"].as_str().unwrap();
    (e["code"].as_i64().unwrap(), message.to_string())
}

/// Counts for a very long time. Its steps take long too, so that a fast machine
/// does not reach the limit of states before the time is up.
const HUGE: &str = "var a: 0..5000 = 0\nvar b: 0..5000 = 0\n\
    action A:\n    when a < 5000 and (all i in 0..2000: i * i >= 0)\n    a += 1\n\
    action B:\n    when b < 5000\n    b += 1\n";

const UP: &str = "var x: 0..2 = 0\naction Up:\n    when x < 2\n    x += 1\ndone when x == 2\n";

#[test]
fn the_current_revision() {
    let mut c = Client::new();
    let found = c.ask("server/discover", json!({}));
    assert_eq!(found["supportedVersions"], json!([VERSION]));
    assert_eq!(found["capabilities"], json!({"tools": {}, "resources": {}}));
    assert!(found["instructions"].as_str().unwrap().contains("`guide`"));
    assert_eq!(found["cacheScope"], "public");
    assert!(found["ttlMs"].as_u64().unwrap() > 0);

    let old = json!({"_meta": {"io.modelcontextprotocol/protocolVersion": "1900-01-01"}});
    let answer = c.raw("tools/list", old);
    assert_eq!(
        error(&answer),
        (-32022, "Unsupported protocol version".into())
    );
    assert_eq!(
        answer["error"]["data"],
        json!({"supported": [VERSION], "requested": "1900-01-01"})
    );
    let bare = json!({"_meta": {"io.modelcontextprotocol/protocolVersion": VERSION}});
    let (code, message) = error(&c.raw("tools/list", bare));
    assert_eq!(code, -32602);
    assert!(message.contains("clientCapabilities"));
    let (code, message) = error(&c.raw("tools/list", json!({})));
    assert_eq!(code, -32602);
    assert!(message.contains("protocolVersion"));
    // Handshakes and pings are gone from this revision.
    for gone in ["initialize", "ping", "nonsense"] {
        assert_eq!(error(&c.raw(gone, json!({"_meta": meta()}))).0, -32601);
    }
    c.close();
}

#[test]
fn earlier_revisions_begin_with_a_handshake() {
    let mut c = Client::new();
    assert_eq!(c.raw("ping", json!({}))["result"], json!({}));
    // Neither this ping nor a refused greeting is the handshake.
    c.raw("initialize", json!({"_meta": meta()}));
    assert_eq!(error(&c.raw("tools/list", json!({}))).0, -32602);
    let hello = |v: &str| json!({"protocolVersion": v, "capabilities": {}, "clientInfo": {}});
    for (asked, given) in [
        ("2025-06-18", "2025-06-18"),
        ("2025-11-25", "2025-11-25"),
        ("2024-11-05", "2025-11-25"),
    ] {
        let result = c.raw("initialize", hello(asked))["result"].take();
        assert_eq!(result["protocolVersion"], given);
        assert_eq!(result["serverInfo"]["name"], "qedo");
        assert_eq!(result["capabilities"]["tools"], json!({}));
        assert!(result["instructions"].is_string());
    }
    c.write(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
    let tools = c.raw("tools/list", json!({}))["result"].take();
    assert_eq!(tools["tools"].as_array().unwrap().len(), 5);
    assert_eq!(tools.as_object().unwrap().len(), 1, "no newer fields");
    let result = c.raw(
        "tools/call",
        json!({"name": "check", "arguments": {"source": UP}}),
    );
    assert_eq!(result["result"]["isError"], false);
    assert!(result["result"]["resultType"].is_null());
    assert_eq!(error(&c.raw("server/discover", json!({}))).0, -32601);
    let missing = c.raw("resources/read", json!({"uri": "qedo://guide/none"}));
    assert_eq!(error(&missing).0, -32002);
    c.close();
}

#[test]
fn messages_that_are_not_requests() {
    let mut c = Client::new();
    c.write("");
    c.write("  ");
    c.write("{nonsense");
    let answer = c.read();
    assert_eq!((error(&answer).0, answer.get("id")), (-32700, None));
    // The answer names the request, unless its id is not a valid one.
    for (wrong, id) in [
        (r#"{"jsonrpc":"2.0","id":7}"#, Some(json!(7))),
        (r#"{"id":"a","method":5}"#, Some(json!("a"))),
        (r#"[1]"#, None),
        (r#"{"id":null,"method":"ping"}"#, None),
        (r#"{"id":1.5,"method":"ping"}"#, None),
        (r#"{"id":{},"method":"ping"}"#, None),
    ] {
        c.write(wrong);
        let answer = c.read();
        assert_eq!((error(&answer).0, answer.get("id")), (-32600, id.as_ref()));
    }
    // Unknown notifications get no answer.
    c.write(r#"{"jsonrpc":"2.0","method":"notifications/other"}"#);
    c.write(r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":99}}"#);
    let unknown = c.raw("tools/call", json!({"name": "fly", "_meta": meta()}));
    assert_eq!(error(&unknown), (-32602, "unknown tool `fly`".into()));
    let odd = json!({"name": "guide", "arguments": "x", "_meta": meta()});
    let odd = error(&c.raw("tools/call", odd));
    assert_eq!(odd, (-32602, "`arguments` must be an object".into()));
    c.close();
}

#[test]
fn every_tool_is_described() {
    let mut c = Client::new();
    let list = c.ask("tools/list", json!({}))["tools"].take();
    let list = list.as_array().unwrap();
    let names: Vec<_> = list.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["check", "explore", "prove", "verify", "guide"]);
    for tool in list {
        let name = tool["name"].as_str().unwrap();
        assert!(tool["description"].as_str().unwrap().len() > 40);
        assert_eq!(tool["inputSchema"]["type"], "object");
        assert_eq!(tool["annotations"]["readOnlyHint"], true);
        // The tool knows exactly the arguments that it describes.
        let refused = c.call(name, json!({"nope": 1})).unwrap_err();
        assert!(refused.starts_with("there is no argument `nope`"));
        let mut told: Vec<_> = refused
            .split_once("expected ")
            .unwrap()
            .1
            .split(", ")
            .collect();
        told.sort_unstable();
        let mut said: Vec<_> = tool["inputSchema"]["properties"]
            .as_object()
            .unwrap()
            .keys()
            .collect();
        said.sort_unstable();
        assert_eq!(told, said);
    }
    c.close();
}

#[test]
fn check_a_model() {
    let mut c = Client::new();
    let text = c
        .call("check", json!({"path": "examples/transfer.qed"}))
        .unwrap();
    let first = "FAILS: at least one rule is broken or cannot be checked.\n  \"money is conserved\"\n\nChecking ";
    assert!(text.starts_with(first), "{text}");
    assert!(text.contains("✗ \"money is conserved\" fails after 6 steps:\n    0. initial state"));
    assert!(text.contains("✓ \"both transfers can finish\" holds\n"));
    let more = json!({"path": "examples/transfer.qed", "witnesses": true});
    let text = c.call("check", more).unwrap();
    assert!(text.contains("\"both transfers can finish\" holds; it is reached in"));

    let text = c.call("check", json!({"source": UP})).unwrap();
    assert!(text.starts_with("HOLDS: "), "{text}");
    for cut in [json!({"max_states": 2}), json!({"simulate": 5, "seed": 3})] {
        let mut arguments = cut;
        arguments["source"] = json!(UP);
        let text = c.call("check", arguments).unwrap();
        assert!(text.starts_with("NOT DECIDED: "), "{text}");
    }
    let random = json!({"source": UP, "simulate": 5, "seed": 3});
    let text = c.call("check", random).unwrap();
    assert!(text.contains("Simulated 5 random runs (seed 3)"), "{text}");
    // A model that cannot start is no pass either.
    let stuck = "var x: 0..1 = 0\nassume x == 1\n";
    let text = c.call("check", json!({"source": stuck})).unwrap();
    let first = "FAILS: at least one rule is broken or cannot be checked.\n  the model itself\n";
    assert!(text.starts_with(first), "{text}");
    let unknown = "var x: 0..1 = 0\naction A:\n    x = 1\nexpect \"small\": always x < 1\n";
    let text = c
        .call("check", json!({"source": unknown, "max_states": 1}))
        .unwrap();
    assert!(text.starts_with("NOT DECIDED: "), "{text}");
    // Not found yet is not a failure.
    let goals = format!("{UP}expect \"top\": possible x == 2\nscenario \"two\":\n    Up then Up\n");
    let text = c.call("check", json!({"source": goals})).unwrap();
    assert!(text.starts_with("HOLDS: "), "{text}");
    let text = c
        .call("check", json!({"source": goals, "max_states": 1}))
        .unwrap();
    assert!(text.starts_with("NOT DECIDED: "), "{text}");
    assert_eq!(text.matches("not found in the part").count(), 2, "{text}");
    // A goal that was not found is not listed with the rules that are broken.
    let both = "var x: 0..5 = 0\naction Up:\n    x = (x + 1) mod 6\n\
        expect \"goal\": possible x == 3\nexpect \"small\": for each n in 1..2: always x < n\n\
        check:\n    max depth 2\n";
    let text = c.call("check", json!({"source": both})).unwrap();
    let first =
        "FAILS: at least one rule is broken or cannot be checked.\n  \"small\" for n = 1\n\n";
    assert!(text.starts_with(first), "{text}");
    c.close();
}

#[test]
fn a_long_answer_begins_with_what_is_broken() {
    let mut c = Client::new();
    let many = "const N = 1\nvar x: 0..1 = 0\naction Go:\n    x = 1 - x\n\
        expect \"odd\": always N mod 40 != 7\ncheck:\n    N in 1..100\n";
    let text = c.call("check", json!({"source": many})).unwrap();
    let first = "FAILS: at least one rule is broken or cannot be checked.\n  \"odd\" with N = 7\n  \"odd\" with N = 47\n  \"odd\" with N = 87\n\n";
    assert!(text.starts_with(first), "{text}");
    assert!(text.contains(" lines left out "));
    let all = many.replace("!= 7", "== 99");
    let text = c.call("check", json!({"source": all})).unwrap();
    assert!(
        text.contains("  \"odd\" with N = 20\n  and 80 more\n\n"),
        "{text}"
    );
    c.close();
}

#[test]
fn a_time_limit_stops_a_check() {
    let mut c = Client::new();
    let start = Instant::now();
    let text = c
        .call("check", json!({"source": HUGE, "time_limit": 1}))
        .unwrap();
    assert!(text.starts_with("NOT DECIDED: "), "{text}");
    assert!(text.contains("the time limit"));
    let took = start.elapsed().as_secs_f64();
    assert!((1.0..40.0).contains(&took), "{took}");
    // Also when each step takes long.
    let slow = "var x: 0..3000 = any\naction F:\n    when all i in 0..300000: i * i >= 0\n    \
        x = (x + 1) mod 3001\n";
    let every = json!({"source": slow, "time_limit": 1});
    let random = json!({"source": slow, "time_limit": 1, "simulate": 100_000});
    for (arguments, simulated) in [(every, false), (random, true)] {
        let start = Instant::now();
        let text = c.call("check", arguments).unwrap();
        assert!(text.starts_with("NOT DECIDED: "), "{text}");
        assert!(start.elapsed() < Duration::from_secs(10));
        assert_eq!(text.contains("\nSimulated "), simulated, "{text}");
    }
    // It says that it goes on, even before the first states are done.
    let mut asked = meta();
    asked["progressToken"] = json!("p");
    let arguments = json!({"source": slow, "time_limit": 3});
    let params = json!({"name": "check", "arguments": arguments, "_meta": asked});
    let call = json!({"jsonrpc": "2.0", "id": "slow", "method": "tools/call", "params": params});
    c.write(&call.to_string());
    let note = c.read();
    assert_eq!(note["params"]["message"], "the first states", "{note}");
    while c.read()["id"] != "slow" {}
    c.close();
}

#[test]
fn mistakes_that_an_agent_can_correct() {
    let mut c = Client::new();
    let mut refused = |tool: &str, arguments: Value, why: &str| {
        let text = c.call(tool, arguments).unwrap_err();
        assert!(text.contains(why), "{text}");
    };
    let wrong = "var x: 0..1 = y\n";
    refused("check", json!({"source": wrong}), "--> 1:15");
    refused("explore", json!({"source": wrong}), "--> 1:15");
    refused("explore", json!({"source": "var"}), "--> 1:");
    refused("check", json!({}), "either `path` or `source`");
    refused(
        "check",
        json!({"path": "a", "source": "b"}),
        "either `path` or",
    );
    refused("check", json!({"path": "none.qed"}), "none.qed: ");
    refused("check", json!({"path": 3}), "`path` must be text, not 3");
    let zero = json!({"source": UP, "time_limit": 0});
    refused("check", zero, "`time_limit` must be a whole number from 1");
    let word = json!({"source": UP, "witnesses": "yes"});
    refused("check", word, "`witnesses` must be true or false");
    let steps = |steps: Value| json!({"source": UP, "steps": steps});
    refused("explore", steps(json!([-1])), "a list of whole numbers");
    refused(
        "explore",
        steps(json!([1])),
        "step 0 of `steps` is 1, but there the possible steps are 0 to 0",
    );
    refused(
        "explore",
        steps(json!([0, 0, 0])),
        "step 2 of `steps` is 0, but there no step is possible",
    );
    let start = json!({"source": UP, "start": 1});
    refused(
        "explore",
        start,
        "`start` is 1, but the initial states are 0 to 0",
    );
    let show = |e: &str| json!({"source": UP, "show": [e]});
    refused("explore", show("y + 1"), "mistake in `show`: ");
    let never = json!({"source": "var x: 0..1 = 0\nassume x == 1\n"});
    refused("explore", never, "no initial state satisfies");
    let constants = |v: Value| json!({"source": UP, "constants": v});
    refused(
        "explore",
        constants(json!({"N": 1})),
        "leave out `constants`",
    );
    refused(
        "explore",
        constants(json!(3)),
        "`constants` must be an object",
    );
    let deep = format!("var x: {}bool = {{}}\n", "set of ".repeat(9000));
    refused("check", json!({"source": deep}), "nested too deeply");
    let slow = json!({"path": "examples/lock.qed", "timeout": 3601});
    refused("prove", slow, "`timeout` is at most 3600 seconds");
    refused(
        "explore",
        show("x\ny"),
        "expected an expression of one line",
    );
    refused(
        "explore",
        show("x # y"),
        "expected an expression of one line",
    );
    refused("explore", show(" "), "expected an expression of one line");
    refused(
        "explore",
        show("1), (2"),
        "expected one expression, not `1), (2`",
    );
    let fails = "var x: 0..1 = 0\naction Bad:\n    x = 5\n";
    let taken = json!({"source": fails, "steps": [0]});
    refused("explore", taken, "step 0 of `steps`, Bad, goes wrong: ");
    refused("prove", json!({}), "expected `path`");
    refused("prove", json!({"path": "none.qed"}), "none.qed: ");
    refused("prove", json!({"path": "--max-size"}), "./--max-size: ");
    let logs = json!({"path": "examples/bank.qed", "logs": []});
    refused("verify", logs, "expected `logs`");
    refused(
        "guide",
        json!({"page": "cooking"}),
        "there is no page `cooking`",
    );
    c.close();
}

#[test]
fn walk_through_a_model() {
    let mut c = Client::new();
    let walk = json!({
        "path": "examples/transfer.qed",
        "steps": [0, 1, 0, 0, 0, 0],
        "show": ["alice + bob", "Transfer[1].a"],
    });
    let text = c.call("explore", walk).unwrap();
    assert!(
        text.starts_with("The run so far:\n  initial state\n  [0] Transfer[1] ran step start: ")
    );
    assert!(
        text.contains("\n  [1] Transfer[2] ran step start: "),
        "{text}"
    );
    assert!(text.contains("\nState now:\n  alice = 40\n"), "{text}");
    assert!(text.contains("\n  Transfer[1].a is 50\n"), "{text}");
    assert!(text.contains("\n  alice + bob is "), "{text}");
    let was = |steps: Value| json!({"source": UP, "steps": steps, "show": ["x - was x"]});
    let now = c.call("explore", was(json!([0, 0]))).unwrap();
    assert!(now.contains("\n  x - was x is 1\n"), "{now}");
    let taken = format!("{UP}view:\n    group QedoShown0 = x\n");
    let taken = json!({"source": taken, "show": ["x + 7"]});
    let now = c.call("explore", taken).unwrap();
    assert!(now.contains("\n  x + 7 is 7\n"), "{now}");
    let now = c.call("explore", was(json!([]))).unwrap();
    assert!(now.contains("\n  x - was x is 0\n"), "{now}");
    assert!(text.contains("\nThe run ends here, in a finished state.\n"));
    assert!(
        text.contains("\nBroken here: \"money is conserved\"\n"),
        "{text}"
    );

    let several = "const N = 1\nvar x: 0..3 = any\nvar y: 0..1 = 0\n\
        action Same:\n    when x < 2\n    y = y\naction Bad:\n    when x == 1\n    x = 9\n\
        check:\n    N in 1..2\n";
    let text = c
        .call("explore", json!({"source": several, "start": 1}))
        .unwrap();
    assert!(
        text.starts_with("This run uses N = 1.\nInitial state 1 of 0..3.\n"),
        "{text}"
    );
    assert!(text.contains("\nPossible next steps:\n  [0] Same\n  [1] Bad goes wrong: "));
    assert!(!text.contains("Broken"));
    let dead = json!({"source": several, "start": 2, "show": ["1 / (x - 2)"]});
    let text = c.call("explore", dead).unwrap();
    assert!(text.contains("(a deadlock)"), "{text}");
    assert!(text.contains("\n  1 / (x - 2) is error: "), "{text}");
    let second = json!({"source": several, "constants": {"N": 2}});
    let text = c.call("explore", second).unwrap();
    assert!(text.starts_with("This run uses N = 2.\n"), "{text}");
    let none = json!({"source": several, "constants": {"N": 3}});
    let text = c.call("explore", none).unwrap_err();
    assert!(text.ends_with("the model checks N = 1; N = 2"), "{text}");
    let none = json!({"source": several, "constants": {"M": 1}});
    c.call("explore", none).unwrap_err();
    let ruled = "const N = 1\nvar x: 0..1 = 0\nassume N > 1\naction Go:\n    x = 1 - x\n\
        expect \"one\": possible x == 1\ncheck:\n    N in 1..3\n";
    let text = c
        .call("explore", json!({"source": ruled, "start": 0.0}))
        .unwrap();
    assert!(text.starts_with("This run uses N = 2.\n"), "{text}");
    assert!(text.contains("\nOnly `check` can judge: \"one\"\n"));
    let third = json!({"source": ruled, "constants": {"N": 3.0}, "steps": [0.0]});
    let text = c.call("explore", third).unwrap();
    assert!(text.starts_with("This run uses N = 3.\n"), "{text}");
    let first = json!({"source": ruled, "constants": {"N": 1}});
    let text = c.call("explore", first).unwrap_err();
    assert!(text.starts_with("no initial state"), "{text}");
    for (most, last) in [(100, "; N = 100"), (101, "; N = 100; …")] {
        let many = several.replace("1..2", &format!("1..{most}"));
        let none = json!({"source": many, "constants": {"N": 0}});
        let text = c.call("explore", none).unwrap_err();
        assert!(text.ends_with(last), "{text}");
    }
    c.close();
}

#[test]
fn what_check_does_differently_from_a_walk() {
    let mut c = Client::new();
    let mut walk = |source: &str, steps: Value| {
        let text = c.call("explore", json!({"source": source, "steps": steps}));
        text.unwrap()
    };
    let limits = |setting: &str| {
        format!(
            "var x: 0..9 = 0\naction Up:\n    when x < 3\n    x += 1\n\
             expect \"later\": eventually x == 3\nexpect \"back\": always possible x == 0\n\
             check:\n    {setting}\n"
        )
    };
    let depth = limits("max depth 2");
    assert!(!walk(&depth, json!([0])).contains("as long as"));
    let text = walk(&depth, json!([0, 0]));
    assert!(
        text.contains("\nThis run is as long as `max depth`, "),
        "{text}"
    );
    assert!(text.contains("\nOnly `check` can judge: \"later\", \"back\"\n"));
    let only = limits("explore only where x < 1");
    assert!(!walk(&only, json!([])).contains("does not go on"));
    let text = walk(&only, json!([0]));
    assert!(
        text.contains("from here (`explore only where`).\n"),
        "{text}"
    );
    let end = json!([0, 0, 0]);
    let text = walk(&only, end.clone());
    assert!(
        text.contains(
            "(a deadlock).\nCounted from step 1, the first of `steps`:\n  Up waits for `x < 3` (line 3), but x = 3 since step 3 (Up)\n"
        ),
        "{text}"
    );
    let nobody = "var x: 0..3 = 0\nactor H:\n    var y: bool = false\n";
    let text = walk(nobody, json!([]));
    assert!(text.ends_with("(a deadlock).\n"), "{text}");
    let text = walk(&limits("deadlock off"), end);
    assert!(
        text.contains("\nNo step is possible. The model allows this.\n"),
        "{text}"
    );

    let wide =
        |n: usize| format!("var x: 0..200 = 0\naction Go:\n    pick v from 1..{n}\n    x = v\n");
    let text = walk(&wide(100), json!([]));
    assert!(text.ends_with("  [99] Go: x = 100\n"), "{text}");
    let text = walk(&wide(130), json!([]));
    assert!(text.ends_with("  [99] Go: x = 100\n  and 30 more, up to [129]\n"));
    assert!(walk(&wide(130), json!([129])).contains("\n  x = 130\n"));
    c.close();
}

#[test]
fn other_files_are_found_from_the_model() {
    let dir = std::env::temp_dir().join(format!("qedo mcp {}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let simple = "var y: 0..1 = 0\naction Flip:\n    y = 1 - y\n";
    fs::write(dir.join("simple.qed"), simple).unwrap();
    let model = dir.join("model.qed");
    let text =
        "var x: 0..1 = 0\naction Go:\n    x = 1 - x\nrefines \"simple.qed\" where y means x\n";
    fs::write(&model, text).unwrap();
    let mut c = Client::new();
    let path = json!({"path": model.to_str().unwrap()});
    let text = c.call("check", path.clone()).unwrap();
    assert!(text.starts_with("HOLDS: "), "{text}");
    c.call("explore", path.clone()).unwrap();
    // The other file matters: this one does something else.
    fs::write(
        dir.join("simple.qed"),
        simple.replace("y = 1 - y", "when y == 1\n    y = 0"),
    )
    .unwrap();
    let text = c.call("check", path).unwrap();
    assert!(text.starts_with("FAILS: "), "{text}");
    c.close();
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn prove_and_verify() {
    let mut c = Client::new();
    let lock = json!({"path": "examples/lock.qed", "timeout": 20});
    let text = c.call("prove", lock).unwrap();
    assert!(text.contains("PROVED one at a time\n"), "{text}");
    let alone = json!({"path": "crates/qedo-induct/tests/models/lock_alone.qed"});
    let text = c.call("prove", alone).unwrap();
    assert!(text.contains("NOT PROVED"), "{text}");
    let broken = json!({"path": "crates/qedo-induct/tests/models/broken.qed"});
    let text = c.call("prove", broken).unwrap();
    assert!(text.contains("BROKEN"), "{text}");

    c.close();
}

#[test]
fn logs_of_a_program() {
    let dir = std::env::temp_dir().join(format!("qedo mcp logs {}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let write = |name: &str, text: &str| {
        fs::write(dir.join(name), text).unwrap();
        dir.join(name).to_str().unwrap().to_string()
    };
    let path = write("up.qed", UP);
    let record = |state: i32| {
        let kind = if state == 0 {
            r#""init":true"#
        } else {
            r#""step":"Up""#
        };
        format!("{{\"qedo\":{{{kind},\"state\":{{\"x\":{state}}}}}}}\n")
    };
    let good = write("good.log", &(record(0) + &record(1)));
    let jump = write("jump.log", &(record(0) + &record(2)));
    let empty = write("empty.log", "nothing\n");
    let mut c = Client::new();
    let mut verify =
        |log: &str, gap: Value| c.call("verify", json!({"path": path, "logs": [log], "gap": gap}));
    let fine = verify(&good, Value::Null).unwrap();
    assert!(fine.contains('✓'), "{fine}");
    let wrong = verify(&jump, json!(0)).unwrap();
    assert!(wrong.contains('✗'), "{wrong}");
    assert!(verify(&jump, json!(1)).unwrap().contains('✓'));
    let none = verify(&empty, json!(0)).unwrap_err();
    assert!(none.contains("no Qedo step events"), "{none}");
    let mut complete = |yes: bool| {
        c.call(
            "verify",
            json!({"path": path, "logs": [good], "complete": yes}),
        )
    };
    assert!(complete(false).unwrap().contains('✓'));
    let lacks = complete(true).unwrap();
    assert!(lacks.contains("does not finish with an `end`"), "{lacks}");
    c.close();
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn pages_about_the_language() {
    let mut c = Client::new();
    let start = c.call("guide", json!({})).unwrap();
    assert!(start.starts_with("---\nname: qedo\n"));
    assert!(start.contains("\n## Pages of this guide\n\nstart: "));
    assert!(start.contains("\npatterns/lock: Pattern: "));
    assert!(start.contains("\nlibrary/graphs: Library: "));
    let list = c.ask("resources/list", json!({}))["resources"].take();
    let list = list.as_array().unwrap();
    assert!(list.len() > 15);
    for page in list {
        let name = page["name"].as_str().unwrap();
        assert_eq!(page["uri"], format!("qedo://guide/{name}"));
        let model = name.contains('/');
        let kind = if model { "text/plain" } else { "text/markdown" };
        assert_eq!(page["mimeType"], kind, "{name}");
        let read = c.ask("resources/read", json!({"uri": page["uri"]}));
        let text = c.call("guide", json!({"page": name})).unwrap();
        assert_eq!(
            read["contents"],
            json!([{"uri": page["uri"], "mimeType": kind, "text": text}])
        );
        assert!(start.contains(&format!(
            "\n{name}: {}\n",
            page["description"].as_str().unwrap()
        )));
    }
    // Every link of the first page leads somewhere.
    let links = start.split("](").skip(1);
    let links: Vec<_> = links.map(|l| l.split_once(')').unwrap().0).collect();
    assert!(links.len() > 10);
    for link in links.into_iter().chain(["checking.md#json-and-pictures"]) {
        assert!(c.call("guide", json!({"page": link})).is_ok(), "{link}");
    }
    let templates = c.ask("resources/templates/list", json!({}));
    assert_eq!(templates["resourceTemplates"], json!([]));
    for uri in ["qedo://guide/none", "file:///start"] {
        let missing = c.raw("resources/read", json!({"uri": uri, "_meta": meta()}));
        assert_eq!(error(&missing), (-32602, "Resource not found".into()));
        assert_eq!(missing["error"]["data"]["uri"], uri);
    }
    c.close();
}

/// A solver that never answers, and the processes that run it.
#[cfg(unix)]
struct Solver(PathBuf);

#[cfg(unix)]
impl Solver {
    fn new(name: &str) -> Solver {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("qedo mcp {name} {}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let script =
            "#!/bin/sh\necho \"$@\" >> \"$0.args\"\necho $$ >> \"$0.pids\"\nexec sleep 60\n";
        fs::write(dir.join("z3"), script).unwrap();
        fs::set_permissions(dir.join("z3"), fs::Permissions::from_mode(0o755)).unwrap();
        Solver(dir)
    }

    fn running(&self) -> usize {
        let pids = fs::read_to_string(self.0.join("z3.pids")).unwrap_or_default();
        let alive = |pid: &&str| {
            let state = Command::new("ps").args(["-o", "stat=", "-p", pid]).output();
            let state = String::from_utf8(state.unwrap().stdout).unwrap();
            // A process that ended may wait for its parent to look.
            !state.trim().is_empty() && !state.starts_with('Z')
        };
        pids.lines().filter(alive).count()
    }

    fn wait(&self, done: impl Fn(usize) -> bool) {
        let start = Instant::now();
        while !done(self.running()) {
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "{}",
                self.running()
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

#[cfg(unix)]
#[test]
fn solvers_end_with_their_call() {
    let prove = |id: i32| {
        let arguments = json!({"path": "examples/lock.qed", "timeout": 3600});
        let params = json!({"name": "prove", "arguments": arguments, "_meta": meta()});
        json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": params}).to_string()
    };
    let solver = Solver::new("solver");
    let mut c = Client::with(vec![solver.0.clone()]);
    c.write(&prove(70));
    solver.wait(|n| n > 0);
    let asked = fs::read_to_string(solver.0.join("z3.args")).unwrap();
    assert!(asked.contains(" -t:3600000 "), "{asked}");
    // The id is taken until the call ends.
    c.write(&prove(70));
    let refused = c.read();
    assert_eq!((error(&refused).0, &refused["id"]), (-32600, &json!(70)));
    c.write(r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":70}}"#);
    solver.wait(|n| n == 0);
    c.write(&prove(71));
    solver.wait(|n| n > 0);
    c.close();
    solver.wait(|n| n == 0);
    // Also when the server has no time to end them.
    let mut c = Client::with(vec![solver.0.clone()]);
    c.write(&prove(72));
    solver.wait(|n| n > 0);
    c.child.kill().unwrap();
    c.child.wait().unwrap();
    solver.wait(|n| n == 0);
    fs::remove_dir_all(solver.0).unwrap();
}

#[test]
fn quick_calls_answer_after_the_input_ends() {
    let mut c = Client::new();
    let params = json!({"name": "check", "arguments": {"source": UP}, "_meta": meta()});
    let call = json!({"jsonrpc": "2.0", "id": "last", "method": "tools/call", "params": params});
    c.write(&call.to_string());
    drop(c.input.take());
    assert_eq!(c.read()["id"], "last");
    c.close();
}

#[test]
fn a_client_that_reads_late_gets_every_answer() {
    let mut c = Client::new();
    let params = json!({"name": "guide", "_meta": meta()});
    for id in 0..40 {
        let call = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": params});
        c.write(&call.to_string());
    }
    drop(c.input.take());
    // The calls are over by now, but their answers do not fit in the pipe.
    std::thread::sleep(Duration::from_millis(500));
    for _ in 0..40 {
        c.read();
    }
    c.close();
}

#[test]
fn a_client_that_does_not_read_keeps_no_server() {
    let mut c = Client::new();
    let params = json!({"name": "guide", "_meta": meta()});
    for id in 0..40 {
        let call = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": params});
        c.write(&call.to_string());
        c.write(&json!({"jsonrpc": "2.0", "id": "p", "method": "ping"}).to_string());
    }
    drop(c.input.take());
    let start = Instant::now();
    while c.child.try_wait().unwrap().is_none() {
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn progress_and_cancelling() {
    let mut c = Client::new();
    let mut asked = meta();
    asked["progressToken"] = json!("p1");
    let slow = |id: Value, meta: &Value| {
        let arguments = json!({"source": HUGE, "time_limit": 600});
        json!({
            "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": {"name": "check", "arguments": arguments, "_meta": meta},
        })
        .to_string()
    };
    c.write(&slow(json!("slow"), &asked));
    let mut last = 0;
    for _ in 0..2 {
        let note = c.read();
        assert_eq!(note["method"], "notifications/progress");
        let params = &note["params"];
        assert_eq!(params["progressToken"], "p1");
        let message = params["message"].as_str().unwrap();
        assert!(message.contains("to explore"), "{message}");
        let now = params["progress"].as_u64().unwrap();
        // One a second.
        assert!(now >= last + 900, "{last} {now}");
        last = now;
    }
    // The server still answers, and says nothing more about a cancelled call.
    let cancel = json!({"requestId": "slow"});
    c.write(
        &json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": cancel})
            .to_string(),
    );
    loop {
        c.write(&json!({"jsonrpc": "2.0", "id": 0, "method": "ping"}).to_string());
        let message = c.read();
        if message["id"] == 0 {
            break;
        }
        assert_eq!(message["method"], "notifications/progress", "{message}");
    }
    std::thread::sleep(Duration::from_secs(2));
    // Without a token there are no progress messages. A client that leaves
    // stops the call.
    c.write(&slow(json!(5), &meta()));
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(c.raw("ping", json!({}))["result"], json!({}));
    c.close();
}
