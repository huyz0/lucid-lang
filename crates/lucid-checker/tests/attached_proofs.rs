use lucid_checker::conform::{attach::Attachment, proof};
use std::{fs, process::Command};

const MODEL: &str = include_str!("../../../examples/bank.lucid");
const JAVA: &str = include_str!("../../../examples/attached/Bank.java");
const MAPPING: &str = include_str!("../../../examples/attached/bank.attach.yaml");
const KEY: &str = "Teller.transfer";

fn project(
    text: &str,
    src: &str,
    lang: &str,
) -> Result<
    (
        lucid_checker::conform::project::Project,
        lucid_checker::ir::Model,
    ),
    String,
> {
    let parsed = lucid_core::parse(text);
    assert!(!parsed.has_errors());
    let m = lucid_checker::compile::compile(text, &parsed.model)
        .unwrap()
        .remove(0);
    let mut cfg = MAPPING.replace("attached/Bank.java", &format!("Bank.{lang}"));
    if matches!(lang, "go" | "ts") {
        cfg.push_str("\npackage: bank\n");
    }
    let project = Attachment::parse(&cfg)?.project(
        text.into(),
        &m,
        format!("Bank.{lang}").into(),
        src.into(),
    )?;
    Ok((project, m))
}

fn lower(text: &str, src: &str, lang: &str, ty: &str) -> Result<proof::Obligations, String> {
    proof::generate_for_project(&project(text, src, lang)?.0, ty, KEY)
}

#[test]
fn direct_actions_have_sequential_obligations() {
    let fixtures=[
        ("java","Bank",JAVA),
        ("ts","Bank","class Bank {reset(){} observe(){} transfer(t:number){if(this.alice<10)return false;this.alice-=10;this.bob+=10;return true;}}"),
        ("kt","Bank","class Bank {\n fun reset() {}\n fun observe() {}\n fun transfer(t:Int):Boolean {\n if(this.alice<10) return false\n this.alice-=10\n this.bob+=10\n return true\n }\n}\n"),
        ("rs","Ledger","trait Bank {fn reset(&mut self);fn observe(&self);fn transfer(&mut self,t:u32)->bool;} impl Bank for Ledger { fn transfer(&mut self,t:u32)->bool { if self.alice<10 {return false;} self.alice-=10;self.bob+=10;true } }"),
        ("go","Ledger","package bank\ntype Bank interface {reset();observe();transfer(int) bool}\nfunc (b *Ledger) transfer(t int) bool {if b.alice<10{return false};b.alice-=10;b.bob+=10;return true}\n"),
    ];
    for (lang, ty, src) in fixtures {
        let (p, m) = project(MODEL, src, lang).unwrap();
        let copy = lucid_checker::conform::instrument::attached(
            &p,
            &m,
            ty,
            KEY,
            Some(if lang == "java" { "teller" } else { "t" }),
        )
        .unwrap();
        let marker = match lang {
            "rs" => "::std::eprintln!",
            "go" => "println(",
            "ts" => "console.error(",
            _ => "java.lang.System.err.println(",
        };
        assert_eq!(copy.matches(marker).count(), 1);
        assert!(copy.contains(match lang {
            "rs" => "self.bob,",
            "go" => "b.bob,",
            _ => "this.bob +",
        }));
        assert!(copy.contains("Teller"));
        assert_eq!(
            lucid_checker::conform::instrument::attached(&p, &m, ty, "Missing", None).unwrap_err(),
            "unbound action Missing"
        );
        let plan = lower(MODEL, src, lang, ty).unwrap_or_else(|err| panic!("{lang}: {err}"));
        assert!(plan.scope.contains("Sequential"));
        assert_eq!(
            plan.queries.iter().map(|q| q.label).collect::<Vec<_>>(),
            ["initial-domain", "guard", "update"]
        );
        assert_eq!(
            plan.sites.iter().map(|s| s.role).collect::<Vec<_>>(),
            ["guard", "write", "write", "return"]
        );
        let update = &plan.queries[2].smt;
        assert!(update.contains("expected_bob () Int (+ pre_bob 10)"));
        assert!(update.contains("expected_alice () Int (- pre_alice 10)"));
        assert!(update.contains("actual_alice () Int (+ pre_alice (- 10))"));
        if lang == "go" {
            assert!(lower(MODEL, &src.replace("*Ledger", "Ledger"), lang, ty).is_err());
        }
        if lang == "rs" {
            let copy = src.replace("&mut self,t", "mut self,t");
            assert!(lower(MODEL, &copy, lang, ty)
                .err()
                .unwrap()
                .contains("&mut self"));
        }
    }
    let changed = MODEL.replace("bob += 10", "bob = 30 - alice");
    let plan = lower(&changed, JAVA, "java", "Bank").unwrap();
    assert!(plan.queries[2]
        .smt
        .contains("expected_bob () Int (- 30 (- pre_alice 10))"));
    for s in [
        JAVA.replace("this.bob +=", "this.alice +="),
        JAVA.replace("return true;", "reset(1,2); return true;"),
        JAVA.replace("this.alice <", "alice <"),
    ] {
        assert!(lower(MODEL, &s, "java", "Bank").is_err());
    }
    for s in [
        MODEL.replace(
            "alice -= 10",
            "alice += 31\n        alice -= 31\n        alice -= 10",
        ),
        MODEL.replace("when alice >= 10", "when true\n        when alice >= 10"),
        MODEL.replace("when alice >= 10", "when alice >= 10\n        let tmp = 10"),
    ] {
        assert!(lower(&s, JAVA, "java", "Bank").is_err());
    }
}

