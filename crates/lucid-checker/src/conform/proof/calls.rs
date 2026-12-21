//! Resolve direct calls into project parts. Only summarize a complete, pure
//! integer function. Nothing outside the recognized expression is executed.
use super::{
    host::{compact, delta},
    Site,
};
use crate::conform::{
    bind::ident,
    project::{parse, Project},
    symbols::{Location, Target},
};
use tree_sitter::Node;
fn package(p: &Project) -> Result<&str, String> {
    p.bindings
        .lines()
        .find_map(|l| l.strip_prefix("// @lucid.package "))
        .ok_or("missing package".into())
}

pub(super) fn binding(
    p: &Project,
    caller: usize,
    callee: usize,
    owner: &str,
) -> Result<bool, String> {
    let path = &p.files[callee];
    let src = p.text(caller);
    let lang = p.language();
    if lang == "rs" {
        let Some(module) = owner.strip_prefix("crate::") else {
            return Ok(false);
        };
        if !ident(module) {
            return Ok(false);
        }
        let relative = path
            .strip_prefix(p.path.parent().unwrap())
            .map_err(|_| "module outside project")?;
        let decl = format!(
            "#[path=\"{}\"]mod {module}",
            relative.to_string_lossy().replace('\\', "/")
        );
        let tree = parse(lang, &p.source)?;
        let root = tree.root_node();
        let mut cursor = root.walk();
        let matches = root.named_children(&mut cursor).any(|n| {
            n.kind() == "mod_item"
                && n.prev_named_sibling().is_some_and(|a| {
                    a.kind() == "attribute_item"
                        && compact(&p.source[a.start_byte()..n.end_byte()]) == decl
                })
        });
        return Ok(matches);
    }
    if path.parent() != p.files[caller].parent() {
        return Ok(false);
    }
    if lang == "ts" {
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or("invalid module name")?;
        let import = format!("import*as {owner} from\"./{stem}\"");
        let tree = parse(lang, src)?;
        let root = tree.root_node();
        let mut cursor = root.walk();
        let found = root
            .named_children(&mut cursor)
            .any(|n| n.kind() == "import_statement" && compact(&src[n.byte_range()]) == import);
        return Ok(found);
    }
    let pkg = package(p)?;
    let declaration = format!("package {pkg}");
    Ok(p.text(callee)
        .lines()
        .any(|l| l.trim().trim_end_matches(';') == declaration))
}

struct Summary {
    at: Location,
    site: Site,
    next: Option<String>,
    adjustment: i64,
}

fn definitions(root: Node<'_>) -> Vec<Node<'_>> {
    let mut stack = vec![root];
    let mut defs = vec![];
    while let Some(n) = stack.pop() {
        if matches!(
            n.kind(),
            "function_item" | "method_declaration" | "function_declaration"
        ) {
            defs.push(n);
        } else {
            stack.extend(n.named_children(&mut n.walk()));
        }
    }
    defs
}

fn select_helper<'tree>(
    p: &Project,
    file: usize,
    defs: &[Node<'tree>],
    owner: &str,
    name: &str,
) -> Result<Option<Node<'tree>>, String> {
    let src = p.text(file);
    let lang = p.language();
    let mut found = None;
    for n in defs {
        if !n
            .child_by_field_name("name")
            .is_some_and(|id| &src[id.byte_range()] == name)
        {
            continue;
        }
        if matches!(lang, "java" | "kt")
            && !n
                .parent()
                .and_then(|b| b.parent())
                .and_then(|o| o.child_by_field_name("name"))
                .is_some_and(|id| &src[id.byte_range()] == owner)
        {
            continue;
        }
        if found.is_some() {
            return Err(format!("ambiguous helper {name}"));
        }
        found = Some(*n);
    }
    Ok(found)
}

// Blank imports without shifting the byte ranges of later declarations.
fn mask_imports(root: Node<'_>, n: Node<'_>, src: &str, shell: &mut String) -> Result<(), String> {
    for item in root
        .named_children(&mut root.walk())
        .filter(|item| item.kind() == "import_statement")
    {
        let text = compact(&src[item.byte_range()]);
        let (alias, path) = text
            .strip_prefix("import*as ")
            .and_then(|s| s.split_once(" from\"./"))
            .ok_or("unsupported helper import")?;
        if !ident(alias)
            || !path.ends_with('"')
            || path.contains('/')
            || item.end_byte() > n.parent().ok_or("missing export")?.start_byte()
        {
            return Err("unsupported helper import".into());
        }
        shell.replace_range(item.byte_range(), &" ".repeat(item.byte_range().len()));
    }
    Ok(())
}

