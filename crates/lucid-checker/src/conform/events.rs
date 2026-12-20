//! Finding step events in logs: JSON records anywhere in a text, each holding
//! a `lucid` object (or a string of one) at any depth (§8.5 of the spec).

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
            // OpenTelemetry's OTLP JSON: {"key": "lucid", "value": {"stringValue": "…"}}.
            if j.get("key").and_then(Json::as_str) == Some("lucid") {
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
                if k == "lucid" {
                    match v {
                        Json::Obj(_) => out.push(event(v, file, line)?),
                        Json::Str(s) => out.push(event_from_str(s, file, line)?),
                        _ => {
                            return Err(error(
                                file,
                                line,
                                "`lucid` must be an object or a string holding one",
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
        .map_err(|e| error(file, line, &format!("the `lucid` string is not JSON: {e}")))?;
    if !matches!(j, Json::Obj(_)) {
        return Err(error(
            file,
            line,
            "`lucid` must be an object or a string holding one",
        ));
    }
    event(&j, file, line)
}

/// Reads the fields of a `lucid` object.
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

/// Splits events into runs, in order of first appearance. A run whose events
/// all carry `seq` is put in `seq` order.
pub fn runs(events: Vec<Event>) -> Vec<(Option<String>, Vec<Event>)> {
    let mut out: Vec<(Option<String>, Vec<Event>)> = Vec::new();
    for e in events {
        match out.iter_mut().find(|(r, _)| *r == e.run) {
            Some((_, list)) => list.push(e),
            None => out.push((e.run.clone(), vec![e])),
        }
    }
    for (_, list) in &mut out {
        if list.iter().all(|e| e.seq.is_some()) {
            list.sort_by_key(|e| e.seq);
        }
    }
    out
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
        let log = "plain text line {not json\n{\"msg\":\"hi\"}\n{\"level\":\"INFO\",\"lucid\":{\"step\":\"send\",\"actor\":\"T\",\"id\":1,\"state\":{\"x\":1},\"run\":\"a\",\"seq\":3}}\n[{\"deep\":{\"lucid\":\"{\\\"init\\\":true}\"}}]\n";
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
        let log = "{\n  \"a\": 1\n}\n{\"lucid\": {\"step\": \"s\"}}\n";
        assert_eq!(one(log).line, 4);
    }

    #[test]
    fn reads_otlp_attributes() {
        let log = r#"{"resourceSpans":[{"events":[{"attributes":[{"key":"other","value":{"stringValue":"x"}},{"key":"lucid","value":{"stringValue":"{\"step\":\"go\",\"run\":7}"}}]}]}]}"#;
        let e = one(log);
        assert_eq!(e.step.as_deref(), Some("go"));
        assert_eq!(e.run.as_deref(), Some("7"));
        // A `key: lucid` entry without a string value is searched like any object.
        let odd = r#"{"key":"lucid","value":{"intValue":3},"lucid":{"step":"s"}}"#;
        assert_eq!(one(odd).step.as_deref(), Some("s"));
    }

    #[test]
    fn rejects_malformed_events() {
        let bad = [
            (r#"{"lucid": 3}"#, "must be an object"),
            (r#"{"lucid": "nope"}"#, "not JSON"),
            (r#"{"lucid": "[1]"}"#, "must be an object"),
            (r#"{"lucid": {}}"#, "needs a `step`"),
            (r#"{"lucid": {"step": 1}}"#, "`step` must be a string"),
            (r#"{"lucid": {"init": 1}}"#, "`init` must be"),
            (r#"{"lucid": {"step": "s", "seq": "x"}}"#, "`seq` must be"),
            (
                r#"{"lucid": {"step": "s", "state": []}}"#,
                "`state` must be",
            ),
            (r#"{"lucid": {"step": "s", "run": true}}"#, "`run` must be"),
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
            r#"{"lucid":{"step":"s","init":false,"actor":null,"id":null,"state":null,"seq":null,"run":null}}"#,
        );
        assert_eq!(e.actor, None);
        assert_eq!(e.id, None);
        assert!(e.state.is_empty());
        assert!(!e.init);
    }

    #[test]
    fn splits_and_orders_runs() {
        let log = r#"{"lucid":{"step":"a","run":"1","seq":2}}
{"lucid":{"step":"b","run":"2"}}
{"lucid":{"step":"c","run":"1","seq":1}}
{"lucid":{"step":"d","run":"2","seq":0}}
"#;
        let rs = runs(scan(0, log).unwrap());
        let names: Vec<(Option<String>, Vec<String>)> = rs
            .into_iter()
            .map(|(r, es)| (r, es.into_iter().map(|e| e.step.unwrap()).collect()))
            .collect();
        assert_eq!(
            names,
            vec![
                (Some("1".into()), vec!["c".into(), "a".into()]),
                (Some("2".into()), vec!["b".into(), "d".into()]),
            ]
        );
    }
}