#[test]
fn cli_sidecar_and_header_prove_and_refute() {
    let dir = std::env::temp_dir().join(format!("proof-attach-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let cfg = MAPPING.replace("attached/Bank.java", "Bank.java");
    fs::write(dir.join("bank.attach.yaml"), &cfg).unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_lucid"))
            .current_dir(&dir)
            .args(["prove", "--impl", "Bank", "--action", KEY])
            .args(args)
            .output()
            .unwrap()
    };
    let solver = Command::new("z3").arg("-version").output().is_ok();
    for inline in [true, false] {
        let mut args = vec!["bank.lucid"];
        let text = if inline {
            let body = cfg.lines().map(|l| format!("# {l}\n")).collect::<String>();
            format!("# @lucid.attach\n{body}# @lucid.end\n{MODEL}")
        } else {
            args.extend(["--attach", "bank.attach.yaml"]);
            MODEL.into()
        };
        fs::write(dir.join("bank.lucid"), &text).unwrap();
        for (src, label) in [
            (JAVA.to_string(), "PROVED Bank"),
            (JAVA.replace("< 10", "<= 10"), "COUNTEREXAMPLE guard"),
            (JAVA.replace("+= 10", "+= 9"), "COUNTEREXAMPLE update"),
            (
                JAVA.replace("return true", "return false"),
                "COUNTEREXAMPLE refusal-after-write",
            ),
        ] {
            fs::write(dir.join("Bank.java"), &src).unwrap();
            let result = run(&args);
            let out = String::from_utf8(result.stdout).unwrap();
            assert!(out.contains("Sequential"), "{:?}", result.stderr);
            if solver {
                assert!(out.contains(label), "{out}");
                assert_eq!(result.status.success(), src == JAVA);
            }
            assert_eq!(fs::read_to_string(dir.join("Bank.java")).unwrap(), src);
            assert_eq!(fs::read_to_string(dir.join("bank.lucid")).unwrap(), text);
        }
    }
    for args in [
        vec!["bank.lucid", "--compiler"],
        vec!["bank.lucid", "--model", "Bank"],
        vec!["Bank.java", "--attach", "bank.attach.yaml"],
    ] {
        assert!(run(&args).stderr.starts_with(b"usage:"));
    }
    assert!(String::from_utf8_lossy(&run(&["bank.lucid"]).stderr).contains("exactly one"));
    fs::remove_dir_all(dir).unwrap();
}
