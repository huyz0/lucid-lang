use lucid_checker::conform::native::bindings;
use std::{fs, process::Command};

#[test]
fn declaration_scopes() {
    let dir = std::env::temp_dir().join(format!("lucid-bindings-{}", std::process::id()));
    for root in ["src", "other"] {
        fs::create_dir_all(dir.join(root)).unwrap();
        fs::write(dir.join(root).join("Bank.java"), "class Bank {}").unwrap();
    }
    fs::write(dir.join("src/Alt.kt"), "class Alt").unwrap();
    let file = dir.join("demo.lucid");
    let resolve = |s: &str| {
        let p = lucid_core::parse(s);
        assert!(!p.has_errors(), "{:?}", p.diagnostics);
        bindings(&file, &p.model)
    };
    let src = r#"@location("src")
@bind("demo.Bank")
@reset("init")
@observe("get")
model "Demo"
@field("total")
var amount: 0..5 = 0
@ignore
var unused: bool = false
@bind("move")
action pay:
    when true
@bind("Wallet")
@observe("read")
actor Clerk:
    @field("ready")
    var active: bool = true
    action inspect:
        when true
    @bind("Alt.kt","Alt.run")
    @commit("return")
    action execute:
        when true
    @ignore
    action skip:
        when true
@ignore
actor Other:
    @location("missing")
    action hide:
        when true
"#;
    let b = resolve(src).unwrap().report();
    assert_eq!(
        b["fields"],
        serde_json::json!({"amount":"total","Clerk.active":"ready"})
    );
    assert_eq!(
        b["ignored"],
        serde_json::json!(["Clerk.skip", "Other", "unused"])
    );
    let actions = &b["actions"];
    assert_eq!(actions.as_object().unwrap().len(), 3);
    assert_eq!(actions["pay"]["host"], "demo.Bank");
    assert_eq!(actions["pay"]["method"], "move");
    assert_eq!(actions["pay"]["files"].as_array().unwrap().len(), 2);
    assert_eq!(actions["Clerk.inspect"]["host"], "Wallet");
    let t = &actions["Clerk.execute"];
    assert_eq!(t["host"], "Alt");
    assert_eq!(t["method"], "run");
    assert_eq!(t["commit"], "return");
    assert_eq!(t["observe"], "read");
    assert_eq!(t["reset"], "init");
    assert_eq!(t["offset"], src.find("action execute").unwrap());
    assert_eq!(
        t["files"],
        serde_json::json!([dir.join("src/Alt.kt").canonicalize().unwrap()])
    );
    let action = "action run:\n    when true\n";
    for (s,error) in [
 ("@location(\"src\")\n@bind(\"Bank.java\",\"X\")\nmodel \"M\"","conflicting"),
 ("@bind(\"other\",\"X\")\nmodel \"M\"","requires a file"),
 ("@location(\"src\")\n@location(\"other\")\nmodel \"M\"\n@bind(\"Bank.java\",\"X.run\")\n","ambiguous"),
 ("@location(\"src\")\nmodel \"M\"\nvar a: bool\n@field(\"a\")\nvar b: bool\n","duplicate implementation"),
 ("model \"M\"\n@location(\"src\")\nactor A:\n    action ok:\n        when true\n","missing source"),
 ("@location(\"src\")\nmodel \"M\"\naction run:\n    when true\n","duplicate action"),
 ]{
 assert!(resolve(&format!("{s}\n{action}")).unwrap_err().contains(error),"{s}");
 }
    let cli = |s: &str| {
        fs::write(&file, s).unwrap();
        Command::new(env!("CARGO_BIN_EXE_lucid"))
            .arg("bindings")
            .arg(&file)
            .output()
            .unwrap()
    };
    let simple = format!("@bind(\"src/Bank.java\",\"Bank\")\nmodel \"M\"\n{action}");
    let output = cli(&simple);
    assert!(output.status.success(), "{output:?}");
    assert!(String::from_utf8(output.stdout)
        .unwrap()
        .contains("Bank.java"));
    assert!(
        String::from_utf8(cli(&format!("# @lucid.attach\n# @lucid.end\n{simple}")).stderr)
            .unwrap()
            .contains("header")
    );
    fs::remove_dir_all(dir).unwrap();
}
