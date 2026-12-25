//! External bindings use the same checked adapter generator as source comments.
use super::{bind, project};
use crate::ir::Model;
use std::collections::BTreeMap;
use std::path::Path;

/// A flat YAML subset. Values are plain names, space-separated names or a path.
#[derive(Default)]
pub struct Attachment(BTreeMap<String, String>);

impl Attachment {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut fields = BTreeMap::new();
        for (i, line) in text.lines().enumerate() {
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, value) = line
                .split_once(": ")
                .ok_or_else(|| format!("line {}: expected key: value", i + 1))?;
            let value = value.trim();
            let valid = match key {
                "source" => {
                    !value.is_empty()
                        && value
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b" ./_-".contains(&b))
                }
                "package" => bind::module(value),
                // `bind` explains why `Lock.owner` cannot be bound.
                "state" => {
                    !value.is_empty()
                        && value
                            .split_whitespace()
                            .all(|v| v.split('.').all(bind::ident))
                }
                "observe" | "ignore" => {
                    !value.is_empty() && value.split_whitespace().all(bind::ident)
                }
                "model" | "host" | "reset" => bind::ident(value),
                _ if key.starts_with("field.") => {
                    bind::ident(&key["field.".len()..]) && bind::ident(value)
                }
                _ => {
                    key.strip_prefix("action.")
                        .is_some_and(|k| k.split('.').all(bind::ident))
                        && bind::ident(value)
                }
            };
            if !valid || fields.insert(key.into(), value.into()).is_some() {
                return Err(format!(
                    "line {}: invalid or duplicate attachment field {key}",
                    i + 1
                ));
            }
        }
        Ok(Self(fields))
    }

    pub fn get(&self, key: &str) -> Result<&str, String> {
        self.0
            .get(key)
            .map(String::as_str)
            .ok_or_else(|| format!("missing attachment field {key}"))
    }

    /// The adapter for a type in `file`, whose text is `source`, one of those
    /// in `code`.
    pub fn generate(
        &self,
        m: &Model,
        file: &Path,
        source: &str,
        code: &[&str],
    ) -> Result<String, String> {
        let lang = project::ext(file);
        let directives = self.directives(lang, source, true)?;
        bind::generate_for(m, lang, &directives, code, Some(file))
    }

    pub fn project(
        &self,
        model: String,
        m: &Model,
        path: std::path::PathBuf,
        source: String,
    ) -> Result<project::Project, String> {
        let lang = project::ext(&path);
        // Proofs and checkpoints need these methods, every variable, and an
        // interface or a trait.
        for key in ["state", "reset", "observe"] {
            self.get(key)?;
        }
        let only_tests = |key: &&String| *key == "ignore" || key.starts_with("field.");
        if let Some(key) = self.0.keys().find(only_tests) {
            return Err(format!("only generated tests can use {key}"));
        }
        bind::action_ids(m)?;
        let bindings = self.directives(lang, &source, false)?;
        // Go and TypeScript need a name in the adapter, but nobody uses this one.
        let module = match lang {
            "go" | "ts" if self.get("package").is_err() => "// @qedo.package module\n",
            _ => "",
        };
        bind::generate(m, lang, &(module.to_owned() + &bindings))?;
        Ok(project::Project::attached(path, source, model, bindings))
    }

    fn directives(&self, lang: &str, source: &str, structs: bool) -> Result<String, String> {
        let host = self.get("host")?;
        let mut methods = declarations(lang, source, host)?;
        if methods.is_none() && structs {
            methods = struct_methods(lang, source, host)?;
        }
        let methods = match methods {
            Some(methods) => methods,
            None if struct_methods(lang, source, host)?.is_some() => {
                return Err(format!(
                    "{host} is not an interface or a trait, which this command needs with an \
                     attachment"
                ))
            }
            None => return Err(format!("missing host {host}")),
        };
        let mut directives = format!("// @qedo.model {} {host}\n", self.get("model")?);
        for (key, value) in &self.0 {
            match key.as_str() {
                "source" | "model" | "host" => continue,
                "state" | "package" | "ignore" => (),
                key if key.starts_with("field.") => (),
                _ => {
                    let name = value.split_whitespace().next().unwrap();
                    match methods.get(name).map(Vec::len) {
                        None => return Err(format!("missing method {host}.{name}")),
                        Some(1) => (),
                        _ => return Err(format!("ambiguous method {host}.{name}")),
                    }
                }
            }
            directives.push_str(&format!(
                "// @qedo.{} {value}\n",
                key.replacen("action.", "action ", 1)
                    .replacen("field.", "field ", 1)
            ));
        }
        Ok(directives)
    }
}

