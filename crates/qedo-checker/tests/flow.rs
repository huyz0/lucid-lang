//! `qedo prove --lower` and `--flow`: finding a translator, running it and
//! reporting the proof. The translators themselves are tested by
//! `tools/lower/check.py`.
#![cfg(unix)]
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};

const MODEL: &str = r#"@location("acc.go")
@bind("Acc")
model "Acc"
@field("n")
var n: 0..100 = 30
@bind("Take")
action take:
    when n >= 10
    n -= 10
check:
    deadlock off
"#;
const GO: &str = "package acc\n\ntype Acc struct{ n int32 }\n\nfunc (a *Acc) Take() bool { return true }\nfunc (a *Acc) Other() bool { return true }\nfunc Take() {}\n";

/// A method that refuses below 10 and subtracts `by`.
fn flow(by: &str, last: &str) -> String {
    format!(
        r#"{{"qedo_flow": 1, "entry": "Take", "functions": {{"Take": {{
  "name": "Take", "file": "acc.go", "line": 5, "result": "bool",
  "params": [{{"name": "a", "type": "ref"}}],
  "blocks": [
    [{{"op": "lock", "of": "a"}},
     {{"op": "get", "to": "n", "of": "a", "field": "n", "type": "i32"}},
     {{"op": "lt", "to": "low", "args": ["n", {{"int": 10}}]}},
     {{"op": "branch", "if": "low", "then": 1, "else": 2}}],
    [{{"op": "return", "value": false}}],
    [{{"op": "assume", "why": "logging changes nothing"}},
     {{"op": "sub", "to": "m", "type": "i32", "args": ["n", {by}]}},
     {{"op": "put", "of": "a", "field": "n", "type": "i32", "value": "m", "line": 9}},
     {last}]
  ]}}}}}}"#
    )
}
fn right() -> String {
    flow(r#"{"int": 10}"#, r#"{"op": "return", "value": true}"#)
}

/// `PATH` after these directories. The mutation job keeps the solver off
/// `PATH` for the slower proof tests, and names its directory instead.
fn path(first: &[PathBuf]) -> std::ffi::OsString {
    let mut dirs = first.to_vec();
    dirs.extend(std::env::var_os("QEDO_TEST_SOLVER").map(PathBuf::from));
    dirs.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap()));
    std::env::join_paths(dirs).unwrap()
}

struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("qedo-flow-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let dir = Dir(dir.canonicalize().unwrap());
        dir.write("acc.qed", MODEL);
        dir.write("acc.go", GO);
        dir.write("right.json", &right());
        dir
    }
    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.path(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }
    fn script(&self, name: &str, text: &str) -> PathBuf {
        let path = self.write(name, &format!("#!/bin/sh\n{text}\n"));
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }
    /// `qedo prove acc.qed --action take`
    fn prove(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_qedo"));
        c.current_dir(&self.0)
            .args(["prove", "acc.qed", "--action", "take"])
            .args(args)
            .env("QEDO_CACHE", self.path("cache"))
            .env("PATH", path(&[]));
        c
    }
    /// `PATH` with this directory's `bin` first.
    fn search(&self) -> std::ffi::OsString {
        path(&[self.path("bin")])
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(cmd: &mut Command, code: i32) -> String {
    let out = cmd.output().unwrap();
    let text = String::from_utf8([out.stdout, out.stderr].concat()).unwrap();
    assert_eq!(out.status.code(), Some(code), "{text}");
    text
}

const PROVED: &str = "PROVED Acc take (8 checks)
  calls of this method cannot interleave: every access holds the lock of the receiver
  other code that writes these fields is not checked
  assumes logging changes nothing
";

#[test]
fn a_proof_reports_what_it_covers_and_a_counterexample_its_line() {
    let dir = Dir::new("report");
    let text = run(&mut dir.prove(&["--flow", "right.json"]), 0);
    assert_eq!(
        text,
        format!("Acc take from compiler output, using z3\n{PROVED}")
    );

    let ret = r#"{"op": "return", "value": true}"#;
    dir.write("wrong.json", &flow(r#"{"int": 9}"#, ret));
    let text = run(&mut dir.prove(&["--flow", "wrong.json"]), 1);
    assert!(text.contains("COUNTEREXAMPLE update-2 "), "{text}");
    assert!(text.contains("(actual_n "), "{text}");
    assert!(text.ends_with("\n  at acc.go:9\n"), "{text}");
    assert!(!text.contains("PROVED"), "{text}");

    let open = right().replace(r#"{"op": "lock", "of": "a"},"#, "");
    dir.write("open.json", &open);
    let text = run(&mut dir.prove(&["--flow", "open.json"]), 0);
    assert!(
        text.contains("\n  one call at a time: concurrent calls may interleave\n"),
        "{text}"
    );

    dir.write(
        "odd.json",
        &flow(
            r#"{"int": 10}"#,
            r#"{"op": "unsupported", "why": "uses a channel"}"#,
        ),
    );
    let text = run(&mut dir.prove(&["--flow", "odd.json"]), 2);
    assert!(
        text.ends_with("UNSUPPORTED Acc take: uses a channel\n  at acc.go:5\n"),
        "{text}"
    );

    let unknown = right().replace(r#"["n", {"int": 10}]}, "#, "").replace(
        r#"{"op": "assume", "why": "logging changes nothing"}"#,
        r#"{"op": "unknown", "to": "n", "type": "i32"}"#,
    );
    dir.write("unknown.json", &unknown);
    let text = run(&mut dir.prove(&["--flow", "unknown.json"]), 2);
    assert!(
        text.ends_with(
            "UNKNOWN update-2: depends on a value the proof does not track\n  at acc.go:9\n"
        ),
        "{text}"
    );

    let text = run(&mut dir.prove(&["--flow", "absent.json"]), 2);
    assert!(
        text.contains("UNSUPPORTED Acc take: absent.json: "),
        "{text}"
    );
    dir.write("bad.json", "{}");
    let text = run(&mut dir.prove(&["--flow", "bad.json"]), 2);
    assert!(text.contains("expected \"qedo_flow\": 1"), "{text}");

    let never = MODEL.replace("when n >= 10", "when n > 100");
    dir.write("acc.qed", &never);
    let text = run(&mut dir.prove(&["--flow", "right.json"]), 2);
    assert!(
        text.ends_with("UNSUPPORTED Acc take: the model never allows this action\n"),
        "{text}"
    );
}

#[test]
fn queries_can_be_exported_once() {
    let dir = Dir::new("export");
    let args = ["--flow", "right.json", "--smt-out", "queries"];
    run(&mut dir.prove(&args), 0);
    let mut names: Vec<_> = fs::read_dir(dir.path("queries"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "enabled.smt2",
            "guard-1.smt2",
            "guard-2.smt2",
            "initial-domain.smt2",
            "invariant.smt2",
            "refusal-after-write-2.smt2",
            "update-1.smt2",
            "update-2.smt2",
        ]
    );
    let query = fs::read_to_string(dir.path("queries/enabled.smt2")).unwrap();
    assert!(query.ends_with("(check-sat)\n"));
    let text = run(&mut dir.prove(&args), 2);
    assert!(text.starts_with("ERROR exporting to queries: "), "{text}");
}

#[test]
fn inconclusive_solver_answers_prove_nothing() {
    let dir = Dir::new("solver");
    for solver in ["z3", "cvc5"] {
        dir.script(
            &format!("bin/{solver}"),
            r#"while read -r line; do
  [ "$line" = "(check-sat)" ] && echo "$ANSWER" && { [ "$ANSWER" != unknown ] || echo "(:reason-unknown \"slow\")"; }
done
true"#,
        );
    }
    let ask = |answer: &str, solver: &str| {
        let mut c = dir.prove(&["--flow", "right.json", "--solver", solver]);
        c.env("PATH", dir.search()).env("ANSWER", answer);
        run(&mut c, 2)
    };
    let text = ask("unknown", "z3");
    assert!(
        text.contains("UNKNOWN initial-domain (:reason-unknown \"slow\")"),
        "{text}"
    );
    assert!(ask("what", "cvc5").contains("ERROR cvc5: what"));
    // The query that must have a solution has none.
    assert!(ask("unsat", "z3").contains("the model never allows this action"));
    let mut c = dir.prove(&["--flow", "right.json"]);
    let text = run(c.env("PATH", dir.path("nothing")), 2);
    assert!(text.contains("ERROR z3: "), "{text}");
}

#[test]
fn a_translator_can_be_named_or_found_on_the_path() {
    let dir = Dir::new("path");
    let tool = "echo \"$@\" > args\ncat right.json";
    let named = dir.script("my-tool", tool);
    let text = run(dir.prove(&["--lower"]).env("QEDO_LOWER_GO", &named), 0);
    assert!(text.contains(PROVED), "{text}");
    let args = || fs::read_to_string(dir.path("args")).unwrap();
    let expected = format!("{} Acc Take\n", dir.path("acc.go").display());
    assert_eq!(args(), expected);

    // A named translator wins over one on the path.
    dir.script("bin/qedo-lower-go", "echo from the path >&2; exit 3");
    let on_path = || {
        let mut c = dir.prove(&["--lower"]);
        c.env("PATH", dir.search());
        c
    };
    run(on_path().env("QEDO_LOWER_GO", &named), 0);
    let text = run(&mut on_path(), 2);
    let tool = dir.path("bin/qedo-lower-go");
    assert!(
        text.ends_with(&format!(
            "UNSUPPORTED Acc take: {}: from the path\n",
            tool.display()
        )),
        "{text}"
    );

    let text = run(
        dir.prove(&["--lower"]).env("QEDO_LOWER_GO", "absent-tool"),
        2,
    );
    assert!(
        text.contains("UNSUPPORTED Acc take: absent-tool: "),
        "{text}"
    );
    dir.script("binary", "printf '\\377'");
    let text = run(
        dir.prove(&["--lower"])
            .env("QEDO_LOWER_GO", dir.path("binary")),
        2,
    );
    assert!(text.contains("invalid utf-8"), "{text}");
}

#[test]
fn the_built_in_go_translator_is_built_once_from_the_embedded_source() {
    let dir = Dir::new("builtin");
    // Stands for the Go on the `PATH` and that of the code, if it is another one:
    // `go env GOVERSION …` in the folder of the code and `go build … -o <tool> .`
    dir.script(
        "bin/go",
        r#"if [ "$*" = "env GOVERSION GOROOT GOHOSTOS GOHOSTARCH" ] && [ "$PWD" = "$CODE_DIR" ]; then
    printf '%s\n' "${CODE:-go1.30.1}" "$ROOT/${CODE_ROOT:-${CODE:-.}}" linux riscv64
    exit
fi
[ "$1 $2 $3 $5" = "build -mod=readonly -o ." ] && [ -s main.go ] && [ -s go.mod ] && [ -s go.sum ] || exit 9
[ "$GOWORK $GOOS $GOARCH $GO111MODULE $GOTOOLCHAIN" = "off linux riscv64 on auto" ] || exit 9
[ "$0" -ef "$GOROOT/bin/go" ] || exit 9
echo "$0" >> "$LOG"
printf '#!/bin/sh\ncat right.json\n' > "$4"
chmod +x "$4""#,
    );
    let log = dir.path("log");
    let prove = || {
        let mut c = dir.prove(&["--lower"]);
        c.env("PATH", dir.search())
            .env("LOG", &log)
            .env("ROOT", dir.path(""))
            .env("CODE_DIR", &dir.0)
            .envs([("GOOS", "plan9"), ("GOARCH", "arm"), ("GOWORK", "work")])
            .envs([
                ("GO111MODULE", "off"),
                ("GOTOOLCHAIN", "go1.9+auto"),
                ("GOROOT", "old"),
            ]);
        c
    };
    let builds = || fs::read_to_string(&log).unwrap().lines().count();
    let text = run(&mut prove(), 0);
    assert!(
        text.contains("building the Go translator (first use)"),
        "{text}"
    );
    assert!(text.contains(PROVED), "{text}");
    assert!(!run(&mut prove(), 0).contains("building"));
    assert_eq!(builds(), 1);
    // The folder of the code counts, not the way or the link to it.
    use std::os::unix::fs::symlink;
    let [link, other] = ["link", "other"].map(|name| dir.path(name));
    symlink(&dir.0, &link).unwrap();
    fs::create_dir(&other).unwrap();
    for file in ["acc.qed", "acc.go", "right.json"] {
        symlink(dir.path(file), other.join(file)).unwrap();
    }
    for from in [link, other] {
        run(prove().current_dir(&from).env("PWD", &from), 0);
    }
    assert_eq!(builds(), 1);

    let built = |base: &Path| {
        let dirs: Vec<_> = fs::read_dir(base).unwrap().map(|e| e.unwrap()).collect();
        assert_eq!(dirs.len(), 1);
        let name = dirs[0].file_name().into_string().unwrap();
        assert!(name.starts_with("go-") && name.len() == 19, "{name}");
        dirs[0].path()
    };
    // Unpacked files are left alone unless they are wrong.
    let home = built(&dir.path("cache"));
    let real = include_str!("../../../tools/lower/go/main.go");
    assert_eq!(fs::read_to_string(home.join("main.go")).unwrap(), real);
    fs::write(home.join("main.go"), "broken").unwrap();
    fs::set_permissions(home.join("go.mod"), fs::Permissions::from_mode(0o444)).unwrap();
    let before = fs::metadata(home.join("go.sum"))
        .unwrap()
        .modified()
        .unwrap();
    run(&mut prove(), 0);
    assert_eq!(fs::read_to_string(home.join("main.go")).unwrap(), real);
    let after = fs::metadata(home.join("go.sum"))
        .unwrap()
        .modified()
        .unwrap();
    assert_eq!(before, after);

    // Other places for the cache.
    let clear = |c: &mut Command| {
        for key in ["QEDO_CACHE", "XDG_CACHE_HOME", "LOCALAPPDATA", "HOME"] {
            c.env_remove(key);
        }
    };
    for (key, below) in [
        ("XDG_CACHE_HOME", "qedo"),
        ("LOCALAPPDATA", "qedo"),
        ("HOME", ".cache/qedo"),
    ] {
        let mut c = prove();
        clear(&mut c);
        run(c.env(key, dir.path(key)), 0);
        built(&dir.path(key).join(below));
    }
    // One of an old Go cannot read the library of a newer one. The code can ask
    // for another Go than the usual one, which then has to build it.
    let script = fs::read_to_string(dir.path("bin/go")).unwrap();
    // With a GOROOT in the environment, the version can be that of another one.
    for (key, code) in [
        ("CODE", "go1.31rc1"),
        ("CODE", "devel go1.32-a1b2 X:nojsonv2"),
        ("CODE_ROOT", "other"),
    ] {
        let own = format!("{code}/bin/go");
        dir.script(&own, script.split_once('\n').unwrap().1);
        let again = || run(prove().env(key, code), 0);
        assert!(again().contains("building the Go translator"), "{code}");
        assert!(!again().contains("building"), "{code}");
        let log = fs::read_to_string(&log).unwrap();
        assert!(log.lines().last().unwrap().ends_with(&own), "{log}");
    }
    let mut c = prove();
    clear(&mut c);
    assert!(run(&mut c, 2).contains("set QEDO_CACHE to a writable directory"));
    let text = run(prove().env("QEDO_CACHE", dir.path("log")), 2);
    assert!(text.contains("UNSUPPORTED Acc take: "), "{text}");

    dir.script("bin/go", "echo go1.30.1");
    let text = run(&mut prove(), 2);
    assert!(text.contains("go env: unexpected answer"), "{text}");
    dir.script("bin/go", "echo no network >&2; exit 1");
    let text = run(prove().env("QEDO_CACHE", dir.path("empty")), 2);
    assert!(
        text.contains("UNSUPPORTED Acc take: go: no network"),
        "{text}"
    );
}

#[test]
fn the_built_in_jvm_translator_runs_from_its_class_files() {
    let dir = Dir::new("jvm");
    // Stands for the JDK: `javac --release 17 -d <classes> Lower.java` and
    // `java -cp <classes> Lower <source> <type> <method>`.
    dir.script(
        "bin/javac",
        r#"[ "$1 $2 $3 $5" = "--release 17 -d Lower.java" ] && [ -s Lower.java ] || exit 9
echo build >> "$LOG"
mkdir "$4""#,
    );
    dir.script(
        "bin/java",
        r#"[ "$1 $3 $5 $6" = "-cp Lower Acc take" ] && [ -d "$2" ] || exit 9
cat right.json"#,
    );
    let log = dir.path("log");
    for (file, source) in [
        ("Acc.java", "class Acc { boolean take() { return true; } }"),
        (
            "Acc.kt",
            "class Acc {\n    fun take(): Boolean {\n        return true\n    }\n}\n",
        ),
    ] {
        dir.write(file, source);
        let model = MODEL.replace("acc.go", file).replace("Take", "take");
        dir.write("acc.qed", &model);
        let mut c = dir.prove(&["--lower"]);
        let text = run(c.env("PATH", dir.search()).env("LOG", &log), 0);
        assert!(text.contains(PROVED), "{file}: {text}");
    }
    assert_eq!(fs::read_to_string(&log).unwrap(), "build\n");
}

#[test]
fn two_first_uses_can_build_a_translator_at_once() {
    let dir = Dir::new("twice");
    dir.write("Acc.java", "class Acc { boolean take() { return true; } }");
    let model = MODEL.replace("acc.go", "Acc.java").replace("Take", "take");
    dir.write("acc.qed", &model);
    dir.script("bin/java", "cat right.json");
    let ask = || {
        let mut c = dir.prove(&["--lower"]);
        c.env("PATH", dir.search());
        c
    };
    // A compiler that leaves nothing behind.
    dir.script("bin/javac", "true");
    let text = run(&mut ask(), 2);
    assert!(
        text.contains("UNSUPPORTED Acc take: No such file"),
        "{text}"
    );
    // Another process finishes first.
    dir.script("bin/javac", r#"mkdir "$4" lower && touch lower/other"#);
    let text = run(&mut ask(), 0);
    assert!(text.contains(PROVED), "{text}");
}

#[test]
fn the_built_in_typescript_translator_runs_in_node() {
    let dir = Dir::new("ts");
    dir.script(
        "bin/node",
        r#"[ "$3 $4" = "Acc take" ] && [ -s "$1" ] || exit 9
cat right.json"#,
    );
    dir.write("acc.ts", "class Acc { take(): boolean { return true; } }\n");
    let model = MODEL.replace("acc.go", "acc.ts").replace("Take", "take");
    dir.write("acc.qed", &model);
    let text = run(dir.prove(&["--lower"]).env("PATH", dir.search()), 0);
    assert!(text.contains(PROVED), "{text}");
}

const RUST: &str = "pub struct Acc { n: i32 }
pub struct Else { n: i32 }
impl Else { fn take(&self) {} }
impl Acc {
    pub fn take(&mut self) -> bool { true }
}
fn take() {}
";

#[test]
fn a_model_binds_directly_to_a_struct() {
    let dir = Dir::new("struct");
    dir.write("acc.rs", RUST);
    dir.write(
        "acc.qed",
        &MODEL.replace("acc.go", "acc.rs").replace("Take", "take"),
    );
    run(&mut dir.prove(&["--flow", "right.json"]), 0);
    // The translator for Rust is part of the command.
    let text = run(&mut dir.prove(&["--lower"]), 1);
    assert!(text.contains("COUNTEREXAMPLE guard-1"), "{text}");
    assert!(text.ends_with("at acc.rs:5\n"), "{text}");
    let one = MODEL.replace("acc.go", "acc.rs").replace("Take", "take");
    let two = one.replace("model \"Acc\"", "model \"My account\"");
    assert_ne!(one, two);
    dir.write("acc.qed", &two);
    assert_eq!(run(&mut dir.prove(&["--lower"]), 1), text);
    let mut bind = Command::new(env!("CARGO_BIN_EXE_qedo"));
    let text = run(bind.current_dir(&dir.0).args(["bind", "acc.qed"]), 0);
    assert!(text.contains("json!(self.0.n)"), "{text}");
    let fails = |file: &str, source: &str, why: &str| {
        dir.write(file, source);
        dir.write("acc.qed", &MODEL.replace("acc.go", file));
        let text = run(&mut dir.prove(&["--flow", "right.json"]), 2);
        assert!(text.contains(why), "{file}: {text}");
    };
    fails(
        "acc.rs",
        &RUST
            .replace("take", "Take")
            .replace("struct Acc", "struct Acd"),
        "Acc",
    );
    fails("acc.rs", RUST, "Take");
    fails(
        "acc.go",
        &GO.replace("(a *Acc) Take", "(a *Acd) Take"),
        "Take",
    );
    fails("acc.go", &GO.replace("type Acc", "type Acd"), "Acc");
    dir.write("acc.go", &GO.replace("(a *Acc) Take", "(a Acc) Take"));
    run(&mut dir.prove(&["--flow", "right.json"]), 0);
}

#[test]
fn a_nested_field_needs_compiler_output() {
    let dir = Dir::new("nested");
    dir.write(
        "acc.qed",
        &MODEL.replace(r#"@field("n")"#, r#"@field("box.n")"#),
    );
    let nested = right().replace(
        r#"{"op": "get", "to": "n", "of": "a""#,
        r#"{"op": "at", "to": "b", "of": "a", "field": "box"}, {"op": "get", "to": "n", "of": "b""#,
    );
    let nested = nested.replace(r#""put", "of": "a""#, r#""put", "of": "b""#);
    dir.write("nested.json", &nested);
    assert!(run(&mut dir.prove(&["--flow", "nested.json"]), 0).contains("PROVED"));
    run(&mut dir.prove(&["--flow", "right.json"]), 2);
    let text = run(&mut dir.prove(&["--impl", "Acc"]), 2);
    assert_eq!(text, "acc.qed: nested fields need --lower\n");
    for bad in ["box.", "box..n", "box.1", "box n"] {
        let field = format!(r#"@field("{bad}")"#);
        dir.write("acc.qed", &MODEL.replace(r#"@field("n")"#, &field));
        run(&mut dir.prove(&["--flow", "nested.json"]), 2);
    }
}

#[test]
fn a_contract_in_the_source_works_the_same_way() {
    let dir = Dir::new("contract");
    let contract = "package acc

// @qedo.model Acc Taker
// @qedo.state n
// @qedo.var n: 0..100 = 30
// @qedo.reset Set
// @qedo.observe Get
// @qedo.action take Take
// @qedo.enabled n >= 10
// @qedo.ensures n == old(n) - 10
type Taker interface {
	Set(n int32)
	Take() bool
	Get() int32
}
";
    let file = dir.write("taker.go", contract);
    let prove = |args: &[&str]| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_qedo"));
        c.current_dir(&dir.0)
            .arg("prove")
            .arg(&file)
            .args(args)
            .env("PATH", path(&[]));
        c
    };
    let flow = ["--flow", "right.json", "--action", "take"];
    // Without an implementation, the bound interface is named.
    let text = run(&mut prove(&flow), 0);
    assert!(text.contains("PROVED Taker take"), "{text}");
    let text = run(prove(&flow).args(["--impl", "Acc", "--model", "Acc"]), 0);
    assert!(text.contains("PROVED Acc take"), "{text}");
    assert!(run(prove(&flow).args(["--attach", "x.yaml"]), 2).contains("usage:"));
    run(prove(&flow).args(["--model", "Other"]), 2);
}

#[test]
fn options_that_do_not_fit_together_show_the_usage() {
    let dir = Dir::new("usage");
    for args in [
        &["--lower", "--compiler"][..],
        &["--lower", "--studio", "x.json"],
        &["--lower", "--flow", "right.json"],
        &["--flow", "right.json", "--model", "Acc"],
        &["--flow", "right.json", "--solver", "vampire"],
        &["--flow", "right.json", "--timeout-ms", "0"],
        &["--flow", "right.json", "--timeout-ms", "x"],
        &["--flow", "right.json", "acc.go"],
    ] {
        let text = run(&mut dir.prove(args), 2);
        assert!(text.contains("usage:"), "{args:?}: {text}");
    }
    let mut c = Command::new(env!("CARGO_BIN_EXE_qedo"));
    c.current_dir(&dir.0)
        .args(["prove", "acc.qed", "--flow", "right.json"]);
    assert!(run(&mut c, 2).contains("usage:"));
    run(
        &mut dir.prove(&["--flow", "right.json", "--timeout-ms", "1000"]),
        0,
    );
    dir.write("acc.qed", "model \"Acc\"\nvar n: 0..1 = 0\n");
    run(&mut dir.prove(&["--flow", "right.json"]), 2);
}
