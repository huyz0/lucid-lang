//! Source-comment bindings. No host expressions are interpolated into templates.
use super::verify::short_name;
use crate::ir::{Model, UnitKind};
use crate::ty::Ty;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn ident(s: &str) -> bool {
    !s.is_empty()
        && !s.as_bytes()[0].is_ascii_digit()
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

#[derive(Default)]
pub(super) struct Contract<'a> {
    host: &'a str,
    reset: &'a str,
    pub(super) observe: &'a str,
    pub(super) state: Vec<&'a str>,
    pub(super) actions: BTreeMap<&'a str, &'a str>,
    package: &'a str,
    getters: Vec<&'a str>,
}

pub(super) fn parse<'a>(model: &Model, source: &'a str) -> Result<Contract<'a>, String> {
    parse_contract(model, source, false)
}

pub(super) fn parse_contract<'a>(
    model: &Model,
    source: &'a str,
    direct: bool,
) -> Result<Contract<'a>, String> {
    if let Some(slot) = model.slots.iter().find(|s| s.name.contains('.')) {
        return Err(format!(
            "code cannot be bound to {}, which is in a module: declare the variable in this model \
             and give it to the module using `with`",
            slot.name
        ));
    }
    let mut c = Contract::default();
    for (i, line) in source.lines().enumerate() {
        let Some(body) = line.trim().strip_prefix("// @qedo.") else {
            continue;
        };
        let parts: Vec<_> = body.split_whitespace().collect();
        let invalid = || format!("line {}: invalid or duplicate directive: {body}", i + 1);
        match parts.as_slice() {
            ["default" | "include" | "part" | "yield" | "commit" | "var" | "actor" | "enabled"
            | "ensures" | "unchanged" | "done" | "invariant" | "possible", ..] => continue,
            ["model", name, host] if c.host.is_empty() && ident(host) => {
                if *name != model.name {
                    return Err(format!("line {}: expected model {}", i + 1, model.name));
                }
                c.host = host;
            }
            ["package", p] if c.package.is_empty() && p.split('.').all(ident) => c.package = p,
            ["state", vars @ ..]
                if c.state.is_empty() && !vars.is_empty() && vars.iter().all(|v| ident(v)) =>
            {
                c.state = vars.to_vec()
            }
            ["reset", method] if c.reset.is_empty() && ident(method) => c.reset = method,
            ["observe", method, getters @ ..]
                if c.observe.is_empty() && ident(method) && getters.iter().all(|v| ident(v)) =>
            {
                c.observe = method;
                c.getters = getters.to_vec();
            }
            ["action", key, method] if ident(method) && key.split('.').all(ident) => {
                if c.actions.insert(key, method).is_some() {
                    return Err(invalid());
                }
            }
            _ => return Err(invalid()),
        }
    }
    let missing_api = c.reset.is_empty() || c.observe.is_empty();
    if c.host.is_empty() || (!direct && missing_api) || c.state.is_empty() {
        return Err("required directives: model, state, reset, observe".into());
    }
    let names: BTreeSet<_> = model.slots.iter().map(|s| s.name.as_str()).collect();
    if c.state.len() != names.len() || c.state.iter().copied().collect::<BTreeSet<_>>() != names {
        return Err(format!("state must list each of {names:?} exactly once"));
    }
    for slot in &model.slots {
        let (lo, hi) = match slot.ty {
            Ty::Bool => continue,
            Ty::Int => model.settings.int_bound,
            Ty::Range(lo, hi) => (lo, hi),
            _ => return Err(format!("{}: expected integer or boolean state", slot.name)),
        };
        if i32::try_from(lo).is_err() || i32::try_from(hi).is_err() {
            return Err(format!(
                "{}: portable bindings require signed 32-bit ranges",
                slot.name
            ));
        }
    }
    Ok(c)
}

