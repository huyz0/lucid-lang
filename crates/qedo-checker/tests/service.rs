use std::{
    fs,
    io::{BufRead, BufReader},
    path::PathBuf,
    process::{Child, Command, Stdio},
};

const MODEL: &str = include_str!("../../../examples/bank.qed");
const CFG: &str = include_str!("../../../examples/attached/service.attach.yaml");
const BANK: &str = include_str!("../../../examples/attached/bank_service.py");

struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn server(src: &str) -> (Server, String) {
    let mut proc = Server(
        Command::new(if cfg!(windows) { "python" } else { "python3" })
            .args(["-c", src, "0"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let mut origin = String::new();
    BufReader::new(proc.0.stdout.take().unwrap())
        .read_line(&mut origin)
        .unwrap();
    assert!(origin.starts_with("http://127.0.0.1:"));
    (proc, origin.trim().to_string())
}

struct Project(PathBuf);
impl Project {
    fn new(tag: &str) -> Self {
        let p =
            Self(std::env::temp_dir().join(format!("qedo-service-{tag}-{}", std::process::id())));
        fs::create_dir(&p.0).unwrap();
        p.write("bank.qed", MODEL);
        p.write("http.yaml", CFG);
        p
    }
    fn write(&self, file: &str, text: &str) {
        fs::write(self.0.join(file), text).unwrap();
    }
    fn run(&self, origin: &str, args: &[&str], status: i32) -> String {
        let out = Command::new(env!("CARGO_BIN_EXE_qedo"))
            .current_dir(&self.0)
            .args(["service", "--base-url", origin])
            .args(args)
            .env("NO_PROXY", "127.0.0.1")
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(status), "{args:?}: {out:?}");
        String::from_utf8(if status == 0 { out.stdout } else { out.stderr }).unwrap()
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
const ARGS: &[&str] = &["bank.qed", "--attach", "http.yaml"];

#[test]
fn service_replay_checks_success_and_refusal() {
    let p = Project::new("bank");
    let (proc, origin) = server(BANK);
    assert!(p
        .run(&origin, ARGS, 0)
        .contains("Bank: 6 service cases passed"));
    let header = CFG.lines().map(|l| format!("# {l}\n")).collect::<String>();
    p.write(
        "bank.qed",
        &format!("# @qedo.attach\n{header}# @qedo.end\n{MODEL}"),
    );
    assert!(p.run(&origin, &["bank.qed"], 0).contains("6 service cases"));
    assert!(p.run(&origin, ARGS, 2).contains("exactly one"));
    drop(proc);
    assert!(p.run(&origin, &["bank.qed"], 2).contains("step 0 (reset)"));
    p.write("bank.qed", MODEL);
    for (from, to, err) in [
        ("+= 10", "+= 9", "bob: expected 10, observed 9"),
        (
            "if accepted:",
            "if not accepted: balances['toBalance'] += 1\n        if accepted:",
            "bob: expected 30, observed 31",
        ),
        ("\"ok\": accepted", "\"ok\": False", "unexpected refusal"),
        ("\"ok\": accepted", "\"ok\": True", "unexpected acceptance"),
    ] {
        let (_proc, origin) = server(&BANK.replace(from, to));
        let failure = p.run(&origin, ARGS, 1);
        assert!(
            failure.contains(err) && failure.contains("step ") && failure.contains("transfer"),
            "{failure}"
        );
    }
}

#[test]
fn observations_respect_model_types() {
    let p = Project::new("collections");
    p.write(
        "http.yaml",
        "model: Collections\nreset: /test/reset\nobserve: /balances\n",
    );
    for (ty, observed, status) in [
        (
            "9007199254740992..9007199254740993 = 9007199254740992",
            "9007199254740993",
            1,
        ),
        ("set of 0..2 = {1, 2}", "[2, 1]", 0),
        ("set of 0..2 = {1, 2}", "[1]", 1),
        ("list of 0..2 max 2 = [1, 2]", "[2, 1]", 1),
        ("list of set of 0..2 max 1 = [{1, 2}]", "[[2, 1]]", 0),
    ] {
        p.write(
            "bank.qed",
            &format!("model \"Collections\"\nvar items: {ty}\n"),
        );
        let (_proc, origin) = server(&BANK.replace(
            "self.reply(self.server.balances)",
            &format!("self.reply({{'items': {observed}}})"),
        ));
        p.run(&origin, ARGS, status);
    }
}

#[test]
fn bad_http_is_not_a_model_verdict() {
    let p = Project::new("protocol");
    for (from, to, err) in [
        ("json.dumps(data).encode()", "b'{'", "invalid JSON"),
        ("json.dumps(data).encode()", "b'[]'", "expected JSON object"),
        ("\"ok\": accepted", "\"ok\": 1", "expected boolean ok"),
        (
            "self.reply(self.server.balances)",
            "self.reply({})",
            "missing observation",
        ),
        (
            "self.send_response(200)",
            "self.send_response(302)",
            "HTTP 302",
        ),
        (
            "self.send_response(200)",
            "self.send_response(500)",
            "HTTP 500",
        ),
    ] {
        let (_proc, origin) = server(&BANK.replace(from, to));
        let failure = p.run(&origin, ARGS, 2);
        assert!(failure.contains(err), "{failure}");
    }
}

#[test]
fn configuration_errors_precede_http() {
    let p = Project::new("config");
    let origin = "http://127.0.0.1:1";
    for (from, to, err) in [
        ("model: Bank", "model: Other", "expected model"),
        (
            "reset: /test/reset",
            "reset: /reset\nreset: /other",
            "duplicate field",
        ),
        ("observe: /balances", "observe: /a//b", "invalid endpoint"),
        ("/test/reset", "/reset?q", "invalid endpoint"),
        ("/test/reset", "https://other", "expected /path"),
        ("action.Teller.transfer", "action.typo", "missing endpoint"),
        ("toBalance", "fromBalance", "duplicate state"),
        ("toBalance", "", "empty or duplicate state"),
        ("teller", "", "empty JSON key"),
        ("ok", "", "empty JSON key"),
        ("accepted: ok", "bogus: ok", "unknown mapping"),
        ("model: Bank", "model", "expected key"),
    ] {
        p.write("http.yaml", &CFG.replace(from, to));
        let failure = p.run(origin, ARGS, 2);
        assert!(failure.contains(err), "{failure}");
    }
    // A name of several words is written as it is, or as one word.
    p.write(
        "two.qed",
        &MODEL.replace("model \"Bank\"", "model \"My bank\""),
    );
    for (name, fits) in [("My bank", true), ("My_bank", true), ("Bank", false)] {
        p.write(
            "http.yaml",
            &CFG.replace("model: Bank", &format!("model: {name}")),
        );
        let failure = p.run(origin, &["two.qed", "--attach", "http.yaml"], 2);
        assert_eq!(
            failure.contains("expected model My bank"),
            !fits,
            "{failure}"
        );
    }
    p.write("http.yaml", "# only a comment\n\nmodel: Other");
    assert!(p
        .run("https://[::1]:8443", ARGS, 2)
        .contains("expected model"));
    p.write("http.yaml", CFG);
    for bad in [
        "file:///tmp",
        "http://",
        "http://host/path",
        "https://bad@host",
    ] {
        let err = p.run(bad, ARGS, 2);
        assert!(err.contains("origin") || err.contains("host with"), "{err}");
    }
    assert!(p
        .run(
            origin,
            &["bank.qed", "--attach", "http.yaml", "--max", "1"],
            2
        )
        .contains("--max"));
    for args in [&["file.java"][..], &["--bad"], &[]] {
        assert!(p.run(origin, args, 2).starts_with("usage:"));
    }
}
#[test]
fn native_service() {
    let p = Project::new("native");
    let (_proc, origin) = server(
        &BANK
            .replace("teller", "id")
            .replace("\"ok\"", "\"accepted\""),
    );
    let text=format!("@location(url=\"{origin}\")\n@reset(\"POST /test/reset\")\n@observe(\"GET /balances\")\n{MODEL}").replace("var alice","@field(\"fromBalance\")\nvar alice").replace("var bob","@field(\"toBalance\")\nvar bob").replace("    action transfer","    @bind(\"POST /transfer\")\n    action transfer");
    p.write("bank.qed", &text);
    assert!(p.run(&origin, &["bank.qed"], 0).contains("6 service cases"));
    assert!(p
        .run("http://localhost", &["bank.qed"], 2)
        .contains("matching --base-url"));
}

#[test]
fn arguments_go_into_the_body() {
    let p = Project::new("arguments");
    let model = MODEL
        .replace("action transfer:", "action transfer(amount: 1..2):")
        .replace(">= 10", ">= 10 * amount")
        .replace("alice -= 10", "alice -= 10 * amount")
        .replace("bob += 10", "bob += 10 * amount");
    p.write("bank.qed", &model);
    let bank = BANK
        .replace(">= 10", ">= 10 * data['amount']")
        .replace("-= 10", "-= 10 * data['amount']")
        .replace("+= 10", "+= 10 * data['amount']");
    let (_proc, origin) = server(&bank);
    p.run(&origin, ARGS, 0);
    // A service that ignores the amount.
    let (_other, origin) = server(BANK);
    let failure = p.run(&origin, ARGS, 1);
    assert!(
        failure.contains(r#"(Teller[1].transfer {"amount":"#),
        "{failure}"
    );
    p.write("bank.qed", &model.replace("amount", "teller"));
    let failure = p.run(&origin, ARGS, 2);
    assert!(
        failure
            .contains("Teller[1].transfer: the parameter teller has the same key as the actor ID"),
        "{failure}"
    );
    // A single actor sends no ID, so its parameter can have that key.
    let single = model
        .replace("amount", "teller")
        .replace("actor Teller count 2:", "actor Teller:");
    p.write("bank.qed", &single);
    let (_single, origin) = server(&bank.replace("amount", "teller"));
    p.run(&origin, ARGS, 0);
}
