//! Inventory roots first. Link includes and validate contracts only after selection.
use super::{parse_args, usage, Args, ExitCode};
use qedo_checker::conform::project::Catalog;
use qedo_core::ast::ItemKind;
use serde_json::json;
use std::path::{Path, PathBuf};

struct Entry {
    name: String,
    path: PathBuf,
    line: usize,
    default: bool,
    catalog: usize,
    standalone: Option<String>,
}

fn standalone(path: &Path) -> Result<Vec<Entry>, String> {
    let src = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let parsed = qedo_core::parse(&src);
    let headers: Vec<_> = parsed
        .model
        .items
        .iter()
        .filter_map(|item| match &item.kind {
            ItemKind::Model(n) => Some((item.span.start as usize, n.value.clone())),
            _ => None,
        })
        .collect();
    let mut result = vec![];
    for (i, (offset, name)) in headers.iter().enumerate() {
        let start = if i == 0 { 0 } else { *offset };
        let end = headers.get(i + 1).map_or(src.len(), |h| h.0);
        result.push(Entry {
            name: name.clone(),
            path: path.into(),
            line: src[..*offset].lines().count() + 1,
            default: false,
            catalog: 0,
            standalone: Some(src[start..end].into()),
        });
    }
    Ok(result)
}

pub fn exact(path: &str, name: &str) -> Result<String, ExitCode> {
    let mut selected = standalone(Path::new(path))
        .map_err(failure)?
        .into_iter()
        .filter(|e| e.name == name);
    match (selected.next(), selected.next()) {
        (Some(entry), None) => Ok(entry.standalone.unwrap()),
        _ => Err(failure(format!("{path}: expected one model named {name}"))),
    }
}

// One row of the glob matching table. '?' consumes a Unicode scalar.
fn matches(pattern: &str, name: &str) -> bool {
    let mut row = vec![false; name.chars().count() + 1];
    row[0] = true;
    for p in pattern.chars() {
        let mut previous = row[0];
        row[0] &= p == '*';
        for (i, c) in name.chars().enumerate() {
            let old = row[i + 1];
            row[i + 1] = if p == '*' {
                old || row[i]
            } else {
                previous && (p == '?' || p == c)
            };
            previous = old;
        }
    }
    *row.last().unwrap()
}

fn select(args: &Args) -> Result<(Vec<Catalog>, Vec<Entry>), String> {
    let patterns = |flag: &str| {
        args.values
            .iter()
            .filter(|(k, _)| k == flag)
            .map(|(_, v)| v.as_str())
            .collect::<Vec<_>>()
    };
    let include = patterns("--model");
    let exclude = patterns("--exclude-model");
    if args.flag("--all") && !include.is_empty() {
        return Err("choose --all or --model".into());
    }
    let mut catalogs = vec![];
    let mut entries = vec![];
    for input in &args.files {
        let catalog = Catalog::new(Path::new(input))?;
        for (name, path, line, default) in catalog.roots() {
            entries.push(Entry {
                name: name.into(),
                path: path.into(),
                line,
                default,
                catalog: catalogs.len(),
                standalone: None,
            });
        }
        for file in &catalog.standalone {
            entries.extend(standalone(file)?);
        }
        catalogs.push(catalog);
    }
    for p in &include {
        if !entries.iter().any(|e| matches(p, &e.name)) {
            return Err(format!("no model matches {p:?}"));
        }
    }
    entries.retain(|e| {
        (include.is_empty() || include.iter().any(|p| matches(p, &e.name)))
            && !exclude.iter().any(|p| matches(p, &e.name))
    });
    if entries.is_empty() {
        return Err("no models selected".into());
    }
    entries.sort_by(|a, b| (&a.name, &a.path, a.line).cmp(&(&b.name, &b.path, b.line)));
    Ok((catalogs, entries))
}

fn failure(message: String) -> ExitCode {
    eprintln!("{message}");
    ExitCode::from(2)
}

/// A model to check. The label names it in messages; the path finds its modules.
pub struct Source {
    pub label: String,
    pub path: String,
    pub text: String,
}

pub fn sources(args: &Args) -> Result<Vec<Source>, ExitCode> {
    let (catalogs, entries) = select(args).map_err(failure)?;
    let mut result = vec![];
    for e in entries {
        let text = match e.standalone {
            Some(s) => s,
            None => {
                catalogs[e.catalog]
                    .load(Some(&e.name))
                    .map_err(failure)?
                    .model
            }
        };
        let path = e.path.display().to_string();
        let label = format!("{path}:{} ({})", e.line, e.name);
        result.push(Source { label, path, text });
    }
    Ok(result)
}

pub fn list(rest: &[String]) -> ExitCode {
    let Some(args) = parse_args(rest, &["--json", "--all"], &["--model", "--exclude-model"]) else {
        return usage();
    };
    if args.files.is_empty() {
        return usage();
    }
    let entries = match select(&args) {
        Ok((_, entries)) => entries,
        Err(e) => return failure(e),
    };
    if args.flag("--json") {
        let rows = entries
            .iter()
            .map(|e| json!({"name":e.name,"file":e.path,"line":e.line,"default":e.default}))
            .collect::<Vec<_>>();
        println!("{}", json!(rows));
    } else {
        for e in entries {
            println!(
                "{}\t{}:{}{}",
                e.name,
                e.path.display(),
                e.line,
                if e.default { " (default)" } else { "" }
            );
        }
    }
    ExitCode::SUCCESS
}
