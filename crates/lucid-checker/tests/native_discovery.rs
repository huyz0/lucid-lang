use lucid_checker::conform::native::discover_bindings;
use std::{fs, process::Command};
#[test]
fn conventions() {
    let dir = std::env::temp_dir().join(format!("lucid-discovery-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("bank.lucid");
    let java="package a; interface Bank { void reset(); int[] observe(); boolean debit(); void pay(); void pay(int n); }";
    fs::write(dir.join("A.java"), java).unwrap();
    fs::write(
        dir.join("B.java"),
        "package b; class Bank { boolean debit(){return true;} }",
    )
    .unwrap();
    fs::write(dir.join("C.java"), "package a; class Helper {}").unwrap();
    fs::write(dir.join("D.go"),"package d\ntype Bank interface { Debit() bool; Reset(); Observe() []int; custom() bool }\n").unwrap();
    let resolve = |s: &str| {
        let p = lucid_core::parse(s);
        assert!(!p.has_errors(), "{:?}", p.diagnostics);
        discover_bindings(&file, &p.model)
    };
    let model = |loc: &str| {
        format!("@location(\"{loc}\")\nmodel \"Bank\"\nvar amount: 0..5 = 0\nactor Teller:\n    action debit:\n        when true\n")
    };
    let simple = model("A.java");
    let plan = resolve(&simple).unwrap().report();
    assert_eq!(plan["fields"]["amount"], "amount");
    let t = &plan["actions"]["Teller.debit"];
    assert_eq!(t["definition"], java.find("debit").unwrap());
    assert_eq!(t["method"], "debit");
    assert_eq!(t["reset"], "reset");
    assert_eq!(t["observe"], "observe");
    let qualified = model(".").replace("model ", "@bind(\"a.Bank\")\nmodel ");
    assert_eq!(
        resolve(&qualified).unwrap().report()["actions"]["Teller.debit"]["files"],
        t["files"]
    );
    let go = resolve(&model("D.go")).unwrap().report();
    let g = &go["actions"]["Teller.debit"];
    assert_eq!(g["method"], "Debit");
    assert_eq!(g["reset"], "Reset");
    assert_eq!(g["observe"], "Observe");
    assert_eq!(
        resolve(&model("D.go").replace("    action", "    @bind(\"custom\")\n    action"))
            .unwrap()
            .report()["actions"]["Teller.debit"]["method"],
        "custom"
    );
    assert!(resolve(&model("B.java")).unwrap().actions["Teller.debit"]
        .observe
        .is_none());
    for (s, error) in [
        (model("."), "ambiguous host"),
        (model("C.java"), "missing host"),
        (simple.replace("debit", "pay"), "ambiguous method"),
        (simple.replace("debit", "absent"), "missing method"),
        (
            model("B.java").replace("model ", "@observe(\"absent\")\nmodel "),
            "missing method",
        ),
        (
            format!("{simple}\naction debit:\n    when true\n"),
            "ambiguous action",
        ),
    ] {
        assert!(resolve(&s).unwrap_err().contains(error), "{s}");
    }
    fs::write(&file, &simple).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_lucid"))
        .arg("bindings")
        .arg(&file)
        .arg("--resolve")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap(),
        plan
    );
    fs::remove_dir_all(dir).unwrap();
}
