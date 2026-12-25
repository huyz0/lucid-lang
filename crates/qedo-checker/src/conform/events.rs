//! Finding step events in logs: JSON records anywhere in a text, each holding
//! a `qedo` object (or a string of one) at any depth (§8.5 of the spec).

use super::jsonv::{self, Json};
use std::cmp::Ordering;
use std::collections::HashMap;

/// What an event says about its run.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// The initial state.
    Init,
    /// The named step was taken.
    Step(String),
    /// The run is over: no step was taken since the event before.
    End,
}

/// One event found in a log.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    /// Which input it came from, and the line where its record starts.
    pub file: usize,
    pub line: usize,
    pub kind: Kind,
    pub actor: Option<String>,
    pub id: Option<Json>,
    pub state: Vec<(String, Json)>,
    pub run: Option<String>,
    pub seq: Option<i64>,
}

impl Event {
    /// The name of the step, if the event is one.
    pub fn step(&self) -> Option<&str> {
        match &self.kind {
            Kind::Step(name) => Some(name),
            Kind::Init | Kind::End => None,
        }
    }
}

/// A malformed event: where it is and what is wrong.
#[derive(Clone, Debug, PartialEq)]
pub struct EventError {
    pub file: usize,
    pub line: usize,
    pub message: String,
}

/// Events in records that are not JSON.
#[derive(Clone, Debug, PartialEq)]
pub struct Unread {
    /// The line where the first of them has its `qedo` key.
    pub line: usize,
    /// What is wrong with the record around it, if that is known.
    pub why: Option<String>,
    /// How many more there are.
    pub more: usize,
}

/// What a text holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Log {
    pub events: Vec<Event>,
    pub unread: Option<Unread>,
}

/// Every step event in a text, in order. Other text is skipped.
pub fn scan(file: usize, text: &str) -> Result<Vec<Event>, EventError> {
    read(file, text).map(|log| log.events)
}

