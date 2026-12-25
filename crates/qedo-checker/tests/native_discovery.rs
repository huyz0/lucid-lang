use qedo_checker::conform::{
    native::{bindings_in, discover_bindings},
    sources::{Listing, Sources},
};
use std::{
    cell::Cell,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

/// A listing that counts how often a text is read.
struct Counted(Listing, Cell<usize>);
impl Sources for Counted {
    fn canonical(&self, path: &Path) -> Result<PathBuf, String> {
        self.0.canonical(path)
    }
    fn exists(&self, path: &Path) -> Result<bool, String> {
        self.0.exists(path)
    }
    fn is_dir(&self, path: &Path) -> bool {
        self.0.is_dir(path)
    }
    fn is_file(&self, path: &Path) -> bool {
        self.0.is_file(path)
    }
    fn is_link(&self, path: &Path) -> bool {
        self.0.is_link(path)
    }
    fn list(&self, dir: &Path) -> Result<Vec<PathBuf>, String> {
        self.0.list(dir)
    }
    fn read(&self, path: &Path) -> Result<String, String> {
        self.1.set(self.1.get() + 1);
        self.0.read(path)
    }
}

#[test]
fn many_actions_read_a_file_once() {
    // Good or broken, for a type with its package or without.
    for (text, host, reads, found) in [
        (
            "class Bank { void a() {} void b() {} void c() {} }",
            "Bank",
            1,
            3,
        ),
        ("class Bank {{{", "Bank", 1, 0),
        (
            "package p; class Bank { void a() {} void b() {} void c() {} }",
            "p.Bank",
            2,
            3,
        ),
        ("package p; class Bank {{{", "p.Bank", 2, 0),
    ] {
        let mut files = Listing::new(["Bank.java".to_owned()], []);
        files.provide("Bank.java", Ok(text.to_owned()));
        let at = Counted(files, Cell::new(0));
        let model = format!("@location(\".\")\n@bind(\"{host}\")\nmodel \"M\"\nvar n: 0..1 = 0\naction a:\n    n = 1\naction b:\n    n = 0\naction c:\n    n = 1\n");
        let model = qedo_core::parse(&model).model;
        let mut plan =
            bindings_in(&at, Path::new("m.qed"), &model, None, Some(Path::new(""))).unwrap();
        at.1.set(0);
        let results = plan.resolve_each(&at);
        assert_eq!(results.len(), 3);
        assert_eq!(
            results.iter().filter(|(_, r)| r.is_ok()).count(),
            found,
            "{text}"
        );
        assert_eq!(at.1.get(), reads, "{host}: {text}");
    }
}

#[test]
fn files_about_other_types_need_not_parse() {
    let dir = std::env::temp_dir().join(format!("qedo-unrelated-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("Bank.java"),
        "class Bank { void pay() {} void save() {} }",
    )
    .unwrap();
    fs::write(dir.join("Broken.java"), "class Broken {{{ ").unwrap();
    let source = "@location(\".\")\nmodel \"Bank\"\nvar n: 0..1 = 0\naction pay:\n    n = 1\naction save:\n    n = 0\n";
    let find = |source: &str| {
        discover_bindings(&dir.join("bank.qed"), &qedo_core::parse(source).model, None)
            .map(|plan| plan.report()["actions"].as_object().unwrap().len())
    };
    assert_eq!(find(source), Ok(2));
    // The same file under two types, and with a package that it does not have.
    let two = format!("{source}@bind(\"Broken\")\nactor Other:\n    action load:\n        n = 0\n");
    assert!(find(&two).unwrap_err().contains("cannot parse"));
    let packaged = source.replace("model", "@bind(\"a.Bank\")\nmodel");
    fs::remove_file(dir.join("Broken.java")).unwrap();
    assert_eq!(find(&packaged).unwrap_err(), "missing host a.Bank for pay");
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn conventions() {
    let dir = std::env::temp_dir().join(format!("qedo-discovery-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("bank.qed");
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
        let p = qedo_core::parse(s);
        assert!(!p.has_errors(), "{:?}", p.diagnostics);
        discover_bindings(&file, &p.model, None)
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
    let output = Command::new(env!("CARGO_BIN_EXE_qedo"))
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