/// Produce a native Adapter. The host compiler checks its calls against the implementation.
pub fn generate(m: &Model, lang: &str, source: &str) -> Result<String, String> {
    #[cfg(not(target_family = "wasm"))]
    let source = &source[super::project::scope(lang, source, &m.name)?];
    let c = parse(m, source)?;
    const RUST_ID: &str = concat!(
        "u32::try_from(s.id.as_ref().and_then(serde_json::Value::as_u64)",
        ".ok_or(\"missing ID\")?).map_err(|_| \"invalid ID\")?"
    );
    let (template, id) = match lang {
        "java" => (include_str!("bind/java.txt"), "s.intId()"),
        "kt" => (include_str!("bind/kt.txt"), "s.intId()"),
        "go" => (include_str!("bind/go.txt"), "s.IntID()"),
        "rs" => (include_str!("bind/rs.txt"), RUST_ID),
        "ts" => (include_str!("bind/ts.txt"), "s.id as number"),
        _ => return Err("expected .java, .kt, .go, .rs or .ts".into()),
    };
    if matches!(lang, "go" | "ts") && !ident(c.package) {
        return Err("Go and TypeScript require @qedo.package".into());
    }
    if !c.getters.is_empty() && (lang != "java" || c.getters.len() != c.state.len()) {
        return Err("snapshot getters require one Java getter per variable".into());
    }
    let actions = action_ids(m)?;
    if actions.is_empty()
        || actions
            .keys()
            .map(String::as_str)
            .ne(c.actions.keys().copied())
    {
        return Err(format!(
            "expected actions {:?}, found {:?}",
            actions.keys(),
            c.actions.keys()
        ));
    }
    let mut dispatch = Vec::new();
    for (key, counted) in actions {
        let arg = if counted { id } else { "" };
        let call = format!("{}({arg})", c.actions[key.as_str()]);
        let k = format!("{key:?}");
        dispatch.push(match lang {
            "java" => format!("      case {k} -> target.{call};"),
            "kt" => format!("            {k} -> target.{call}"),
            "rs" => format!("            {k} => self.0.{call},"),
            "go" => format!("\tcase {k}:\n\t\taccepted = a.target.{call}"),
            _ => format!("      case {k}: accepted = await this.target.{call}; break;"),
        });
    }
    let mut init = Vec::new();
    let mut vars = Vec::new();
    let mut fields = Vec::new();
    for (i, name) in c.state.iter().enumerate() {
        let k = format!("{name:?}");
        let v = format!("v{i}");
        let slot = m
            .slots
            .iter()
            .find(|s| s.name == *name)
            .expect("validated state name");
        init.push(if matches!(slot.ty, Ty::Bool) {
            match lang {
                "java" => format!("(Boolean) s.state().get({k})"),
                "kt" => format!("s.state()[{k}] as Boolean"),
                "rs" => format!("s.state[{k}].as_bool().unwrap()"),
                "go" => format!("s.State[{k}].(bool)"),
                _ => format!("s.state[{k}] as boolean"),
            }
        } else {
            match lang {
                "java" => format!("Math.toIntExact((Long) s.state().get({k}))"),
                "kt" => format!("Math.toIntExact(s.state()[{k}] as Long)"),
                "rs" => format!("s.state[{k}].as_i64().unwrap()"),
                "go" => format!("int(s.State[{k}].(float64))"),
                _ => format!("s.state[{k}] as number"),
            }
        });
        fields.push(match lang {
            "java" if !c.getters.is_empty() => {
                format!("values.put({k}, snapshot.{}());", c.getters[i])
            }
            "java" => format!("values.put({k}, snapshot[{i}]);"),
            "kt" => format!("{k} to {v}"),
            "rs" => format!("values.insert({k}.into(), serde_json::json!({v}));"),
            "ts" => format!("[{k}]: {v}"),
            _ => format!("{k}: {v}"),
        });
        vars.push(v);
    }
    let mut pattern = vars.join(", ");
    if vars.len() > 1 || lang == "ts" {
        pattern = match lang {
            "kt" | "rs" => format!("({pattern})"),
            "ts" => format!("[{pattern}]"),
            _ => pattern,
        };
    }
    let package = match lang {
        "java" if !c.package.is_empty() => format!("package {};\n\n", c.package),
        "kt" | "go" if !c.package.is_empty() => format!("package {}\n\n", c.package),
        _ => String::new(),
    };
    let sep = match lang {
        "rs" => "\n        ",
        "java" => "\n    ",
        _ => ", ",
    };
    Ok(format!(
        "// Generated by qedo bind. Do not edit.\n{package}{}",
        template
            .replace("$module", c.package)
            .replace("$Host", c.host)
            .replace("$reset", c.reset)
            .replace("$observe", c.observe)
            .replace("$args", &init.join(", "))
            .replace("$pattern", &pattern)
            .replace("$fields", &fields.join(sep))
            .replace("$actions", &dispatch.join("\n"))
    ))
}

/// Qualified action names and whether they take a numeric actor ID.
pub fn action_ids(m: &Model) -> Result<BTreeMap<String, bool>, String> {
    let mut actions = BTreeMap::new();
    for unit in &m.units {
        if !matches!(unit.kind, UnitKind::Program { event: Some(_), .. }) {
            return Err("only ordinary actions are supported".into());
        }
        let mut key = short_name(m, unit);
        let mut counted = false;
        if let Some((a, _)) = unit.owner {
            let actor = &m.actors[a as usize];
            if actor.keys.is_some() {
                return Err("keyed actors need a custom adapter".into());
            }
            key = format!("{}.{}", actor.name, key);
            if !actor.single {
                counted = true;
            }
        }
        actions.insert(key, counted);
    }
    Ok(actions)
}
