use super::{
    super::{bind, project::Project},
    *,
};
use crate::ir::{Model as Ir, SlotInit};
use std::fs;

fn checked(name: &str) -> Result<&str, String> {
    if !ident(name) {
        return Err(format!("expected identifier, found {name:?}"));
    }
    Ok(name)
}

fn directive(key: &str, t: &Target) -> Result<String, String> {
    if !matches!(t.commit.as_deref(), None | Some("return")) {
        return Err("only @commit(\"return\") is supported".into());
    }
    let method = checked(t.method.as_deref().unwrap())?;
    Ok(format!("// @qedo.action {key} {method}\n"))
}

fn contract(m: &Ir, b: &Bindings, t: &Target, nested: bool) -> Result<String, String> {
    let host = checked(t.host.rsplit('.').next().unwrap())?;
    let mut names = Vec::new();
    let mut more = String::new();
    for slot in &m.slots {
        // Tests can leave out a variable. Proofs cannot.
        if !nested && b.ignored.contains(&slot.name) {
            more += &format!("// @qedo.ignore {}\n", checked(&slot.name)?);
            continue;
        }
        let alias = b.fields.get(&slot.name).ok_or_else(|| match slot.init {
            SlotInit::Fixed(_) => format!(
                "unmapped state {}, a channel, which cannot have an annotation. For tests, \
                     bind with comments in the code, which can leave it out (`ignore`)",
                slot.name
            ),
            _ => format!("unmapped state {}", slot.name),
        })?;
        // Proofs accept `waiters.len`, a field of a struct stored in the object.
        let parts: Vec<_> = if nested {
            alias.split('.').collect()
        } else {
            vec![alias.as_str()]
        };
        for part in parts {
            checked(part)?;
        }
        names.push(checked(&slot.name)?);
        // A method that observes gives the variables in the order of the model.
        if !nested && t.observe.is_none() && b.named.contains(&slot.name) {
            more += &format!("// @qedo.field {} {alias}\n", slot.name);
        }
    }
    if names.is_empty() {
        return Err("every variable is ignored, so the tests would compare nothing".into());
    }
    // Which of them a method gives when one is ignored is not known.
    let state = match more.contains("@qedo.ignore") {
        true => String::new(),
        false => format!("// @qedo.state {}\n", names.join(" ")),
    };
    Ok(format!(
        "// @qedo.model {} {host}\n{state}{more}",
        if nested {
            checked(&m.name)?.to_owned()
        } else {
            bind::word(&m.name)
        }
    ))
}

pub fn adapter(path: &Path, model: &Model, m: &Ir) -> Result<String, String> {
    // Why a test cannot follow the model says more than what has no code.
    bind::variables(m)?;
    bind::action_keys(m)?;
    let b = discover_bindings(path, model)?;
    let written = bindings(path, model)?;
    let first = b.actions.values().next().ok_or("no bound actions")?;
    let file = &first.files[0];
    let lang = ext(file);
    let source = fs::read_to_string(file).map_err(|e| e.to_string())?;
    let mut text = String::new();
    let pkg = if lang == "ts" {
        Some(checked(file.file_stem().unwrap().to_str().ok_or("invalid module")?)?.to_owned())
    } else {
        package(file, &source)?
    };
    if let Some(pkg) = pkg {
        text.push_str(&format!("// @qedo.package {pkg}\n"));
    }
    for (key, t) in &b.actions {
        if (&t.host, &t.files, &t.reset, &t.observe)
            != (&first.host, &first.files, &first.reset, &first.observe)
        {
            return Err(
                "generated adapter requires a single host, file, reset and observe method".into(),
            );
        }
        text.push_str(&directive(key, t)?);
    }
    let code = super::with_package(file, &source, vec![source.clone()]);
    let code: Vec<_> = code.iter().map(String::as_str).collect();
    // `reset` and `observe` without an annotation are used only if they fit.
    let mut target = first.clone();
    let host = first.host.rsplit('.').next().unwrap();
    let kept = m.slots.iter().map(|s| s.name.as_str());
    let kept: Vec<_> = kept.filter(|name| !b.ignored.contains(*name)).collect();
    let fits = |key: &str, method: &Option<String>, named: bool| match method {
        Some(name) if !named => bind::usual(m, lang, &code, host, &kept, key, name),
        found => Ok(found.is_some()),
    };
    // Every action has the same. An annotation of one of them is enough.
    let mut all = written.actions.values();
    let reset = fits("reset", &first.reset, all.any(|t| t.reset.is_some()))?;
    let mut all = written.actions.values();
    let observe = fits("observe", &first.observe, all.any(|t| t.observe.is_some()))?;
    target.reset = target.reset.filter(|_| reset);
    target.observe = target.observe.filter(|_| observe);
    let mut start = contract(m, &b, &target, false)?;
    for (key, method) in [("reset", &target.reset), ("observe", &target.observe)] {
        if let Some(method) = method {
            start.push_str(&format!("// @qedo.{key} {}\n", checked(method)?));
        }
    }
    bind::generate_for(m, lang, &(start + &text), &code)
}

pub fn direct_project(
    path: &Path,
    text: &str,
    model: &Model,
    m: &Ir,
    key: &str,
) -> Result<Project, String> {
    let b = bindings(path, model)?;
    let mut target = b
        .actions
        .get(key)
        .ok_or_else(|| format!("unbound action {key}"))?
        .clone();
    resolve(key, &mut target)?;
    let mut directives = contract(m, &b, &target, true)?;
    directives.push_str(&directive(key, &target)?);
    let file = target.files.remove(0);
    let source = fs::read_to_string(&file).map_err(|e| e.to_string())?;
    let mut p = Project::attached(file, source, text.into(), directives);
    p.fields = b.fields;
    Ok(p)
}
