//! End-to-end compiler protocols on small projects without external dependencies.
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

struct Fixture(PathBuf);
impl Fixture {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("lucid-{name}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    fn write(&self, file: &str, src: &str) -> PathBuf {
        let path = self.0.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, src).unwrap();
        path
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap()
    }
}
fn cli(cmd: &str, path: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_lucid"));
    c.arg(cmd)
        .arg(path)
        .args(["--model", "Gate", "--impl", "Door", "--action", "User.open"]);
    c
}
fn run(c: &mut Command, code: i32) -> String {
    let out = c.output().unwrap();
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.status.code(), Some(code), "{c:?} {log}");
    log
}
const CONTRACT: &str = r#"// @lucid.model Other
// @lucid.include missing.rs
// @lucid.model Gate Gate
// @lucid.var count: 0..1 = 0
// @lucid.actor User count 2
// @lucid.action User.open open
// @lucid.enabled count == 0
// @lucid.ensures count == 1
"#;

#[test]
fn rustc_resolves_calls_and_dispatch_in_a_selected_section() {
    let dir = Fixture::new("rustc-gate");
    dir.write(
        "Cargo.toml",
        "[package]\nname='gate'\nversion='0.1.0'\nedition='2021'\n[workspace]\n",
    );
    let file = dir.write(
        "tests/gate.rs",
        &format!(
            "{CONTRACT}{}",
            r#"
trait Gate { fn open(&self, id:u32)->bool; }
struct Door;
trait Writer { fn post(&self, n:i64)->i64; }
fn next(n:i64)->i64 {n+1}
impl Writer for Door {
    fn post(&self,n:i64)->i64 { next(n) }
}
impl Gate for Door {
    fn open(&self, id:u32)->bool {
        let w:&dyn Writer=self;
        let count=w.post(0);
        // @lucid.commit User.open log id
        count==1
    }
}
"#
        ),
    );
    let command = |name| {
        let mut c = cli(name, &file);
        c.env("CARGO_TARGET_DIR", dir.0.join("target"))
            .env("CARGO_NET_OFFLINE", "true")
            .env_remove("LUCID_RUST_TEST")
            .env_remove("CARGO_ENCODED_RUSTFLAGS")
            .env_remove("RUSTFLAGS");
        c
    };
    let failure = run(command("resolve").env("LUCID_RUST_TEST", "absent"), 2);
    assert!(
        failure.contains("resolution failed") && !failure.contains("could not remove"),
        "{failure}"
    );
    let result = run(&mut command("resolve"), 0);
    for expected in [
        "Door.open implements User.open",
        "-> post",
        "-> dispatch",
        "-> next",
    ] {
        assert!(result.contains(expected), "{result}");
    }
    for (edge, needle) in [
        ("next", "fn next"),
        ("post", "trait Writer"),
        ("dispatch", "fn post(&self,n"),
    ] {
        let text = fs::read_to_string(&file).unwrap();
        let line = text.lines().position(|s| s.contains(needle)).unwrap() + 1;
        assert!(
            result.contains(&format!("-> {edge} {}:{line}", file.display())),
            "{result}"
        );
    }
    let preview = run(&mut command("instrument"), 0);
    assert!(preview.contains("lucid:generated"));
    assert!(run(command("instrument").arg("--check"), 1).contains("stale instrumentation"));
    let original = fs::metadata(&file).unwrap().permissions();
    let mut readonly = original.clone();
    readonly.set_readonly(true);
    fs::set_permissions(&file, readonly).unwrap();
    let denied = run(command("instrument").arg("--write"), 2);
    fs::set_permissions(&file, original).unwrap();
    assert!(denied.contains("writable regular file"), "{denied}");
    run(command("instrument").arg("--write"), 0);
    assert!(fs::read_to_string(&file)
        .unwrap()
        .contains("lucid:generated"));
}

