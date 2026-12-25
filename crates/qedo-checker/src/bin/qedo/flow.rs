//! `qedo prove --lower`: prove a method from compiler output.
//!
//! A translator prints the method as a language-neutral program. The one for
//! `.go` files is `$QEDO_LOWER_GO`, else `qedo-lower-go` on `PATH`, else
//! the one built into this command. Other extensions work the same way.
use super::{prove::solve, usage, Args, ExitCode};
use qedo_checker::conform::project::Project;
use qedo_flow::{program::Program, Meaning, Plan};
use std::{
    collections::BTreeMap,
    env, fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};

const GO: [(&str, &str); 3] = [
    (
        "main.go",
        include_str!("../../../../../tools/lower/go/main.go"),
    ),
    (
        "go.mod",
        include_str!("../../../../../tools/lower/go/go.mod"),
    ),
    (
        "go.sum",
        include_str!("../../../../../tools/lower/go/go.sum"),
    ),
];

const JVM: [(&str, &str); 1] = [(
    "Lower.java",
    include_str!("../../../../../tools/lower/jvm/Lower.java"),
)];

const TS: [(&str, &str); 1] = [(
    "lower.cjs",
    include_str!("../../../../../tools/lower/ts/lower.cjs"),
)];

fn output(cmd: &mut Command) -> Result<String, String> {
    let name = cmd.get_program().to_string_lossy().into_owned();
    let out = cmd.output().map_err(|e| format!("{name}: {e}"))?;
    if !out.status.success() {
        let errors = String::from_utf8_lossy(&out.stderr);
        return Err(format!("{name}: {}", errors.trim()));
    }
    String::from_utf8(out.stdout).map_err(|e| format!("{name}: {e}"))
}

/// Where helpers built on first use are kept.
fn cache() -> Result<PathBuf, String> {
    if let Some(dir) = env::var_os("QEDO_CACHE") {
        return Ok(dir.into());
    }
    let base = env::var_os("XDG_CACHE_HOME")
        .or_else(|| env::var_os("LOCALAPPDATA"))
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|h| Path::new(&h).join(".cache")))
        .ok_or("set QEDO_CACHE to a writable directory")?;
    Ok(base.join("qedo"))
}

