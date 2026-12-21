//! Join typed compiler declarations to concrete, byte-addressed method bodies.
use super::{
    project::{self, Project},
    proof::host,
};
use std::{ops::Range, path::PathBuf};
/// Project file index and one-based declaration line.
pub type Location = (usize, usize);
#[derive(Debug, Default)]
pub struct CallGraph(pub std::collections::BTreeSet<(Location, String, Location)>);
impl CallGraph {
    pub fn edge(&self, from: Location, name: &str) -> Result<Location, String> {
        let mut hits = self
            .0
            .iter()
            .filter(|(src, id, _)| *src == from && id == name);
        let (_, _, to) = hits
            .next()
            .ok_or_else(|| format!("missing compiler edge to {name}"))?;
        if hits.next().is_some() {
            return Err(format!("ambiguous compiler edge to {name}"));
        }
        Ok(*to)
    }
}
#[derive(Debug)]
pub struct Target {
    pub file: usize,
    pub range: Range<usize>,
    pub line: usize,
    pub graph: Option<std::sync::Arc<CallGraph>>,
}
impl Target {
    #[cfg(test)]
    pub(crate) fn test_root(source: &str) -> Self {
        Self {
            file: 0,
            line: 1,
            range: 0..source.len(),
            graph: None,
        }
    }

    pub fn location(&self) -> Location {
        (self.file, self.line)
    }
}
pub struct Declaration {
    pub path: PathBuf,
    pub line: usize,
    pub contract: String,
}

/// An explicit compiler location is mandatory for semantic instrumentation.
/// The ordinary source-only proof mode rejects ambiguous declarations.
pub fn locate(
    project: &Project,
    ty: &str,
    key: &str,
    decl: Option<&Declaration>,
) -> Result<Target, String> {
    let name = project.method(key)?;
    let lang = project.language();
    let mut found = None;
    for (file, path) in project.files.iter().enumerate() {
        if decl.is_some_and(|d| {
            !path.canonicalize().is_ok_and(|p| {
                if lang == "rs" {
                    p.ends_with(&d.path)
                } else {
                    p == d.path
                }
            })
        }) {
            continue;
        }
        let src = project.text(file);
        let tree = project::parse(lang, src)?;
        let mut stack = vec![tree.root_node()];
        while let Some(n) = stack.pop() {
            stack.extend(n.named_children(&mut n.walk()));
            if !matches!(
                n.kind(),
                "method_declaration"
                    | "method_definition"
                    | "function_declaration"
                    | "function_item"
            ) {
                continue;
            }
            let Some(id) = n.child_by_field_name("name") else {
                continue;
            };
            if &src[id.byte_range()] != name || !host::owner(n, src, lang, ty) {
                continue;
            }
            let Some(body) = n.child_by_field_name("body").or_else(|| {
                n.named_children(&mut n.walk())
                    .find(|x| x.kind() == "function_body")
            }) else {
                continue;
            };
            if let Some(d) = decl {
                if lang == "rs" {
                    let imp = n.parent().and_then(|b| b.parent()).ok_or("missing impl")?;
                    if imp.start_position().row + 1 != d.line
                        || !imp.child_by_field_name("trait").is_some_and(|t| {
                            src[t.byte_range()].rsplit("::").next() == Some(d.contract.as_str())
                        })
                    {
                        continue;
                    }
                } else if !(n.start_position().row + 1..=body.start_position().row + 1)
                    .contains(&d.line)
                {
                    continue;
                }
            }
            if n.has_error() {
                return Err(format!("{}: malformed method", path.display()));
            }
            if found.is_some() {
                return Err(format!("ambiguous method {ty}.{name}"));
            }
            found = Some(Target {
                graph: None,
                file,
                range: n.byte_range(),
                line: id.start_position().row + 1,
            });
        }
    }
    found.ok_or_else(|| format!("no matching declaration for {ty}.{name} in project"))
}

