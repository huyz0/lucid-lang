//! Finding step events in logs: JSON records anywhere in a text, each holding
//! a `qedo` object (or a string of one) at any depth (§8.5 of the spec).

use super::jsonv::{self, Json};

/// One step event found in a log.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    /// Which input it came from, and the line where its record starts.
    pub file: usize,
    pub line: usize,
    pub init: bool,
    pub step: Option<String>,
    pub actor: Option<String>,
    pub id: Option<Json>,
    pub state: Vec<(String, Json)>,
    pub run: Option<String>,
    pub seq: Option<i64>,
}

/// A malformed event: where it is and what is wrong.
#[derive(Clone, Debug, PartialEq)]
pub struct EventError {
    pub file: usize,
    pub line: usize,
    pub message: String,
}

/// Every step event in a text, in order. Text that is not JSON is skipped.
pub fn scan(file: usize, text: &str) -> Result<Vec<Event>, EventError> {
    let mut out = Vec::new();
    let mut line = 1;
    let mut i = 0;
    let bytes = text.as_bytes();
    while i < bytes.len() {
        match bytes[i] {
            b'\n' => {
                line += 1;
                i += 1;
            }
            b'{' | b'[' => match jsonv::parse_prefix(&text[i..]) {
                Ok((record, len)) => {
                    find(&record, file, line, &mut out)?;
                    line += text[i..i + len].matches('\n').count();
                    i += len;
                }
                Err(_) => {
                    // Not a JSON record: skip the rest of the line.
                    match text[i..].find('\n') {
                        Some(n) => i += n,
                        None => break,
                    }
                }
            },
            _ => i += 1,
        }
    }
    Ok(out)
}

fn find(j: &Json, file: usize, line: usize, out: &mut Vec<Event>) -> Result<(), EventError> {
    match j {
        Json::Obj(fields) => {
            // OpenTelemetry's OTLP JSON: {"key": "qedo", "value": {"stringValue": "…"}}.
            if j.get("key").and_then(Json::as_str) == Some("qedo") {
                if let Some(s) = j
                    .get("value")
                    .and_then(|v| v.get("stringValue"))
                    .and_then(Json::as_str)
                {
                    out.push(event_from_str(s, file, line)?);
                    return Ok(());
                }
            }
            for (k, v) in fields {
                if k == "qedo" {
                    match v {
                        Json::Obj(_) => out.push(event(v, file, line)?),
                        Json::Str(s) => out.push(event_from_str(s, file, line)?),
                        _ => {
                            return Err(error(
                                file,
                                line,
                                "`qedo` must be an object or a string holding one",
                            ))
                        }
                    }
                } else {
                    find(v, file, line, out)?;
                }
            }
            Ok(())
        }
        Json::Arr(items) => items.iter().try_for_each(|v| find(v, file, line, out)),
        _ => Ok(()),
    }
}

fn error(file: usize, line: usize, message: &str) -> EventError {
    EventError {
        file,
        line,
        message: message.to_string(),
    }
}

fn event_from_str(s: &str, file: usize, line: usize) -> Result<Event, EventError> {
    let j = jsonv::parse(s)
        .map_err(|e| error(file, line, &format!("the `qedo` string is not JSON: {e}")))?;
    if !matches!(j, Json::Obj(_)) {
        return Err(error(
            file,
            line,
            "`qedo` must be an object or a string holding one",
        ));
    }
    event(&j, file, line)
}

