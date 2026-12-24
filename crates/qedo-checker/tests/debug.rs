//! The debugger as a program that is not the `qedo` command uses it: with
//! files of its own and with results that the person has already seen.
use qedo_checker::{
    check_with,
    debug::{Debugger, Host},
    explore::{LoadFn, Options},
    Report,
};
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Arc};

/// A model that lives in memory, and what it may read.
#[derive(Clone)]
struct Page {
    source: String,
    load: Option<LoadFn>,
}

impl Host for Page {
    fn open(&self, program: &str) -> Result<(String, String), String> {
        Ok((program.into(), self.source.clone()))
    }

    fn real(&self, path: &str) -> Option<PathBuf> {
        Some(path.into())
    }

    fn loader(&self, _: &str) -> Option<LoadFn> {
        self.load.clone()
    }
}

struct Client {
    debugger: Debugger,
    page: Page,
    events: Vec<Value>,
}

impl Client {
    fn new(source: &str, load: Option<LoadFn>) -> Client {
        let page = Page {
            source: source.into(),
            load,
        };
        let debugger = Debugger::new(Box::new(page.clone()));
        let (page, events) = (page, vec![]);
        let mut client = Client {
            debugger,
            page,
            events,
        };
        client.ask("initialize", json!({})).unwrap();
        client
    }

    fn reports(&self) -> Vec<Report> {
        let load = self.page.load.clone();
        let options = Options {
            load,
            ..Options::default()
        };
        check_with(&self.page.source, &options).unwrap()
    }

    fn ask(&mut self, command: &str, arguments: Value) -> Result<Value, String> {
        let request = json!({"seq": 7, "command": command, "arguments": arguments});
        assert!(self.debugger.receive(&request));
        self.answer()
    }

    fn answer(&mut self) -> Result<Value, String> {
        let mut answer = Err("no answer".to_string());
        for mut message in self.debugger.messages() {
            if message["type"] == "event" {
                self.events.push(message);
            } else if message["success"] == true {
                answer = Ok(message["body"].take());
            } else {
                answer = Err(message["message"].as_str().unwrap().into());
            }
        }
        answer
    }

    /// Starts with results that the person has seen, up to the first stop.
    fn known(&mut self, mut arguments: Value) -> Result<(), String> {
        arguments["program"] = json!("model.qed");
        self.ask("launch", arguments)?;
        self.ask("configurationDone", json!({}))?;
        if let Some(work) = self.debugger.work() {
            let reports = self.reports();
            self.debugger.known(work.id, reports);
            let _ = self.answer();
        }
        assert!(self.debugger.work().is_none(), "one check");
        match self.events.iter().any(|e| e["event"] == "stopped") {
            true => Ok(()),
            false => Err(self.said()),
        }
    }

    fn said(&mut self) -> String {
        let said = self.events.iter().filter(|e| e["event"] == "output");
        let said = said
            .map(|e| e["body"]["output"].as_str().unwrap())
            .collect();
        self.events.clear();
        said
    }

    fn value(&mut self, expression: &str) -> Value {
        let value = self.ask("evaluate", json!({"expression": expression}));
        value.unwrap()["result"].take()
    }

    fn last(&mut self) -> String {
        let trace = self.ask("stackTrace", json!({})).unwrap();
        trace["stackFrames"][0]["name"].as_str().unwrap().into()
    }
}

const SWEPT: &str =
    "const N = 1\nvar x: 0..5 = any\nassume x <= N\naction Up:\n    when x < N\n    \
    x += 1\ndone when x == N\nexpect \"small\": always x < 2\nexpect \"two\": possible x == 2\n\
    check:\n    N in 1..3\n";