#[test]
fn javac_declared_method_and_helper_edge() {
    // Limit both JVMs to fit the mutation runner's address space.
    const OPTIONS: &str =
        "-Xmx256m -XX:CompressedClassSpaceSize=64m -XX:ActiveProcessorCount=2 -XX:+UseSerialGC";
    let probe = Command::new("javac")
        .env("JAVA_TOOL_OPTIONS", OPTIONS)
        .arg("-version")
        .output();
    if matches!(&probe, Err(e) if e.kind() == std::io::ErrorKind::NotFound) {
        return;
    }
    let probe = probe.unwrap();
    assert!(probe.status.success(), "{probe:?}");
    let dir = Fixture::new("javac-gate");
    dir.write("build/lucid/test.classpath", dir.0.to_str().unwrap());
    let file = dir.write(
        "Door.java",
        &format!(
            "package demo;\n{CONTRACT}// @lucid.package demo\n{}",
            r#"
interface Gate { boolean open(int id); }
final class Door implements Gate {
    static int next(int n) { return n+1; }
    public boolean open(int id) {
        int count=next(0);
        // @lucid.commit User.open log id
        return count==1;
    }
}
"#
        ),
    );
    let mut c = cli("resolve", &file);
    c.env_remove("LUCID_JVM_CLASSPATH")
        .env_remove("LUCID_SYMBOLS_HOME")
        .env("JAVA_TOOL_OPTIONS", OPTIONS);
    let result = run(&mut c, 0);
    assert!(
        result.contains("Door.open implements User.open") && result.contains("-> next"),
        "{result}"
    );
}

#[test]
fn invalid_compiler_requests_fail_closed() {
    let dir = Fixture::new("invalid-gate");
    for ext in ["kt", "java", "ts", "go", "rs"] {
        let file = dir.write(
            &format!("Gate.{ext}"),
            &format!("{CONTRACT}// @lucid.package demo\n"),
        );
        let mut c = cli("resolve", &file);
        c.env_remove("LUCID_JVM_CLASSPATH")
            .env("LUCID_SYMBOLS_HOME", &dir.0);
        let error = run(&mut c, 2);
        assert!(error.contains("resolution failed"));
        assert!(run(c.args(["--model", "Other"]), 2).contains("usage"));
    }
    let file = dir.0.join("Gate.rs");
    assert!(run(cli("prove", &file).arg("--compiler"), 2).contains("resolution failed"));
    for args in [
        ["--timeout-ms", "0"],
        ["--timeout-ms", "x"],
        ["--solver", "missing"],
    ] {
        assert!(run(cli("prove", &file).args(args), 2).contains("usage"));
    }
    assert!(run(cli("instrument", &file).args(["--check", "--write"]), 2).contains("usage"));
}

#[cfg(unix)]
#[test]
fn inconclusive_solver_responses_never_prove_a_transfer() {
    use std::os::unix::fs::PermissionsExt;
    let dir = Fixture::new("solver-result");
    // Exercise the subprocess protocol without relying on solver timing.
    let shim = dir.write(
        "z3",
        r#"#!/bin/sh
[ "$1" = "-in" ] && [ "$2" = "-smt2" ] || exit 1
while read -r line; do
  if [ "$line" = "(check-sat)" ]; then
    echo "$ANSWER"
    if [ "$ANSWER" = unknown ]; then
      read -r query
      [ "$query" = "(get-info :reason-unknown)" ] || exit 1
      echo "$REASON"
    fi
    if [ "$ANSWER" = sat ]; then
      read -r query
      case "$query" in "(get-value ("?*"))") echo "((actor 2))" ;; *) exit 1 ;; esac
    fi
    if [ "$ANSWER" = unsat ]; then
      [ -z "$REASON" ] || echo "$REASON"
    fi
    exit "${STATUS:-0}"
  fi
done
exit 1
"#,
    );
    fs::set_permissions(&shim, fs::Permissions::from_mode(0o755)).unwrap();
    let bank = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libs/go/examples/bank/bank.go");
    let cmd = || {
        let mut c = Command::new(env!("CARGO_BIN_EXE_lucid"));
        c.arg("prove")
            .arg(&bank)
            .args(["--impl", "Locked", "--action", "Teller.transfer"])
            .env("PATH", &dir.0);
        c
    };
    let out = dir.0.join("queries");
    let log = run(
        cmd()
            .env("ANSWER", "unknown")
            .env("REASON", "timeout")
            .arg("--smt-out")
            .arg(&out),
        2,
    );
    assert!(log.contains("TIMEOUT"), "{log}");
    assert!(log.contains("open-guard | if"), "{log}");
    assert!(!log.contains("open-guard | // @lucid"), "{log}");
    let first = fs::read_dir(&out).unwrap().next().unwrap().unwrap().path();
    let original = fs::read_to_string(&first).unwrap();
    assert!(original.contains("(check-sat)"));
    assert!(run(cmd().arg("--smt-out").arg(&out), 2).contains("ERROR exporting"));
    assert_eq!(fs::read_to_string(first).unwrap(), original);
    for (answer, expect) in [("unknown", "UNKNOWN"), ("invalid", "ERROR z3")] {
        let log = run(cmd().env("ANSWER", answer).env("REASON", "incomplete"), 2);
        assert!(log.contains(expect) && !log.contains("PROVED"), "{log}");
    }
    let sat = run(cmd().env("ANSWER", "sat"), 1);
    assert!(
        sat.contains("COUNTEREXAMPLE") && sat.contains("((actor 2))"),
        "{sat}"
    );
    assert!(run(cmd().env("ANSWER", "unsat").env_remove("REASON"), 0).contains("PROVED"));
    for (key, val) in [("REASON", "unexpected diagnostics"), ("STATUS", "1")] {
        assert!(run(cmd().env("ANSWER", "unsat").env(key, val), 2).contains("ERROR z3"));
    }
    fs::remove_file(shim).unwrap();
    assert!(run(&mut cmd(), 2).contains("ERROR z3"));
}

