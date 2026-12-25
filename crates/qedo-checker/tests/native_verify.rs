use std::{fs, process::Command};
const MODEL: &str = include_str!("../../../examples/bank.qed");
const JAVA: &str = include_str!("../../../examples/attached/Bank.java");
#[test]
fn local_verification() {
    let dir = std::env::temp_dir().join(format!("qedo-native-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    // Names of the variables, so that `reset` is found by its name.
    let source = JAVA
        .replace("alice", "available")
        .replace("int from, int to", "int alice, int bob")
        .replace("= from", "= alice")
        .replace("= to", "= bob")
        .replace("transfer", "pay");
    fs::write(dir.join("Bank.java"), &source).unwrap();
    let model = format!("@location(\"Bank.java\")\n{MODEL}")
        .replace("var alice", "@field(\"available\")\nvar alice")
        .replace(
            "    action transfer",
            "    @bind(\"pay\")\n    @commit(\"return\")\n    action transfer",
        );
    let run = |s: &str, args: &[&str], ok: bool| {
        fs::write(dir.join("model.qed"), s).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_qedo"))
            .current_dir(&dir)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.success(), ok, "{out:?}");
        String::from_utf8(if ok { out.stdout } else { out.stderr }).unwrap()
    };
    let bind = &["bind", "model.qed"];
    // `reset(width, height)` could set anything.
    fs::write(
        dir.join("Bank.java"),
        source.replace("int alice, int bob", "int a, int b"),
    )
    .unwrap();
    assert!(!run(&model, bind, true).contains("target.reset("));
    let actor = model.replace("actor Teller", "@reset(\"reset\")\nactor Teller");
    assert!(run(&actor, bind, true).contains("target.reset("));
    fs::write(dir.join("Bank.java"), &source).unwrap();
    let adapter = run(&model, bind, true);
    assert!(adapter.contains("target.pay(s.intId())") && adapter.contains("target.reset("));
    assert!(!adapter.contains("package Bank;"));
    assert!(run(&model.replace("return", "before"), bind, false).contains("@commit"));
    assert!(run(&model.replace("available", "a.b"), bind, false).contains("identifier"));
    let teller = "actor Teller count 2:\n";
    let own = model.replace(teller, &format!("{teller}    var tired: bool = false\n"));
    assert!(run(&own, bind, false).contains("a variable of an actor"));
    let process = format!("actor Auditor:\n    process:\n        when bob > 0\n\n{teller}");
    let sends = model
        .replace(teller, &format!("channel net: 1..2 max 1\n\n{teller}"))
        .replace("bob += 10\n", "bob += 10\n        send 1 on net\n");
    let error = run(&sends, bind, false);
    assert!(error.contains("unmapped state net, a channel"), "{error}");
    let error = run(&model.replace(teller, &process), bind, false);
    assert!(error.contains("Auditor has a process"), "{error}");
    assert!(
        run(&model, &["bind", "model.qed", "--attach", "missing"], false)
            .contains("cannot combine")
    );
    assert!(
        run(&model, &["attach", "model.qed", "--to", "Bank.java"], false).contains("--resolve")
    );
    let direct = source
        .replace(" reset(", " setup(")
        .replace(" observe(", " read(")
        .replace("private ", "");
    fs::write(dir.join("Bank.java"), &direct).unwrap();
    // Without the usual methods, the adapter reads the fields of their names.
    let fields = run(&model, bind, true);
    for line in [
        "values.put(\"alice\", target.available);",
        "values.put(\"bob\", target.bob);",
        "each test starts with a new Bank",
    ] {
        assert!(fields.contains(line), "{fields}");
    }
    let one = run(&model.replace("var bob", "@ignore\nvar bob"), bind, true);
    assert!(
        one.contains("// Not compared: bob.\n") && !one.contains("target.bob"),
        "{one}"
    );
    // `@field` also decides when it is the name of the variable.
    let own = "int b; int getBob() { return 0; } int bob() { return b; }";
    fs::write(dir.join("Bank.java"), direct.replace("int bob;", own)).unwrap();
    let guessed = run(&model, bind, true);
    assert!(guessed.contains("target.getBob()"), "{guessed}");
    let named = model.replace("var bob", "@field(\"bob\")\nvar bob");
    let named = run(&named, bind, true);
    assert!(named.contains("target.bob()"), "{named}");
    // Methods of the usual names that do something else are left alone. One that
    // sets a fixed state would hide that a new object starts in a wrong one.
    for more in [
        "public void reset() {} public void observe(Runnable r) {}",
        "private void reset(int a, int b) {} void observe() {}",
        "void reset(String why) {} boolean observe() { return true; }",
        "void reset(int width, int height) {} int[] observe() { return null; } int[] observe(int n) { return null; }",
    ] {
        let both = direct.replace("public void setup", &format!("{more} public void setup"));
        fs::write(dir.join("Bank.java"), both).unwrap();
        let code = run(&model, bind, true);
        assert_eq!(code, fields, "{more}");
        run(
            &model.replace("model \"", "@reset(\"reset\")\nmodel \""),
            bind,
            !more.contains("reset(String"),
        );
    }
    // Which value of `observe` belongs to which variable is not known then.
    fs::write(dir.join("Bank.java"), &source).unwrap();
    let both = run(&model.replace("var bob", "@ignore\nvar bob"), bind, false);
    assert!(both.contains("observe can give several values"), "{both}");
    fs::write(dir.join("Bank.java"), &direct).unwrap();
    let none = model.replace("@field(\"available\")", "@ignore");
    let none = none.replace("var bob", "@ignore\nvar bob");
    assert!(run(&none, bind, false).contains("every variable is ignored"));
    let explicit = model.replace(
        "model \"Bank\"",
        "@reset(\"setup\")\n@observe(\"read\")\nmodel \"Bank\"",
    );
    assert!(run(&explicit, bind, true).contains("target.read()"));
    let opts = ["model.qed", "--impl", "Bank", "--action", "Teller.transfer"];
    let mut args = vec!["instrument"];
    args.extend(opts);
    args.extend(["--actor-id", "teller", "-o", "Stage.java"]);
    run(&model, &args, true);
    let copy = fs::read_to_string(dir.join("Stage.java")).unwrap();
    // The name of the model does not have to be one word.
    let words = model.replace("model \"Bank\"", "@bind(\"Bank\")\nmodel \"2 big banks\"");
    args.pop();
    args.push("Words.java");
    run(&words, &args, true);
    assert_eq!(fs::read_to_string(dir.join("Words.java")).unwrap(), copy);
    assert!(copy.contains("this.available +") && copy.contains("\\\"alice\\\""));
    assert_eq!(fs::read_to_string(dir.join("Bank.java")).unwrap(), direct);
    // The action can come from a module, and be named before the actor.
    fs::write(dir.join("all.qed"), MODEL).unwrap();
    let parts = "@location(\"Bank.java\")\nmodel \"Bank\"\nuse \"all.qed\" as All with alice = alice, bob = bob\n@field(\"available\")\nvar alice: 0..30 = 30\nvar bob: 0..30 = 0\n@action(\"transfer\", \"pay\")\nactor Teller count 2 is All.Teller\n";
    args.pop();
    args.push("Parts.java");
    run(parts, &args, true);
    assert_eq!(fs::read_to_string(dir.join("Parts.java")).unwrap(), copy);
    // Or before the `use`.
    let (parts, _) = parts.split_once("@action").unwrap();
    let parts = parts.replace("use ", "@action(\"Teller.transfer\", \"pay\")\nuse ");
    args[5] = "All.Teller.transfer";
    args.pop();
    args.push("Used.java");
    run(&parts, &args, true);
    let used = fs::read_to_string(dir.join("Used.java")).unwrap();
    assert_eq!(used.replace("All.", ""), copy);
    if Command::new("z3").arg("--version").output().is_ok() {
        let mut args = vec!["prove"];
        args.extend(opts);
        run(&model, &args, true);
        run(&words, &args, true);
    }
    fs::write(
        dir.join("bank.ts"),
        "export interface Bank {reset(alice:number, bob:number):void; observe():number[]; pay(t:number):boolean;}",
    )
    .unwrap();
    assert!(run(&model.replace("Bank.java", "bank.ts"), bind, true).contains("\"./bank\""));
    fs::rename(dir.join("bank.ts"), dir.join("my-bank.ts")).unwrap();
    assert!(run(&model.replace("Bank.java", "my-bank.ts"), bind, true).contains("\"./my-bank\""));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_service_gets_the_name_of_the_model_as_one_word() {
    let model = "@location(url=\"http://local\")\nmodel \"My bank \"\n";
    let model = qedo_core::parse(model).model;
    let config = qedo_checker::conform::native::service_config(&model, "http://local");
    assert_eq!(config.unwrap(), "model: My_bank_\n");
}

#[test]
fn service_validation() {
    let cfg = |s: &str| {
        let model = qedo_core::parse(s);
        assert!(!model.has_errors(), "{:?}", model.diagnostics);
        qedo_checker::conform::native::service_config(&model.model, "http://local")
    };
    let base = "@location(url=\"http://local\")\nmodel \"M\"\n";
    assert!(cfg(&format!(
        "{base}@bind(\"POST /x\")\naction go:\n    when true"
    ))
    .unwrap()
    .contains("action.go: /x"));
    let parts = "@action(\"grab\", \"POST /grab\")\n@action(\"In.put\", \"POST /put\")\nuse \"m.qed\" as L\n@action(\"take\", \"POST /take\")\nactor A is L.User:\n    @bind(\"POST /go\")\n    action go:\n        when true\n";
    assert_eq!(
        cfg(&format!("{base}{parts}")).unwrap(),
        "model: M\naction.L.grab: /grab\naction.L.In.put: /put\naction.A.take: /take\naction.A.go: /go\n"
    );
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
        (
            format!("{base}@bind(\"a.go\", \"POST /x\")\nactor A is L.User"),
            "belongs to the model or an action",
        ),
        (
            format!("{base}@ignore\nuse \"m.qed\" as L"),
            "needs every action",
        ),
        (format!("{base}actor A:\n    var x: bool"), "global state"),
        (
            format!("{base}@ignore\nactor A:\n    var x: bool"),
            "needs every action",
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
