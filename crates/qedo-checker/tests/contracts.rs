//! Compare extracted behavior with an independently authored reference model.
use qedo_checker::conform::contracts::extract;
use std::{fs, path::Path, process::Command};

const SOURCES: [&str; 5] = [
    "crates/qedo-trace/tests/bank.rs",
    "libs/go/examples/bank/bank.go",
    "web/qedo-trace/examples/bank.ts",
    "libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/Bank.kt",
    "libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaBankTest.java",
];
const REFERENCE: &str = "examples/bank.qed";

fn cli(args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_qedo"))
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn all_five_banks_match_the_handwritten_model() {
    let expected = cli(&["extract", SOURCES[0]]);
    let report = cli(&["check", REFERENCE]);
    let cases = cli(&["tests", "--negative", REFERENCE]);
    assert!(report.contains("All 4 properties hold in all 4 reachable states"));
    assert_eq!(cases.matches("\"refuse\":true").count(), 2);
    for src in SOURCES {
        let dir = Path::new(src).parent().unwrap().to_str().unwrap();
        assert_eq!(cli(&["extract", dir, "--model", "Bank"]), expected, "{dir}");
        assert_eq!(cli(&["check", dir]), report, "{dir}");
        assert_eq!(cli(&["bind", dir, "--model", "Bank"]), cli(&["bind", src]));
        assert_eq!(cli(&["tests", dir, "--model", "Bank", "--negative"]), cases);
        assert_eq!(
            cli(&[
                "schedules",
                dir,
                "--model",
                "Bank",
                "--action",
                "Teller.transfer"
            ])
            .lines()
            .count(),
            6
        );
        assert_eq!(
            cli(&["bind", dir, src, "--model", "Bank"]),
            cli(&["bind", src])
        );
        cli(&["instrument", dir, src, "--model", "Bank", "--check"]);
        assert_eq!(cli(&["extract", src]), expected, "{src}");
        assert_eq!(cli(&["check", src]), report, "{src}");
        assert_eq!(cli(&["tests", "--negative", src]), cases, "{src}");
        assert_eq!(cli(&["bind", src]), cli(&["bind", REFERENCE, src]), "{src}");
        cli(&["instrument", src, "--check"]);
    }
    let output = std::env::temp_dir().join(format!("inline-bank-{}.qed", std::process::id()));
    let path = output.to_str().unwrap();
    cli(&["extract", SOURCES[0], "-o", path]);
    assert_eq!(fs::read_to_string(&output).unwrap(), expected);
    assert_eq!(cli(&["check", path]), report);
    fs::remove_file(output).unwrap();
}

const SWAP: &str = r#"// @qedo.model Swap
// @qedo.var x: -1..1 = -1
// @qedo.var y: -1..1 = 1
// @qedo.var qedoNext0: bool = false
// @qedo.var z: 0..2 = 2
// @qedo.action exchange
// @qedo.enabled not qedoNext0
// @qedo.ensures x == old(y)
// @qedo.ensures y == old(x)
// @qedo.ensures qedoNext0 == not old(qedoNext0)
// @qedo.unchanged z
// @qedo.done qedoNext0
// @qedo.invariant "preserved": x + y == 0 and z == 2
// @qedo.possible "exchanged": x == 1 and y == -1
"#;

fn holds(src: &str) -> bool {
    qedo_checker::check(&extract(src).unwrap()).unwrap()[0].all_hold()
}

#[test]
fn assignments_use_a_single_snapshot_and_explicit_frame() {
    assert!(holds(SWAP));
    assert!(!holds(&SWAP.replace("x == old(y)", "x == old(x)")));
    assert!(holds(&SWAP.replace("old(y)", "(old(y) + old(x)) - old(x)")));
    assert!(holds(
        &SWAP.replace("old(y)", "old(y) if old(z) > 0 else old(x)")
    ));
    assert!(holds(&SWAP.replace("old(y)", "old(y) * 1")));
}

#[test]
fn rejects_bad_contracts_instead_of_weakening_them() {
    for (from, to) in [
        ("model Swap", "model Swap\n// @qedo.model Other"),
        ("var y:", "var x:"),
        ("-1..1 = 1", "-1..1 = 2"),
        ("y: -1..1", "y: int"),
        ("action exchange", "action Wrong.exchange"),
        ("enabled not qedoNext0", "enabled x"),
        ("enabled not qedoNext0", "enabled old(x) == 0"),
        ("enabled not qedoNext0", "enabled not x"),
        (
            "enabled not qedoNext0",
            "enabled true\n// @qedo.enabled true",
        ),
        ("// @qedo.enabled not qedoNext0", ""),
        ("old(y)", "y"),
        ("old(y)", "old(missing)"),
        ("old(y)", "old(y + 1)"),
        ("old(y)", "old(y, x)"),
        ("old(y)", "invoke(y)"),
        ("old(y)", "old(y) + true"),
        ("old(y)", "true"),
        ("old(y)", "old(x) if 1 else 0"),
        ("old(y)", "1 +"),
        ("ensures x ==", "ensures y =="),
        ("ensures x ==", "ensures x ="),
        ("ensures x ==", "ensures missing =="),
        ("unchanged z", "unchanged y"),
        ("// @qedo.unchanged z", ""),
        ("invariant", "unrecognized"),
        ("exchanged", "preserved"),
    ] {
        let err = extract(&SWAP.replace(from, to)).unwrap_err();
        assert!(err.contains("line "), "{from} -> {to}: {err}");
    }
    assert!(extract("class Empty {}").is_err());
    assert!(extract(&SWAP.replace("action exchange", "action set"))
        .unwrap_err()
        .contains("generated model"));
}

#[test]
fn single_and_counted_actors_can_share_an_action_name() {
    let src = r#"// @qedo.model Switch
// @qedo.var lamp: bool = false
// @qedo.actor Home
// @qedo.actor Remote count 2
// @qedo.action Home.flip
// @qedo.enabled true
// @qedo.ensures lamp == not old(lamp)
// @qedo.action Remote.flip
// @qedo.enabled true
// @qedo.ensures lamp == not old(lamp)
// @qedo.possible "on": lamp
"#;
    assert!(holds(src));
    assert!(extract(&src.replace("count 2", "count 0")).is_err());
    assert!(extract(&src.replace("Remote count 2", "Home")).is_err());
    assert!(extract(&src.replace("Remote.flip", "Home.flip")).is_err());
    assert!(extract(&src.replace("Remote.flip", "flip")).is_err());
}

#[test]
fn project_discovery_is_ordered_scoped_and_source_aware() {
    use qedo_checker::conform::project;
    let dir = std::env::temp_dir().join(format!("qedo-project-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let write = |path: &str, text: &str| {
        let file = dir.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    };
    let root = "// @qedo.model Switch\n// @qedo.invariant \"valid\": x >= 0\n";
    let action="// @qedo.part Switch\n// @qedo.action turn\n// @qedo.enabled x == 0\n// @qedo.ensures x == 1\n";
    write("src/index.ts", root);
    write("a/action.ts", action);
    write(
        "z/state.ts",
        "// @qedo.part Switch\n// @qedo.var x: 0..1 = 0\n",
    );
    write("node_modules/example.ts", root);
    write(
        "src/example.ts",
        "const example = `\n// @qedo.model Fake\n`;\n/*\n// @qedo.model More\n*/",
    );
    let load = |name| project::load(&dir, name);
    let first = load(None).unwrap();
    assert_eq!(first.files.len(), 3);
    assert!(first.model.contains("action turn:"));
    assert_eq!(first.model, load(Some("Switch")).unwrap().model);
    write("other.ts", &root.replace("Switch", "Other"));
    assert!(load(None).is_err());
    assert_eq!(first.model, load(Some("Switch")).unwrap().model);
    assert!(load(Some("Missing")).is_err());
    write("z/bad.ts", "// @qedo.part Switch\n// @qedo.ensures x == 1");
    let error = || load(Some("Switch")).err().expect("invalid project");
    assert!(error().contains("bad.ts:2"));
    write("z/bad.ts", "// @qedo.part Switch\n// @qedo.var x: 0..1 = 0");
    assert!(error().contains("state.ts:2"));
    write("z/bad.ts", root);
    assert!(error().contains("one model root"));
    write("z/bad.ts", "");
    write(
        "a/action.ts",
        &action.replace("// @qedo.ensures x == 1", ""),
    );
    assert!(error().contains("action.ts:2"));
    write("a/action.ts", action);
    write(
        "src/index.ts",
        &format!("{root}// @qedo.include missing.ts"),
    );
    assert!(error().contains("missing.ts"));
    assert!(project::load(&dir.join("src/index.ts"), None).is_err());
    write(
        "src/index.ts",
        &format!("{root}// @qedo.include ../z/state.ts"),
    );
    assert!(error().contains("relative include"));
    write("src/index.ts", root);
    write("foreign.go", "package foreign\n// @qedo.part Switch\n");
    assert!(error().contains("mixed languages"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn discover_and_filter_all_five_projects() {
    for src in SOURCES {
        let dir = Path::new(src).parent().unwrap().to_str().unwrap();
        let list: Vec<serde_json::Value> =
            serde_json::from_str(&cli(&["models", dir, "--json"])).unwrap();
        assert_eq!(
            list.iter()
                .map(|row| row["name"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["Bank", "BankLimit", "Door", "Inventory"]
        );
        assert_eq!(list[0]["default"], true);
        assert_eq!(list[0]["file"], list[1]["file"]);
        assert_ne!(list[0]["file"], list[2]["file"]);
        assert!(list[0]["line"].as_u64() < list[1]["line"].as_u64());
        assert_eq!(cli(&["models", src]).lines().count(), 3);
        assert_eq!(
            cli(&["check", src, "--model", "Inventory"]),
            cli(&["check", dir, "--model", "Inv?ntory"])
        );
        let both = cli(&[
            "check",
            dir,
            "--model",
            "Bank*",
            "--model",
            "Inventory",
            "--exclude-model",
            "BankLimit",
        ]);
        assert_eq!(
            both,
            cli(&["check", REFERENCE]) + &cli(&["check", src, "--model", "Inventory"])
        );
        let docs: Vec<serde_json::Value> =
            serde_json::from_str(&cli(&["check", dir, "--all", "--json"])).unwrap();
        assert_eq!(docs.len(), 4);
        let bank = qedo_checker::conform::project::load(
            &Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join(src),
            Some("Bank"),
        )
        .unwrap();
        let sites = qedo_checker::conform::proof::project_sites(&bank, "Teller.transfer");
        assert_eq!(sites.iter().filter(|s| s.role == "var").count(), 2);
    }
}

#[test]
fn isolate_invalid_and_failing_models() {
    let dir = std::env::temp_dir().join(format!("qedo-selection-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let file = dir.join("models.ts");
    let path = file.to_str().unwrap();
    let fail = |args: &[&str], code: i32| {
        let out = Command::new(env!("CARGO_BIN_EXE_qedo"))
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(code), "{args:?} {out:?}");
        String::from_utf8(out.stderr).unwrap()
    };
    let bad = SWAP
        .replace("model Swap", "model Broken")
        .replace("x == old(y)", "x == old(x)");
    fs::write(
        &file,
        format!("{SWAP}{bad}// @qedo.model Draft\n// @qedo.include missing.ts\n"),
    )
    .unwrap();
    assert_eq!(cli(&["models", path]).lines().count(), 3);
    assert_eq!(
        cli(&["check", path, "--model", "Swap"]),
        cli(&[
            "check",
            path,
            "--exclude-model",
            "Draft",
            "--exclude-model",
            "Broken"
        ])
    );
    fail(&["check", path, "--exclude-model", "Draft"], 1);
    assert!(fail(&["check", path, "--all"], 2).contains("missing.ts"));
    assert!(fail(&["check", path, "--model", "Swap", "--model", "Missing"], 2).contains("Missing"));
    fail(&["check", path, "--exclude-model", "*"], 2);
    fail(&["check", path], 2);
    let native = dir.join("models.qed");
    let standalone = extract(SWAP).unwrap();
    fs::write(&native, format!("{standalone}\n{}", extract(&bad).unwrap())).unwrap();
    let p = native.to_str().unwrap();
    let rows: serde_json::Value = serde_json::from_str(&cli(&["models", p, "--json"])).unwrap();
    assert_eq!(rows.as_array().unwrap().len(), 2);
    assert_eq!(rows[1]["name"], "Swap");
    assert_eq!(rows[1]["line"], 1);
    assert_eq!(
        rows[0]["line"],
        format!("{standalone}\n").lines().count() + 1
    );
    assert_eq!(cli(&["models", p, "--model", "*wap"]).lines().count(), 1);
    assert!(fail(&["instrument", p], 2).contains("usage"));
    assert_eq!(
        cli(&["check", p, "--model", "Swap"]),
        cli(&["check", path, "--model", "Swap"])
    );
    assert!(fail(&["tests", p, "--model", "S*"], 2).contains("expected one model"));
    fail(&["check", p, "--model", "Broken"], 1);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn selectors_preserve_single_document_and_disk_semantics() {
    assert_eq!(
        cli(&["tests", REFERENCE, "--model", "Bank"]),
        cli(&["tests", REFERENCE])
    );
    let bank = cli(&["check", REFERENCE, "--json"]);
    assert_eq!(
        cli(&["check", REFERENCE, "--model", "Bank", "--json"]),
        bank
    );
    let path = std::env::temp_dir().join(format!("qedo-disk-choice-{}", std::process::id()));
    let disk = path.to_str().unwrap();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let args = ["check", SOURCES[1], "--disk", disk, "--model", "Bank*"];
    let result = Command::new(env!("CARGO_BIN_EXE_qedo"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(!path.exists());
    assert!(
        cli(&["check", SOURCES[1], "--disk", disk, "--model", "Bank"])
            .contains("4 reachable states")
    );
    fs::remove_dir_all(path).unwrap();
    assert!(extract(&SWAP.replace("old(y)", "y"))
        .unwrap_err()
        .contains("old(y)"));
    assert!(extract(&SWAP.replace("not qedoNext0", "x == qedoNext0")).is_err());
}
#[test]
fn malformed_directives_fail_during_extraction() {
    for suffix in [
        "actor Bad-Name",
        "actor A count 0",
        "actor A\n// @qedo.actor A",
        "action another extra word",
        "action another broken-name",
        "action .another",
        "action exchange",
        "done true",
        "invariant \"\": true",
        "invariant \"bad\\label\": true",
        "invariant \"same\": true\n// @qedo.possible \"same\": true",
    ] {
        let err = extract(&format!("{SWAP}\n// @qedo.{suffix}")).unwrap_err();
        let reason = match suffix {
            "actor A count 0" => "expected actor",
            "action another extra word" | "action another broken-name" | "done true" => {
                "unknown, malformed or duplicate"
            }
            other if other.starts_with("actor") => "invalid or duplicate actor",
            other if other.starts_with("action") => "invalid or duplicate action",
            _ => "invalid or duplicate property label",
        };
        assert!(err.contains(reason), "{suffix}: {err}");
    }
    for invalid in [
        "// @qedo.model A\n// @qedo.action run",
        "// @qedo.var x: bool = true\n// @qedo.action run",
        "// @qedo.model A\n// @qedo.var x: bool = true",
    ] {
        assert!(extract(invalid)
            .unwrap_err()
            .contains("inline model requires"));
    }
    assert!(extract(&SWAP.replace("bool = false", "bool = 0")).is_err());
    let plain = SWAP.replace("qedoNext0", "flag");
    for action in [
        "action qedoNext0",
        "actor qedoNext0\n// @qedo.action qedoNext0.go",
    ] {
        let text = extract(&plain.replace("action exchange", action)).unwrap();
        assert!(text.contains("let qedoNextX0"), "{text}");
    }
}