#[test]
fn reject_ambiguous_ownership_and_malformed_includes() {
    use lucid_checker::conform::project::load;
    let dir = Fixture::new("bad-sections");
    let bad = |text: &str, expected: &str| {
        let file = dir.write("bad.ts", text);
        let error = load(&file, None).err().unwrap();
        assert!(error.contains(expected), "{error}");
    };
    bad(
        "// @lucid.model A\n// @lucid.enabled true",
        "declare an action in the same file first",
    );
    bad("// @lucid.model Bad-Name", "invalid project header");
    bad("// @lucid.var x: bool = false", "missing @lucid.model");
    bad(
        "// @lucid.model A\n// @lucid.default\n// @lucid.default",
        "invalid include or default",
    );
    bad(
        "// @lucid.model A\n// @lucid.default\n// @lucid.model A",
        "one model root",
    );
    bad("// @lucid.model A\n// @lucid.part A", "duplicate section");
    bad("// @lucid.model A\n// @lucid.part B", "orphan part");
    dir.write("part.ts", "// @lucid.part A\n// @lucid.include x.ts");
    bad(
        "// @lucid.model A\n// @lucid.include part.ts",
        "only model roots",
    );
    bad(
        "// @lucid.model A\n// @lucid.include part.ts\n// @lucid.include part.ts",
        "unique @lucid.part",
    );
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(dir.0.join("part.ts"), dir.0.join("link.ts")).unwrap();
        bad("// @lucid.model A\n// @lucid.include link.ts", "symlink");
    }
}

