//! Explicitly opt in to invoking the project's compiler toolchain.
use super::{compile_source, parse_args, project, replace_source, usage, ExitCode};
use lucid_checker::conform::{
    instrument,
    project::Project,
    symbols::{self, CallGraph, Declaration, Target},
};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn output(cmd: &mut Command) -> Result<String, String> {
    let out = cmd
        .output()
        .map_err(|e| format!("{:?}: {e}", cmd.get_program()))?;
    if !out.status.success() {
        return Err(format!(
            "{:?}: {}",
            cmd.get_program(),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    String::from_utf8(out.stdout).map_err(|e| e.to_string())
}

fn classpath(root: &Path, kind: &str) -> Result<std::ffi::OsString, String> {
    if let Some(cp) = env::var_os("LUCID_JVM_CLASSPATH") {
        return Ok(cp);
    }
    for dir in root.ancestors() {
        let file = dir.join(format!("build/lucid/{kind}.classpath"));
        if file.exists() {
            return fs::read_to_string(file)
                .map(|s| s.trim().into())
                .map_err(|e| e.to_string());
        }
    }
    Err("set LUCID_JVM_CLASSPATH to the module's compile classpath".into())
}

// Stable rustc can emit typed MIR for a Cargo integration test. The impl
// location in its definition header ties the receiver to the source block.
fn rustc(root: &Path) -> Result<String, String> {
    let manifest = root
        .ancestors()
        .map(|p| p.join("Cargo.toml"))
        .find(|p| p.is_file())
        .ok_or("missing Cargo.toml")?;
    let test = env::var_os("LUCID_RUST_TEST").unwrap_or_else(|| root.file_stem().unwrap().into());
    let dir = env::temp_dir().join(format!(
        "lucid-mir-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).map_err(|e| e.to_string())?;
    let file = dir.join("symbols.mir");
    let built = output(
        Command::new("cargo")
            .args(["rustc", "--manifest-path"])
            .arg(manifest)
            .arg("--test")
            .arg(test)
            .arg("--")
            .arg(format!("--emit=mir={}", file.display())),
    );
    let mir = built.and_then(|_| fs::read_to_string(&file).map_err(|e| e.to_string()));
    if let Err(err) = fs::remove_file(&file) {
        if err.kind() != std::io::ErrorKind::NotFound {
            eprintln!("could not remove {}: {err}", file.display());
        }
    }
    if let Err(err) = fs::remove_dir(&dir) {
        eprintln!("could not remove {}: {err}", dir.display());
    }
    mir
}

fn rust_graph(
    p: &Project,
    key: &str,
    contract: &str,
    ty: &str,
    mir: &str,
    graph: &mut CallGraph,
) -> Result<Vec<(PathBuf, usize)>, String> {
    let helpers = symbols::rust_helpers(p)?;
    let mut nodes = std::collections::BTreeMap::new();
    let traits = symbols::rust_trait_methods(p)?;
    for (iface, _, _, at) in traits.iter().filter(|x| x.1.is_none()) {
        let key = format!("<dyn {iface} as {iface}>::post");
        if nodes.insert(key, *at).is_some() {
            return Err(format!("ambiguous trait {iface}"));
        }
    }
    let method = p.method(key)?;
    let mut matches = vec![];
    // Index all definitions first. A MIR call may precede its definition.
    for line in mir.lines().filter_map(|s| s.strip_prefix("fn ")) {
        if let Some(name) = line.strip_suffix("(_1: i64) -> i64 {") {
            if let Some([at]) = helpers.get(name).map(Vec::as_slice) {
                nodes.insert(name.to_owned(), *at);
            }
            continue;
        }
        if let Some((prefix, tail)) = line.split_once(">::post(_1: &") {
            let Some((owner, _)) = tail.split_once(',') else {
                continue;
            };
            let Some((path, num)) = prefix
                .rsplit_once("<impl at ")
                .and_then(|(_, s)| s.rsplit_once(": "))
                .and_then(|(s, _)| s.rsplit_once(':'))
                .and_then(|(s, _)| s.rsplit_once(':'))
            else {
                continue;
            };
            for (iface, ty, start, at) in &traits {
                if ty.as_deref() != Some(owner)
                    || num.parse::<usize>().ok() != Some(*start)
                    || !p.files[at.0]
                        .canonicalize()
                        .is_ok_and(|s| s.ends_with(path))
                {
                    continue;
                }
                if let Some(base) = nodes
                    .get(&format!("<dyn {iface} as {iface}>::post"))
                    .copied()
                {
                    graph.0.insert((base, "dispatch".into(), *at));
                    nodes.insert(format!("{prefix}>::post"), *at);
                }
            }
            continue;
        }
        let Some((prefix, recv)) = line.split_once(&format!(">::{method}(_1: &")) else {
            continue;
        };
        let Some(owner) = recv.strip_suffix(", _2: u32) -> bool {") else {
            continue;
        };
        let Some((_, location)) = prefix.rsplit_once("<impl at ") else {
            continue;
        };
        let Some((path, num)) = location
            .rsplit_once(": ")
            .and_then(|(start, _)| start.rsplit_once(':'))
            .and_then(|(start, _)| start.rsplit_once(':'))
        else {
            continue;
        };
        let decl = Declaration {
            path: path.into(),
            line: num.parse::<usize>().map_err(|e| e.to_string())?,
            contract: contract.into(),
        };
        if let Ok(target) = symbols::locate(p, owner, key, Some(&decl)) {
            if owner == ty {
                matches.push((decl.path, decl.line));
            }
            let dest = format!("<{owner} as {contract}>::{method}");
            if nodes.insert(dest.clone(), target.location()).is_some() {
                return Err(format!("ambiguous MIR function {dest}"));
            }
            nodes.insert(format!("{prefix}>::{method}"), target.location());
        }
    }
    let mut caller = None;
    for line in mir.lines() {
        if let Some(header) = line.strip_prefix("fn ") {
            caller = header.split_once('(').and_then(|(name, _)| nodes.get(name));
        } else if line == "}" {
            caller = None
        } else if let Some(from) = caller {
            if !line.contains(" -> [") {
                continue;
            }
            let Some((callee, _)) = line.split_once(" = ").and_then(|(_, s)| s.split_once('('))
            else {
                continue;
            };
            if let Some(to) = nodes.get(callee) {
                graph
                    .0
                    .insert((*from, callee.rsplit("::").next().unwrap().into(), *to));
            }
        }
    }
    Ok(matches)
}

pub(super) fn resolve(p: &Project, ty: &str, key: &str) -> Result<Target, String> {
    let home = env::var_os("LUCID_SYMBOLS_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/symbols"));
    let directive = |name: &str| {
        p.bindings
            .lines()
            .find_map(|line| line.strip_prefix(name))
            .ok_or_else(|| format!("missing {name}"))
    };
    let contract = directive("// @lucid.model ")?
        .split_whitespace()
        .nth(1)
        .ok_or("missing contract type")?;
    let method = p.method(key)?;
    let root = p.path.canonicalize().map_err(|e| e.to_string())?;
    let dir = root.parent().unwrap();
    let jvm = || directive("// @lucid.package ").map(|pkg| format!("{pkg}.{contract}"));
    let mut cmd;
    let mut graph = CallGraph::default();
    let matches = if p.language() == "rs" {
        rust_graph(p, key, contract, ty, &rustc(&root)?, &mut graph)?
    } else {
        match p.language() {
            "go" => {
                cmd = Command::new(
                    home.join("go/symbols")
                        .with_extension(env::consts::EXE_EXTENSION),
                );
                cmd.arg(dir).arg(contract).arg(method);
            }
            "ts" => {
                cmd = Command::new("node");
                cmd.arg(home.join("typescript/symbols.cjs"))
                    .arg(&root)
                    .arg(contract)
                    .arg(method);
            }
            "java" => {
                cmd = Command::new("java");
                cmd.arg(home.join("java/Symbols.java"))
                    .arg(classpath(dir, "test")?)
                    .arg(jvm()?)
                    .arg(method);
                for f in fs::read_dir(dir).map_err(|e| e.to_string())? {
                    let path = f.map_err(|e| e.to_string())?.path();
                    if path.extension().is_some_and(|s| s == "java") {
                        cmd.arg(path);
                    }
                }
            }
            "kt" => {
                let tool = home.join("kotlin/build/resolver");
                cmd = Command::new("java");
                cmd.arg("-cp")
                    .arg(
                        env::join_paths([tool.join("classes"), tool.join("*")])
                            .map_err(|e| e.to_string())?,
                    )
                    .arg("SymbolsKt")
                    .arg(dir)
                    .arg(classpath(dir, "main")?)
                    .arg(jvm()?)
                    .arg(method);
            }
            _ => return Err("unsupported language".into()),
        }
        let files = p
            .files
            .iter()
            .enumerate()
            .map(|(i, f)| {
                f.canonicalize()
                    .map(|path| (path, i))
                    .map_err(|e| e.to_string())
            })
            .collect::<Result<std::collections::BTreeMap<_, _>, _>>()?;
        let mut found = vec![];
        for row in output(&mut cmd)?.lines() {
            let fields: Vec<_> = row.split('\t').collect();
            if let ["edge", src, a, name, dest, b] = fields.as_slice() {
                let index = |path: &str| {
                    Path::new(path)
                        .canonicalize()
                        .ok()
                        .and_then(|f| files.get(&f).copied())
                };
                if let (Some(i), Some(j)) = (index(src), index(dest)) {
                    graph.0.insert((
                        (i, a.parse::<usize>().map_err(|e| e.to_string())?),
                        (*name).into(),
                        (j, b.parse::<usize>().map_err(|e| e.to_string())?),
                    ));
                }
                continue;
            }
            let [name, path, line] = fields.as_slice() else {
                return Err(format!("invalid resolver output: {row}"));
            };
            if *name == ty {
                found.push((
                    Path::new(path).canonicalize().map_err(|e| e.to_string())?,
                    line.parse::<usize>().map_err(|e| e.to_string())?,
                ));
            }
        }
        found
    };
    let [(path, line)] = matches.as_slice() else {
        return Err(format!(
            "expected one compiler declaration for {ty}.{method}, found {}",
            matches.len()
        ));
    };
    for (i, path) in p.files.iter().enumerate() {
        if fs::read_to_string(path).map_err(|e| e.to_string())? != p.text(i) {
            return Err(format!("{} changed during resolution", path.display()));
        }
    }
    let mut target = symbols::locate(
        p,
        ty,
        key,
        Some(&Declaration {
            path: path.clone(),
            line: *line,
            contract: contract.into(),
        }),
    )?;
    target.graph = Some(graph.into());
    Ok(target)
}

pub(super) fn run(rest: &[String], edit: bool) -> ExitCode {
    let Some(args) = parse_args(
        rest,
        if edit { &["--write", "--check"] } else { &[] },
        &["--impl", "--action", "--model"],
    ) else {
        return usage();
    };
    let ([path], Some(ty), Some(key)) = (
        args.files.as_slice(),
        args.value("--impl"),
        args.value("--action"),
    ) else {
        return usage();
    };
    if args.flag("--write") && args.flag("--check") {
        return usage();
    }
    let err = ExitCode::from(2);
    let Ok(p) = project(path, args.value("--model")) else {
        return err;
    };
    let target = match resolve(&p, ty, key) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("resolution failed: {e}");
            return err;
        }
    };
    let file = p.files[target.file].to_string_lossy();
    let info = format!(
        "{file}:{}: {ty}.{} implements {key}",
        target.line,
        p.method(key).unwrap()
    );
    if !edit {
        println!("{info}");
        let mut pending = vec![target.location()];
        let mut visited = std::collections::BTreeSet::new();
        while let Some(at) = pending.pop() {
            if !visited.insert(at) {
                continue;
            }
            for (from, name, to) in &target.graph.as_ref().unwrap().0 {
                if *from == at {
                    println!(
                        "  {}:{} -> {name} {}:{}",
                        p.files[from.0].display(),
                        from.1,
                        p.files[to.0].display(),
                        to.1
                    );
                    pending.push(*to);
                }
            }
        }
        return ExitCode::SUCCESS;
    }
    eprintln!("{info}");
    let Ok((_, m)) = compile_source(path, p.model.clone()) else {
        return err;
    };
    let input = p.text(target.file);
    let body = &input[target.range.clone()];
    if let Err(e) = symbols::validate_markers(&p, &target, key) {
        eprintln!("{file}: {e}");
        return err;
    }
    let generated = match instrument::generate(&m, p.language(), body) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{file}: {e}");
            return err;
        }
    };
    let mut result = input.to_owned();
    result.replace_range(target.range, &generated);
    if args.flag("--check") {
        if result != input {
            eprintln!("stale instrumentation in {file}");
            return ExitCode::FAILURE;
        }
    } else if args.flag("--write") {
        if result != input {
            if let Err(e) = replace_source(&file, input, &result) {
                eprintln!("{file}: {e}");
                return err;
            }
        }
    } else {
        print!("{result}")
    }
    ExitCode::SUCCESS
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mir_dispatch_requires_the_impl_owner_file_and_line() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../lucid-trace/tests/bank.rs");
        let p = lucid_checker::conform::project::load(&path, Some("Bank")).unwrap();
        let traits = symbols::rust_trait_methods(&p).unwrap();
        let (_, owner, start, at) = traits.iter().find(|t| t.1.is_some()).unwrap();
        let ty = owner.as_deref().unwrap();
        let file = &p.files[at.0];
        let edge = |file: &Path, line: usize, owner: &str| {
            let mir = format!(
                "fn <impl at {}:{line}:1: {line}:2>::post(_1: &{owner}, _2: i64) -> () {{",
                file.canonicalize().unwrap().display()
            );
            let mut graph = CallGraph::default();
            rust_graph(&p, "Teller.transfer", "Bank", "Locked", &mir, &mut graph).unwrap();
            graph
                .0
                .iter()
                .any(|(_, name, to)| name == "dispatch" && to == at)
        };
        assert!(edge(file, *start, ty));
        assert!(!edge(file, *start + 1, ty));
        assert!(!edge(&path, *start, ty));
        assert!(!edge(file, *start, "Unknown"));
    }
}