/// The line-based emitter must not treat strings or nested callable bodies as
/// markers belonging to the selected method.
pub fn validate_markers(project: &Project, target: &Target, key: &str) -> Result<(), String> {
    let src = project.text(target.file);
    let tree = project::parse(project.language(), src)?;
    let mut offset = target.range.start;
    let mut commit = false;
    for line in src[target.range.clone()].split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let text = line.trim();
        if !text.starts_with("// @lucid.commit ") && !text.starts_with("// @lucid.yield ") {
            continue;
        }
        let pos = start + line.len() - line.trim_start().len();
        if !project.scopes[target.file].contains(&pos) {
            return Err(format!("marker outside selected model at byte {pos}"));
        }
        let node = tree
            .root_node()
            .named_descendant_for_byte_range(pos, pos + text.len())
            .ok_or("missing marker node")?;
        if !matches!(node.kind(), "line_comment" | "comment") || node.start_byte() != pos {
            return Err(format!("marker outside a line comment at byte {pos}"));
        }
        let mut parent = node.parent();
        while let Some(n) = parent {
            if n.byte_range() == target.range {
                break;
            }
            // Kotlin's synchronized critical section is an inline lambda.
            if n.kind() == "lambda_literal"
                && project.language() == "kt"
                && src[target.range.start..n.start_byte()]
                    .trim_end()
                    .ends_with("synchronized(this)")
            {
                parent = n.parent();
                continue;
            }
            if matches!(
                n.kind(),
                "method_declaration"
                    | "method_definition"
                    | "function_declaration"
                    | "function_item"
                    | "lambda_literal"
                    | "lambda_expression"
                    | "closure_expression"
                    | "func_literal"
                    | "arrow_function"
                    | "function_expression"
            ) {
                return Err("marker inside nested callable".into());
            }
            parent = n.parent();
        }
        if let Some(marker) = text.strip_prefix("// @lucid.commit ") {
            if marker.split_whitespace().next() != Some(key) {
                return Err(format!("expected commit for {key}"));
            }
            commit = true;
        }
    }
    if !commit {
        return Err(format!("no commit marker for {key}"));
    }
    Ok(())
}

/// MIR prints short paths for unique free functions. Join only top-level
/// project definitions, and require exactly one candidate for each name.
pub fn rust_helpers(
    p: &Project,
) -> Result<std::collections::BTreeMap<String, Vec<Location>>, String> {
    let mut defs = std::collections::BTreeMap::<String, Vec<Location>>::new();
    for file in 0..p.files.len() {
        let src = p.text(file);
        let tree = project::parse("rs", src)?;
        let root = tree.root_node();
        for n in root.named_children(&mut root.walk()) {
            if n.kind() == "function_item" {
                if let Some(id) = n.child_by_field_name("name") {
                    defs.entry(src[id.byte_range()].into())
                        .or_default()
                        .push((file, id.start_position().row + 1));
                }
            }
        }
    }
    Ok(defs)
}

/// Source coordinates for MIR trait calls and concrete impl definitions.
/// The MIR backend additionally checks receiver, impl file and start line.
pub type TraitSite = (String, Option<String>, usize, Location);
pub fn rust_trait_methods(p: &Project) -> Result<Vec<TraitSite>, String> {
    let mut result = vec![];
    for file in 0..p.files.len() {
        let src = p.text(file);
        let tree = project::parse("rs", src)?;
        let root = tree.root_node();
        for n in root.named_children(&mut root.walk()) {
            let text = |field| {
                n.child_by_field_name(field)
                    .map(|x| src[x.byte_range()].rsplit("::").next().unwrap().to_string())
            };
            let (iface, owner) = match n.kind() {
                "trait_item" => (text("name"), None),
                "impl_item" => (text("trait"), text("type")),
                _ => continue,
            };
            let (Some(iface), Some(body)) = (iface, n.child_by_field_name("body")) else {
                continue;
            };
            for f in body.named_children(&mut body.walk()) {
                if let Some(id) = f
                    .child_by_field_name("name")
                    .filter(|id| &src[id.byte_range()] == "post")
                {
                    result.push((
                        iface.clone(),
                        owner.clone(),
                        n.start_position().row + 1,
                        (file, id.start_position().row + 1),
                    ));
                }
            }
        }
    }
    Ok(result)
}
