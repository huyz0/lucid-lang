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
        let mut dirs: Vec<PathBuf> = vec![];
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

/// Counts for a very long time.
const HUGE: &str = "var a: 0..5000 = 0\nvar b: 0..5000 = 0\n\
    action A:\n    when a < 5000\n    a += 1\naction B:\n    when b < 5000\n    b += 1\n";

const UP: &str = "var x: 0..2 = 0\naction Up:\n    when x < 2\n    x += 1\ndone when x == 2\n";

#[test]
fn the_current_revision() {
    let mut c = Client::new();
    let found = c.ask("server/discover", json!({}));
    assert_eq!(
        found["supportedVersions"],
        json!([VERSION, "2025-11-25", "2025-06-18"])
    );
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
        json!({"supported": [VERSION, "2025-11-25", "2025-06-18"], "requested": "1900-01-01"})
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
    c.close();
}

#[test]
fn messages_that_are_not_requests() {
    let mut c = Client::new();
    c.write("");
    c.write("  ");
    c.write("{nonsense");
    let answer = c.read();
    assert_eq!((error(&answer).0, &answer["id"]), (-32700, &Value::Null));
    c.write(r#"{"jsonrpc":"2.0","id":7}"#);
    assert_eq!(error(&c.read()).0, -32600);
    c.write(r#"[1]"#);
    assert_eq!(error(&c.read()).0, -32600);
    // Unknown notifications get no answer.
    c.write(r#"{"jsonrpc":"2.0","method":"notifications/other"}"#);
    c.write(r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":99}}"#);
    let unknown = c.raw("tools/call", json!({"name": "fly", "_meta": meta()}));
    assert_eq!(error(&unknown), (-32602, "unknown tool `fly`".into()));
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
    assert!(text.starts_with("FAILS: "), "{text}");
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
    assert!(text.starts_with("FAILS: "), "{text}");
    let unknown = "var x: 0..1 = 0\naction A:\n    x = 1\nexpect \"small\": always x < 1\n";
    let text = c
        .call("check", json!({"source": unknown, "max_states": 1}))
        .unwrap();
    assert!(text.starts_with("NOT DECIDED: "), "{text}");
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
        "`start` is 1, but the model has 1 initial states",
    );
    let show = |e: &str| json!({"source": UP, "show": [e]});
    refused("explore", show("y + 1"), "`show` has mistakes.");
    refused("explore", show("x\ny"), "expressions of one line");
    refused("explore", show("x # y"), "expressions of one line");
    refused("explore", show(" "), "expressions of one line");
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
    c.call("explore", path).unwrap();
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
    for link in links {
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

#[test]
fn long_answers_lose_their_middle() {
    let mut c = Client::new();
    let long = "var x: 0..900 = 0\naction Up:\n    x += 1\nexpect \"small\": always x < 800\n";
    let text = c.call("check", json!({"source": long})).unwrap();
    assert_eq!(text.lines().count(), 301);
    assert!(text.contains("\n    … "), "{text}");
    assert!(text.contains("    0. initial state"));
    assert!(text.contains("reachable states"));
    let cut: usize = text
        .split_once("… ")
        .unwrap()
        .1
        .split_once(' ')
        .unwrap()
        .0
        .parse()
        .unwrap();
    // Two runs, one of 800 steps and one that leaves the type of `x`.
    assert!((1400..1800).contains(&cut), "{cut}");
    c.close();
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
        assert!(params["message"].as_str().unwrap().contains("states"));
        let now = params["progress"].as_u64().unwrap();
        assert!(now > last);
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
