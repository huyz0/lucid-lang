//! Local implementation lookup. Never invoked by parsing or model checking.
use super::{
    bind::ident,
    project::{discover, ext, parse},
};
use lucid_core::{
    ast::{ActorItem, ItemKind, Model},
    Span,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

mod bindings;
pub use bindings::*;
mod discovery;
pub use discovery::*;
mod verify;
pub use verify::*;
mod service;
pub use service::*;

/// Declared package, excluding comments and strings. Rust and TypeScript
/// use directory components instead of package statements.
pub fn package(file: &Path, src: &str) -> Result<Option<String>, String> {
    let tree = parse(ext(file), src)?;
    let root = tree.root_node();
    for node in root.named_children(&mut root.walk()) {
        if matches!(
            node.kind(),
            "package_declaration" | "package_header" | "package_clause"
        ) {
            let mut parts = Vec::new();
            let mut stack = vec![node];
            while let Some(part) = stack.pop() {
                // Java package-info may carry annotations before the package keyword.
                if matches!(part.kind(), "annotation" | "marker_annotation") {
                    continue;
                }
                if matches!(
                    part.kind(),
                    "identifier" | "package_identifier" | "simple_identifier"
                ) {
                    parts.push(&src[part.byte_range()]);
                } else {
                    let children = part.named_children(&mut part.walk()).collect::<Vec<_>>();
                    stack.extend(children.into_iter().rev());
                }
            }
            return Ok(Some(parts.join(".")));
        }
    }
    Ok(None)
}

fn matches_package(file: &Path, expected: &str) -> Result<bool, String> {
    if matches!(ext(file), "rs" | "ts") {
        let suffix: PathBuf = expected.split('.').collect();
        return Ok(file.parent().unwrap().ends_with(suffix));
    }
    let src = fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(package(file, &src)?.as_deref() == Some(expected))
}

#[derive(Clone)]
struct Root {
    path: PathBuf,
    package: Option<String>,
}

fn select(
    m: &Model,
    span: Span,
    parents: &[Root],
    result: &mut BTreeMap<u32, Vec<PathBuf>>,
) -> Result<Vec<Root>, String> {
    let mut roots = Vec::new();
    let mut files = BTreeSet::new();
    let tags = m.annotations_for(span);
    let explicit = tags
        .iter()
        .find(|a| a.name.name == "bind" && a.args.len() == 2);
    let locations = tags.iter().filter(|a| a.name.name == "location");
    if explicit.is_some() && locations.clone().next().is_some() {
        return Err(format!(
            "conflicting @location and @bind file at byte {}",
            span.start
        ));
    }
    for tag in locations.chain(explicit) {
        let mut path = None;
        let mut package = None;
        let args = if explicit.is_some() {
            &tag.args[..1]
        } else {
            &tag.args
        };
        for (key, value) in args {
            match key.as_ref().map(|k| k.name.as_str()) {
                None => path = Some(value.value.as_str()),
                Some("package") => {
                    if !value.value.split('.').all(ident) {
                        return Err(format!("invalid package {}", value.value));
                    }
                    package = Some(value.value.clone());
                }
                _ => return Err("service URLs cannot select local sources".into()),
            }
        }
        let mut found = false;
        for parent in parents {
            let candidate = match path {
                Some(child) if parent.path.is_file() => parent.path.parent().unwrap().join(child),
                Some(child) => parent.path.join(child),
                None => parent.path.clone(),
            };
            if !candidate
                .try_exists()
                .map_err(|e| format!("{}: {e}", candidate.display()))?
            {
                continue;
            }
            let absolute = candidate.canonicalize().map_err(|e| e.to_string())?;
            let mut choices = Vec::new();
            if absolute.is_dir() {
                if explicit.is_some() {
                    return Err("@bind requires a file".into());
                }
                discover(&absolute, &mut choices)?;
            } else if absolute.is_file() {
                choices.push(absolute.clone());
            }
            let filter = package.clone().or_else(|| parent.package.clone());
            let mut selected = false;
            for file in choices {
                if !matches!(ext(&file), "rs" | "ts" | "go" | "java" | "kt") {
                    continue;
                }
                if let Some(name) = &filter {
                    if !matches_package(&file, name)? {
                        continue;
                    }
                }
                files.insert(file);
                selected = true;
            }
            if selected {
                roots.push(Root {
                    path: absolute,
                    package: filter,
                });
                found = true;
            }
        }
        if !found {
            return Err(format!(
                "no matching source for @location at byte {} ({}, package {})",
                tag.span.start,
                path.unwrap_or("."),
                package.as_deref().unwrap_or("*")
            ));
        }
    }
    if roots.is_empty() {
        return Ok(parents.to_vec());
    }
    if explicit.is_some() && files.len() != 1 {
        return Err(format!("ambiguous @bind file at byte {}", span.start));
    }
    result.insert(span.start, files.into_iter().collect());
    Ok(roots)
}

/// Resolve explicit locations by declaration start. Children without a
/// location inherit roots without rescanning them.
pub fn locations(path: &Path, m: &Model) -> Result<BTreeMap<u32, Vec<PathBuf>>, String> {
    let mut result = BTreeMap::new();
    let mut defaults = vec![Root {
        path: path.parent().ok_or("missing model directory")?.join("."),
        package: None,
    }];
    for item in &m.items {
        if matches!(item.kind, ItemKind::Model(_)) {
            defaults = select(m, item.span, &defaults, &mut result)?;
        }
    }
    for item in &m.items {
        match &item.kind {
            ItemKind::Actor(actor) => {
                if m.annotations_for(item.span)
                    .iter()
                    .any(|a| a.name.name == "ignore")
                {
                    continue;
                }
                let roots = select(m, item.span, &defaults, &mut result)?;
                for member in &actor.items {
                    if let ActorItem::Action(action) = member {
                        select(m, action.span, &roots, &mut result)?;
                    }
                }
            }
            ItemKind::Action(_) => {
                select(m, item.span, &defaults, &mut result)?;
            }
            _ => (),
        }
    }
    if result.is_empty() {
        return Err("no @location declarations".into());
    }
    Ok(result)
}