/// Reads the fields of a `qedo` object.
pub fn event(j: &Json, file: usize, line: usize) -> Result<Event, EventError> {
    let text = |key: &str| -> Result<Option<String>, EventError> {
        match j.get(key) {
            None | Some(Json::Null) => Ok(None),
            Some(Json::Str(s)) => Ok(Some(s.clone())),
            Some(_) => Err(error(file, line, &format!("`{key}` must be a string"))),
        }
    };
    let init = match j.get("init") {
        None | Some(Json::Null) | Some(Json::Bool(false)) => false,
        Some(Json::Bool(true)) => true,
        Some(_) => return Err(error(file, line, "`init` must be true or false")),
    };
    let step = text("step")?;
    if step.is_none() && !init {
        return Err(error(
            file,
            line,
            "an event needs a `step` (or `\"init\": true`)",
        ));
    }
    let run = match j.get("run") {
        Some(Json::Int(i)) => Some(i.to_string()),
        _ => text("run")?,
    };
    let seq = match j.get("seq") {
        None | Some(Json::Null) => None,
        Some(Json::Int(i)) => Some(*i),
        Some(_) => return Err(error(file, line, "`seq` must be a whole number")),
    };
    let state = match j.get("state") {
        None | Some(Json::Null) => vec![],
        Some(Json::Obj(fields)) => fields.clone(),
        Some(_) => return Err(error(file, line, "`state` must be an object")),
    };
    Ok(Event {
        file,
        line,
        init,
        step,
        actor: text("actor")?,
        id: j.get("id").filter(|v| **v != Json::Null).cloned(),
        state,
        run,
        seq,
    })
}

/// The events of each run, with its name.
pub type Runs = Vec<(Option<String>, Vec<Event>)>;

/// Two events of one run whose order cannot be known: the file and line of
/// each, and why.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderError {
    pub places: [(usize, usize); 2],
    pub message: String,
}

/// Splits events into runs, in order of first appearance, and puts the events
/// of each run in order: by `seq` if its steps have one, else as they came.
pub fn runs(events: Vec<Event>) -> Result<Runs, OrderError> {
    let mut out = Runs::new();
    for e in events {
        match out.iter_mut().find(|(r, _)| *r == e.run) {
            Some((_, list)) => list.push(e),
            None => out.push((e.run.clone(), vec![e])),
        }
    }
    for (_, list) in &mut out {
        order(list)?;
    }
    Ok(out)
}

/// Orders one run. An `init` event without `seq` comes before all numbered
/// steps. Any other doubt is an error, because a wrong order can make a
/// correct run fail and a wrong one pass.
fn order(list: &mut [Event]) -> Result<(), OrderError> {
    let unknown = |a: &Event, b: &Event, why: String| OrderError {
        places: [(a.file, a.line), (b.file, b.line)],
        message: match &a.run {
            Some(run) => format!("the order of these events of run \"{run}\" is unknown: {why}"),
            None => format!("the order of these events is unknown: {why}"),
        },
    };
    let step = |numbered: bool| list.iter().find(|e| !e.init && e.seq.is_some() == numbered);
    match (step(true), step(false)) {
        (Some(a), Some(b)) => {
            return Err(unknown(
                a,
                b,
                "the first has `seq` and the second has none".into(),
            ))
        }
        (None, _) => return Ok(()),
        (Some(_), None) => list.sort_by_key(|e| e.seq),
    }
    for w in list.windows(2) {
        if let (Some(a), Some(b)) = (w[0].seq, w[1].seq) {
            // Also for an initial state: the step of the same number is then
            // from another tracer, so the other numbers say nothing either.
            if a == b {
                let init = match w[0].init != w[1].init {
                    true => ", or leave `seq` out of the `init` event",
                    false => "",
                };
                return Err(unknown(
                    &w[0],
                    &w[1],
                    format!("both have `seq` {a}. Share one tracer in a run{init}, and give each run a name (`run`) if the logs hold several, as after a restart"),
                ));
            }
        }
    }
    Ok(())
}

