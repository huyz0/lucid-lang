use qedo_checker::conform::native::bindings;
use std::{fs, path::PathBuf, process::Command};

#[test]
fn declaration_scopes() {
    let dir = std::env::temp_dir().join(format!("qedo-bindings-{}", std::process::id()));
    for root in ["src", "other"] {
        fs::create_dir_all(dir.join(root)).unwrap();
        fs::write(dir.join(root).join("Bank.java"), "class Bank {}").unwrap();
    }
    fs::write(dir.join("src/Alt.kt"), "class Alt").unwrap();
    let file = dir.join("demo.qed");
    let resolve = |s: &str| {
        let p = qedo_core::parse(s);
        assert!(!p.has_errors(), "{:?}", p.diagnostics);
        bindings(&file, &p.model, None)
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
        Command::new(env!("CARGO_BIN_EXE_qedo"))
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
        String::from_utf8(cli(&format!("# @qedo.attach\n# @qedo.end\n{simple}")).stderr)
            .unwrap()
            .contains("header")
    );
    fs::remove_dir_all(dir).unwrap();
}

/// A folder with a module and code, gone at the end of the test.
struct Folder(PathBuf);
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
impl Folder {
    fn new(name: &str) -> Self {
        let at = Self(std::env::temp_dir().join(format!("qedo-{name}-{}", std::process::id())));
        fs::create_dir_all(&at.0).unwrap();
        at.write("lib.qed", "model \"Lib\"\nvar n: 0..3 = 3\naction grab:\n    when n > 0\n    n -= 1\nactor User count 2:\n    action take:\n        when n > 0\n        n -= 1\n    action give:\n        when n < 3\n        n += 1\n");
        at.write("outer.qed", "model \"Outer\"\nuse \"lib.qed\" as In\n");
        at.write("jar.go", "package jar\n\ntype Jar struct{ n int }\n\nfunc (j *Jar) Grab() bool { return true }\nfunc (j *Jar) Take() bool { return true }\nfunc (j *Jar) Give() bool { return true }\nfunc (j *Jar) Fetch() bool { return true }\n");
        at.write("other.go", "package jar\n\ntype Other struct{ n int }\n\nfunc (j *Other) Give() bool { return true }\nfunc (j *Other) Lay() bool { return true }\n");
        at
    }
    fn write(&self, name: &str, text: &str) {
        fs::write(self.0.join(name), text).unwrap();
    }
    /// What `qedo COMMAND main.qed …` prints, or its error.
    fn run(&self, command: &str, body: &str, more: &[&str]) -> Result<String, String> {
        self.write(
            "main.qed",
            &format!("@location(\".\")\nmodel \"Jar\"\n{body}"),
        );
        self.call(&[&[command, "main.qed"], more].concat())
    }
    fn call(&self, args: &[&str]) -> Result<String, String> {
        let out = Command::new(env!("CARGO_BIN_EXE_qedo"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap();
        let text = |bytes| String::from_utf8(bytes).unwrap();
        if out.status.success() {
            Ok(text(out.stdout))
        } else {
            Err(text(out.stderr))
        }
    }
    /// Each action with its type and its method.
    fn methods(&self, body: &str) -> Result<Vec<String>, String> {
        let plan = self.run("bindings", body, &["--resolve"])?;
        let plan: serde_json::Value = serde_json::from_str(&plan).unwrap();
        let actions = plan["actions"].as_object().unwrap();
        let method = |(name, t): (&String, &serde_json::Value)| {
            let word = |key: &str| t[key].as_str().unwrap().to_owned();
            format!("{name}: {}.{}", word("host"), word("method"))
        };
        Ok(actions.iter().map(method).collect())
    }
}

#[test]
fn actions_of_modules() {
    let at = Folder::new("module-actions");
    let lib = "use \"lib.qed\" as L with n = n\nvar n: 0..3 = 3\n";
    let mine = "    action fetch:\n        when n > 0\n        n -= 1\n";
    // An actor of the module that the model takes the place of.
    let is = format!("actor Client is L.User:\n{mine}");
    let same = [
        "L.User.give: Jar.Give",
        "L.User.take: Jar.Take",
        "L.grab: Jar.Grab",
    ];
    for (body, methods) in [
        (lib.to_owned(), same.to_vec()),
        (
            format!("@action(\"grab\", \"Fetch\")\n@action(\"User.give\", \"Other.Lay\")\n{lib}"),
            vec!["L.User.give: Other.Lay", "L.User.take: Jar.Take", "L.grab: Jar.Fetch"],
        ),
        (
            "use \"outer.qed\" as L\n".into(),
            vec!["L.In.User.give: Jar.Give", "L.In.User.take: Jar.Take", "L.In.grab: Jar.Grab"],
        ),
        (
            "@action(\"In.grab\", \"Fetch\")\nuse \"outer.qed\" as L\n".into(),
            vec!["L.In.User.give: Jar.Give", "L.In.User.take: Jar.Take", "L.In.grab: Jar.Fetch"],
        ),
        (
            format!("{lib}{is}"),
            vec!["Client.fetch: Jar.Fetch", "Client.give: Jar.Give", "Client.take: Jar.Take", "L.grab: Jar.Grab"],
        ),
        // The actor's own type is that of the actions it has from the module.
        (
            format!("{lib}@bind(\"Other\")\n@action(\"take\", \"Lay\")\nactor Client is L.User\n"),
            vec!["Client.give: Other.Give", "Client.take: Other.Lay", "L.grab: Jar.Grab"],
        ),
        (format!("{lib}@ignore\n{is}"), vec!["L.grab: Jar.Grab"]),
        (
            format!("@ignore\n{lib}{is}"),
            vec!["Client.fetch: Jar.Fetch", "Client.give: Jar.Give", "Client.take: Jar.Take"],
        ),
        // Another actor of the model replaces the one of the module.
        (
            format!("use \"lib.qed\" as L with n = n, User = Client\nvar n: 0..3 = 3\nactor Client:\n{mine}"),
            vec!["Client.fetch: Jar.Fetch", "L.grab: Jar.Grab"],
        ),
    ] {
        let methods = Ok(methods.into_iter().map(String::from).collect());
        assert_eq!(at.methods(&body), methods, "{body}");
    }
    for (body, error) in [
        (
            format!("@action(\"gone\", \"Grab\")\n{lib}"),
            " names gone, but the actions that L has from a module are \
             {\"User.give\", \"User.take\", \"grab\"}. Those of an actor with `is` are named before that actor",
        ),
        (
            format!("@action(\"User.take\", \"Take\")\n{lib}{is}"),
            " names User.take, but the actions that L has from a module are {\"grab\"}",
        ),
        // Its own actions have `@bind`.
        (
            format!("{lib}@action(\"fetch\", \"Take\")\n{is}"),
            " names fetch, but the actions that Client has from a module are {\"give\", \"take\"}. Those that an actor declares itself have `@bind`",
        ),
        (
            format!("@action(\"grab\", \"Grab\")\n@action(\"grab\", \"Fetch\")\n{lib}"),
            " names grab of L twice",
        ),
        (
            format!("@action(\"fetch\", \"Take\")\nactor Me:\n{mine}{lib}"),
            " names fetch, but Me has no actions from a module. Those that an actor",
        ),
        (format!("@action(\"grab\", \"Gone\")\n{lib}"), "missing method Jar.Gone"),
        (
            "use \"lib.qed\" as A\nuse \"lib.qed\" as B\n".into(),
            "ambiguous action mapping for B.User.give: A.User.give has the same method",
        ),
    ] {
        let found = at.methods(&body).unwrap_err();
        assert!(found.contains(error), "{body}{found}");
    }
    for (tag, ignored) in [("", vec![]), ("@ignore\n", vec!["L"])] {
        let plan = at.run("bindings", &format!("{tag}{lib}"), &[]).unwrap();
        let plan: serde_json::Value = serde_json::from_str(&plan).unwrap();
        assert_eq!(plan["ignored"], serde_json::json!(ignored));
    }
    // Without `--resolve`, the place is that of the `use`.
    let plan = at
        .run(
            "bindings",
            &format!("@action(\"grab\", \"Fetch\")\n{lib}"),
            &[],
        )
        .unwrap();
    let plan: serde_json::Value = serde_json::from_str(&plan).unwrap();
    let text = fs::read_to_string(at.0.join("main.qed")).unwrap();
    assert_eq!(
        plan["actions"]["L.grab"]["offset"],
        text.find("use ").unwrap()
    );
    assert_eq!(plan["actions"]["L.grab"]["method"], "Fetch");
    assert_eq!(
        plan["actions"]["L.User.take"]["method"],
        serde_json::Value::Null
    );
}

#[test]
fn adapters_for_actions_of_modules() {
    let at = Folder::new("module-adapters");
    let body = "@action(\"grab\", \"Fetch\")\nuse \"lib.qed\" as L with n = n\nvar n: 0..3 = 3\n";
    let adapter = at.run("bind", body, &[]).unwrap();
    for call in ["Fetch()", "Take()", "Give()"] {
        assert!(adapter.contains(call), "{call}: {adapter}");
    }
    assert!(!adapter.contains("Grab()"), "{adapter}");
    // The names of these two are known though no action of the model has them.
    let named = "@location(\"set.go\")\n@reset(\"Set\")\n@observe(\"Look\")\nmodel \"Jar\"\n";
    at.write("set.go", "package jar\n\ntype Jar struct{ n int }\n\nfunc (j *Jar) Set(x int) {}\nfunc (j *Jar) Look() int { return j.n }\nfunc (j *Jar) Take() bool { return true }\nfunc (j *Jar) Give() bool { return true }\nfunc (j *Jar) Fetch() bool { return true }\n");
    at.write("named.qed", &format!("{named}{body}"));
    let adapter = at.call(&["bind", "named.qed"]).unwrap();
    assert!(
        adapter.contains(".Set(") && adapter.contains(".Look("),
        "{adapter}"
    );
    // Only those that are looked for need a file.
    let own = "@bind(\"Jar\")\nmodel \"Jar\"\nuse \"lib.qed\" as L\nvar n: 0..3 = 3\n@location(\"jar.go\")\naction fetch:\n    n = 1\n";
    at.write("own.qed", own);
    let plan = at.call(&["bindings", "own.qed"]).unwrap();
    assert!(plan.contains("jar.go") && plan.contains("L.grab"), "{plan}");
    let error = at.call(&["bindings", "own.qed", "--resolve"]).unwrap_err();
    assert!(error.contains("missing source for L.User.give"), "{error}");
    fs::remove_file(at.0.join("set.go")).unwrap();
    let prove = at
        .run("prove", body, &["--impl", "Jar", "--action", "L.grab"])
        .unwrap_err();
    assert!(prove.contains("modules"), "{prove}");
}
