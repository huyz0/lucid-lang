//! Insert synchronous events at annotated linearization points.
//! No locks or post-return observation: the caller owns the critical section.
use super::bind::{action_ids, ident};
use crate::ir::Model;
use std::collections::BTreeMap;

const MARKER: &str = "// @lucid.commit ";
const YIELD: &str = "// @lucid.yield ";
const BEGIN: &str = " // lucid:begin";
const GENERATED: &str = " // lucid:generated";

/// Only field paths, locals and Rust tuple indexes are interpolated.
fn path(lang: &str, value: &str) -> bool {
    let mut parts = value.split('.');
    ident(parts.next().unwrap_or_default())
        && parts.all(|p| {
            ident(p) || (lang == "rs" && !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
        })
}

fn statement(
    m: &Model,
    actions: &BTreeMap<String, bool>,
    lang: &str,
    body: &str,
) -> Result<String, String> {
    let mut words = body.split_whitespace();
    let key = words.next().ok_or("missing action")?;
    let counted = *actions
        .get(key)
        .ok_or_else(|| format!("unknown action {key}"))?;
    if !key.split('.').all(ident) {
        return Err("expected simple action names".into());
    }
    let tracer = words
        .next()
        .filter(|v| path(lang, v))
        .ok_or("expected tracer field")?;
    let id = if counted {
        Some(
            words
                .next()
                .filter(|v| path(lang, v))
                .ok_or("expected actor ID")?,
        )
    } else {
        None
    };
    let mut fields = BTreeMap::new();
    for word in words {
        let (name, value) = word.split_once('=').ok_or("expected variable=field")?;
        if !m.slots.iter().any(|s| s.name == name)
            || !path(lang, value)
            || fields.insert(name, value).is_some()
        {
            return Err(format!("unknown, duplicate or invalid mapping {word}"));
        }
    }
    let (step, actor, single, set, emit) = match lang {
        "go" => ("Step", "Actor", "Single", "Set", "Emit()"),
        "rs" => ("step", "actor", "single", "state", "emit();"),
        "kt" => ("step", "actor", "actor", "set", "emit()"),
        "java" | "ts" => ("step", "actor", "actor", "set", "emit();"),
        _ => return Err("expected .java, .kt, .go, .rs or .ts".into()),
    };
    let (owner, name) = key
        .split_once('.')
        .map_or((None, key), |(a, n)| (Some(a), n));
    let sep = if lang == "rs" { "\n    " } else { "" };
    let begin = if lang == "rs" { BEGIN } else { "" };
    let mut code = format!("{tracer}{begin}{sep}.{step}({name:?})");
    if let Some(a) = owner {
        if let Some(id) = id {
            code.push_str(&format!("{sep}.{actor}({a:?}, {id})"))
        } else {
            code.push_str(&format!("{sep}.{single}({a:?})"))
        }
    }
    for slot in &m.slots {
        let name = slot.name.as_str();
        if !ident(name) {
            return Err(format!("unsupported state name {name}"));
        }
        let value = fields.get(name).copied().unwrap_or(name);
        code.push_str(&format!("{sep}.{set}({name:?}, {value})"));
    }
    Ok(format!("{code}{sep}.{emit}{GENERATED}"))
}

/// Refresh just the generated statement immediately following each marker.
/// Preserve the source's indentation and line endings, including mixed files.
pub fn generate(m: &Model, lang: &str, source: &str) -> Result<String, String> {
    #[cfg(not(target_family = "wasm"))]
    let scope = super::project::scope(lang, source, &m.name)?;
    let actions = action_ids(m)?;
    #[cfg(target_family = "wasm")]
    let scope = 0..source.len();
    let prefix = &source[..scope.start];
    let indices = prefix.lines().count()..;
    let mut lines = indices
        .zip(source[scope.clone()].split_inclusive('\n'))
        .peekable();
    let mut out = prefix.to_owned();
    let mut found = false;
    while let Some((i, line)) = lines.next() {
        let text = line.trim_start();
        if text.trim_end().ends_with(GENERATED) || text.trim_end().ends_with(BEGIN) {
            return Err(format!("line {}: orphaned generated statement", i + 1));
        }
        out.push_str(line);
        if text.trim_end() == MARKER.trim_end() || text.trim_end() == YIELD.trim_end() {
            return Err(format!("line {}: missing action", i + 1));
        }
        let code = if let Some(body) = text.strip_prefix(MARKER) {
            statement(m, &actions, lang, body).map_err(|e| format!("line {}: {e}", i + 1))?
        } else if let Some(body) = text.strip_prefix(YIELD) {
            let fields: Vec<_> = body.split_whitespace().collect();
            let [tracer, id] = fields.as_slice() else {
                return Err(format!("line {}: expected tracer and actor ID", i + 1));
            };
            if !path(lang, tracer) || !path(lang, id) {
                return Err(format!("line {}: invalid checkpoint path", i + 1));
            }
            match lang {
                "go" => format!("{tracer}.Checkpoint({id}){GENERATED}"),
                "java" | "rs" => format!("{tracer}.checkpoint({id});{GENERATED}"),
                "kt" => format!("{tracer}.checkpoint({id}){GENERATED}"),
                "ts" => format!("await {tracer}.checkpoint({id});{GENERATED}"),
                _ => return Err("unsupported checkpoint language".into()),
            }
        } else {
            continue;
        };
        found = true;
        let newline = if line.ends_with("\r\n") { "\r\n" } else { "\n" };
        if !line.ends_with('\n') {
            out.push_str(newline)
        }
        let indent = &line[..line.len() - text.len()];
        let mut ending = newline;
        if lang == "rs"
            && lines
                .next_if(|(_, old)| old.trim_end().ends_with(BEGIN))
                .is_some()
        {
            // Do not consume unrelated code if someone edited a generated chain.
            loop {
                let Some((n, old)) = lines.next() else {
                    return Err(format!("line {}: incomplete generated chain", i + 1));
                };
                let part = old.trim();
                if part == ".emit(); // lucid:generated" {
                    if !old.ends_with('\n') {
                        ending = ""
                    }
                    break;
                }
                if ![".step(", ".actor(", ".single(", ".state("]
                    .iter()
                    .any(|p| part.starts_with(p))
                    || !part.ends_with(')')
                    || part.contains(';')
                {
                    return Err(format!(
                        "line {}: unexpected code inside generated chain",
                        n + 1
                    ));
                }
            }
        } else if let Some((_, old)) = lines.next_if(|(_, old)| old.trim_end().ends_with(GENERATED))
        {
            if !old.ends_with('\n') {
                ending = ""
            }
        }
        out.push_str(indent);
        out.push_str(&code.replace('\n', &format!("{newline}{indent}")));
        out.push_str(ending);
    }
    if !found {
        return Err("no // @lucid.commit markers".into());
    }
    out.push_str(&source[scope.end..]);
    Ok(out)
}