#[test]
fn a_result_is_followed_by_its_place() {
    let mut c = Client::new(SWEPT, None);
    let reports = c.reports();
    let place = |model: usize, name: &str| {
        let results = &reports[model].results;
        results.iter().position(|r| r.name == name).unwrap()
    };
    let small = place(2, "small");
    c.known(json!({"model": 2, "result": small})).unwrap();
    let said = c.said();
    let first = "This run breaks \"small\" with N = 3.\n";
    assert!(
        said.starts_with(first),
        "the results are not repeated: {said}"
    );
    c.ask("continue", json!({})).unwrap();
    assert_eq!(c.value("(N, x)"), "(3, 2)");
    // Also one that shows a rule.
    let mut c = Client::new(SWEPT, None);
    let two = place(1, "two");
    c.known(json!({"model": 1, "result": two})).unwrap();
    let first = "This run shows \"two\" with N = 2.\n";
    assert!(c.said().starts_with(first));

    let refused = |arguments: Value| {
        let mut c = Client::new(SWEPT, None);
        c.known(arguments).unwrap_err()
    };
    let none = "this result has no run to follow\n";
    assert_eq!(refused(json!({"model": 0, "result": small})), none);
    assert_eq!(refused(json!({"model": 0, "result": two})), none);
    let missing = "the check has no such result\n";
    assert_eq!(refused(json!({"model": 1, "result": 99})), missing);
    assert_eq!(refused(json!({"model": 3, "result": small})), missing);
    let odd = refused(json!({"model": -1}));
    assert_eq!(odd, "`model` must be a whole number from 0, not -1");
    let odd = refused(json!({"result": "small"}));
    assert_eq!(odd, "`result` must be a whole number from 0, not \"small\"");
    let mut c = Client::new(SWEPT, None);
    c.known(json!({"walk": true, "model": 0, "result": 99}))
        .unwrap();
    let gone = refused(json!({"model": 3, "walk": true}));
    assert_eq!(gone, "the model does not check these constants\n");
    let huge = refused(json!({"model": u64::MAX, "result": 0}));
    assert_eq!(huge, missing);
}

#[test]
fn an_error_is_only_told_about_the_model_that_was_asked_for() {
    let source = "const N = 1\nvar x: 0..1 = N\ncheck:\n    N in 1..2\n";
    let refused = |arguments: Value| {
        let mut c = Client::new(source, None);
        c.known(arguments).unwrap_err()
    };
    let missing = "the check has no such result\n";
    assert_eq!(refused(json!({"model": 0, "result": 99})), missing);
    let error = refused(json!({"model": 1, "result": 99}));
    assert!(error.contains("`x` is 2"), "{error}");
    let other = json!({"model": 1, "result": 99, "constants": {"N": 1}});
    assert_eq!(refused(other), missing);
}

#[test]
fn two_results_with_one_name_are_told_apart() {
    let source = "var x: 0..2 = 0\nvar y: 0..2 = 0\naction X:\n    when x < 2\n    x += 1\n\
        action Y:\n    when y < 2\n    y += 1\ndone when true\n\
        expect \"same\": always x < 1\nexpect \"same\": always y < 2\n";
    let steps = |result: Option<usize>| {
        let mut c = Client::new(source, None);
        let index = result.map(|n| {
            let results = c.reports()[0].results.clone();
            let mut same = (0..results.len()).filter(|i| results[*i].name == "same");
            same.nth(n).unwrap()
        });
        c.known(json!({"result": index, "property": "same"}))
            .unwrap();
        c.ask("continue", json!({})).unwrap();
        c.last()
    };
    assert_eq!(steps(Some(0)), "1. X");
    assert_eq!(steps(Some(1)), "2. Y");
    assert_eq!(steps(None), "1. X");
}

#[test]
fn a_walk_begins_in_any_state_of_any_combination() {
    let mut c = Client::new(SWEPT, None);
    let starts = c.ask("qedo/starts", json!({"program": "model.qed"}));
    let all = json!({"models": [
        {"constants": "N = 1", "starts": 2},
        {"constants": "N = 2", "starts": 3},
        {"constants": "N = 3", "starts": 4},
    ]});
    assert_eq!(starts.unwrap(), all);
    c.known(json!({"walk": true, "model": 2, "start": 3}))
        .unwrap();
    assert!(c.said().contains("initial state 3 of 0..3."));
    assert_eq!(c.value("(N, x)"), "(3, 3)");
    let wrong = "`x` is 7";
    let mut c = Client::new("var x: 0..1 = 7\n", None);
    let none = c.ask("qedo/starts", json!({"program": "model.qed"}));
    let none = none.unwrap();
    assert_eq!(none["models"][0]["starts"], 0, "{none}");
    let why = c.known(json!({"walk": true})).unwrap_err();
    assert!(why.contains(wrong), "{why}");
    let mut c = Client::new("var x: 0..1 = any\nassume x > 1\n", None);
    let why = c.known(json!({"walk": true})).unwrap_err();
    assert_eq!(why, "the model has no initial state for these constants\n");
    let mut c = Client::new("var x: 0..1 = y\n", None);
    let mistake = c.ask("qedo/starts", json!({"program": "model.qed"}));
    assert!(mistake.unwrap_err().contains("--> 1:15"));
}

