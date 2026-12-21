//! Closed local interface dispatch. Resolve the two constructors from the
//! selector, then check each complete posting body against the same state.
use super::super::{calls, Site};
use super::{compact, heap, statements, Body, Statement};
use crate::conform::{
    bind::ident,
    project::{parse, Project},
    symbols::{Location, Target},
};

pub(super) type Writes = [Option<(usize, i64)>; 2];
pub(super) struct Dispatch {
    pub aliased: [bool; 2],
    pub branches: [Writes; 2],
    pub sites: Vec<Site>,
    pub intermediate: Vec<(Option<usize>, usize, i64)>,
}

struct Selection<'a> {
    iface: &'a str,
    types: [&'a str; 2],
}

fn selection<'a>(lang: &str, body: &mut Body<'a>) -> Option<Selection<'a>> {
    let line = body.pop().ok()?;
    let (iface, first, second) = match lang {
        "rs" => {
            let (iface, choices) = line
                .strip_prefix("let writer:&dyn ")?
                .split_once("=if teller==1{&")?;
            let (a, b) = choices.strip_suffix('}')?.split_once("}else{&")?;
            (iface, a, b)
        }
        "go" => {
            let (iface, a) = line
                .strip_prefix("var writer ")?
                .strip_suffix("{}")?
                .split_once('=')?;
            let b = body
                .pop()
                .ok()?
                .strip_prefix("if teller!=1{writer=")?
                .strip_suffix("{}}")?;
            (iface, a, b)
        }
        "kt" => {
            let (iface, choices) = line
                .strip_prefix("val writer:")?
                .split_once("=if(teller==1)")?;
            let (a, b) = choices.split_once(" else ")?;
            (iface, a, b)
        }
        _ => {
            let (iface, choices) = if lang == "ts" {
                line.strip_prefix("const writer:")?
                    .split_once("=teller===1?new ")?
            } else {
                line.split_once(" writer=teller==1?new ")?
            };
            let (a, b) = choices.strip_suffix("()")?.split_once("():new ")?;
            (iface, a, b)
        }
    };
    Some(Selection {
        iface,
        types: [first, second],
    })
}

fn short<'a>(lang: &str, path: &'a str) -> Result<&'a str, String> {
    let name = if lang == "rs" {
        path.rsplit_once("::")
            .ok_or("expected qualified posting type")?
            .1
    } else {
        path
    };
    if !ident(name) {
        return Err("unsupported posting type".into());
    }
    Ok(name)
}

fn visible(p: &Project, caller: usize, file: usize, path: &str) -> Result<bool, String> {
    let lang = p.language();
    if lang == "rs" {
        return calls::binding(
            p,
            caller,
            file,
            path.rsplit_once("::").ok_or("missing module")?.0,
        );
    }
    if lang != "ts" {
        return calls::binding(p, caller, file, path);
    }
    if p.files[file].parent() != p.files[caller].parent() {
        return Ok(false);
    }
    let stem = p.files[file]
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or("invalid posting file")?;
    let src = p.text(caller);
    let tree = parse(lang, src)?;
    let root = tree.root_node();
    let mut cursor = root.walk();
    let found = root.named_children(&mut cursor).any(|n| {
        if n.kind() != "import_statement" {
            return false;
        }
        let text = compact(&src[n.byte_range()]);
        ["import", "import type"]
            .iter()
            .any(|kind| text == format!("{kind}{{{path}}}from\"./{stem}\""))
    });
    Ok(found)
}

struct Interface {
    at: Location,
    site: Site,
    signature: String,
}

