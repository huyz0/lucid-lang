//! Native project discovery. Parse files independently, then link named
//! contract fragments. No host import graph or guessed symbol resolution.
use super::{bind::ident, contracts};
use std::{
    collections::BTreeSet,
    fs,
    path::{Component, Path, PathBuf},
};

pub struct Project {
    pub(super) fields: std::collections::BTreeMap<String, String>,
    pub(crate) attached: bool,
    pub path: PathBuf,
    pub source: String,
    pub model: String,
    /// Validated line comments for adapter generation, without host code.
    pub bindings: String,
    pub files: Vec<PathBuf>,
    pub(crate) scopes: Vec<std::ops::Range<usize>>,
    parts: Vec<String>,
}

impl Project {
    pub(super) fn field<'a>(&'a self, name: &'a str) -> &'a str {
        self.fields.get(name).map_or(name, String::as_str)
    }
    /// The implementation's name for each model variable that has its own.
    pub fn aliases(&self) -> &std::collections::BTreeMap<String, String> {
        &self.fields
    }
    pub(super) fn attached(path: PathBuf, source: String, model: String, bindings: String) -> Self {
        Self {
            attached: true,
            fields: Default::default(),
            files: vec![path.clone()],
            scopes: std::iter::once(0..source.len()).collect(),
            path,
            source,
            model,
            bindings,
            parts: Vec::new(),
        }
    }
    pub fn text(&self, index: usize) -> &str {
        if index == 0 {
            &self.source
        } else {
            &self.parts[index - 1]
        }
    }
    pub fn language(&self) -> &str {
        ext(&self.path)
    }
    pub fn method(&self, key: &str) -> Result<&str, String> {
        self.bindings
            .lines()
            .find_map(|line| {
                let mut words = line.strip_prefix("// @lucid.action")?.split_whitespace();
                if words.next()? == key {
                    words.next()
                } else {
                    None
                }
            })
            .ok_or_else(|| format!("unbound action {key}"))
    }
}

pub(super) fn parse(lang: &str, src: &str) -> Result<tree_sitter::Tree, String> {
    let grammar = match lang {
        "go" => tree_sitter_go::LANGUAGE,
        "rs" => tree_sitter_rust::LANGUAGE,
        "kt" => tree_sitter_kotlin_ng::LANGUAGE,
        "ts" => tree_sitter_typescript::LANGUAGE_TYPESCRIPT,
        "java" => tree_sitter_java::LANGUAGE,
        _ => return Err("unknown source language".into()),
    };
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&grammar.into())
        .map_err(|e| e.to_string())?;
    parser.parse(src, None).ok_or_else(|| "parse failed".into())
}

pub(super) fn ext(p: &Path) -> &str {
    p.extension().and_then(|e| e.to_str()).unwrap_or("")
}

pub(super) fn discover(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let error = |e| format!("{}: {e}", dir.display());
    for entry in fs::read_dir(dir).map_err(error)? {
        let entry = entry.map_err(error)?;
        let kind = entry.file_type().map_err(error)?;
        let path = entry.path();
        if kind.is_dir() {
            if !matches!(
                entry.file_name().to_str(),
                Some(
                    ".git"
                        | ".gradle"
                        | ".idea"
                        | "vendor"
                        | "node_modules"
                        | "target"
                        | "build"
                        | "dist"
                        | "out"
                )
            ) {
                discover(&path, out)?;
            }
        } else if kind.is_file()
            && matches!(ext(&path), "go" | "rs" | "kt" | "ts" | "java" | "lucid")
        {
            out.push(path)
        }
    }
    Ok(())
}

#[derive(Clone)]
struct Fragment {
    scope: std::ops::Range<usize>,
    default: bool,
    path: PathBuf,
    src: std::sync::Arc<str>,
    name: String,
    root: bool,
    header: usize,
    directives: Vec<(usize, String)>,
}

fn comments(lang: &str, src: &str) -> Result<Vec<(usize, usize, String)>, String> {
    if !src.contains("// @lucid.") {
        return Ok(vec![]);
    }
    let tree = parse(lang, src)?;
    let mut directives = vec![];
    let mut offset = 0;
    for (i, line) in src.split_inclusive('\n').enumerate() {
        let start = offset + line.len() - line.trim_start().len();
        offset += line.len();
        let Some(body) = line.trim().strip_prefix("// @lucid.") else {
            continue;
        };
        let Some(node) = tree
            .root_node()
            .named_descendant_for_byte_range(start, start + line.trim().len())
        else {
            continue;
        };
        if !matches!(node.kind(), "line_comment" | "comment") || node.start_byte() != start {
            continue;
        }
        directives.push((i + 1, offset - line.len(), body.to_owned()));
    }
    Ok(directives)
}