#[test]
fn files_are_read_as_the_check_reads_them() {
    let refines = "var x: 0..2 = 0\naction Up:\n    when x < 2\n    x += 1\ndone when x == 2\n\
        refines \"other.qed\" where s means x\nexpect \"small\": always x < 1\n";
    // The check accepts this without the file, so the debugger does too.
    let mut c = Client::new(refines, None);
    c.known(json!({"property": "small"})).unwrap();
    c.ask("next", json!({})).unwrap();
    assert_eq!(c.value("x + 1"), "2");
    assert_eq!(
        c.ask("stackTrace", json!({})).unwrap()["stackFrames"][0]["line"],
        2
    );

    let load = |text: Result<&'static str, &'static str>| -> Option<LoadFn> {
        Some(Arc::new(move |name| {
            assert_eq!(name, "other.qed");
            text.map(str::to_string).map_err(str::to_string)
        }))
    };
    let uses = "use \"other.qed\" as M\nexpect \"low\": always M.s < 1\n";
    let mut c = Client::new(
        uses,
        load(Ok(
            "var s: 0..2 = 0\naction Go:\n    when s < 2\n    s += 1\n",
        )),
    );
    c.known(json!({})).unwrap();
    c.ask("next", json!({})).unwrap();
    assert_eq!(c.last(), "1. M.Go");
    assert_eq!(c.value("M.s"), "1");
    let mut c = Client::new(uses, load(Err("it is outside the repository")));
    let why = c.known(json!({})).unwrap_err();
    assert!(why.contains("it is outside the repository"), "{why}");
}

#[test]
fn a_late_question_never_gets_another_value() {
    let mut c = Client::new(SWEPT, None);
    c.known(json!({"walk": true, "model": 2})).unwrap();
    let scope = |c: &mut Client| {
        let scopes = c.ask("scopes", json!({})).unwrap();
        scopes["scopes"].as_array().unwrap().last().unwrap()["variablesReference"].clone()
    };
    let open = |c: &mut Client, n: &Value| c.ask("variables", json!({"variablesReference": n}));
    let before = scope(&mut c);
    assert!(open(&mut c, &before).is_ok());
    c.ask("next", json!({})).unwrap();
    let after = scope(&mut c);
    assert!(open(&mut c, &after).is_ok());
    let late = open(&mut c, &before).unwrap_err();
    assert_eq!(late, "these values are from an earlier step");
    let next = json!(after.as_u64().unwrap() + 1);
    assert!(open(&mut c, &next).is_err());
    // Nor does a question from before another launch, moved or not.
    let mut before = after;
    for _ in 0..2 {
        c.known(json!({"walk": true, "model": 2})).unwrap();
        let last = scope(&mut c);
        assert!(last.as_u64() > before.as_u64());
        assert_eq!(open(&mut c, &before).unwrap_err(), late);
        assert!(open(&mut c, &last).is_ok());
        before = last;
    }
    let mut c = Client::new(SWEPT, None);
    c.known(json!({"walk": true, "model": 2})).unwrap();
    let before = scope(&mut c);
    c.known(json!({"walk": true, "model": 2})).unwrap();
    assert!(scope(&mut c).as_u64() > before.as_u64());
}