fn interface(p: &Project, t: &Target, path: &str) -> Result<Interface, String> {
    let lang = p.language();
    let name = short(lang, path)?;
    let mut found = None;
    for file in 0..p.files.len() {
        let src = p.text(file);
        if !src.contains(name) || !visible(p, t.file, file, path)? {
            continue;
        }
        let tree = parse(lang, src)?;
        let root = tree.root_node();
        for item in root.named_children(&mut root.walk()) {
            let mut n = item;
            if matches!(n.kind(), "export_statement" | "type_declaration") {
                let Some(child) = n.named_child(0) else {
                    continue;
                };
                n = child;
            }
            if !matches!(
                n.kind(),
                "trait_item" | "interface_declaration" | "type_spec" | "class_declaration"
            ) || !n
                .child_by_field_name("name")
                .is_some_and(|id| &src[id.byte_range()] == name)
            {
                continue;
            }
            let mut stack = vec![n];
            let mut methods = vec![];
            while let Some(node) = stack.pop() {
                if let Some(id) = node
                    .child_by_field_name("name")
                    .filter(|id| &src[id.byte_range()] == "post")
                {
                    methods.push((node, id));
                }
                stack.extend(node.named_children(&mut node.walk()));
            }
            let [(method, id)] = methods.as_slice() else {
                return Err(format!("expected one post declaration on {name}"));
            };
            let signature = compact(&src[id.start_byte()..method.end_byte()]);
            // Require two immutable balance arguments and a mutable target.
            let valid = match lang {
                "rs" => signature == "post(&self,book:&mut(i64,i64),a:i64,b:i64)",
                "go" => signature == "post(alice,bob*int,a,b int)",
                "kt" => signature
                    .strip_prefix("post(book:")
                    .and_then(|s| s.strip_suffix(",a:Int,b:Int)"))
                    .is_some_and(ident),
                "ts" => signature
                    .strip_prefix("post(book:")
                    .and_then(|s| s.strip_suffix(",a:number,b:number):void"))
                    .is_some_and(ident),
                _ => signature
                    .strip_prefix("post(")
                    .and_then(|s| s.strip_suffix(" book,int a,int b)"))
                    .is_some_and(|ty| ty.split('.').all(ident)),
            };
            if !valid && signature.replace(",)", ")") != heap::signature(lang) {
                return Err(format!("unsupported interface signature {signature}"));
            }
            if found.is_some() || n.has_error() {
                return Err(format!("invalid or ambiguous interface {name}"));
            }
            let start = id.start_byte();
            let at = (file, src[..start].matches('\n').count() + 1);
            if let Some(g) = &t.graph {
                if g.edge(t.location(), "post")? != at {
                    return Err("compiler interface mismatch".into());
                }
            }
            let mut site = Site::new("interface", start..start + 4);
            site.file = file;
            found = Some(Interface {
                at,
                site,
                signature,
            });
        }
    }
    found.ok_or_else(|| format!("unresolved interface {path}"))
}

// Match the entire module around the method. No constructors, initializers,
// extra fields, embedded methods or unverified calls may affect the result.
fn signature(lang: &str, name: &str, iface: &str, method: &str) -> (String, &'static str) {
    let prefix = match lang {
        "rs" => format!("pub(super)struct {name};impl {iface} for {name}{{fn "),
        "go" => format!("type {name} struct{{}}func({name})"),
        "kt" => format!("internal object {name}:{iface}{{override fun "),
        "ts" => format!("export class {name} implements {iface}{{"),
        _ => format!("final class {name} implements {iface}{{@Override public void "),
    };
    (prefix + method, if lang == "go" { "" } else { "}" })
}

fn implementation(
    p: &Project,
    t: &Target,
    base: &Interface,
    iface: &str,
    path: &str,
) -> Result<(Target, Vec<Statement>), String> {
    let lang = p.language();
    let name = short(lang, path)?;
    let (prefix, suffix) = signature(lang, name, iface, &base.signature);
    let mut found = None;
    for file in 0..p.files.len() {
        let src = p.text(file);
        if !src.contains(name) || !visible(p, t.file, file, path)? {
            continue;
        }
        let tree = parse(lang, src)?;
        let mut stack = vec![tree.root_node()];
        while let Some(n) = stack.pop() {
            stack.extend(n.named_children(&mut n.walk()));
            if !matches!(
                n.kind(),
                "function_item"
                    | "method_declaration"
                    | "function_declaration"
                    | "method_definition"
            ) {
                continue;
            }
            let Some(id) = n
                .child_by_field_name("name")
                .filter(|x| &src[x.byte_range()] == "post")
            else {
                continue;
            };
            let body = n
                .child_by_field_name("body")
                .or_else(|| {
                    n.named_children(&mut n.walk())
                        .find(|x| x.kind() == "function_body")
                })
                .ok_or("missing posting body")?;
            let header = src[..body.start_byte()]
                .lines()
                .filter(|l| {
                    let s = l.trim();
                    !(s.starts_with("// @lucid.part ")
                        || s.starts_with("package ")
                        || lang == "ts" && s.starts_with("import "))
                })
                .collect::<Vec<_>>()
                .join("\n");
            if compact(&header) != prefix || src[body.end_byte()..].trim() != suffix {
                continue;
            }
            if found.is_some() || tree.root_node().has_error() {
                return Err(format!("invalid or ambiguous implementation {name}"));
            }
            let target = Target {
                file,
                line: id.start_position().row + 1,
                range: n.byte_range(),
                graph: t.graph.clone(),
            };
            if let Some(g) = &t.graph {
                if !g
                    .0
                    .contains(&(base.at, "dispatch".into(), target.location()))
                {
                    return Err(format!("missing compiler dispatch edge to {name}"));
                }
            }
            let mut lines = vec![];
            statements(body, src, &mut lines)?;
            found = Some((target, lines));
        }
    }
    found.ok_or_else(|| format!("unsupported or unresolved posting implementation {path}"))
}