fn header(body: &str) -> Option<(bool, &str)> {
    let mut words = body.split_whitespace();
    let root = match words.next()? {
        "model" => true,
        "part" => false,
        _ => return None,
    };
    Some((root, words.next().unwrap_or_default()))
}

// A section owns the preamble of the file only when it is the first one.
pub(super) fn scope(lang: &str, src: &str, name: &str) -> Result<std::ops::Range<usize>, String> {
    let directives = comments(lang, src)?;
    let heads: Vec<_> = directives
        .iter()
        .filter_map(|(_, offset, body)| header(body).map(|(_, n)| (*offset, n)))
        .collect();
    if heads.is_empty() {
        return Ok(0..src.len());
    }
    let mut matching = heads.iter().enumerate().filter(|(_, (_, n))| *n == name);
    let Some((i, (start, _))) = matching.next() else {
        return Err(format!("expected model {name}"));
    };
    if matching.next().is_some() {
        return Err(format!("duplicate section for {name}"));
    }
    Ok((if i == 0 { 0 } else { *start })..heads.get(i + 1).map_or(src.len(), |h| h.0))
}

fn scan(path: PathBuf) -> Result<Vec<Fragment>, String> {
    let src = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let src: std::sync::Arc<str> = src.into();
    let mut result: Vec<Fragment> = vec![];
    let mut pending = vec![];
    for (line, start, body) in comments(ext(&path), &src)? {
        if let Some((root, name)) = header(&body) {
            if !ident(name) || (!root && body.split_whitespace().count() != 2) {
                return Err(format!("{}:{line}: invalid project header", path.display()));
            }
            let from = if let Some(last) = result.last_mut() {
                last.scope.end = start;
                start
            } else {
                0
            };
            result.push(Fragment {
                path: path.clone(),
                src: src.clone(),
                root,
                name: name.into(),
                header: line,
                default: false,
                scope: from..src.len(),
                directives: std::mem::take(&mut pending),
            });
            if !root {
                continue;
            }
        }
        if let Some(last) = result.last_mut() {
            if body == "default" && last.root && !last.default {
                last.default = true;
            } else {
                last.directives.push((line, body))
            }
        } else {
            pending.push((line, body))
        }
    }
    if pending
        .iter()
        .any(|(_, d)| !matches!(d.split_whitespace().next(), Some("yield" | "commit")))
    {
        return Err(format!(
            "{}: missing @lucid.model or @lucid.part",
            path.display()
        ));
    }
    Ok(result)
}

impl Fragment {
    fn validate(&self) -> Result<Vec<(usize, PathBuf)>, String> {
        let mut includes = vec![];
        let mut action = false;
        let path = &self.path;
        for (at, body) in &self.directives {
            let err = |why: &str| format!("{}:{at}: {why}", path.display());
            let words: Vec<_> = body.split_whitespace().collect();
            match words.as_slice() {
                ["include", ..] if !self.root => {
                    return Err(err("only model roots can include files"))
                }
                ["include", file] => {
                    let relative = Path::new(file);
                    if relative
                        .components()
                        .any(|c| !matches!(c, Component::Normal(_)))
                        || ext(relative) != ext(path)
                    {
                        return Err(err("expected a relative include of the same language"));
                    }
                    let mut included = path.parent().unwrap().to_owned();
                    for part in relative.components() {
                        included.push(part);
                        if included.is_symlink() {
                            return Err(err("symlink in include path"));
                        }
                    }
                    includes.push((*at, included));
                }
                ["include" | "default", ..] => {
                    return Err(err("invalid include or default directive"))
                }
                ["action", ..] => action = true,
                ["enabled" | "ensures" | "unchanged", ..] if !action => {
                    return Err(err("declare an action in the same file first"))
                }
                _ => {}
            }
        }
        Ok(includes)
    }
}

pub struct Catalog {
    directory: bool,
    fragments: Vec<Fragment>,
    pub standalone: Vec<PathBuf>,
}