#[test]
fn results_are_never_taken_for_another_launch() {
    let mut c = Client::new(SWEPT, None);
    let launch = json!({"program": "model.qed", "model": 2, "result": 0});
    let start = |c: &mut Client| {
        c.ask("launch", launch.clone()).unwrap();
        c.debugger.work().unwrap()
    };
    // The answer is there before the breakpoints, then comes another launch.
    let first = start(&mut c);
    c.debugger.checked(first.id, Err("the first".into()));
    let second = start(&mut c);
    c.ask("configurationDone", json!({})).unwrap();
    assert_eq!(c.said(), "");
    // The next launch does not wait for the check, or for `terminate`.
    c.ask("terminate", json!({})).unwrap();
    let third = start(&mut c);
    c.ask("configurationDone", json!({})).unwrap();
    c.debugger.checked(second.id, Err("the second".into()));
    let _ = c.answer();
    assert_eq!(c.said(), "");
    let reports = c.reports();
    c.debugger.known(third.id, reports);
    let _ = c.answer();
    assert!(c.said().starts_with("This run breaks"));
}

#[test]
fn an_editor_may_be_ready_before_it_launches() {
    let mut c = Client::new(SWEPT, None);
    c.ask("configurationDone", json!({})).unwrap();
    let launch = json!({"program": "model.qed", "walk": true});
    c.ask("launch", launch).unwrap();
    assert_eq!(c.last(), "0. initial state");
}

#[test]
fn a_launch_begins_afresh() {
    let mut c = Client::new(
        "var x: 0..2 = 0\naction Up:\n    when x < 2\n    x += 1\ndone when x == 2\n\
        expect \"small\": always x < 2\n",
        None,
    );
    let progress = json!({"supportsProgressReporting": true});
    c.ask("initialize", progress).unwrap();
    let launch = json!({"program": "model.qed", "stopOnEntry": false});
    c.known(launch.clone()).unwrap();
    let stop = json!({"source": {"path": "model.qed"}, "breakpoints": [{"line": 4}]});
    c.ask("setBreakpoints", stop).unwrap();
    c.events.clear();
    c.ask("launch", launch.clone()).unwrap();
    let work = c.debugger.work().unwrap();
    assert!(c.ask("stackTrace", json!({})).is_err());
    c.debugger.progress(work.id - 1, "of the check before");
    c.debugger.progress(work.id, "of this check");
    let _ = c.answer();
    let lines = c.events.iter().filter(|e| e["event"] == "progressUpdate");
    let lines: Vec<_> = lines.map(|e| e["body"]["message"].clone()).collect();
    assert_eq!(lines, ["of this check"]);
    // It waits for its own breakpoints.
    let reports = c.reports();
    c.debugger.known(work.id, reports);
    let _ = c.answer();
    assert_eq!(c.said(), "");
    c.ask("configurationDone", json!({})).unwrap();
    assert_eq!(c.last(), "2. Up", "the breakpoint before is gone");
    // The editor sees the end of every check, also of one that is left.
    c.events.clear();
    let shown = |c: &mut Client| -> Vec<String> {
        let events = c.events.drain(..);
        let names = events.map(|e| e["event"].as_str().unwrap().to_string());
        names.filter(|name| name.starts_with("progress")).collect()
    };
    c.ask("launch", launch.clone()).unwrap();
    let left = c.debugger.work().unwrap();
    c.ask("launch", launch).unwrap();
    let again = ["progressStart", "progressEnd", "progressStart"];
    assert_eq!(shown(&mut c), again);
    c.known(json!({"walk": true})).unwrap();
    c.debugger.checked(left.id, Err("late".into()));
    let _ = c.answer();
    assert_eq!(shown(&mut c), ["progressEnd"]);
}

#[test]
fn the_host_runs_the_check_and_sends_the_rest() {
    let mut c = Client::new(SWEPT, None);
    let launch = json!({"program": "model.qed", "timeLimit": 5});
    c.ask("launch", launch).unwrap();
    let work = c.debugger.work().unwrap();
    assert_eq!((work.source.as_str(), work.seconds), (SWEPT, 5));
    assert!(work.load.is_none());
    // Nothing is said before the editor has sent its breakpoints.
    let reports = c.reports();
    c.debugger.checked(work.id, Ok(reports));
    c.ask("threads", json!({})).unwrap();
    assert_eq!(c.said(), "");
    c.ask("configurationDone", json!({})).unwrap();
    let said = c.said();
    assert!(said.contains("\"small\" fails after"), "{said}");
    // An answer to the last request still has to be sent.
    assert!(!c
        .debugger
        .receive(&json!({"seq": 9, "command": "disconnect"})));
    assert_eq!(c.answer().unwrap(), json!({}));
}