pub(super) fn lower(
    p: &Project,
    t: &Target,
    b: &mut Body,
    fields: (&str, &str),
    inputs: (&str, &str),
    snapshot: bool,
) -> Result<Dispatch, String> {
    let lang = p.language();
    let (x, y) = fields;
    let (a, c) = inputs;
    let selector = b.0.first().ok_or("missing selector")?.range.clone();
    let selected = selection(lang, b).ok_or("unsupported interface selector")?;
    if selected.types[0] == selected.types[1] {
        return Err("duplicate posting targets".into());
    }
    let base = interface(p, t, selected.iface)?;
    let mut sites = vec![base.site.clone()];
    let mut site = Site::new("selector", selector);
    site.file = t.file;
    sites.push(site);
    let refs = if base.signature.replace(",)", ")") == heap::signature(lang) {
        Some(heap::invoke(p, t, b, fields, inputs, &mut sites)?)
    } else {
        let args = match lang {
            "rs" if (x, y) == ("b.0", "b.1") => {
                if !snapshot {
                    b.expect("let(alice,bob)=*b")?
                }
                "&mut b,alice,bob".to_owned()
            }
            "go" => format!("&{x},&{y},{a},{c}"),
            "kt" | "ts" => {
                let dst = x.strip_suffix(".alice").ok_or("unbound mutable book")?;
                if y != format!("{dst}.bob") {
                    return Err("mismatched mutable book".into());
                }
                format!("{dst},{a},{c}")
            }
            "java" if (x, y) == ("alice", "bob") => format!("this,{a},{c}"),
            _ => return Err("unsupported posting arguments".into()),
        };
        let invoke = b.0.first().ok_or("missing dispatch")?.range.clone();
        b.expect(&format!("writer.post({args})"))?;
        let mut site = Site::new("dispatch", invoke);
        site.file = t.file;
        sites.push(site);
        None
    };
    let mut out = Dispatch {
        branches: [[None; 2]; 2],
        aliased: [false; 2],
        sites,
        intermediate: vec![],
    };
    let slots = match lang {
        "rs" => ["book.0", "book.1"],
        "go" => ["*alice", "*bob"],
        _ => ["book.alice", "book.bob"],
    };
    for (branch, path) in selected.types.iter().enumerate() {
        let (target, lines) = implementation(p, t, &base, selected.iface, path)?;
        let start = out.sites.len();
        let mut method = Site::new("implementation", target.range.clone());
        method.file = target.file;
        out.sites.push(method);
        let mut effects = calls::Effects::default();
        let mut locals = refs.as_ref().map(|paths| paths[branch].clone());
        let mut written = std::collections::BTreeSet::new();
        for line in &lines {
            let (field, input, rhs) = if let Some(env) = &mut locals {
                if !line.text.contains(".balance") {
                    env.bind(lang, &target, line, &mut out.sites)?;
                    continue;
                }
                let (name, slot, value) = env.store(lang, &line.text)?;
                // Rebinding starts a new version of the local. Its old
                // store still belongs to the allocation used at that point.
                if !written.insert((name, env.origin(name))) {
                    return Err("repeated state write".into());
                }
                let source = usize::from(
                    value.ends_with("(b)") || value.starts_with("b+") || value.starts_with("b-"),
                );
                if source != slot {
                    if let Some(index) = env.origin(name) {
                        out.sites[index].role = "misdirected";
                    }
                }
                (slot, source, value)
            } else {
                let (lhs, rhs) = line.text.split_once('=').ok_or("expected state mutation")?;
                let field = slots
                    .iter()
                    .position(|x| *x == lhs)
                    .ok_or("write outside the bound state")?;
                if out.branches[branch][field].is_some() {
                    return Err("repeated state write".into());
                }
                (field, field, rhs)
            };
            let adjustment = calls::update(
                Some((p, &target)),
                rhs,
                ["a", "b"][input],
                input,
                &mut effects,
            )?;
            // Strong update by allocation. Check even the writes overwritten
            // through another reference before returning to the caller.
            effects.intermediate.push((input, adjustment));
            if field != input || out.branches[branch][field].is_some() {
                out.aliased[branch] = true;
                let mut site = Site::new("alias-write", line.range.clone());
                site.file = target.file;
                site.field = Some(field);
                out.sites.push(site);
            }
            out.branches[branch][field] = Some((input, adjustment));
            let mut site = Site::new("write", line.range.clone());
            site.file = target.file;
            site.field = Some(field);
            out.sites.push(site);
        }
        out.sites.extend(effects.sites);
        out.intermediate.extend(
            effects
                .intermediate
                .into_iter()
                .map(|(i, d)| (Some(branch + 1), i, d)),
        );
        // Use state order for navigation even if this implementation
        // performs its independent writes in the opposite order.
        out.sites[start..].sort_by_key(|s| s.field);
        for site in &mut out.sites[start..] {
            site.branch = Some(branch + 1)
        }
    }
    Ok(out)
}
