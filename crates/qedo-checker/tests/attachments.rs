use std::{fs, path::PathBuf, process::Command};

const MODEL: &str = include_str!("../../../examples/bank.qed");
const TRAIT:&str="trait Bank { fn set(&self,a:i64,b:i64); fn balances(&self)->(i64,i64); fn transfer(&self,teller:u32)->bool; }";
struct Project(PathBuf);
impl Project {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("qedo-attach-{tag}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let p = Self(dir);
        p.write("bank.qed", MODEL);
        p
    }
    fn write(&self, path: &str, text: &str) {
        fs::write(self.0.join(path), text).unwrap();
    }
    fn cli(&self, args: &[&str], ok: bool) -> String {
        let out = Command::new(env!("CARGO_BIN_EXE_qedo"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(if ok { 0 } else { 2 }),
            "{args:?} {out:?}"
        );
        String::from_utf8(if ok { out.stdout } else { out.stderr }).unwrap()
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn unannotated_hosts_match_the_adapters_exercised_by_native_suites() {
    let p = Project::new("hosts");
    let fixtures = [
        ("rs",TRAIT,"crates/qedo-trace/tests/generated/bank.rs"),
        ("kt","interface Bank {\n fun set(a:Int,b:Int)\n fun balances():Pair<Int,Int>\n fun transfer(teller:Int):Boolean\n}\n","libs/jvm/examples/bank-kotlin/src/test/kotlin/bank/KotlinBankBinding.kt"),
        ("java","interface Bank { void set(int a,int b); Snapshot balances(); boolean transfer(int teller); }","libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaBankBinding.java"),
        ("go","package bank\ntype Bank interface { Set(int,int); Balances()(int,int); Transfer(int) bool }\n","libs/go/examples/bank/binding_test.go"),
        ("ts","export interface Bank { set(a:number,b:number):void; balances():[number,number]; transfer(teller:number):boolean; }","web/qedo-trace/examples/binding.ts"),
        ("ts","export abstract class Bank { abstract set(a:number,b:number):void; abstract balances():[number,number]; abstract transfer(teller:number):boolean; }","web/qedo-trace/examples/binding.ts")
    ];
    for (ext, src, expected) in fixtures {
        let source = format!("bank.{ext}");
        p.write(&source, src);
        let mut args = vec![
            "attach",
            "bank.qed",
            "--to",
            &source,
            "--reset",
            if ext == "go" { "Set" } else { "set" },
            "--observe",
            match ext {
                "go" => "Balances",
                "java" => "balances getFirst getSecond",
                _ => "balances",
            },
        ];
        // The others say it in the source, or by the name of the file.
        if matches!(ext, "java" | "kt") {
            args.extend(["--package", "bank"]);
        }
        let config = p.cli(&args, true);
        p.write(
            "bank.attach.yaml",
            &format!("# explicit mapping\n\n{config}"),
        );
        let bind = ["bind", "bank.qed", "--attach", "bank.attach.yaml"];
        let adapter = p.cli(&bind, true);
        let checked = fs::read_to_string(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join(expected),
        )
        .unwrap();
        assert_eq!(adapter.replace("\r\n", "\n"), checked.replace("\r\n", "\n"));
        args.push("--inline");
        let header = p.cli(&args, true);
        p.write("bank.qed", &format!("# Test model\n{header}{MODEL}"));
        p.cli(&["check", "bank.qed"], true);
        assert_eq!(p.cli(&["bind", "bank.qed"], true), adapter);
        assert!(p.cli(&bind, false).contains("exactly one"));
        p.write("bank.qed", MODEL);
        assert_eq!(fs::read_to_string(p.0.join(source)).unwrap(), src);
    }
}

#[test]
fn reject_invalid_and_stale_bindings() {
    let p = Project::new("invalid");
    let src="class Bank { void reset(int alice, int bob){} int[] observe(){return null;} boolean pay(int t){return true;} }";
    p.write("Bank.java", src);
    let config="model: Bank\nhost: Bank\nsource: Bank.java\nstate: alice bob\nreset: reset\nobserve: observe\naction.Teller.transfer: pay\n";
    let bind = ["bind", "bank.qed", "--attach", "bank.attach.yaml"];
    for (from, to, err) in [
        ("pay", "transfer", "missing method"),
        ("pay", "pay()", "invalid"),
        ("Bank.java", "bad:source", "invalid"),
        (
            "alice bob",
            "alice bob()",
            "invalid or duplicate attachment field state",
        ),
        (
            "observe: observe",
            "observe: ",
            "invalid or duplicate attachment field observe",
        ),
        ("pay", "pay\nreset: other", "duplicate"),
        ("state: ", "states: ", "invalid"),
        ("alice bob", "alice", "each"),
        ("host: Bank", "host: Missing", "missing host"),
        ("model: Bank", "model: Other", "expected model"),
        ("reset: reset", "reset", "expected key"),
        (
            "reset: reset",
            "reset: reset\nignore: ",
            "invalid or duplicate attachment field ignore",
        ),
        (
            "reset: reset",
            "reset: reset\nfield.alice: money()",
            "invalid or duplicate attachment field field.alice",
        ),
        (
            "reset: reset",
            "reset: reset\nfield.alice(): money",
            "invalid or duplicate attachment field field.alice()",
        ),
        ("source: Bank.java", "", "missing attachment"),
        ("action.Teller.transfer: pay", "", "expected actions"),
    ] {
        p.write("bank.attach.yaml", &config.replace(from, to));
        assert!(p.cli(&bind, false).contains(err), "{from} -> {to}");
    }
    p.write("bank.attach.yaml", config);
    let mut args = bind.to_vec();
    args.extend(["-o", "Bank.java"]);
    p.cli(&args, false);
    assert_eq!(fs::read_to_string(p.0.join("Bank.java")).unwrap(), src);
    args[5] = "Generated.java";
    p.cli(&args, true);
    assert!(fs::read_to_string(p.0.join("Generated.java"))
        .unwrap()
        .contains("target.pay("));
    p.write(
        "Bank.java",
        &src.replace("void reset", "void pay(){} void reset"),
    );
    assert!(p.cli(&bind, false).contains("ambiguous method"));
    p.write("Bank.java", &src.repeat(2));
    assert!(p.cli(&bind, false).contains("ambiguous host"));
    p.write("Bank.java", "class Bank {");
    assert!(p.cli(&bind, false).contains("cannot parse"));
    for (header, err) in [
        ("# @qedo.attach", "missing # @qedo.end"),
        ("# @qedo.end", "unexpected attachment marker"),
        (
            "# @qedo.attach\n# @qedo.attach",
            "unexpected attachment marker",
        ),
        ("", "exactly one"),
    ] {
        p.write("bank.qed", &format!("{header}\n{MODEL}"));
        assert!(p.cli(&["bind", "bank.qed"], false).contains(err));
    }
}

#[test]
fn discovery_requires_a_standalone_model_and_unique_methods() {
    let p = Project::new("discovery");
    let args = ["attach", "bank.qed", "--to", "bank.go", "--package", "bank"];
    p.write("bank.go", "package bank\ntype Safe struct {}\n");
    assert!(p.cli(&args, false).contains("missing host Bank"));
    p.write("bank.go", "package bank\ntype Bank struct {}\n");
    assert!(p.cli(&args, false).contains("missing method Bank."));
    p.write(
        "bank.go",
        "package bank\ntype Bank struct {}\nfunc (b *Bank) Reset(alice, bob int) {}\n\
         func (b *Bank) Observe() (int, int) { return 0, 0 }\n\
         func (b *Bank) Transfer(id int) error { return nil }\n",
    );
    let config = p.cli(&args, true);
    // `bind` takes structs. Proofs and checkpoints do not.
    p.write("bank.attach.yaml", &config);
    let with = ["bank.qed", "--attach", "bank.attach.yaml"];
    let choice = ["--impl", "Bank", "--action", "Teller.transfer"];
    let bound = p.cli(&[&["bind"], &with[..]].concat(), true);
    assert!(bound.contains("target *Bank"), "{bound}");
    let copy = ["-o", "copy.go", "--actor-id", "clerk"];
    for (command, output) in [("prove", &[][..]), ("instrument", &copy[..])] {
        let error = p.cli(
            &[&[command], &with[..], &choice[..], output].concat(),
            false,
        );
        assert!(
            error.contains("Bank is not an interface"),
            "{command}: {error}"
        );
    }
    // Without the usual methods, `attach` leaves them out, and tests read fields.
    p.write(
        "bank.go",
        "package bank\ntype Bank struct { alice, bob, money int }\n\
         func (b *Bank) Transfer(id int) error { return nil }\n",
    );
    let config = p.cli(&args, true);
    assert!(
        !config.contains("reset") && !config.contains("observe"),
        "{config}"
    );
    // The same for methods of these names that do something else.
    let code = fs::read_to_string(p.0.join("bank.go")).unwrap();
    for reset in ["", "a, c int", "alice, money int", "int, int"] {
        let other =
            format!("func (b *Bank) Reset({reset}) {{}}\nfunc (b *Bank) Observe(f func()) {{}}\n");
        p.write("bank.go", &(code.clone() + &other));
        assert_eq!(p.cli(&args, true), config, "{reset}");
    }
    p.write("bank.attach.yaml", &format!("{config}field.bob: money\n"));
    let bound = p.cli(&[&["bind"], &with[..]].concat(), true);
    assert!(
        bound.contains("{\"alice\": a.target.alice, \"bob\": a.target.money}"),
        "{bound}"
    );
    let config = config.replace("state: alice bob", "ignore: bob");
    p.write("bank.attach.yaml", &config);
    let bound = p.cli(&[&["bind"], &with[..]].concat(), true);
    assert!(bound.contains("// Not compared: bob."), "{bound}");
    let reset = [&args[..], &["--reset", "Start"]].concat();
    let config = p.cli(&args, true);
    assert!(p.cli(&reset, false).contains("missing method Bank.Start"));
    // Proofs need the methods and every variable.
    for (more, wanted) in [
        ("", "missing attachment field reset"),
        (
            "reset: Transfer\nobserve: Transfer\nignore: bob\n",
            "only generated tests can use ignore",
        ),
    ] {
        p.write("bank.attach.yaml", &format!("{config}{more}"));
        let error = p.cli(&[&["prove"], &with[..], &choice[..]].concat(), false);
        assert!(error.contains(wanted), "{error}");
    }
    p.write("bank.go","package bank\ntype Bank interface { Reset(int,int); Observe()(int,int); Transfer(int) bool }\n");
    p.cli(&args, true);
    p.cli(&["attach", "bank.qed"], false);
    assert!(p
        .cli(&["attach", "bank.go", "--to", "bank.go"], false)
        .starts_with("usage:"));
    p.cli(
        &[
            "attach",
            "bank.qed",
            "--to",
            "bank.go",
            "--host",
            "Bank\nsource: file",
        ],
        false,
    );
    p.cli(&["bind", "bank.qed", "--model", "Bank"], false);
    p.cli(&["bind", "bank.qed", "bank.go", "--attach", "extra"], false);
    for name in ["Bank model", "", "2banks"] {
        p.write(
            "bank.qed",
            &MODEL.replace("\"Bank\"", &format!("\"{name}\"")),
        );
        let error = p.cli(&args, false);
        assert!(
            error.contains("name the type with --host, as the model has another name"),
            "{error}"
        );
    }
    let mut named = args.to_vec();
    named.extend(["--host", "Bank"]);
    assert!(p.cli(&named, true).contains("model: Bank_model\n"));
    p.write("bank.qed",&MODEL.replace("done when", "actor Clerk count 2:\n    action transfer:\n        when alice >= 10\n        alice -= 10\n        bob += 10\n\ndone when"));
    assert!(p.cli(&args, false).contains("ambiguous action"));
}

#[test]
fn code_is_bound_to_variables_of_the_main_model() {
    let p = Project::new("modules");
    p.write("Bank.java", "class Bank { void reset(int alice, int bob){} int[] observe(){return null;} boolean pay(int t){return true;} }");
    let config = "model: Bank\nhost: Bank\nsource: Bank.java\nstate: B.alice B.bob\nreset: reset\nobserve: observe\naction.B.Teller.transfer: pay\n";
    p.write("bank.attach.yaml", config);
    let bind = ["bind", "main.qed", "--attach", "bank.attach.yaml"];
    p.write("main.qed", "model \"Bank\"\nuse \"bank.qed\" as B\n");
    let error = p.cli(&bind, false);
    assert!(error.contains("cannot be bound to B.alice"), "{error}");
    let main = "model \"Bank\"
use \"bank.qed\" as B with alice = alice, bob = bob
var alice: 0..30 = 30
var bob: 0..30 = 0
";
    p.write("main.qed", main);
    p.write(
        "bank.attach.yaml",
        &config.replace("B.alice B.bob", "alice bob"),
    );
    let adapter = p.cli(&bind, true);
    let call = "case \"B.Teller.transfer\" -> target.pay(s.intId());";
    assert!(adapter.contains(call), "{adapter}");
    assert!(adapter.contains("// t is the number of the Teller."));
    // The names decide, and the type must hold every number.
    let java = |params: &str| {
        let pay = format!("boolean pay({params}){{return true;}}");
        p.write("Bank.java", &format!("class Bank {{ void reset(int alice, int bob){{}} int[] observe(){{return null;}} {pay} }}"));
    };
    java("int teller, int fee");
    let error = p.cli(&bind, false);
    assert!(error.contains("also takes fee"), "{error}");
    java("byte teller");
    p.write("bank.qed", &MODEL.replace("count 2", "count 128"));
    let error = p.cli(&bind, false);
    assert!(error.contains("cannot hold every value"), "{error}");
    p.write("bank.qed", MODEL);
    // Its parameters too are known by their own names.
    let limited = "action transfer(fee: 0..1, sum: 0..1):";
    p.write("bank.qed", &MODEL.replace("action transfer:", limited));
    java("int sum, int teller, int fee");
    let adapter = p.cli(&bind, true);
    let order = "pay(Math.toIntExact((Long) s.arg(\"B.sum\")), s.intId(), Math.toIntExact((Long) s.arg(\"B.fee\")))";
    assert!(adapter.contains(order), "{adapter}");
    p.write("bank.qed", MODEL);
    let mut prove = vec!["prove", "main.qed", "--attach", "bank.attach.yaml"];
    prove.extend(["--impl", "Bank", "--action", "B.Teller.transfer"]);
    let error = p.cli(&prove, false);
    assert!(error.contains("uses modules"), "{error}");
}

#[test]
fn discovery_leaves_out_a_reset_with_overloads() {
    let p = Project::new("overloads");
    let args = ["attach", "bank.qed", "--to", "Bank.java"];
    let take = "boolean transfer(int teller) { return true; }";
    for (more, left) in [
        ("", &["reset: reset\n", "observe: observe\n"][..]),
        ("private void reset() {}", &["observe: observe\n"]),
        ("private void observe(int n) {}", &["reset: reset\n"]),
    ] {
        p.write("Bank.java", &format!("class Bank {{ int alice, bob; void reset(int alice, int bob) {{}} int[] observe() {{ return null; }} {more} {take} }}"));
        let config = p.cli(&args, true);
        for line in ["reset: reset\n", "observe: observe\n"] {
            assert_eq!(
                config.contains(line),
                left.contains(&line),
                "{more} {config}"
            );
        }
    }
}

#[test]
fn names_of_a_module_come_from_the_main_model() {
    let p = Project::new("module-names");
    p.write(
        "lib.qed",
        "model \"Lib\"\ntype Kid = ana | ben\nvar n: 0..3 = 3\naction give(to: Kid):\n    n = 2\n\
         actor Child in Kid:\n    action take:\n        n = 1\n",
    );
    let code = "// @qedo.model Jar Jar\n// @qedo.action KEY\n\
                class Jar { int n; void take(String child) {} void give(String to) {} }";
    let bind = ["bind", "main.qed", "Jar.java"];
    let main = |kid: &str| {
        let text = format!("model \"Jar\"\n{kid}\nvar n: 0..3 = 3\n");
        p.write("main.qed", &text);
    };
    let advice = "is a name of a module, which code does not know. Declare the type in this \
                  model and give it to the module using `with`";
    main("use \"lib.qed\" as L with n = n");
    for key in ["L.Child.take take", "L.give give"] {
        p.write("Jar.java", &code.replace("KEY", key));
        let error = p.cli(&bind, false);
        assert!(error.contains(&format!("L.ana {advice}")), "{error}");
    }
    main("type Name = ana | ben\nuse \"lib.qed\" as L with n = n, Kid = Name");
    p.write(
        "Jar.java",
        &code.replace("KEY", "L.Child.take take\n// @qedo.action L.give give"),
    );
    let adapter = p.cli(&bind, true);
    for call in [
        "var a0 = (String) s.id()",
        "var a0 = (String) s.arg(\"L.to\")",
    ] {
        assert!(adapter.contains(call), "{adapter}");
    }
}