/// Whether the source declares exactly one method of this name for the type.
pub fn declares_one(lang: &str, source: &str, host: &str, name: &str) -> Result<bool, String> {
    let mut methods = declarations(lang, source, host)?;
    if methods.is_none() {
        methods = struct_methods(lang, source, host)?;
    }
    let all = methods.as_ref().and_then(|methods| methods.get(name));
    Ok(all.is_some_and(|all| all.len() == 1))
}

/// Match direct members only. Signature and visibility checks belong to the host compiler.
pub(super) fn declarations<'a>(
    lang: &str,
    src: &'a str,
    host: &str,
) -> Result<Option<BTreeMap<&'a str, Vec<usize>>>, String> {
    let tree = project::parse(lang, src)?;
    let root = tree.root_node();
    if root.has_error() {
        return Err("cannot parse attachment source".into());
    }
    let mut methods = BTreeMap::<_, Vec<usize>>::new();
    let mut found = false;
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        stack.extend(n.named_children(&mut n.walk()));
        let target = match lang {
            "rs" => n.kind() == "trait_item",
            "go" => {
                n.kind() == "type_spec"
                    && n.child_by_field_name("type")
                        .is_some_and(|t| t.kind() == "interface_type")
            }
            _ => matches!(
                n.kind(),
                "class_declaration" | "abstract_class_declaration" | "interface_declaration"
            ),
        };
        if !target
            || !n
                .child_by_field_name("name")
                .is_some_and(|id| &src[id.byte_range()] == host)
        {
            continue;
        }
        if found {
            return Err(format!("ambiguous host {host}"));
        }
        found = true;
        let body = n
            .child_by_field_name("body")
            .or_else(|| n.child_by_field_name("type"))
            .or_else(|| {
                n.named_children(&mut n.walk())
                    .find(|x| x.kind() == "class_body")
            })
            .ok_or_else(|| format!("missing body for {host}"))?;
        for method in body.named_children(&mut body.walk()) {
            if matches!(
                method.kind(),
                "method_declaration"
                    | "function_declaration"
                    | "method_definition"
                    | "method_signature"
                    | "abstract_method_signature"
                    | "function_item"
                    | "function_signature_item"
                    | "method_elem"
            ) {
                let Some(id) = method.child_by_field_name("name") else {
                    continue;
                };
                methods
                    .entry(&src[id.byte_range()])
                    .or_default()
                    .push(id.start_byte());
            }
        }
    }
    Ok(found.then_some(methods))
}

/// `Host` in the Go method `func (s *Host) name()`.
pub(super) fn receiver<'a>(method: tree_sitter::Node, src: &'a str) -> Option<&'a str> {
    let ty = method
        .child_by_field_name("receiver")?
        .named_child(0)?
        .child_by_field_name("type")?;
    Some(src[ty.byte_range()].trim_start_matches('*'))
}

/// Methods declared for a Go or Rust struct, which are outside its declaration.
pub(super) fn struct_methods<'a>(
    lang: &str,
    src: &'a str,
    host: &str,
) -> Result<Option<BTreeMap<&'a str, Vec<usize>>>, String> {
    let tree = project::parse(lang, src)?;
    let mut methods = BTreeMap::<_, Vec<usize>>::new();
    let mut found = false;
    let mut stack = vec![tree.root_node()];
    while let Some(n) = stack.pop() {
        stack.extend(n.named_children(&mut n.walk()));
        let name = n.child_by_field_name("name");
        let owner = match (lang, n.kind()) {
            ("go", "type_spec") | ("rs", "struct_item" | "enum_item" | "union_item") => {
                found |= name.is_some_and(|id| &src[id.byte_range()] == host);
                continue;
            }
            ("go", "method_declaration") => receiver(n, src),
            ("rs", "function_item") => n
                .parent()
                .and_then(|body| body.parent())
                .filter(|p| p.kind() == "impl_item")
                .and_then(|p| p.child_by_field_name("type"))
                .map(|t| &src[t.byte_range()]),
            _ => continue,
        };
        if let (true, Some(id)) = (owner == Some(host), name) {
            methods
                .entry(&src[id.byte_range()])
                .or_default()
                .push(id.start_byte());
        }
    }
    Ok(found.then_some(methods))
}

pub fn discover(m: &Model, go: bool, base: &str) -> Result<String, String> {
    let mut text = format!(
        "model: {}\n{base}state: {}\n",
        bind::word(&m.name),
        m.slots
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    );
    let mut used = std::collections::BTreeSet::new();
    for key in bind::action_keys(m)? {
        let mut name = key.rsplit('.').next().unwrap().to_owned();
        if go {
            name.get_mut(..1)
                .ok_or_else(|| format!("unsupported action {key}"))?
                .make_ascii_uppercase();
        }
        if !used.insert(name.clone()) {
            return Err(format!("ambiguous action {name}, map actions explicitly"));
        }
        text.push_str(&format!("action.{key}: {name}\n"));
    }
    Ok(text)
}
