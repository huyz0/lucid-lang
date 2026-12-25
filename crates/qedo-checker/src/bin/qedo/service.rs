//! Execute deterministic model cases against a disposable HTTP service.
use super::{attach, parse_args, testgen, usage, ExitCode};
use qedo_checker::{conform::bind, ir::Model};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    process::Command,
};

struct Service<'a> {
    origin: &'a str,
    reset: &'a str,
    observe: &'a str,
    actions: BTreeMap<String, &'a str>,
    fields: BTreeMap<String, &'a str>,
    id: &'a str,
    accepted: &'a str,
}

fn endpoint<'a>(entries: &mut BTreeMap<&str, &'a str>, key: &str) -> Result<&'a str, String> {
    let path = entries
        .remove(key)
        .ok_or_else(|| format!("missing endpoint {key}"))?;
    let segments = path
        .strip_prefix('/')
        .ok_or_else(|| format!("expected /path for {key}"))?;
    for segment in segments.split('/') {
        if segment.is_empty()
            || !segment
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
        {
            return Err(format!("invalid endpoint {key}"));
        }
    }
    Ok(path)
}

fn validate_origin(origin: &str) -> Result<(), String> {
    let host = origin
        .strip_prefix("https://")
        .or_else(|| origin.strip_prefix("http://"))
        .ok_or("expected HTTP(S) origin")?;
    if host.is_empty()
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-.:[]".contains(&b))
    {
        return Err("expected a host with optional port and no path".into());
    }
    Ok(())
}

fn mappings(config: &str) -> Result<BTreeMap<&str, &str>, String> {
    let mut entries = BTreeMap::new();
    for line in config.lines() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line.split_once(": ").ok_or("expected key: value")?;
        if entries.insert(key, value.trim()).is_some() {
            return Err(format!("duplicate field {key}"));
        }
    }
    Ok(entries)
}

fn state_fields<'a>(
    m: &'a Model,
    entries: &mut BTreeMap<&str, &'a str>,
) -> Result<BTreeMap<String, &'a str>, String> {
    let mut fields = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for slot in &m.slots {
        let field = entries
            .remove(format!("state.{}", slot.name).as_str())
            .unwrap_or(&slot.name);
        if field.is_empty() || !seen.insert(field) {
            return Err(format!("empty or duplicate state mapping {field}"));
        }
        fields.insert(slot.name.clone(), field);
    }
    Ok(fields)
}

impl<'a> Service<'a> {
    fn parse(m: &'a Model, origin: &'a str, config: &'a str) -> Result<Self, String> {
        validate_origin(origin)?;
        let mut entries = mappings(config)?;
        let name = entries.remove("model").unwrap_or_default();
        if name != m.name && name != bind::word(&m.name) {
            return Err(format!("expected model {}", m.name));
        }
        let reset = endpoint(&mut entries, "reset")?;
        let observe = endpoint(&mut entries, "observe")?;
        let mut actions = BTreeMap::new();
        for key in bind::action_ids(m)?.into_keys() {
            let path = endpoint(&mut entries, &format!("action.{key}"))?;
            actions.insert(key, path);
        }
        let fields = state_fields(m, &mut entries)?;
        let id = entries.remove("id").unwrap_or("id");
        let accepted = entries.remove("accepted").unwrap_or("accepted");
        if id.is_empty() || accepted.is_empty() {
            return Err("empty JSON key".into());
        }
        for (u, unit) in m.units.iter().enumerate() {
            let has_id = unit
                .owner
                .is_some_and(|(a, _)| !m.actors[a as usize].single);
            if has_id && testgen::parameters(m, u).iter().any(|(p, _)| *p == id) {
                return Err(format!(
                    "{}: the parameter {id} has the same key as the actor ID; \
                     rename it, or map `id` to another key in an attachment",
                    unit.name
                ));
            }
        }
        if let Some(key) = entries.keys().next() {
            return Err(format!("unknown mapping {key}"));
        }
        Ok(Self {
            origin,
            reset,
            observe,
            actions,
            fields,
            id,
            accepted,
        })
    }

    fn request(&self, path: &str, body: Option<Value>) -> Result<String, String> {
        // No shell, curl config, glob expansion, redirection or retries. In
        // particular a POST with an uncertain outcome must never be repeated.
        let mut cmd = Command::new("curl");
        cmd.args([
            "--disable",
            "--silent",
            "--show-error",
            "--globoff",
            "--proto",
            "=http,https",
            "--max-time",
            "10",
            "--max-filesize",
            "1048576",
            "--write-out",
            "\n%{http_code}",
        ]);
        if let Some(payload) = body {
            cmd.args([
                "--header",
                "Content-Type: application/json",
                "--data-raw",
                &payload.to_string(),
            ]);
        }
        let result = cmd
            .arg("--url")
            .arg(format!("{}{path}", self.origin))
            .output()
            .map_err(|e| format!("curl: {e}"))?;
        if !result.status.success() {
            return Err(format!(
                "{path}: {}",
                String::from_utf8_lossy(&result.stderr).trim()
            ));
        }
        let response = String::from_utf8(result.stdout).map_err(|_| "expected UTF-8 response")?;
        let (data, status) = response.rsplit_once('\n').ok_or("missing HTTP status")?;
        if !status.starts_with('2') {
            return Err(format!("{path}: HTTP {status}"));
        }
        Ok(data.to_string())
    }