/// The events in a text, and what may be one in a record that is not JSON.
pub fn read(file: usize, text: &str) -> Result<Log, EventError> {
    let mut log = Log::default();
    let mut line = 1;
    // Where the last text after a `{` stops being a record.
    let mut stop = 0;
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
                    find(&record, file, line, &mut log.events)?;
                    line += text[i..i + len].matches('\n').count();
                    i += len;
                }
                // Not a record, like `[main]` or a color code: one can follow.
                Err(at) => {
                    // Until there, what is inside says no more than the whole.
                    if bytes[i] == b'{' && i >= stop {
                        stop = i + at;
                    }
                    i += 1;
                }
            },
            b'"' | b'\'' if names_event(text, i) => {
                match &mut log.unread {
                    Some(first) => first.more += 1,
                    none => {
                        *none = Some(Unread {
                            line,
                            why: why_unread(text, i, stop),
                            more: 0,
                        });
                    }
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    Ok(log)
}

/// The text after the spaces and tabs at its start.
fn after_blanks(text: &str) -> &str {
    text.trim_start_matches([' ', '\t'])
}

/// Whether the quote at `at` starts the key of an event: `"qedo":` before an
/// object or a string of one, `'qedo':` as Python prints it, or the
/// `"key": "qedo"` of OpenTelemetry. Its line may be cut off.
fn names_event(text: &str, at: usize) -> bool {
    let (before, rest) = text.split_at(at);
    let Some(rest) = ["\"qedo\"", "'qedo'"]
        .iter()
        .find_map(|key| rest.strip_prefix(key))
    else {
        return false;
    };
    let before = before.trim_end();
    // One line can hold many events, so this looks at their starts only.
    let rest = after_blanks(rest);
    let ends = |rest: &str| rest.is_empty() || rest.starts_with(['\r', '\n']);
    if let Some(value) = rest.strip_prefix(':') {
        let value = after_blanks(value);
        let inside = value.strip_prefix(['"', '\'']).unwrap_or(value);
        let inside = after_blanks(inside);
        // Text can end like this, too: `loading "qedo":`.
        return inside.starts_with('{') || (ends(inside) && before.ends_with(['{', ',']));
    }
    let named = before.strip_suffix(':').map(str::trim_end);
    if !named.is_some_and(|b| b.ends_with("\"key\"")) {
        return false;
    }
    let Some(rest) = rest.strip_prefix(',') else {
        return false;
    };
    let rest = after_blanks(rest);
    let value = "\"value\"";
    let same = rest.bytes().zip(value.bytes()).take_while(|(a, b)| a == b);
    let same = same.count();
    same == value.len() || ends(&rest[same..])
}

/// Why the record with the event at `at` is not JSON, if it stops at `stop`
/// being that and this is on the same line.
fn why_unread(text: &str, at: usize, stop: usize) -> Option<String> {
    // A record around the event has its key, unless that is Python's. Another
    // `{` can be in other text or in a string.
    let around = match text.as_bytes()[at] {
        b'"' => stop >= at + "\"qedo\"".len(),
        _ => stop == at,
    };
    if !around {
        return None;
    }
    let end = text[at..].find('\n').map_or(text.len(), |n| at + n);
    let Some(rest) = text.get(stop..end) else {
        // What follows an unfinished line is not a part of the record.
        let cut = text[end..stop].trim().is_empty();
        return cut.then(|| "it seems to be cut off".into());
    };
    if !rest.contains([',', ']', '}']) {
        // Unless the next line goes on with the record.
        let next = text[end..].trim_start();
        let cut = !next.starts_with([',', ']', '}']);
        return cut.then(|| "it seems to be cut off".into());
    }
    let ends = |c: char| c.is_whitespace() || ",]}".contains(c);
    let first = rest.chars().next().map_or(0, char::len_utf8);
    let len = rest[first..].find(ends).map_or(rest.len(), |n| first + n);
    let mut what = String::new();
    for c in rest[..len].chars().take(20) {
        match c.is_control() {
            true => what.extend(c.escape_debug()),
            false => what.push(c),
        }
    }
    Some(format!("it is no JSON from `{what}` on"))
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
    let flag = |key: &str| match j.get(key) {
        None | Some(Json::Null) | Some(Json::Bool(false)) => Ok(false),
        Some(Json::Bool(true)) => Ok(true),
        Some(_) => Err(error(file, line, &format!("`{key}` must be true or false"))),
    };
    let kind = match (flag("init")?, text("step")?, flag("end")?) {
        (true, None, false) => Kind::Init,
        (false, Some(step), false) => Kind::Step(step),
        (false, None, true) => Kind::End,
        (false, None, false) => {
            return Err(error(
                file,
                line,
                "an event needs a `step` (or `\"init\": true` or `\"end\": true`)",
            ))
        }
        _ => {
            return Err(error(
                file,
                line,
                "an event has only one of `step`, `init` and `end`",
            ))
        }
    };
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
        kind,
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
    let mut places = HashMap::new();
    for e in events {
        let place = *places.entry(e.run.clone()).or_insert_with(|| {
            out.push((e.run.clone(), Vec::new()));
            out.len() - 1
        });
        out[place].1.push(e);
    }
    for (_, list) in &mut out {
        order(list)?;
    }
    Ok(out)
}

/// Orders one run. Without `seq`, an `init` event comes before all numbered
/// steps and an `end` event after them. Any other doubt is an error, because a
/// wrong order can make a correct run fail and a wrong one pass.
fn order(list: &mut [Event]) -> Result<(), OrderError> {
    let unknown = |a: &Event, b: &Event, why: String| OrderError {
        places: [(a.file, a.line), (b.file, b.line)],
        message: match &a.run {
            Some(run) => format!("the order of these events of run \"{run}\" is unknown: {why}"),
            None => format!("the order of these events is unknown: {why}"),
        },
    };
    let step = |numbered: bool| {
        list.iter()
            .find(|e| e.step().is_some() && e.seq.is_some() == numbered)
    };
    match (step(true), step(false)) {
        (Some(a), Some(b)) => {
            return Err(unknown(
                a,
                b,
                "the first has `seq` and the second has none".into(),
            ))
        }
        (None, Some(_)) => return Ok(()),
        (_, None) => list.sort_by_key(|e| match (&e.kind, e.seq) {
            (Kind::End, None) => (1, None),
            (_, seq) => (0, seq),
        }),
    }
    for w in list.windows(2) {
        if let (Some(a), Some(b)) = (w[0].seq, w[1].seq) {
            // Also for an `init` or `end` event: the step of the same number
            // is then from another tracer, so no number says anything.
            if a == b {
                let other = match (&w[0].kind, &w[1].kind) {
                    (a, b) if a == b => "",
                    (Kind::Init, _) | (_, Kind::Init) => ", or leave `seq` out of the `init` event",
                    (Kind::End, _) | (_, Kind::End) => ", or leave `seq` out of the `end` event",
                    _ => "",
                };
                return Err(unknown(
                    &w[0],
                    &w[1],
                    format!("both have `seq` {a}. Share one tracer in a run{other}, and give each run a name (`run`) if the logs hold several, as after a restart"),
                ));
            }
        }
    }
    Ok(())
}

/// The first numbers that an ordered run leaves out, as a phrase: "3" or
/// "3 to 5". An event with such a number was probably lost.
pub fn hole(list: &[Event]) -> Option<String> {
    list.windows(2).find_map(|w| {
        let (from, to) = (w[0].seq?.checked_add(1)?, w[1].seq?.checked_sub(1)?);
        match from.cmp(&to) {
            Ordering::Less => Some(format!("{from} to {to}")),
            Ordering::Equal => Some(from.to_string()),
            Ordering::Greater => None,
        }
    })
}

/// Why an ordered run may lack events, if it may.
pub fn incomplete(list: &[Event]) -> Option<String> {
    if list.first().is_none_or(|e| e.kind != Kind::Init) {
        return Some("it does not start with an `init` event".into());
    }
    if list.last().is_none_or(|e| e.kind != Kind::End) {
        return Some("it does not finish with an `end` event".into());
    }
    if list.iter().any(|e| e.seq.is_none()) {
        return Some("some of its events have no `seq`, so a lost one would not show".into());
    }
    hole(list).map(|h| format!("no event has the `seq` {h}"))
}

/// Whether the order in which the files were given decides the order of some
/// run: its steps have no `seq` and its events come from several files. An
/// initial state that is first is in its place whatever the files.
pub fn ordered_by_files(runs: &Runs) -> bool {
    runs.iter().any(|(_, list)| {
        let unnumbered = list.iter().any(|e| e.step().is_some() && e.seq.is_none());
        let rest = &list[usize::from(list[0].kind == Kind::Init)..];
        unnumbered && rest.iter().any(|e| e.file != rest[0].file)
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
        assert_eq!(v[0].step(), Some("send"));
        assert_eq!(v[0].actor.as_deref(), Some("T"));
        assert_eq!(v[0].id, Some(Json::Int(1)));
        assert_eq!(v[0].state, vec![("x".to_string(), Json::Int(1))]);
        assert_eq!(v[0].run.as_deref(), Some("a"));
        assert_eq!(v[0].seq, Some(3));
        assert_eq!(v[1].kind, Kind::Init);
        assert_eq!(v[1].line, 4);
    }

    #[test]
    fn a_record_can_follow_other_text() {
        let event = r#"{"qedo":{"step":"s"}}"#;
        for before in [
            "12:00 ",
            "[main] ",
            "[2025-01-02 12:00:00,123] [INFO] ",
            "[7] [\"a\"] {} ",
            "\u{1b}[32mINFO\u{1b}[0m ",
            "{main} [x {\"a\" ",
            "\"[\" é [é ",
            "[",
            "{\"deep\": nothing, \"in\": ",
            &"[".repeat(1000),
        ] {
            let log = format!("[a]\n{before}{event}{event} [b]\n[c] {event}");
            let lines: Vec<usize> = scan(0, &log).unwrap().iter().map(|e| e.line).collect();
            assert_eq!(lines, [2, 2, 3], "{before}");
        }
        // The rest of a record that was cut off is still read.
        assert_eq!(one(&format!("[\n1,\n{event},\n{{\"a\"")).line, 3);
        // A mistake after such text is reported, too.
        assert_eq!(scan(0, "\n[main] {\"qedo\": 3}").unwrap_err().line, 2);
    }

    #[test]
    fn tells_about_records_that_it_cannot_read() {
        let unread = |text: &str| -> Vec<(usize, String)> {
            let log = read(0, text).unwrap();
            let all = log.unread.into_iter();
            all.map(|u| (u.line + 100 * u.more, u.why.unwrap_or_default()))
                .collect()
        };
        let event = r#"{"qedo":{"step":"s"}}"#;
        let from = |what: &str| format!("it is no JSON from `{what}` on");
        let cut = "it seems to be cut off".to_string();
        for (record, why) in [
            // Values that some languages write and JSON does not have.
            (r#"{"qedo":{"step":"s","state":{"x":NaN}}}"#, from("NaN")),
            (
                r#"{"qedo":{"step":"s","seq":Infinity,"id":1}}"#,
                from("Infinity"),
            ),
            // The mistake is before the event, and what stops there can be
            // other text.
            (r#"{"t":NaN,"qedo":{"step":"s"}}"#, String::new()),
            (
                r#"{"t":NaN,"msg":"{id} moved","qedo":{"step":"s"}}"#,
                String::new(),
            ),
            (
                r#"{"t":NaN,"msg":"open {","qedo":{"step":"s"}}"#,
                String::new(),
            ),
            (
                r#"{"msg":"open {","qedo":{"step":"s"},"t":NaN}"#,
                from("NaN"),
            ),
            (r#"{main} {"qedo":{"step":NaN}}"#, from("NaN")),
            // It is after the event.
            (r#"{"qedo":{"step":"s"},"t":}"#, from("}")),
            (r#"{"qedo":{"step":"s"} é"x"}"#, from("é\"x\"")),
            (
                r#"{"qedo":{"step":"s"},"t":aaaaaaaaaaaaaaaaaaaaaaaaaaa}"#,
                from(&"a".repeat(20)),
            ),
            ("{\"qedo\":{\"step\":\"\t\"}}", from("\\t\"")),
            // Braces in a string are no record.
            (
                r#"{"msg":"{id} moved","qedo":{"step":"s","x":NaN}}"#,
                from("NaN"),
            ),
            (
                r#"{"qedo":{"step":"C:\work"},"x":"\ud800é"}"#,
                from("\\work\""),
            ),
            (r#"{"qedo":{"step":"s"},"x":"\ud800é"}"#, from("\\ud800é\"")),
            (r#"{"qedo":{"step":"\é"}}"#, from("\\é\"")),
            // An event in a string, in Python's form, and for OpenTelemetry.
            (r#"{"qedo" : "{\"step\":\"s\"}" x}"#, from("x")),
            ("{'qedo': {'step': 's'}}", from("'qedo':")),
            ("{'qedo': '{\"step\": \"s\"}'}", from("'qedo':")),
            (r#"{"key": "qedo", "value": {"stringValue": x}}"#, from("x")),
            // Cut off at every kind of place.
            (r#"{"qedo":"#, cut.clone()),
            (r#"{"qedo": "#, cut.clone()),
            (r#"{"qedo":""#, cut.clone()),
            (r#"{"qedo":{"#, cut.clone()),
            (r#"{"qedo":{"step":"s","#, cut.clone()),
            (r#"{"qedo":{"step":"s"#, cut.clone()),
            (r#"{"qedo":{"step":"s\"#, cut.clone()),
            (r#"{"qedo":{"step":"s"}"#, cut.clone()),
            (r#"{"key":"qedo","value":{"str"#, cut.clone()),
            (r#"{"qedo":{"step":"s","x":tru"#, cut.clone()),
            (r#"{"qedo":{"step":"s\u00"#, cut.clone()),
            (r#"{"key":"qedo","#, cut.clone()),
            (r#"{"key":"qedo","va"#, cut.clone()),
            // The start is missing.
            (r#""qedo":{"step":"s"}}"#, String::new()),
        ] {
            // At the end of the text, after other text in the line, and with
            // lines of both kinds around it.
            assert_eq!(unread(record), [(1, why.clone())], "{record}");
            for end in ["\n", "\r\n"] {
                for next in [event, "12:00 INFO done"] {
                    let log = format!("{event}{end}[main] {record}{end}{next}{end}");
                    // The next line could start with the value that is missing.
                    let value = record.trim_end().ends_with(':');
                    let why = if value { String::new() } else { why.clone() };
                    assert_eq!(unread(&log), [(2, why)], "{log}");
                    let events = if next == event { 2 } else { 1 };
                    assert_eq!(scan(0, &log).unwrap().len(), events, "{log}");
                }
            }
        }
        // Another line says nothing about this one.
        let log = "{oops\n\"qedo\":{\"step\":\"s\"}}";
        assert_eq!(unread(log), [(2, String::new())]);
        // The next line starts like the value that is missing.
        let log = "{\"qedo\":{\"id\":\n2026-12-25 INFO";
        assert_eq!(unread(log), [(1, String::new())]);
        // A record over several lines.
        let log = "{\n  \"qedo\":\n  {\n    \"step\": \"s\",\n    \"seq\": NaN\n  }\n}\n";
        assert_eq!(unread(log), [(2, String::new())]);
        let log = "{\"qedo\": {\"seq\": NaN,\n  \"id\": 1}}\n";
        assert_eq!(unread(log), [(1, from("NaN"))]);
        for next in ["\n  }\n}\n", "\n, \"id\": 1}}"] {
            let log = format!("{{\"qedo\": {{\"seq\": NaN{next}");
            assert_eq!(unread(&log), [(1, String::new())], "{log}");
        }
        // Each is told.
        let bad = "{\"qedo\":{\"seq\":NaN}}\n";
        assert_eq!(unread(&bad.repeat(3)), [(201, from("NaN"))]);
    }

    #[test]
    fn other_text_is_no_event_that_it_cannot_read() {
        let event = r#"{"qedo":{"step":"s"}}"#;
        for text in [
            r#"npm {"dependencies": {"qedo": "^1.0.0", "x": }, }"#,
            r#"{"packages": ["qedo", ]"#,
            r#"loaded module "qedo""#,
            r#"loaded module "qedo": done"#,
            r#"{"name": "qedo", x}"#,
            r#"{"qedo": 3, x}"#,
            r#"{"key": "qedo", "hits": NaN}"#,
            r#"{"key": "qedo"} NaN"#,
            r#"{"name": "qedo", "value": NaN}"#,
            &format!("loading \"qedo\":\n{event}"),
            r#"{"qedo step": {"step": NaN}}"#,
            "'qedo' : it's fine",
            "{\"t\": NaN, \"level\": \"info\"}",
            // The event is whole, and it is read.
            &format!("{{\"t\": NaN, \"a\": {event}}}"),
            &format!("{event}{event}"),
        ] {
            assert_eq!(read(0, text).unwrap().unread, None, "{text}");
        }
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
        assert_eq!(e.step(), Some("go"));
        assert_eq!(e.run.as_deref(), Some("7"));
        // A `key: qedo` entry without a string value is searched like any object.
        let odd = r#"{"key":"qedo","value":{"intValue":3},"qedo":{"step":"s"}}"#;
        assert_eq!(one(odd).step(), Some("s"));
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
            (r#"{"qedo": {"end": 1}}"#, "`end` must be"),
            (r#"{"qedo": {"step": "s", "init": true}}"#, "only one of"),
            (r#"{"qedo": {"step": "s", "end": true}}"#, "only one of"),
            (r#"{"qedo": {"init": true, "end": true}}"#, "only one of"),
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
            r#"{"qedo":{"step":"s","init":false,"end":false,"actor":null,"id":null,"state":null,"seq":null,"run":null}}"#,
        );
        assert_eq!(e.actor, None);
        assert_eq!(e.id, None);
        assert!(e.state.is_empty());
        assert_eq!(e.kind, Kind::Step("s".into()));
    }

    fn named(log: &str) -> Vec<(Option<String>, Vec<String>)> {
        let name = |e: Event| match e.kind {
            Kind::Init => "init".to_string(),
            Kind::Step(name) => name,
            Kind::End => "end".to_string(),
        };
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
    fn an_end_comes_last() {
        let steps = |log: &str| named(log).remove(0).1.join(" ");
        assert_eq!(
            steps(
                r#"{"qedo":{"end":true}}
{"qedo":{"step":"b","seq":2}}
{"qedo":{"init":true}}
{"qedo":{"step":"a","seq":1}}"#
            ),
            "init a b end"
        );
        // A run without steps.
        assert_eq!(
            steps(r#"{"qedo":{"end":true,"seq":1}} {"qedo":{"init":true,"seq":0}}"#),
            "init end"
        );
        // With a number it is sorted like a step, so that `verify` sees a
        // step that comes after it.
        assert_eq!(
            steps(r#"{"qedo":{"step":"b","seq":2}} {"qedo":{"end":true,"seq":1}}"#),
            "end b"
        );
        let e = runs(
            scan(
                0,
                r#"{"qedo":{"step":"b","seq":2}} {"qedo":{"end":true,"seq":2}}"#,
            )
            .unwrap(),
        )
        .unwrap_err();
        assert!(
            e.message
                .contains("in a run, or leave `seq` out of the `end` event, and"),
            "{}",
            e.message
        );
        let twice = r#"{"qedo":{"step":"a","seq":0}} {"qedo":{"end":true,"seq":2}} {"qedo":{"end":true,"seq":2}}"#;
        let e = runs(scan(0, twice).unwrap()).unwrap_err();
        assert!(e.message.contains("in a run, and"), "{}", e.message);
        let twice = twice.replace("end", "init");
        let e = runs(scan(0, &twice).unwrap()).unwrap_err();
        assert!(e.message.contains("in a run, and"), "{}", e.message);
    }

    #[test]
    fn finds_what_a_run_lacks() {
        // Kinds and numbers, as in "init0 a1 end2".
        let run = |text: &str| -> Vec<Event> {
            let event = |word: &str| {
                let name = word.trim_end_matches(|c: char| c.is_ascii_digit());
                let kind = match name {
                    "init" | "end" => format!("\"{name}\":true"),
                    step => format!("\"step\":\"{step}\""),
                };
                let seq = match &word[name.len()..] {
                    "" => "null",
                    n => n,
                };
                format!("{{\"qedo\":{{{kind},\"seq\":{seq}}}}}\n")
            };
            scan(0, &text.split(' ').map(event).collect::<String>()).unwrap()
        };
        let lost = |text: &str| hole(&run(text));
        assert_eq!(lost("a0 b1 c2"), None);
        assert_eq!(lost("a5 b6"), None);
        assert_eq!(lost("a b"), None);
        assert_eq!(lost("a0 b1 c3 d9"), Some("2".into()));
        assert_eq!(lost("init a4 b7 end"), Some("5 to 6".into()));
        let max = i64::MAX;
        assert_eq!(lost(&format!("a{max} b{max}")), None);
        let why = |text: &str| incomplete(&run(text)).unwrap_or_default();
        assert_eq!(why("init0 a1 end2"), "");
        assert_eq!(why("init7 end8"), "");
        assert_eq!(why("a0 end1"), "it does not start with an `init` event");
        assert_eq!(why("init0 a1"), "it does not finish with an `end` event");
        let unnumbered = "some of its events have no `seq`, so a lost one would not show";
        for text in ["init a1 end2", "init0 a1 end", "init a end"] {
            assert_eq!(why(text), unnumbered);
        }
        assert_eq!(why("init0 a2 end3"), "no event has the `seq` 1");
        assert_eq!(why("init0 a1 end4"), "no event has the `seq` 2 to 3");
        assert!(incomplete(&[]).is_some());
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
        assert!(!given([one, r#"{"qedo":{"end":true}}"#]));
    }
}