#[test]
fn generated_artifacts_cannot_replace_project_inputs() {
    let dir = Fixture::new("binding-outputs");
    let bank = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libs/go/examples/bank");
    for entry in fs::read_dir(bank).unwrap() {
        let src = entry.unwrap().path();
        if src.extension().is_some_and(|ext| ext == "go") {
            fs::copy(&src, dir.0.join(src.file_name().unwrap())).unwrap();
        }
    }
    let root = dir.0.join("bank.go");
    let run_out = |cmd: &str, path: &Path, code| {
        run(
            Command::new(env!("CARGO_BIN_EXE_lucid"))
                .arg(cmd)
                .arg(&root)
                .arg("-o")
                .arg(path),
            code,
        )
    };
    let part = dir.0.join("state.go");
    let original = fs::read_to_string(&part).unwrap();
    assert!(run_out("bind", &part, 2).contains("must differ"));
    assert_eq!(fs::read_to_string(&part).unwrap(), original);

    let mut bind = Command::new(env!("CARGO_BIN_EXE_lucid"));
    bind.arg("bind").arg(&root);
    let direct = run(&mut bind, 0);
    assert_eq!(run(bind.arg(dir.0.join("./bank.go")), 0), direct);
    let distinct = dir.write("separate.go", "package bank\n");
    let message = run(
        Command::new(env!("CARGO_BIN_EXE_lucid"))
            .arg("bind")
            .arg(&root)
            .arg(distinct),
        2,
    );
    assert!(message.contains("required directives"), "{message}");
    let existing = dir.write("output.go", "placeholder");
    run_out("bind", &existing, 0);
    assert!(fs::read_to_string(&existing)
        .unwrap()
        .contains("package bank"));
    let model = dir.write("output.lucid", "placeholder");
    run_out("extract", &model, 0);
    assert!(fs::read_to_string(&model).unwrap().contains("Bank"));
    run_out("extract", &existing, 2);
    #[cfg(unix)]
    {
        let link = dir.0.join("alias.lucid");
        std::os::unix::fs::symlink(&root, &link).unwrap();
        run_out("extract", &link, 2);
    }
}
#[cfg(unix)]
#[test]
fn compiler_adapters_forward_selected_contract_and_classpath() {
    use std::os::unix::fs::PermissionsExt;
    let dir = Fixture::new("compiler-protocol");
    dir.write("build/lucid/main.classpath", " /deps/main.jar\n");
    for (ext, tool, expected) in [
        (
            "kt",
            "java",
            r#"[ "$3 $5 $6 $7" = "SymbolsKt /deps/main.jar demo.Gate open" ]"#,
        ),
        ("go", "go/symbols", r#"[ "$2 $3" = "Gate open" ]"#),
        ("ts", "node", r#"[ "$3 $4" = "Gate open" ]"#),
    ] {
        let shim = dir.write(
            tool,
            &format!("#!/bin/sh\n{expected} || exit 1\necho malformed-{ext}\n"),
        );
        fs::set_permissions(shim, fs::Permissions::from_mode(0o755)).unwrap();
        let file = dir.write(
            &format!("Gate.{ext}"),
            &format!("{CONTRACT}// @lucid.package demo\n"),
        );
        let log = run(
            cli("resolve", &file)
                .env("PATH", &dir.0)
                .env_remove("LUCID_JVM_CLASSPATH")
                .env("LUCID_SYMBOLS_HOME", &dir.0),
            2,
        );
        assert!(
            log.contains(&format!("invalid resolver output: malformed-{ext}")),
            "{log}"
        );
    }
}
#[test]
fn catalog_ignores_binary_assets_and_orders_the_header_first() {
    use lucid_checker::conform::project::load;
    let dir = Fixture::new("project-header");
    fs::write(dir.0.join("asset.bin"), [255, 254]).unwrap();
    dir.write(
        "gate.ts",
        &CONTRACT.replace("// @lucid.model Other\n// @lucid.include missing.rs\n", ""),
    );
    let p = load(&dir.0, None).unwrap();
    assert_eq!(p.bindings.lines().next(), Some("// @lucid.model Gate Gate"));
}
#[test]
fn markers_belong_to_the_outer_implementation() {
    use lucid_checker::conform::{
        project,
        proof::project_sites,
        symbols::{locate, validate_markers, Declaration},
    };
    let dir = Fixture::new("marker-ownership");
    let key = "User.open";
    let header = CONTRACT.replace("// @lucid.model Other\n// @lucid.include missing.rs\n", "");
    let marker = "// @lucid.commit User.open log id";
    // Go uses the same syntax node kind for block and line comments.
    let file=dir.write("door.go",&format!("package gate\n{header}type Door struct{{}}\nfunc (d Door) open(id int) bool {{\n/*\n// @lucid.invariant \"fake\": false\n{marker}\n*/\nreturn true\n}}\n"));
    let go = project::load(&file, None).unwrap();
    let target = locate(&go, "Door", key, None).unwrap();
    assert!(
        validate_markers(&go, &target, key).is_err_and(|e| e.contains("outside a line comment"))
    );
    assert!(!project_sites(&go, key)
        .iter()
        .any(|s| s.role == "invariant"));
    for (prefix, suffix, expected) in [
        ("synchronized(this) {", "}", None),
        ("run {", "}", Some("nested callable")),
        ("/*", "*/", Some("outside a line comment")),
    ] {
        let src=format!("{header}/*\n// @lucid.invariant \"fake\": false\n*/\nclass Door {{\n fun open(\n id:Int\n ):Boolean {{\n {prefix}\n {marker}\n {suffix}\n return true\n }}\n}}\n");
        let file = dir.write("Door.kt", &src);
        let project = project::load(&file, None).unwrap();
        let decl = Declaration {
            contract: "Gate".into(),
            line: src.lines().position(|l| l.contains("):Boolean")).unwrap() + 1,
            path: file.canonicalize().unwrap(),
        };
        let target = locate(&project, "Door", key, Some(&decl)).unwrap();
        let result = validate_markers(&project, &target, key);
        if let Some(reason) = expected {
            assert!(result.is_err_and(|e| e.contains(reason)), "{reason}");
        } else {
            result.unwrap();
        }
        assert!(!project_sites(&project, key)
            .iter()
            .any(|s| s.role == "invariant"));
    }
}