impl Catalog {
    pub fn new(path: &Path) -> Result<Self, String> {
        let directory = path.is_dir();
        let mut paths = vec![];
        if directory {
            discover(path, &mut paths)?;
            paths.sort()
        } else {
            paths.push(path.to_owned())
        }
        let mut fragments = vec![];
        let mut standalone = vec![];
        for p in paths {
            if ext(&p) == "lucid" {
                standalone.push(p)
            } else {
                fragments.extend(scan(p)?)
            }
        }
        Ok(Self {
            directory,
            fragments,
            standalone,
        })
    }
    pub fn roots(&self) -> impl Iterator<Item = (&str, &Path, usize, bool)> {
        self.fragments
            .iter()
            .filter(|f| f.root)
            .map(|f| (f.name.as_str(), f.path.as_path(), f.header, f.default))
    }
    pub fn load(&self, selected: Option<&str>) -> Result<Project, String> {
        let defaults = self.fragments.iter().any(|f| f.default);
        let roots: Vec<_> = self
            .fragments
            .iter()
            .filter(|f| f.root && selected.map_or(!defaults || f.default, |n| f.name == n))
            .collect();
        let [root] = roots.as_slice() else {
            let list = self
                .roots()
                .map(|(n, p, l, _)| format!("{n} ({}:{l})", p.display()))
                .collect::<Vec<_>>()
                .join(", ");
            return Err(format!("expected one model root for {}. Use --model NAME or a narrower directory. Found: {list}",selected.unwrap_or("this project")));
        };
        if self.roots().filter(|(n, ..)| *n == root.name).count() != 1 {
            return Err(format!("expected one model root for {}", root.name));
        }
        let mut fragments = vec![];
        for f in &self.fragments {
            if f.root {
                continue;
            }
            if f.name == root.name {
                fragments.push(f.clone())
            } else if selected.is_none() && !self.roots().any(|(n, ..)| n == f.name) {
                return Err(format!(
                    "{}:{}: orphan part {}",
                    f.path.display(),
                    f.header,
                    f.name
                ));
            }
        }
        let mut seen = BTreeSet::new();
        for (line, p) in root.validate()? {
            let err = || {
                format!(
                    "{}:{line}: expected a unique @lucid.part {} in {}",
                    root.path.display(),
                    root.name,
                    p.display()
                )
            };
            if !seen.insert(p.clone()) {
                return Err(err());
            }
            if !self.directory {
                fragments.extend(
                    scan(p.clone())?
                        .into_iter()
                        .filter(|f| !f.root && f.name == root.name),
                )
            }
            if fragments.iter().filter(|f| f.path == p).count() != 1 {
                return Err(err());
            }
        }
        let mut files = BTreeSet::from([&root.path]);
        for f in &fragments {
            if !files.insert(&f.path) {
                return Err(format!(
                    "{}:{}: duplicate section for {}",
                    f.path.display(),
                    f.header,
                    f.name
                ));
            }
            if ext(&f.path) != ext(&root.path) {
                return Err(format!(
                    "{}:{}: mixed languages in model {}",
                    f.path.display(),
                    f.header,
                    f.name
                ));
            }
            f.validate()?;
        }
        fragments.sort_by(|a, b| a.path.cmp(&b.path));
        fragments.insert(0, (*root).clone());
        // Stable ordering preserves action blocks and property order. Resolve all
        // declarations before checking expressions, independent of filename order.
        let mut lines = vec![];
        for f in &fragments {
            for (line, body) in &f.directives {
                let pass = match body.split_whitespace().next() {
                    Some("include") => continue,
                    Some("model") => 0,
                    Some("var" | "actor") => 1,
                    _ => 2,
                };
                lines.push((pass, &f.path, line, body));
            }
        }
        lines.sort_by_key(|l| l.0);
        let mut bindings = String::new();
        for (_, _, _, body) in &lines {
            bindings.push_str("// @lucid.");
            bindings.push_str(body);
            bindings.push('\n');
        }
        let model =
            contracts::extract_directives(lines.into_iter().map(|(_, file, line, body)| {
                (format!("{}:{line}", file.display()), body.as_str())
            }))?;
        let files = fragments.iter().map(|f| f.path.clone()).collect();
        let scopes = fragments.iter().map(|f| f.scope.clone()).collect();
        let root = fragments.remove(0);
        Ok(Project {
            attached: false,
            fields: Default::default(),
            path: root.path,
            source: root.src.to_string(),
            model,
            bindings,
            scopes,
            files,
            parts: fragments.into_iter().map(|f| f.src.to_string()).collect(),
        })
    }
}
pub fn load(path: &Path, selected: Option<&str>) -> Result<Project, String> {
    Catalog::new(path)?.load(selected)
}