fn module_shell(
    p: &Project,
    file: usize,
    root: Node<'_>,
    n: Node<'_>,
    mut defs: Vec<Node<'_>>,
) -> Result<String, String> {
    let src = p.text(file);
    let lang = p.language();
    let mut shell = src.to_string();
    if lang == "ts" {
        mask_imports(root, n, src, &mut shell)?;
    }
    defs.sort_by_key(|n| n.start_byte());
    for f in defs.into_iter().rev() {
        let item = if lang == "ts" {
            f.parent()
                .filter(|n| {
                    n.kind() == "export_statement"
                        && n.end_byte() == f.end_byte()
                        && src[n.start_byte()..f.start_byte()].trim() == "export"
                })
                .ok_or("expected exported helper")?
        } else {
            f
        };
        shell.replace_range(item.byte_range(), "");
    }
    let shell = compact(
        &shell
            .lines()
            .filter(|l| !l.trim().starts_with("// @lucid.part "))
            .collect::<Vec<_>>()
            .join("\n"),
    );
    Ok(shell)
}

fn validate_shell(p: &Project, file: usize, owner: &str, shell: &str) -> Result<(), String> {
    let valid = match p.language() {
        "rs" | "ts" => shell.is_empty(),
        "go" => shell == format!("package {}", package(p)?),
        "kt" => shell == format!("package {} internal object {owner}{{}}", package(p)?),
        _ => {
            let prefix = format!("package {};final class {owner}", package(p)?);
            shell == format!("{prefix}{{}}")
                || shell == format!("{prefix}{{private {owner}(){{}}}}")
        }
    };
    if !valid {
        return Err(format!(
            "unsupported helper module {}",
            p.files[file].display()
        ));
    }
    Ok(())
}

fn arithmetic(lang: &str, name: &str, raw: &str) -> Result<(Option<String>, i64), String> {
    let text = compact(raw);
    // Bind the formal parameter by its declaration. The accepted helper
    // language has one scalar argument and a single arithmetic return.
    let params = text
        .split_once(&format!("{name}("))
        .and_then(|(_, s)| s.split_once(')'))
        .map(|(params, _)| params)
        .ok_or("missing helper parameter")?;
    let arg = match lang {
        "java" => params.strip_prefix("int "),
        "go" => params.strip_suffix(" int"),
        _ => params.split_once(':').map(|(id, _)| id),
    }
    .filter(|s| ident(s))
    .ok_or("expected one scalar parameter")?;
    let (prefix, end) = match lang {
        "rs" => (format!("pub(super)fn {name}({arg}:i64)->i64{{"), "}"),
        "go" => (format!("func {name}({arg} int)int{{return "), "}"),
        "ts" => (
            format!("function {name}({arg}:number):number{{return "),
            ";}",
        ),
        "kt" => (format!("fun {name}({arg}:Int):Int="), ""),
        _ => (format!("static int {name}(int {arg}){{return "), ";}"),
    };
    let expr = text
        .strip_prefix(&prefix)
        .and_then(|x| x.strip_suffix(end))
        .ok_or_else(|| format!("unsupported helper signature or body: {name}"))?;
    let (next, adjustment) = if let Some((callee, tail)) = expr.split_once(&format!("({arg})")) {
        (
            Some(callee.to_owned()),
            if tail.is_empty() {
                0
            } else {
                delta(tail, false)?
            },
        )
    } else {
        (
            None,
            delta(
                expr.strip_prefix(arg)
                    .ok_or("expected arithmetic on the helper parameter")?,
                false,
            )?,
        )
    };
    Ok((next, adjustment))
}

fn expression_range(lang: &str, n: Node<'_>, raw: &str) -> Result<std::ops::Range<usize>, String> {
    let after = match lang {
        "rs" => "{",
        "kt" => "=",
        _ => "return",
    };
    let start = raw.rfind(after).ok_or("missing helper expression")? + after.len();
    let start = n.start_byte() + start + raw[start..].len() - raw[start..].trim_start().len();
    let end = n.start_byte()
        + raw
            .trim_end_matches(['}', ';', ' ', '\r', '\n', '\t'])
            .len();
    Ok(start..end)
}

