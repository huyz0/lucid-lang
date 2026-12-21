use std::{fs, process::Command};
const MODEL: &str = include_str!("../../../examples/bank.lucid");
const JAVA: &str = include_str!("../../../examples/attached/Bank.java");
#[test]
fn local_verification() {
    let dir = std::env::temp_dir().join(format!("lucid-native-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let source = JAVA
        .replace("alice", "available")
        .replace("transfer", "pay");
    fs::write(dir.join("Bank.java"), &source).unwrap();
    let model = format!("@location(\"Bank.java\")\n{MODEL}")
        .replace("var alice", "@field(\"available\")\nvar alice")
        .replace(
            "    action transfer",
            "    @bind(\"pay\")\n    @commit(\"return\")\n    action transfer",
        );
    let run = |s: &str, args: &[&str], ok: bool| {
        fs::write(dir.join("model.lucid"), s).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_lucid"))
            .current_dir(&dir)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.success(), ok, "{out:?}");
        String::from_utf8(if ok { out.stdout } else { out.stderr }).unwrap()
    };
    let bind = &["bind", "model.lucid"];
    let adapter = run(&model, bind, true);
    assert!(adapter.contains("target.pay(s.intId())") && adapter.contains("target.reset("));
    assert!(!adapter.contains("package Bank;"));
    assert!(run(&model.replace("return", "before"), bind, false).contains("@commit"));
    assert!(run(&model.replace("available", "a.b"), bind, false).contains("identifier"));
    assert!(run(
        &model,
        &["bind", "model.lucid", "--attach", "missing"],
        false
    )
    .contains("cannot combine"));
    assert!(run(
        &model,
        &["attach", "model.lucid", "--to", "Bank.java"],
        false
    )
    .contains("--resolve"));
    let direct = source
        .replace(" reset(", " setup(")
        .replace(" observe(", " read(");
    fs::write(dir.join("Bank.java"), &direct).unwrap();
    assert!(run(&model, bind, false).contains("missing reset"));
    let explicit = model.replace(
        "model \"Bank\"",
        "@reset(\"setup\")\n@observe(\"read\")\nmodel \"Bank\"",
    );
    assert!(run(&explicit, bind, true).contains("target.read()"));
    let opts = [
        "model.lucid",
        "--impl",
        "Bank",
        "--action",
        "Teller.transfer",
    ];
    let mut args = vec!["instrument"];
    args.extend(opts);
    args.extend(["--actor-id", "teller", "-o", "Stage.java"]);
    run(&model, &args, true);
    let copy = fs::read_to_string(dir.join("Stage.java")).unwrap();
    assert!(copy.contains("this.available +") && copy.contains("\\\"alice\\\""));
    assert_eq!(fs::read_to_string(dir.join("Bank.java")).unwrap(), direct);
    if Command::new("z3").arg("--version").output().is_ok() {
        let mut args = vec!["prove"];
        args.extend(opts);
        run(&model, &args, true);
    }
    fs::write(
        dir.join("bank.ts"),
        "export interface Bank {reset():void; observe():number[]; pay(t:number):boolean;}",
    )
    .unwrap();
    assert!(run(&model.replace("Bank.java", "bank.ts"), bind, true).contains("./bank"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn service_validation() {
    let cfg = |s: &str| {
        let model = lucid_core::parse(s);
        assert!(!model.has_errors(), "{:?}", model.diagnostics);
        lucid_checker::conform::native::service_config(&model.model, "http://local")
    };
    let base = "@location(url=\"http://local\")\nmodel \"M\"\n";
    assert!(cfg(&format!(
        "{base}@bind(\"POST /x\")\naction go:\n    when true"
    ))
    .unwrap()
    .contains("action.go: /x"));
    for (s, error) in [
        ("model \"M\"".to_owned(), "missing service URL"),
        (
            format!("@location(url=\"http://local\")\n{base}"),
            "one URL",
        ),
        (base.replace("url=", ""), "expected service URL"),
        (base.replace("url=", "package="), "one URL"),
        (format!("@bind(\"M\")\n{base}"), "unexpected"),
        (format!("{base}@ignore\nvar x: bool"), "all state"),
        (format!("{base}actor A:\n    var x: bool"), "global state"),
        (
            format!("{base}@ignore\nactor A:\n    var x: bool"),
            "belong",
        ),
        (
            format!("{base}@ignore\naction go:\n    when true"),
            "expected @bind",
        ),
        (
            format!("{base}@bind(\"x\",\"y\")\naction go:\n    when true"),
            "one endpoint",
        ),
        (format!("{base}action go:\n    when true"), "one endpoint"),
        (
            format!("{base}@bind(\"GET /go\")\naction go:\n    when true"),
            "POST",
        ),
    ] {
        assert!(cfg(&s).unwrap_err().contains(error), "{s}");
    }
}