    fn step(&self, types: &Value, step: &Value) -> Result<(), Failure> {
        let state = step["state"].as_object().expect("generated state");
        if step["init"] == true {
            let payload = state
                .iter()
                .map(|(key, v)| (self.fields[key].to_string(), v.clone()))
                .collect();
            self.request(self.reset, Some(Value::Object(payload)))?;
        } else {
            let name = step["step"].as_str().expect("generated action");
            let action = step["actor"]
                .as_str()
                .map_or_else(|| name.to_owned(), |a| format!("{a}.{name}"));
            let mut body = step["args"].as_object().cloned().unwrap_or_default();
            if let Some(id) = step.get("id") {
                body.insert(self.id.into(), id.clone());
            }
            let path = self.actions[&action];
            let reply = object(path, &self.request(path, Some(Value::Object(body)))?)?;
            let accepted = reply[self.accepted]
                .as_bool()
                .ok_or_else(|| format!("{path}: expected boolean {}", self.accepted))?;
            if accepted == (step["refuse"] == true) {
                return Err(Failure::Mismatch(format!(
                    "{action}: unexpected {}",
                    if accepted { "acceptance" } else { "refusal" }
                )));
            }
        }
        let actual = object(self.observe, &self.request(self.observe, None)?)?;
        for (name, want) in state {
            let field = self.fields[name];
            let got = actual
                .get(field)
                .ok_or_else(|| format!("missing observation {field}"))?;
            if !qedo_trace::testing::same(types.get(name), want, got) {
                return Err(Failure::Mismatch(format!(
                    "{name}: expected {want}, observed {got}"
                )));
            }
        }
        Ok(())
    }
}

/// A step for messages, such as `Teller[1].transfer {"amount":2}`.
fn describe(step: &Value) -> String {
    let Some(name) = step["step"].as_str() else {
        return "reset".into();
    };
    let who = match (step["actor"].as_str(), step.get("id")) {
        (Some(actor), Some(id)) => format!("{actor}[{id}]."),
        (Some(actor), None) => format!("{actor}."),
        _ => String::new(),
    };
    let args = step
        .get("args")
        .map_or_else(String::new, |args| format!(" {args}"));
    format!("{who}{name}{args}")
}

fn object(path: &str, body: &str) -> Result<Value, String> {
    let value: Value =
        serde_json::from_str(body).map_err(|e| format!("{path}: invalid JSON: {e}"))?;
    if !value.is_object() {
        return Err(format!("{path}: expected JSON object"));
    }
    Ok(value)
}

enum Failure {
    Mismatch(String),
    Error(String),
}
impl From<String> for Failure {
    fn from(e: String) -> Self {
        Self::Error(e)
    }
}

fn replay(service: &Service, m: &Model, max: usize) -> Result<usize, Failure> {
    let generated = testgen::generate_cases(m, testgen::Cover::Transitions, max, true)?;
    let suite: Value = serde_json::from_str(&generated.doc.text()).map_err(|e| e.to_string())?;
    for case in suite["tests"].as_array().expect("generated tests") {
        for (i, step) in case["steps"]
            .as_array()
            .expect("generated steps")
            .iter()
            .enumerate()
        {
            if let Err(e) = service.step(&suite["types"], step) {
                eprintln!("{} step {i} ({})", case["name"], describe(step));
                return Err(e);
            }
        }
    }
    Ok(generated.names.len())
}

pub(super) fn run(rest: &[String]) -> ExitCode {
    let Some(args) = parse_args(rest, &[], &["--base-url", "--attach", "--max"]) else {
        return usage();
    };
    let (Some(path), Some(origin), Some(max)) = (
        args.model_path(),
        args.value("--base-url"),
        args.number("--max", 100),
    ) else {
        return usage();
    };
    let Ok((text, m)) = super::model(path, None) else {
        return ExitCode::from(2);
    };
    let result = attach::annotated(&text, &args)
        .and_then(|model| match model {
            Some(ast) => qedo_checker::conform::native::service_config(&ast, origin),
            None => attach::config(&text, args.value("--attach")),
        })
        .map_err(Failure::Error)
        .and_then(|cfg| {
            let service = Service::parse(&m, origin, &cfg)?;
            replay(&service, &m, max)
        });
    match result {
        Ok(n) => {
            println!("{}: {n} service cases passed", m.name);
            ExitCode::SUCCESS
        }
        Err(Failure::Mismatch(e)) => {
            eprintln!("MISMATCH {e}");
            ExitCode::FAILURE
        }
        Err(Failure::Error(e)) => {
            eprintln!("ERROR {e}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::describe;
    use serde_json::json;

    #[test]
    fn steps_in_messages() {
        for (step, text) in [
            (json!({"init": true}), "reset"),
            (json!({"step": "tick"}), "tick"),
            (json!({"step": "sign", "actor": "Boss"}), "Boss.sign"),
            (
                json!({"step": "take", "actor": "Cook", "id": 2, "args": {"n": 1}}),
                r#"Cook[2].take {"n":1}"#,
            ),
        ] {
            assert_eq!(describe(&step), text);
        }
    }
}