// Require a module containing only functions, with no class initializers,
// annotations, mutable fields or overloads that could change call semantics.
fn body(p: &Project, file: usize, owner: &str, name: &str) -> Result<Option<Summary>, String> {
    let src = p.text(file);
    let lang = p.language();
    let tree = parse(lang, src)?;
    let root = tree.root_node();
    let defs = definitions(root);
    let Some(n) = select_helper(p, file, &defs, owner, name)? else {
        return Ok(None);
    };
    if root.has_error() {
        return Err("syntax errors in helper file".into());
    }
    let shell = module_shell(p, file, root, n, defs)?;
    validate_shell(p, file, owner, &shell)?;
    let raw = &src[n.byte_range()];
    let (next, adjustment) = arithmetic(lang, name, raw)?;
    let range = expression_range(lang, n, raw)?;
    let id = n.child_by_field_name("name").ok_or("missing helper name")?;
    Ok(Some(Summary {
        at: (file, id.start_position().row + 1),
        adjustment,
        site: Site {
            file,
            branch: None,
            role: if next.is_some() { "call" } else { "helper" },
            field: None,
            range,
        },
        next,
    }))
}

fn resolve(
    p: &Project,
    target: &Target,
    caller: Location,
    callee: &str,
) -> Result<Summary, String> {
    let (owner, name) = match p.language() {
        "rs" => callee
            .rsplit_once("::")
            .ok_or("expected qualified Rust helper")?,
        "go" => ("", callee),
        _ => callee.split_once('.').ok_or("expected qualified helper")?,
    };
    if !ident(name) || (!matches!(p.language(), "go" | "rs") && !ident(owner)) {
        return Err("invalid helper name".into());
    }
    let dest = target
        .graph
        .as_ref()
        .map(|g| g.edge(caller, name))
        .transpose()?;
    let mut matched = None;
    for file in 0..p.files.len() {
        if dest.is_some_and(|at| at.0 != file) || !binding(p, caller.0, file, owner)? {
            continue;
        }
        if let Some(summary) = body(p, file, owner, name)? {
            if dest.is_some_and(|at| at != summary.at) {
                return Err(format!("compiler location mismatch for {callee}"));
            }
            if matched.is_some() {
                return Err(format!("ambiguous helper {callee}"));
            }
            matched = Some(summary);
        }
    }
    matched.ok_or_else(|| format!("unresolved helper {callee}"))
}

#[derive(Default)]
pub(super) struct Effects {
    pub sites: Vec<Site>,
    pub intermediate: Vec<(usize, i64)>,
}

/// Unwind in return order. Every intermediate value must also fit the
/// portable integer domain, even if later operations cancel a large delta.
pub(super) fn update(
    project: Option<(&Project, &Target)>,
    rhs: &str,
    from: &str,
    field: usize,
    effects: &mut Effects,
) -> Result<i64, String> {
    if let Some(rest) = rhs.strip_prefix(from) {
        if rest.starts_with(['+', '-']) {
            return delta(rest, false);
        }
    }
    let (p, target) = project.ok_or("helper requires a project")?;
    let mut callee = rhs
        .strip_suffix(&format!("({from})"))
        .ok_or("wrong helper argument or unsupported assignment")?
        .to_owned();
    let mut at = target.location();
    let mut visited = std::collections::BTreeSet::new();
    let mut stack = vec![];
    loop {
        if stack.len() >= 32 {
            return Err("helper depth exceeds 32".into());
        }
        let mut summary = resolve(p, target, at, &callee)?;
        if !visited.insert(summary.at) {
            return Err(format!("recursive helper {callee}"));
        }
        at = summary.at;
        summary.site.field = Some(field);
        effects.sites.push(summary.site);
        stack.push(summary.adjustment);
        let Some(next) = summary.next else { break };
        callee = next;
    }
    let mut sum = 0i64;
    while let Some(change) = stack.pop() {
        sum = sum
            .checked_add(change)
            .ok_or("helper adjustment overflow")?;
        if !stack.is_empty() {
            effects.intermediate.push((field, sum));
        }
    }
    Ok(sum)
}