/// Whether the order in which the files were given decides the order of some
/// run: its steps have no `seq` and its events come from several files. An
/// initial state that is first is in its place whatever the files.
pub fn ordered_by_files(runs: &Runs) -> bool {
    runs.iter().any(|(_, list)| {
        let numbered = list.iter().any(|e| !e.init && e.seq.is_some());
        let rest = &list[usize::from(list[0].init)..];
        !numbered && rest.iter().any(|e| e.file != rest[0].file)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(text: &str) -> Event {
        let mut v = scan(0, text).unwrap();
        assert_eq!(v.len(), 1, "{v:?}");
        v.remove(0)
    }

    #[test]
    fn finds_events_in_mixed_logs() {
        let log = "plain text line {not json\n{\"msg\":\"hi\"}\n{\"level\":\"INFO\",\"qedo\":{\"step\":\"send\",\"actor\":\"T\",\"id\":1,\"state\":{\"x\":1},\"run\":\"a\",\"seq\":3}}\n[{\"deep\":{\"qedo\":\"{\\\"init\\\":true}\"}}]\n";
        let v = scan(4, log).unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].line, 3);
        assert_eq!(v[0].file, 4);
        assert_eq!(v[0].step.as_deref(), Some("send"));
        assert_eq!(v[0].actor.as_deref(), Some("T"));
        assert_eq!(v[0].id, Some(Json::Int(1)));
        assert_eq!(v[0].state, vec![("x".to_string(), Json::Int(1))]);
        assert_eq!(v[0].run.as_deref(), Some("a"));
        assert_eq!(v[0].seq, Some(3));
        assert!(v[1].init);
        assert_eq!(v[1].line, 4);
    }

    #[test]
    fn counts_lines_inside_pretty_records() {
        let log = "{\n  \"a\": 1\n}\n{\"qedo\": {\"step\": \"s\"}}\n";
        assert_eq!(one(log).line, 4);
    }

    #[test]
    fn reads_otlp_attributes() {
        let log = r#"{"resourceSpans":[{"events":[{"attributes":[{"key":"other","value":{"stringValue":"x"}},{"key":"qedo","value":{"stringValue":"{\"step\":\"go\",\"run\":7}"}}]}]}]}"#;
        let e = one(log);
        assert_eq!(e.step.as_deref(), Some("go"));
        assert_eq!(e.run.as_deref(), Some("7"));
        // A `key: qedo` entry without a string value is searched like any object.
        let odd = r#"{"key":"qedo","value":{"intValue":3},"qedo":{"step":"s"}}"#;
        assert_eq!(one(odd).step.as_deref(), Some("s"));
    }

    #[test]
    fn rejects_malformed_events() {
        let bad = [
            (r#"{"qedo": 3}"#, "must be an object"),
            (r#"{"qedo": "nope"}"#, "not JSON"),
            (r#"{"qedo": "[1]"}"#, "must be an object"),
            (r#"{"qedo": {}}"#, "needs a `step`"),
            (r#"{"qedo": {"step": 1}}"#, "`step` must be a string"),
            (r#"{"qedo": {"init": 1}}"#, "`init` must be"),
            (r#"{"qedo": {"step": "s", "seq": "x"}}"#, "`seq` must be"),
            (r#"{"qedo": {"step": "s", "state": []}}"#, "`state` must be"),
            (r#"{"qedo": {"step": "s", "run": true}}"#, "`run` must be"),
        ];
        for (text, msg) in bad {
            let e = scan(1, text).unwrap_err();
            assert!(e.message.contains(msg), "{text}: {}", e.message);
            assert_eq!((e.file, e.line), (1, 1));
        }
    }

    #[test]
    fn optional_fields_may_be_null() {
        let e = one(
            r#"{"qedo":{"step":"s","init":false,"actor":null,"id":null,"state":null,"seq":null,"run":null}}"#,
        );
        assert_eq!(e.actor, None);
        assert_eq!(e.id, None);
        assert!(e.state.is_empty());
        assert!(!e.init);
    }

    fn named(log: &str) -> Vec<(Option<String>, Vec<String>)> {
        let name = |e: Event| e.step.unwrap_or("init".into());
        runs(scan(0, log).unwrap())
            .unwrap()
            .into_iter()
            .map(|(r, es)| (r, es.into_iter().map(name).collect()))
            .collect()
    }

    #[test]
    fn splits_and_orders_runs() {
        let log = r#"{"qedo":{"step":"a","run":"1","seq":2}}
{"qedo":{"step":"d","run":"2"}}
{"qedo":{"step":"c","run":"1","seq":-1}}
{"qedo":{"step":"b","run":"2"}}
"#;
        let list = |steps: [&str; 2]| steps.map(String::from).to_vec();
        assert_eq!(
            named(log),
            vec![
                (Some("1".into()), list(["c", "a"])),
                (Some("2".into()), list(["d", "b"])),
            ]
        );
    }

    #[test]
    fn an_initial_state_needs_no_number() {
        let order = |lines: [&str; 3]| {
            let log = lines.map(|l| format!("{{\"qedo\":{{{l}}}}}\n")).concat();
            named(&log).remove(0).1.join(" ")
        };
        let (a, b) = (r#""step":"a","seq":1"#, r#""step":"b","seq":0"#);
        assert_eq!(order([r#""init":true"#, a, b]), "init b a");
        assert_eq!(order([a, r#""init":true"#, b]), "init b a");
        // With a number it is sorted like a step, and `verify` says so if a
        // step comes before it.
        assert_eq!(order([a, r#""init":true,"seq":-1"#, b]), "init b a");
        assert_eq!(order([r#""init":true,"seq":7"#, a, b]), "b a init");
        // Two without a number are left for `verify` to refuse.
        let init = r#""init":true"#;
        assert_eq!(order([init, a, init]), "init init a");
        // Its number alone does not order steps without one.
        let (a, b) = (r#""step":"a""#, r#""step":"b""#);
        assert_eq!(order([a, r#""init":true,"seq":3"#, b]), "a init b");
    }

    #[test]
    fn refuses_an_order_it_cannot_know() {
        let error = |log: &str| runs(scan(2, log).unwrap()).unwrap_err();
        let e = error(
            r#"{"qedo":{"init":true}}
{"qedo":{"step":"a"}}
{"qedo":{"step":"b","seq":0}}"#,
        );
        assert_eq!(e.places, [(2, 3), (2, 2)]);
        assert_eq!(
            e.message,
            "the order of these events is unknown: the first has `seq` and the second has none"
        );
        let e = error(
            r#"{"qedo":{"step":"a","run":"x","seq":4}}
{"qedo":{"step":"b","run":"y","seq":4}}
{"qedo":{"step":"c","run":"x","seq":3}}
{"qedo":{"step":"d","run":"x","seq":4}}"#,
        );
        assert_eq!(e.places, [(2, 1), (2, 4)]);
        assert!(
            e.message.starts_with(
                "the order of these events of run \"x\" is unknown: both have `seq` 4. "
            ),
            "{}",
            e.message
        );
        assert!(!e.message.contains("init"), "{}", e.message);
        // An initial state and a step with one number come from two tracers,
        // so the step with number 1 may be before the one with 0.
        let e = error(
            r#"{"qedo":{"init":true,"seq":0}}
{"qedo":{"step":"a","seq":1}}
{"qedo":{"step":"b","seq":0}}"#,
        );
        assert_eq!(e.places, [(2, 1), (2, 3)]);
        assert!(
            e.message
                .contains("in a run, or leave `seq` out of the `init` event, and"),
            "{}",
            e.message
        );
    }

    #[test]
    fn sees_when_the_files_give_the_order() {
        let given = |logs: [&str; 2]| {
            let mut all = scan(0, logs[0]).unwrap();
            all.extend(scan(1, logs[1]).unwrap());
            ordered_by_files(&runs(all).unwrap())
        };
        let a = r#"{"qedo":{"step":"a"}}"#;
        assert!(given([a, a]));
        assert!(!given([&format!("{a}{a}"), ""]));
        let init = r#"{"qedo":{"init":true}}"#;
        assert!(!given([init, a]));
        assert!(!given([init, ""]));
        assert!(given([a, init]));
        assert!(given([&format!("{init}{a}"), a]));
        assert!(!given([a, r#"{"qedo":{"step":"a","run":"b"}}"#]));
        let (one, two) = (
            r#"{"qedo":{"step":"a","seq":1}}"#,
            r#"{"qedo":{"step":"a","seq":2}}"#,
        );
        assert!(!given([one, two]));
        assert!(!given([one, init]));
    }
}