/// Write the files of a built-in helper to a directory named after their content
/// and what else decides the result.
fn unpack(name: &str, files: &[(&str, &str)], with: &str) -> Result<PathBuf, String> {
    let mut hash = DefaultHasher::new();
    (files, with).hash(&mut hash);
    let dir = cache()?.join(format!("{name}-{:016x}", hash.finish()));
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for (file, text) in files {
        let path = dir.join(file);
        if fs::read_to_string(&path).is_ok_and(|old| old == *text) {
            continue;
        }
        // Another process may read the file at the same moment.
        let part = dir.join(format!("{file}-{}", std::process::id()));
        fs::write(&part, text)
            .and_then(|()| fs::rename(&part, &path))
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(dir)
}

/// Build a helper in its own directory unless that was done before. `build`
/// gets that directory, where it runs, and the place for the result, which
/// appears there only once complete. It is built anew when `with` changes.
fn install(
    language: &str,
    files: &[(&str, &str)],
    with: &str,
    build: impl Fn(&Path, &Path) -> Command,
) -> Result<PathBuf, String> {
    let dir = unpack(&language.to_lowercase(), files, with)?;
    let tool = dir.join("lower").with_extension(env::consts::EXE_EXTENSION);
    if !tool.exists() {
        eprintln!("building the {language} translator (first use)");
        let part = dir.join(format!("lower-{}", std::process::id()));
        output(build(&dir, &part).current_dir(&dir))?;
        if let Err(e) = fs::rename(&part, &tool) {
            // Another process may have finished first.
            let _ = fs::remove_dir_all(&part);
            if !tool.exists() {
                return Err(e.to_string());
            }
        }
    }
    Ok(tool)
}

/// The version of Go for the code in `dir`, whose go.mod can ask for another one
/// than that on the `PATH`.
fn go_version(dir: &Path) -> Result<String, String> {
    let mut c = Command::new("go");
    let version = output(c.args(["env", "GOVERSION"]).current_dir(dir))?;
    Ok(version.trim().to_owned())
}

/// The `GOTOOLCHAIN` that builds for code of a released version such as
/// `go1.27.5`, if that is newer than the `usual` one: a program built with an
/// older Go cannot read the standard library of a newer one.
fn toolchain(version: &str, usual: &str) -> Option<String> {
    let version = version.split_whitespace().next()?;
    let known = |c: char| c.is_ascii_alphanumeric() || c == '.';
    let newer = minor(version)? > minor(usual)?;
    (newer && version.chars().all(known)).then(|| format!("{version}+auto"))
}

/// The 27 of `go1.27.5` and of `go1.27rc1`.
fn minor(version: &str) -> Option<u32> {
    let rest = version.strip_prefix("go1.")?;
    let end = rest.find(|c: char| !c.is_ascii_digit());
    rest[..end.unwrap_or(rest.len())].parse().ok()
}

/// The translator for the file `source`.
fn builtin(ext: &str, source: &Path) -> Result<Command, String> {
    match ext {
        // It reads the standard library, so it must not be older than that.
        "go" => {
            let version = go_version(source.parent().unwrap_or(Path::new(".")))?;
            install("Go", &GO, &version, |dir, to| {
                let mut c = Command::new("go");
                c.args(["build", "-mod=readonly", "-o"]).arg(to).arg(".");
                // Settings for the user's code must not decide how this is built.
                c.env("GOWORK", "off")
                    .env_remove("GOOS")
                    .env_remove("GOARCH");
                // Where the go.mod of the code does not count, `go` may be older.
                let usual = go_version(dir).unwrap_or_default();
                if let Some(chosen) = toolchain(&version, &usual) {
                    c.env("GOTOOLCHAIN", chosen);
                }
                c
            })
            .map(Command::new)
        }
        "java" | "kt" => {
            // The classes also run on an older Java than the one that compiles them.
            let release = ["--release", "17"];
            let classes = install("JVM", &JVM, &release.concat(), |_, to| {
                let mut c = Command::new("javac");
                c.args(release).arg("-d").arg(to).arg("Lower.java");
                c
            })?;
            let mut c = Command::new("java");
            c.arg("-cp").arg(classes).arg("Lower");
            Ok(c)
        }
        "ts" => {
            let mut c = Command::new("node");
            c.arg(unpack("ts", &TS, "")?.join("lower.cjs"));
            Ok(c)
        }
        _ => Err(format!(
            "no translator for .{ext} files: put qedo-lower-{ext} on PATH"
        )),
    }
}

/// The program for an extension. The translator for Rust is part of this one.
fn translator(ext: &str, source: &Path) -> Result<Option<Command>, String> {
    if let Some(tool) = env::var_os(format!("QEDO_LOWER_{}", ext.to_uppercase())) {
        return Ok(Some(Command::new(tool)));
    }
    let name = Path::new(&format!("qedo-lower-{ext}")).with_extension(env::consts::EXE_EXTENSION);
    let found = env::var_os("PATH")
        .iter()
        .flat_map(env::split_paths)
        .map(|dir| dir.join(&name))
        .find(|path| path.is_file());
    match found {
        Some(path) => Ok(Some(Command::new(path))),
        None if ext == "rs" => Ok(None),
        None => builtin(ext, source).map(Some),
    }
}

fn plan(args: &Args, project: &Project, ty: &str, key: &str) -> Result<Plan, String> {
    let json = match args.value("--flow") {
        Some(path) => fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?,
        None => {
            let method = project.method(key)?;
            let source = project.path.canonicalize().map_err(|e| e.to_string())?;
            match translator(project.language(), &source)? {
                Some(mut tool) => output(tool.arg(source).arg(ty).arg(method))?,
                None => qedo_lower_rust::lower(&source, ty, method)?,
            }
        }
    };
    let program = Program::parse(&json)?;
    let mut fields = project.aliases().clone();
    if fields.is_empty() {
        let names = project
            .bindings
            .lines()
            .find_map(|line| line.strip_prefix("// @qedo.state "))
            .unwrap_or("");
        fields = names
            .split_whitespace()
            .map(|n| (n.to_owned(), n.to_owned()))
            .collect::<BTreeMap<_, _>>();
    }
    qedo_flow::plan(&project.model, key, &fields, &program)
}

/// The type to prove: the one given, or the one the model is bound to.
fn implementation<'a>(args: &'a Args, project: &'a Project) -> Option<&'a str> {
    args.value("--impl").or_else(|| {
        project
            .bindings
            .lines()
            .find_map(|line| line.strip_prefix("// @qedo.model "))
            .and_then(|line| line.split_whitespace().nth(1))
    })
}

pub(super) fn run(args: &Args) -> ExitCode {
    let ([path], Some(key)) = (args.files.as_slice(), args.value("--action")) else {
        return usage();
    };
    let solver = args.value("--solver").unwrap_or("z3");
    let ms = args.value("--timeout-ms").unwrap_or("5000").parse::<u32>();
    let clash = args.flag("--compiler")
        || args.value("--studio").is_some()
        || (args.flag("--lower") && args.value("--flow").is_some());
    let (Ok(ms @ 1..), "z3" | "cvc5", false) = (ms, solver, clash) else {
        return usage();
    };
    let err = ExitCode::from(2);
    let project = if path.ends_with(".qed") {
        if args.value("--model").is_some() {
            return usage();
        }
        super::attach::project(path, args).map(|(p, _)| p)
    } else if args.value("--attach").is_some() {
        return usage();
    } else {
        super::project(path, args.value("--model"))
    };
    let Ok(project) = project else {
        return err;
    };
    let Some(ty) = implementation(args, &project) else {
        return usage();
    };
    let plan = match plan(args, &project, ty, key) {
        Ok(plan) => plan,
        Err(e) => {
            eprintln!("UNSUPPORTED {ty} {key}: {e}");
            return err;
        }
    };
    if let Some(dir) = args.value("--smt-out") {
        if let Err(e) = export(Path::new(dir), &plan) {
            eprintln!("ERROR exporting to {dir}: {e}");
            return err;
        }
    }
    println!("{ty} {key} from compiler output, using {solver}");
    for query in &plan.queries {
        let (answer, details) = match solve(solver, ms, &query.smt, &query.symbols) {
            Ok(x) => x,
            Err(e) => {
                eprintln!("ERROR {solver}: {e}");
                return err;
            }
        };
        let place = match &query.site {
            Some((file, line)) => format!("\n  at {file}:{line}"),
            None => String::new(),
        };
        let label = &query.label;
        match (answer.as_str(), &query.meaning) {
            ("unsat", Meaning::Violation | Meaning::Unsupported(_)) => {}
            ("sat", Meaning::Witness) => {}
            ("unsat", Meaning::Witness) => {
                eprintln!("UNSUPPORTED {ty} {key}: the model never allows this action");
                return err;
            }
            ("sat", Meaning::Unsupported(why)) => {
                eprintln!("UNSUPPORTED {ty} {key}: {why}{place}");
                return err;
            }
            ("sat", Meaning::Violation) if query.inexact => {
                eprintln!("UNKNOWN {label}: depends on a value the proof does not track{place}");
                return err;
            }
            ("sat", Meaning::Violation) => {
                println!("COUNTEREXAMPLE {label} {details}{place}");
                return ExitCode::FAILURE;
            }
            ("unknown", _) => {
                eprintln!("UNKNOWN {label} {details}{place}");
                return err;
            }
            _ => {
                eprintln!("ERROR {solver}: {answer} {details}");
                return err;
            }
        }
    }
    println!("PROVED {ty} {key} ({} checks)", plan.queries.len());
    match &plan.atomic {
        Some(why) => {
            println!("  calls of this method cannot interleave: {why}");
            println!("  other code that writes these fields is not checked");
        }
        None => println!("  one call at a time: concurrent calls may interleave"),
    }
    for assumption in &plan.assumptions {
        println!("  assumes {assumption}");
    }
    ExitCode::SUCCESS
}

fn export(dir: &Path, plan: &Plan) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    for query in &plan.queries {
        fs::File::create_new(dir.join(format!("{}.smt2", query.label)))?
            .write_all(query.smt.as_bytes())?;
    }
    Ok(())
}