/// Resolve the wrapper's statically named receiver. Reject interfaces and
/// computed receivers rather than guessing a target from its method name.
pub(super) fn delegate(
    method: tree_sitter::Node,
    src: &str,
    lang: &str,
    ty: &str,
) -> Result<String, String> {
    let base = if matches!(lang, "rs" | "go") {
        let mut root = method;
        while let Some(parent) = root.parent() {
            root = parent
        }
        let mut bases = vec![];
        for n in root.named_children(&mut root.walk()) {
            if !matches!(n.kind(), "struct_item" | "type_declaration") {
                continue;
            }
            let text = compact(&src[n.byte_range()]);
            let (prefix, end) = if lang == "rs" {
                (format!("struct {ty}("), ")")
            } else {
                (format!("type {ty} struct{{*"), "}")
            };
            if let Some(name) = text
                .strip_prefix(&prefix)
                .and_then(|rest| rest.strip_suffix(end))
            {
                bases.push(name.to_owned());
            }
        }
        let [only] = bases.as_slice() else {
            return Err("expected one concrete wrapped type".into());
        };
        only.clone()
    } else {
        let body = method.parent().ok_or("missing class body")?;
        let class = body.parent().ok_or("missing class")?;
        let header = compact(&src[class.start_byte()..body.start_byte()]);
        if lang == "kt" {
            header
                .rsplit_once("):")
                .and_then(|(_, s)| s.strip_suffix("(tracer)"))
                .ok_or("unsupported Kotlin superclass")?
                .to_owned()
        } else {
            header
                .rsplit_once(" extends ")
                .ok_or("missing superclass")?
                .1
                .to_owned()
        }
    };
    if base == ty || !ident(&base) {
        return Err("unsupported or recursive delegate".into());
    }
    Ok(base)
}
#[cfg(test)]
mod tests {
    use super::{binding, body, resolve, Target};
    use std::fs;

    #[test]
    fn only_exported_helpers_with_prior_sibling_imports_are_resolved() {
        let dir = std::env::temp_dir().join(format!("lucid-helper-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let file = dir.join("root.ts");
        let part = dir.join("ledger.ts");
        fs::write(&file,"// @lucid.model A\n// @lucid.include ledger.ts\n// @lucid.var x: 0..1 = 0\n// @lucid.action run\n// @lucid.enabled true\n// @lucid.ensures x == 1\nimport * as math from \"./ledger\";\n").unwrap();
        let load = |src: &str| {
            fs::write(&part, format!("// @lucid.part A\n{src}")).unwrap();
            crate::conform::project::load(&file, None).unwrap()
        };
        let fun = "export function add(x:number):number{return x+1;}";
        let import = "import * as ledger from \"./base\";";
        let p = load(&format!("{import}{fun}"));
        assert!(body(&p, 1, "math", "add").unwrap().is_some());
        let stateful = load(&format!("let counter = 0;\n{fun}"));
        assert!(body(&stateful, 1, "math", "add")
            .is_err_and(|e| e.contains("unsupported helper module")));
        assert!(binding(&p, 0, 1, "math").unwrap());
        assert!(!binding(&p, 0, 1, "other").unwrap());
        let target = Target::test_root("");
        for invalid in ["other.add", "bad-name.add", "math.bad-name"] {
            assert!(
                resolve(&p, &target, target.location(), invalid).is_err_and(|e| e.contains(
                    if invalid == "other.add" {
                        "unresolved"
                    } else {
                        "invalid helper name"
                    }
                ))
            );
        }
        for invalid in [
            format!("{fun}{import}"),
            format!("{}{fun}", import.replace("ledger", "$ledger")),
            format!("{}{fun}", import.replace("./base", "./lib/base")),
            format!("{}{fun}", import.replace(";", " assert {type:'json'};")),
        ] {
            let p = load(&invalid);
            assert!(body(&p, 1, "math", "add").is_err(), "{invalid}");
        }
        for invalid in [
            fun.replace("export ", ""),
            fun.replace("export ", "export default "),
        ] {
            let p = load(&invalid);
            assert!(body(&p, 1, "math", "add").is_err(), "{invalid}");
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
