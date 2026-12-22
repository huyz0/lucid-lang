use super::{
    super::{attach::declarations, bind, project::Project},
    *,
};
use crate::ir::Model as Ir;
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
    for slot in &m.slots {
        let alias = b
            .fields
            .get(&slot.name)
            .ok_or_else(|| format!("unmapped state {}", slot.name))?;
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
    }
    Ok(format!(
        "// @qedo.model {} {host}\n// @qedo.state {}\n",
        checked(&m.name)?,
        names.join(" ")
    ))
}

pub fn adapter(path: &Path, model: &Model, m: &Ir) -> Result<String, String> {
    let b = discover_bindings(path, model)?;
    let first = b.actions.values().next().ok_or("no bound actions")?;
    let file = &first.files[0];
    let lang = ext(file);
    let source = fs::read_to_string(file).map_err(|e| e.to_string())?;
    let host = first.host.rsplit('.').next().unwrap();
    if declarations(lang, &source, host)?.is_none() {
        return Err(format!(
            "adapters need an interface or trait, not the struct {host}"
        ));
    }
    let mut text = contract(m, &b, first, false)?;
    let reset = checked(first.reset.as_deref().ok_or("missing reset method")?)?;
    let observe = checked(first.observe.as_deref().ok_or("missing observe method")?)?;
    text.push_str(&format!(
        "// @qedo.reset {reset}\n// @qedo.observe {observe}\n"
    ));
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
    bind::generate(m, lang, &text)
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
