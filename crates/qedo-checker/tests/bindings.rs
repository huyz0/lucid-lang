//! Cross-language fixtures also protect the checked-in adapters against drift.
use qedo_checker::{
    compile,
    conform::{
        bind, instrument,
        jsonv::Json,
        testgen::{generate_cases, Cover},
    },
    ir::Model,
};
use std::{fs, path::Path, process::Command};

const BANK: &str = include_str!("../../../examples/bank.qed");
const SOURCE: &str = include_str!("../../qedo-trace/tests/bank.rs");

fn model(src: &str) -> Model {
    let parsed = qedo_core::parse(src);
    assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
    compile::compile(src, &parsed.model).unwrap().remove(0)
}

#[test]
fn example_bindings_are_current() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (model, src, out) in [
        (
            "examples/wallet.qed",
            "crates/qedo-trace/wallet/wallet.rs",
            "crates/qedo-trace/wallet/binding.rs",
        ),
        (
            "examples/wallet.qed",
            "libs/go/examples/wallet/wallet.go",
            "libs/go/examples/wallet/binding_test.go",
        ),
        (
            "examples/wallet.qed",
            "web/qedo-trace/wallet/wallet.ts",
            "web/qedo-trace/wallet/binding.ts",
        ),
        (
            "examples/wallet.qed",
            "libs/jvm/examples/bank-kotlin/src/main/kotlin/wallet/Wallet.kt",
            "libs/jvm/examples/bank-kotlin/src/test/kotlin/wallet/KotlinWalletBinding.kt",
        ),
        (
            "examples/wallet.qed",
            "libs/jvm/examples/bank-kotlin/src/test/java/wallet/Pocket.java",
            "libs/jvm/examples/bank-kotlin/src/test/java/wallet/JavaPocketBinding.java",
        ),
        (
            "examples/stand.qed",
            "crates/qedo-trace/stand/stand.rs",
            "crates/qedo-trace/stand/binding.rs",
        ),
        (
            "examples/stand.qed",
            "libs/go/examples/stand/stand.go",
            "libs/go/examples/stand/binding_test.go",
        ),
        (
            "examples/stand.qed",
            "web/qedo-trace/stand/stand.ts",
            "web/qedo-trace/stand/binding.ts",
        ),
        (
            "examples/stand.qed",
            "libs/jvm/examples/bank-kotlin/src/main/kotlin/stand/Stand.kt",
            "libs/jvm/examples/bank-kotlin/src/test/kotlin/stand/KotlinStandBinding.kt",
        ),
        (
            "examples/stand.qed",
            "libs/jvm/examples/bank-kotlin/src/test/java/stand/Booth.java",
            "libs/jvm/examples/bank-kotlin/src/test/java/stand/JavaBoothBinding.java",
        ),
        (
            "examples/bank.qed",
            "crates/qedo-trace/tests/bank.rs",
            "crates/qedo-trace/tests/generated/bank.rs",
        ),
        (
            "examples/bank.qed",
            "libs/go/examples/bank/bank.go",
            "libs/go/examples/bank/binding_test.go",
        ),
        (
            "examples/bank.qed",
            "web/qedo-trace/examples/bank.ts",
            "web/qedo-trace/examples/binding.ts",
        ),
        (
            "examples/bank.qed",
            "libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/Bank.kt",
            "libs/jvm/examples/bank-kotlin/src/test/kotlin/bank/KotlinBankBinding.kt",
        ),
        (
            "examples/bank.qed",
            "libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaBankTest.java",
            "libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaBankBinding.java",
        ),
    ] {
        let run = Command::new(env!("CARGO_BIN_EXE_qedo"))
            .current_dir(&root)
            .args(["bind", model, src])
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        assert_eq!(
            String::from_utf8(run.stdout).unwrap().replace("\r\n", "\n"),
            fs::read_to_string(root.join(out))
                .unwrap()
                .replace("\r\n", "\n"),
            "regenerate {out} with sh examples/bind-bank.sh"
        );
    }
}

#[test]
fn rejects_bad_contracts_before_emitting_source() {
    let m = model(BANK);
    for (from, to) in [
        ("model Bank", "model Other"),
        ("state alice bob", "state bob bob"),
        ("reset set", "reset bad()"),
        ("observe balances", "observe balances value"),
        ("Teller.transfer", "Teller.typo"),
        ("// @qedo.reset", "// reset"),
        ("state alice bob", "state alice extra"),
        ("reset set", "reset set\n// @qedo.reset set"),
        (
            "action Teller.transfer transfer",
            "action Teller.transfer transfer\n// @qedo.action Teller.transfer other",
        ),
    ] {
        assert!(
            bind::generate(&m, "rs", &SOURCE.replace(from, to)).is_err(),
            "{to}"
        );
    }
    for lang in ["go", "ts", "invalid"] {
        assert!(bind::generate(&m, lang, SOURCE).is_err());
    }
    let boolean=model("model \"Bank\"\nvar alice: bool = true\nvar bob: bool = false\naction flip:\n    alice = not alice\n");
    let source = format!(
        "// @qedo.package bank\n{}",
        qedo_checker::conform::project::load(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../qedo-trace/tests/bank.rs"),
            Some("Bank"),
        )
        .unwrap()
        .bindings
        .replace("Teller.transfer", "flip")
    );
    for (lang, cast) in [
        ("rs", "as_bool()"),
        ("kt", "as Boolean"),
        ("java", "(boolean)"),
        ("ts", "as boolean"),
        ("go", ".(bool)"),
    ] {
        assert!(bind::generate(&boolean, lang, &source)
            .unwrap()
            .contains(cast));
    }
    let unbounded = model(&BANK.replace("0..30", "int"));
    bind::generate(&unbounded, "rs", SOURCE).unwrap();
    let wide = model(&BANK.replace("0..30", "0..3000000000"));
    assert!(bind::generate(&wide, "go", &source)
        .unwrap_err()
        .contains("32-bit"));
}

#[test]
fn probes_are_isolated_and_preserve_the_pre_state() {
    let m = model(BANK);
    let generate = |max| generate_cases(&m, Cover::Transitions, max, true);
    assert!(generate(3).is_err());
    assert!(generate(5).is_err());
    let file = generate(6).unwrap();
    let Some(Json::Arr(cases)) = file.doc.get("tests") else {
        panic!()
    };
    assert_eq!(cases.len(), 6);
    for (i, t) in cases.iter().enumerate() {
        let Some(Json::Arr(steps)) = t.get("steps") else {
            panic!()
        };
        let (last, prefix) = steps.split_last().unwrap();
        assert!(prefix.iter().all(|s| s.get("refuse").is_none()));
        if i < 4 {
            assert!(last.get("refuse").is_none());
            continue;
        }
        assert_eq!(last.get("refuse"), Some(&Json::Bool(true)));
        assert_eq!(last.get("id"), Some(&Json::Int(i as i64 - 3)));
        assert_eq!(last.get("state"), prefix.last().unwrap().get("state"));
        assert_eq!(last.get("state").unwrap().get("alice"), Some(&Json::Int(0)));
    }
    let limited = model(include_str!("cases/limits.qed"));
    assert!(generate_cases(&limited, Cover::Transitions, 100, true).is_err());
}

#[test]
fn multiple_actions_including_a_permanently_disabled_one() {
    let m=model("model \"Counter\"\nvar n: 0..1 = 0\naction up:\n    when n == 0\n    n += 1\naction stopHere:\n    when n > 1\n    n = 0\n");
    let source="// @qedo.model Counter Counter\n// @qedo.state n\n// @qedo.reset reset\n// @qedo.observe value\n// @qedo.action up increment\n// @qedo.action stopHere stopHere";
    let code = bind::generate(&m, "java", source).unwrap();
    assert!(code.contains("target.increment()") && code.contains("target.stopHere()"));
    assert!(code.contains("snapshot[0]"));
    let file = generate_cases(&m, Cover::Transitions, 10, true).unwrap();
    assert_eq!(file.names.len(), 4);
    assert_eq!(file.doc.text().matches("\"refuse\":true").count(), 3);
}

#[test]
fn instrumented_sources_are_current() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for src in [
        "crates/qedo-trace/tests/bank/racy.rs",
        "libs/go/examples/bank/racy.go",
        "web/qedo-trace/examples/racy-bank.ts",
        "libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/RacyBank.kt",
        "libs/jvm/examples/bank-kotlin/src/test/java/bank/RacyJavaBank.java",
        "crates/qedo-trace/examples/bank.rs",
        "crates/qedo-trace/tests/bank.rs",
        "libs/go/examples/bank/bank.go",
        "web/qedo-trace/examples/bank.ts",
        "libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/Bank.kt",
        "libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaBankTest.java",
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_qedo"))
            .current_dir(&root)
            .args(["instrument", "examples/bank.qed", src, "--check"])
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{src}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
}

#[test]
fn trace_sites_validate_bindings_and_refresh_in_place() {
    let m = model(BANK);
    let source = "if ok {\r\n    // @qedo.commit Teller.transfer log id alice=account.a\r\n}\r\n";
    for lang in ["go", "rs", "ts", "kt", "java"] {
        let code = instrument::generate(&m, lang, source).unwrap();
        assert!(code.contains("(\"Teller\", id)"));
        assert!(code.contains("(\"alice\", account.a)"));
        assert!(code.contains("(\"bob\", bob)"));
        assert!(!code.replace("\r\n", "").contains('\n'));
        assert_eq!(code, instrument::generate(&m, lang, &code).unwrap());
        let updated = instrument::generate(
            &m,
            lang,
            &code.replace("alice=account.a", "alice=account.other"),
        )
        .unwrap();
        assert!(!updated.contains("account.a"));
        assert_eq!(updated.matches("qedo:generated").count(), 1);
    }
    for body in [
        "Teller.missing log id",
        "Teller.transfer log",
        "Teller.transfer log id x=other",
        "Teller.transfer log id alice=x alice=y",
        "Teller.transfer log id alice=call()",
        "Teller.transfer log id alice=b.0",
        "Teller.transfer log() id",
        "Teller.transfer log id missing",
        "",
    ] {
        let invalid = format!("code\n// @qedo.commit {body}\n");
        assert!(instrument::generate(&m, "java", &invalid)
            .unwrap_err()
            .contains("line 2"));
    }
    assert!(instrument::generate(&m, "rs", "old(); // qedo:generated").is_err());
    assert!(instrument::generate(&m, "rs", "no markers").is_err());
    let broken = "// @qedo.commit Teller.transfer log id\nlog // qedo:begin\n";
    assert!(instrument::generate(&m, "rs", broken).is_err());
    assert!(instrument::generate(&m, "rs", &format!("{broken}do_work();")).is_err());
}

#[test]
fn instrument_top_level_and_single_actor_actions() {
    let m = model(
        "var n: 0..1 = 0\naction clear:\n    n = 0\nactor Agent:\n    action raiseValue:\n        n = 1\n",
    );
    let source = "// @qedo.commit clear tr\n// @qedo.commit Agent.raiseValue tr";
    for (lang, method) in [
        ("go", "Single"),
        ("rs", "single"),
        ("kt", "actor"),
        ("ts", "actor"),
        ("java", "actor"),
    ] {
        let out = instrument::generate(&m, lang, source).unwrap();
        assert!(out.contains(&format!(".{method}(\"Agent\")")));
        assert_eq!(out.matches("qedo:generated").count(), 2);
        assert_eq!(out.matches("\"Agent\"").count(), 1);
    }
}

#[test]
fn checkpoint_markers_are_portable_and_idempotent() {
    let m = model(BANK);
    for (lang, call) in [
        ("java", "tr.checkpoint(id);"),
        ("kt", "tr.checkpoint(id)"),
        ("rs", "tr.checkpoint(id);"),
        ("go", "tr.Checkpoint(id)"),
        ("ts", "await tr.checkpoint(id);"),
    ] {
        let src = "// @qedo.yield tr id\n";
        let out = instrument::generate(&m, lang, src).unwrap();
        assert_eq!(out, format!("{src}{call} // qedo:generated\n"));
        assert_eq!(instrument::generate(&m, lang, &out).unwrap(), out);
    }
    for src in [
        "// @qedo.yield tr",
        "// @qedo.yield tr id()",
        "// @qedo.yield",
    ] {
        assert!(instrument::generate(&m, "go", src).is_err());
    }
}

#[test]
fn instrumentation_only_refreshes_selected_sections() {
    let m = model(BANK);
    let prefix = "// @qedo.model Other\n// @qedo.commit unrelated tr\n";
    let body = "  // @qedo.model Bank Bank\n// @qedo.commit Teller.transfer log id\n";
    let suffix = "// @qedo.part OtherPart\n// @qedo.yield invalid\n";
    for lang in ["java", "kt", "go", "rs", "ts"] {
        let input = format!("{prefix}{body}{suffix}");
        let updated = instrument::generate(&m, lang, &input).unwrap();
        assert!(updated.starts_with(prefix));
        assert!(updated.ends_with(suffix));
        assert_eq!(updated.matches("qedo:generated").count(), 1);
        assert_eq!(updated, instrument::generate(&m, lang, &updated).unwrap());
    }
}

const SINGLE: &str = "// @qedo.model Switch Relay
// @qedo.state lit
// @qedo.reset reset
// @qedo.observe value
// @qedo.action flip toggle";

#[test]
fn adapters_require_one_complete_binding_per_member() {
    let m = model("model \"Switch\"\nvar lit: bool = true\naction flip:\n    lit = not lit\n");
    let source = format!("// @qedo.package demo\n{SINGLE}");
    for line in source.lines() {
        let without = source.replace(line, "");
        assert!(
            bind::generate(&m, "ts", &without).is_err(),
            "missing {line}"
        );
        let twice = source.replace(line, &format!("{line}\n{line}"));
        assert!(
            bind::generate(&m, "ts", &twice).is_err(),
            "duplicate {line}"
        );
    }
    for (original, invalid) in [
        ("Relay", "1Relay"),
        ("demo", "demo..sub"),
        ("demo", "a-b"),
        ("reset reset", "reset reset()"),
        ("observe value", "observe value!"),
        ("observe value", "observe value get()"),
        ("state lit", "state lit lit"),
        ("state lit", "state missing"),
        ("state lit", "state"),
        ("flip toggle", "flip toggle()"),
        ("flip toggle", "wrong toggle"),
        ("flip toggle", "flip() toggle"),
    ] {
        assert!(
            bind::generate(&m, "ts", &source.replace(original, invalid)).is_err(),
            "{invalid}"
        );
    }
    let getters = source.replace("observe value", "observe value getLit");
    assert!(bind::generate(&m, "java", &getters)
        .unwrap()
        .contains("snapshot.getLit()"));

    assert!(bind::generate(&m, "java", &getters.replace("getLit", "getLit more")).is_err());
    for lang in ["go", "kt", "ts", "rs"] {
        assert!(bind::generate(&m, lang, &getters).is_err());
    }
    for (lang, observation) in [
        ("kt", "val v0 = target.value()"),
        ("rs", "let v0 = self.0.value();"),
        ("ts", "const [v0] = this.target.value();"),
        ("go", "v0 := a.target.value()"),
    ] {
        assert!(
            bind::generate(&m, lang, &source)
                .unwrap()
                .contains(observation),
            "{lang}"
        );
    }
    for lang in ["kt", "java"] {
        assert!(!bind::generate(&m, lang, SINGLE)
            .unwrap()
            .contains("package "));
    }
    assert!(bind::generate(&m, "go", &source.replace("demo", "demo.sub")).is_err());
    assert!(
        bind::generate(&m, "java", &source.replace("demo", "demo.sub"))
            .unwrap()
            .contains("package demo.sub;")
    );
}

#[test]
fn schedule_limits_and_sampling_are_exact() {
    use qedo_checker::conform::schedules::{plans, Mode};
    let bank = model(BANK);
    let run = |points, max, mode| plans(&bank, "Teller.transfer", points, max, mode);
    assert_eq!(run(0, 2, Mode::All).unwrap(), ["1,2", "2,1"]);
    assert_eq!(
        run(1, 6, Mode::All).unwrap(),
        ["1,1,2,2", "1,2,1,2", "1,2,2,1", "2,1,1,2", "2,1,2,1", "2,2,1,1"]
    );
    assert!(run(1, 5, Mode::All).is_err());
    for (draws, max, ok) in [
        (0, 2, false),
        (1, 0, false),
        (1, 1, true),
        (2, 1, false),
        (2, 3, true),
    ] {
        assert_eq!(run(1, max, Mode::Sample { draws, seed: 12 }).is_ok(), ok);
    }
    let sampled = run(127, 1, Mode::Sample { draws: 1, seed: 7 }).unwrap();
    assert_eq!(sampled[0].split(',').count(), 256);
    assert_eq!(run(127, 1, Mode::Replay(&sampled[0])).unwrap(), sampled);
    assert!(run(128, 1, Mode::Sample { draws: 1, seed: 7 }).is_err());
    assert!(run(usize::MAX, 1, Mode::All).is_err());
    assert!(run(0, 0, Mode::Replay("1,2")).is_err());
    for bad in ["01,2", "+1,2", "1,1", "2", "x,2"] {
        assert!(run(0, 2, Mode::Replay(bad)).is_err());
    }
    let samples = run(
        1,
        100,
        Mode::Sample {
            draws: 100,
            seed: 7,
        },
    )
    .unwrap();
    assert_eq!(samples.len(), 6);
    // SplitMix64 seed 0 keeps the original order on the first draw.
    assert_eq!(
        run(0, 1, Mode::Sample { draws: 1, seed: 0 }).unwrap(),
        ["1,2"]
    );
    assert_eq!(
        run(
            0,
            100,
            Mode::Sample {
                draws: 100,
                seed: 7
            }
        )
        .unwrap()
        .len(),
        2
    );
    assert_eq!(
        samples,
        run(
            1,
            100,
            Mode::Sample {
                draws: 100,
                seed: 7
            }
        )
        .unwrap()
    );
}
#[test]
fn damaged_generated_chains_do_not_consume_user_code() {
    let m = model(BANK);
    for (text, msg) in [
        ("log // qedo:begin", "orphaned"),
        ("// @qedo.yield", "missing action"),
        ("// @qedo.commit", "missing action"),
    ] {
        assert!(instrument::generate(&m, "rs", text)
            .unwrap_err()
            .contains(msg));
    }
    for line in [".actor(id", ".actor(id); call()", ".other()"] {
        let src =
            format!("// @qedo.yield tr id\ntr // qedo:begin\n{line}\n.emit(); // qedo:generated\n");
        assert!(instrument::generate(&m, "rs", &src)
            .unwrap_err()
            .contains("unexpected code"));
    }
}

#[test]
fn arguments_follow_the_actor_id_in_the_order_of_the_model() {
    let m = model(
        "model \"Jar\"\nvar n: 0..9 = 0\nactor Child count 2:\n    \
         action put(b: 0..3, a: bool):\n        n = b if a else 0\n\
         action shake:\n    n = 0\n",
    );
    let source = "// @qedo.package jar\n// @qedo.model Jar Jar\n// @qedo.state n\n\
                  // @qedo.reset reset\n// @qedo.observe see\n\
                  // @qedo.action Child.put put\n// @qedo.action shake shake";
    for (lang, call) in [
        (
            "go",
            r#"put(s.IntID(), int(s.Arg("b").(float64)), s.Arg("a").(bool))"#,
        ),
        (
            "java",
            r#"put(s.intId(), Math.toIntExact((Long) s.arg("b")), (boolean) s.arg("a"))"#,
        ),
        (
            "kt",
            r#"val a0 = s.intId(); val a1 = Math.toIntExact(s.arg("b") as Long); val a2 = s.arg("a") as Boolean; "#,
        ),
        (
            "ts",
            r#"const a0 = s.id as number; const a1 = arg(s, "b") as number; const a2 = arg(s, "a") as boolean; "#,
        ),
        (
            "rs",
            r#"s.arg("b")?.as_i64().ok_or("expected a number")?, s.arg("a")?.as_bool().ok_or("expected true or false")?)"#,
        ),
    ] {
        let code = bind::generate(&m, lang, source).unwrap();
        assert!(code.contains(call), "{lang}: {code}");
        assert!(code.contains("shake()"), "{lang}: {code}");
    }
    // TypeScript often runs without a check of the types, so what a method
    // returns is looked at if its declaration was not found.
    let declared = format!("{source}\ninterface Jar {{ put(id: number, b: number, a: boolean): boolean; shake(): boolean }}");
    let code = bind::generate(&m, "ts", &declared).unwrap();
    assert!(code.contains(r#"put(s.id as number, arg(s, "b") as number, arg(s, "a") as boolean)"#));
    assert!(!code.contains("attempt("), "{code}");
}

#[test]
fn arguments_of_other_kinds_are_refused_by_name() {
    let generate = |ty: &str| {
        let m = model(&format!(
            "model \"Jar\"\ntype Mood = Calm | Wild\nvar n: 0..9 = 0\naction put(k: {ty}):\n    n = 1\n"
        ));
        bind::generate(
            &m,
            "java",
            "// @qedo.model Jar Jar\n// @qedo.state n\n// @qedo.reset reset\n\
             // @qedo.observe see\n// @qedo.action put put",
        )
    };
    for ty in ["bool", "-2147483648..-2147483647", "2147483646..2147483647"] {
        assert!(generate(ty).is_ok(), "{ty}");
    }
    for ty in [
        "Mood",
        "2147483647..2147483648",
        "(bool, bool)",
        "0..1 or none",
    ] {
        let error = generate(ty).unwrap_err();
        assert!(
            error.starts_with("put: the parameter k must be"),
            "{ty}: {error}"
        );
    }
    assert_eq!(
        generate("bool, k: bool").unwrap_err(),
        "put: two parameters are called k; give them different names"
    );
}

/// The adapter for a type `Jar`, whose method `put` is declared like this.
fn put(lang: &str, declaration: &str) -> Result<String, String> {
    let m = model("model \"Cookie jar\"\nvar n: 0..9 = 0\naction put(k: 1..2):\n    n = k\n");
    let source = "// @qedo.model Cookie_jar Jar\n// @qedo.state n\n// @qedo.reset reset\n\
                  // @qedo.observe see\n// @qedo.action put put\n// @qedo.package jars\n";
    bind::generate(&m, lang, &format!("{source}{declaration}"))
}

/// What the adapter does for the action `put`.
fn call(lang: &str, declaration: &str) -> String {
    let code = put(lang, declaration).unwrap();
    let from = code.find("\"put\"").expect(&code);
    let to = code[from..]
        .find("unknown action")
        .or(code[from..].find("nknown"));
    let to = to.or(code[from..].find("default ->")).unwrap();
    code[from..from + to].to_owned()
}

#[test]
fn refusals_follow_the_declared_result() {
    let go = |result: &str| {
        let source =
            format!("type Jar struct{{}}\nfunc (j *Jar) put(k int) {result} {{ panic(0) }}");
        call("go", &source)
    };
    let arg = "int(s.Arg(\"k\").(float64))";
    assert!(go("bool").contains(&format!("\n\t\taccepted = a.target.put({arg})\n")));
    let error = go("error");
    assert!(error.contains(&format!("\n\t\terr := a.target.put({arg})\n")));
    assert!(error.contains("refused enabled action: %w"), "{error}");
    assert!(error.contains("\n\t\taccepted = err == nil\n"), "{error}");
    assert!(!error.contains("ok"), "{error}");
    assert!(go("(int, Coin, error)").contains("\n\t\t_, _, err := a.target.put("));
    let unseen = "// The model does not check: ";
    let value = go("(int, bool)");
    assert!(value.contains(&format!(
        "\n\t\t{unseen}int.\n\t\t_, accepted = a.target.put("
    )));
    assert!(!go("bool").contains(unseen) && !error.contains(unseen));
    let both = go("(bool, error)");
    assert!(both.contains("\n\t\tok, err := a.target.put("), "{both}");
    assert!(
        both.contains("if ok && err != nil {\n\t\t\treturn"),
        "{both}"
    );
    assert!(
        both.contains("if err != nil && !s.Refuse {\n\t\t\treturn"),
        "{both}"
    );
    assert!(both.contains("\n\t\taccepted = ok\n"), "{both}");
    assert!(go("(int, bool, error)").contains("\n\t\t_, ok, err := a.target.put("));
    for silent in ["", "int"] {
        let code = go(silent);
        assert!(code.contains("only the state is compared.\n\t\ta.target.put("));
        assert!(code.contains("\n\t\taccepted = !s.Refuse\n"), "{code}");
    }

    let rust = |result: &str| {
        let source = format!("struct Jar;\nimpl Jar {{ fn put(&mut self, k: i64) {result} {{}} }}");
        call("rs", &source).replace("s.arg(\"k\")?.as_i64().ok_or(\"expected a number\")?", "k")
    };
    assert!(rust("-> bool").starts_with("\"put\" => self.0.put(k),\n"));
    // The code can have a `Result` of its own, which hides the usual one.
    let own = "type Result<T> = std::io::Result<T>; struct Jar;";
    assert!(put("rs", own)
        .unwrap()
        .contains(" -> std::result::Result<(), String> {"));
    assert!(rust("-> Result<(), Full>").starts_with("\"put\" => self.0.put(k).is_ok(),\n"));
    assert!(rust("-> Option<i64>").starts_with("\"put\" => self.0.put(k).is_some(),\n"));
    for (result, seen) in [
        ("bool", true),
        ("Result<(), Full>", true),
        ("Option<i64>", false),
    ] {
        let source =
            format!("struct Jar;\nimpl Jar {{ fn put(&mut self, k: i64) -> {result} {{}} }}");
        assert_eq!(
            put("rs", &source).unwrap().contains(unseen),
            !seen,
            "{result}"
        );
    }
    let value = "struct Jar;\nimpl Jar { fn put(&mut self, k: i64) -> Result<u8, Full> {} }";
    assert!(put("rs", value).unwrap().contains(unseen));
    assert!(rust("-> Result<bool, Full>")
        .starts_with("\"put\" => matches!(self.0.put(k), Ok(true)),\n"));
    let silent = rust("");
    assert!(
        silent.contains("                self.0.put(k);\n"),
        "{silent}"
    );
    assert!(silent.contains("                !s.refuse\n"), "{silent}");
}

#[test]
fn exceptions_are_refusals_only_without_a_boolean_result() {
    let boolean = put("java", "class Jar { boolean put(int k) { return true; } }").unwrap();
    assert!(boolean.contains("public void run(Step s) {"), "{boolean}");
    assert!(!boolean.contains("attempt"), "{boolean}");
    let throws = put(
        "java",
        "class Jar { boolean put(int k) throws Full { return true; } }",
    );
    let throws = throws.unwrap();
    assert!(throws.contains("public void run(Step s) throws Exception {"));
    assert!(!throws.contains("attempt"), "{throws}");
    let java = put("java", "class Jar { void put(int k) {} }").unwrap();
    assert!(java.contains("public void run(Step s) throws Exception {"));
    assert!(java.contains(
        "case \"put\" -> { var a0 = Math.toIntExact((Long) s.arg(\"k\")); \
         yield attempt(s, false, () -> target.put(a0)); }"
    ));
    assert!(
        java.contains("boolean attempt(Step s, boolean value, JarCall call)"),
        "{java}"
    );

    let kotlin = put("kt", "class Jar { fun put(k: Int) {} }").unwrap();
    assert!(kotlin.contains(
        "\"put\" -> { val a0 = Math.toIntExact(s.arg(\"k\") as Long); \
         attempt(s, false) { target.put(a0) } }"
    ));
    assert!(kotlin.contains("private fun attempt("), "{kotlin}");
    // A number without a declared result may mean that the code refused.
    assert!(kotlin.contains("if (!value) error("), "{kotlin}");
    let kotlin = put("kt", "class Jar { fun put(k: Int): Boolean = true }").unwrap();
    assert!(!kotlin.contains("attempt"), "{kotlin}");

    for result in ["", ": void", ": Promise<void>"] {
        let ts = put(
            "ts",
            &format!("class Jar {{ put(k: number){result} {{}} }}"),
        )
        .unwrap();
        assert!(ts.contains(
            "case \"put\": { const a0 = arg(s, \"k\") as number; \
             accepted = await attempt(s, false, () => this.target.put(a0)); break; }"
        ));
        assert!(ts.contains("async function attempt("), "{ts}");
    }
    let ts = put(
        "ts",
        "class Jar { put(k: number): boolean { return true } }",
    )
    .unwrap();
    assert!(!ts.contains("attempt"), "{ts}");
}

#[test]
fn values_that_do_not_say_are_named_in_the_adapter() {
    for (lang, declaration, expected) in [
        (
            "go",
            "type Jar struct{}\nfunc (j *Jar) put(k int) (int, string) { return 0, \"\" }",
            "\tcase \"put\":\n\t\t// The model does not check: int, string.\n\t\t\
             // The method does not say if it refused: only the state is compared.\n",
        ),
        (
            "rs",
            "struct Jar; impl Jar { fn put(&mut self, k: i64) -> i64 { k } }",
            "            // The model does not check: i64.\n            \
             // The method does not say if it refused: only the state is compared.\n",
        ),
        (
            "java",
            "class Jar { Integer put(int k) { return null; } }",
            "// The model does not check: Integer.\n      case \"put\" -> { \
             var a0 = Math.toIntExact((Long) s.arg(\"k\")); \
             yield attempt(s, true, () -> target.put(a0)); }\n",
        ),
        (
            "kt",
            "class Jar { fun put(k: Int): String = \"\" }",
            "// The model does not check: String.\n            \"put\" -> { \
             val a0 = Math.toIntExact(s.arg(\"k\") as Long); \
             attempt(s, true) { target.put(a0) } }\n",
        ),
        (
            "ts",
            "class Jar { put(k: number): string | number { return k } }",
            "// The model does not check: string|number.\n      case \"put\": { \
             const a0 = arg(s, \"k\") as number; accepted = await attempt(s, \
             true, () => this.target.put(a0)); break; }\n",
        ),
    ] {
        let code = put(lang, declaration).unwrap();
        assert!(code.contains(expected), "{code}");
    }
}

#[test]
fn a_struct_is_held_directly() {
    let held = |lang: &str, declaration: &str| put(lang, declaration).unwrap();
    assert!(held("go", "type Jar struct{}").contains("struct{ target *Jar }"));
    assert!(held("go", "type Jar interface{}").contains("struct{ target Jar }"));
    assert!(held("rs", "struct Jar;").contains("struct JarBinding(Jar);"));
    // The type may also be in a file that was not given.
    for declaration in ["trait Jar {}", ""] {
        let code = held("rs", declaration);
        assert!(code.contains("struct JarBinding(Box<dyn Jar>);"), "{code}");
        let unknown = "// Jar is not declared in the file with the comments";
        assert_eq!(code.contains(unknown), declaration.is_empty(), "{code}");
    }
}

#[test]
fn types_and_methods_that_do_not_fit_are_refused_with_advice() {
    for (lang, declaration, message) in [
        (
            "go",
            "type Jar[T any] struct{}",
            "Jar has type or lifetime parameters. Bind a type without them, such as a small one that holds it",
        ),
        ("rs", "struct Jar<'a>(&'a str);", "Jar has type or lifetime parameters"),
        ("kt", "class Jar<T>", "Jar has type or lifetime parameters"),
        ("ts", "class Jar<T> {}", "Jar has type or lifetime parameters"),
        (
            "go",
            "type Jar struct{}\nfunc (j *Jar) put(k int) Coin { panic(0) }",
            "put: Jar.put returns Coin, which does not say whether the code refused. \
             Return true or false or an error, or bind a small method that does",
        ),
        (
            "rs",
            "struct Jar; impl Jar { fn put(&mut self, k: i64) -> Coin { todo!() } }",
            "Return true or false, a Result or an Option, or bind a small method that does",
        ),
        (
            "java",
            "class Jar { Coin put(int k) { return null; } }",
            "Jar.put returns Coin, which does not say whether the code refused. \
             Return true or false, or bind a small method that does",
        ),
        (
            "rs",
            "struct Jar; impl Jar { async fn put(&mut self, k: i64) {} }",
            "put: Jar.put is asynchronous. Bind a small method that waits for its result",
        ),
        (
            "rs",
            "struct Jar; impl Jar { fn see(&mut self) -> i64 { 0 } }",
            "Jar.see takes `&mut self`, but observing must not change the code. Take `&self`",
        ),
        (
            "kt",
            "class Jar { fun put(k: Coin): Boolean = true\n fun put(k: Any) {} }",
            "put: Jar has several methods called put with different results that could take",
        ),
    ] {
        let error = put(lang, declaration).unwrap_err();
        assert!(error.contains(message), "{declaration}: {error}");
    }
    // Only the method that takes the arguments counts.
    let other = "class Jar { fun put(): Boolean = true\n fun put(k: Int) {} }";
    assert!(put("kt", other).unwrap().contains("attempt(s, false)"));
    // TypeScript and Java have defaults for type parameters.
    assert!(put("java", "class Jar<T> {}").is_ok());
    assert!(put("ts", "class Jar<T = string> {}").is_ok());
}

#[test]
fn adapters_of_java_wrap_checked_exceptions_of_reset_and_observe() {
    let jar = |throws: [&str; 2]| {
        let source = format!(
            "class Jar {{ void reset(int n) {} {{}} int[] see() {} {{ return null; }} \
             boolean put(int k) {{ return true; }} }}",
            throws[0], throws[1]
        );
        put("java", &source).unwrap()
    };
    let state = "Math.toIntExact((Long) s.state().get(\"n\"))";
    let plain = jar(["", ""]);
    assert!(plain.contains(&format!("\n    target.reset({state});\n")));
    assert!(plain.contains("\n    var snapshot = target.see();\n"));
    assert!(!plain.contains("checked("), "{plain}");
    let helper = "private static <T> T checked(";
    let reset = jar(["throws Full", ""]);
    assert!(reset.contains(&format!(
        "\n    checked(() -> {{ target.reset({state}); return true; }});\n"
    )));
    assert!(reset.contains(helper) && reset.contains("snapshot = target.see();"));
    let observe = jar(["", "throws Full"]);
    assert!(observe.contains("var snapshot = checked(() -> target.see());"));
    assert!(observe.contains(helper) && observe.contains(&format!("\n    target.reset({state});")));
}

#[test]
fn a_reset_is_waited_for_and_cannot_fail_silently() {
    let state = "int(s.State[\"n\"].(float64))";
    let go = |result: &str| {
        let methods =
            "func (j *Jar) see() int { return 0 }\nfunc (j *Jar) put(k int) error { return nil }";
        put(
            "go",
            &format!("type Jar struct{{}}\nfunc (j *Jar) reset(n int) {result} {{}}\n{methods}"),
        )
        .unwrap()
    };
    assert!(go("").contains(&format!("{{\n\ta.target.reset({state})\n}}")));
    assert!(go("error").contains(&format!(
        "\tif err := a.target.reset({state}); err != nil {{\n\t\tpanic(err)\n\t}}\n}}"
    )));
    assert!(go("(int, error)").contains("\tif _, err := a.target.reset("));
    assert!(go("(bool, error)").contains("\tif _, err := a.target.reset("));
    assert!(go("(ok, fresh bool, err error)").contains("\tif _, _, err := a.target.reset("));
    assert!(go("(int, bool, error)").contains("\tif _, _, err := a.target.reset("));
    assert!(go("bool").contains(&format!("{{\n\ta.target.reset({state})\n}}")));
    let rust = |reset: &str| {
        put("rs", &format!("struct Jar;\nimpl Jar {{ {reset} {{ x }} fn see(&self) -> i64 {{ 1 }} fn put(&mut self, k: i64) -> bool {{ true }} }}"))
    };
    let state = "s.state[\"n\"].as_i64().unwrap()";
    let plain = rust("fn reset(&mut self, n: i64)").unwrap();
    assert!(
        plain.contains(&format!("{{\n        self.0.reset({state});\n    }}")),
        "{plain}"
    );
    for ty in ["()", "bool", "(i64, bool)", "Option<i64>"] {
        let fails = rust(&format!(
            "fn reset(&mut self, n: i64) -> Result<{ty}, Full>"
        ))
        .unwrap();
        assert!(
            fails.contains(&format!(
                "\n        assert!(self.0.reset({state}).is_ok(), \"reset failed\");\n"
            )),
            "{fails}"
        );
    }
    assert_eq!(
        rust("async fn reset(&mut self, n: i64)").unwrap_err(),
        "Jar.reset is asynchronous. Bind a small method that waits for its result"
    );
    assert_eq!(
        put(
            "kt",
            "class Jar {\n fun reset(n: Int) {}\n suspend fun see(): Int = 1\n}"
        )
        .unwrap_err(),
        "Jar.see is asynchronous. Bind a small method that waits for its result"
    );
    // Only the methods that take the state are meant.
    let kt = "class Jar {\n fun reset(n: Int) {}\n suspend fun reset() {}\n \
              fun see(): Int = 1\n suspend fun see(k: Int): Int = 1\n}";
    assert!(put("kt", kt).is_ok());
    let java = "class Jar { void reset(int n) {} void reset() throws Full {} int[] see() {} \
                int[] see(int n) throws Full {} boolean put(int k) {} }";
    assert!(!put("java", java).unwrap().contains("checked("));
    let java = java.replace("reset(int n)", "reset(int n) throws Full");
    assert!(put("java", &java)
        .unwrap()
        .contains("checked(() -> { target.reset("));
    let lamp = model("model \"Lamp\"\nvar lit: bool = false\naction flip:\n    lit = not lit\n");
    let java = "// @qedo.model Lamp Lamp\n// @qedo.state lit\n// @qedo.reset reset\n\
                // @qedo.observe see\n// @qedo.action flip flip\n\
                class Lamp { void reset(boolean lit) throws Full {} void reset(int n) {}\n\
                boolean[] see() {} boolean flip() {} }";
    let java = bind::generate(&lamp, "java", java).unwrap();
    assert!(
        java.contains("checked(() -> { target.reset((boolean) "),
        "{java}"
    );
    let two = "struct Jar;\ntrait Reset { fn reset(&mut self, n: i64) -> Result<(), Full>; }\n\
               impl Jar { fn reset(&mut self, n: i64) {} }\n\
               impl Reset for Jar { fn reset(&mut self, n: i64) -> Result<(), Full> { Ok(()) } }";
    assert_eq!(
        put("rs", two).unwrap_err(),
        "Jar has several methods called reset with different results. \
         Bind a small method with a name of its own"
    );
    let ts = put(
        "ts",
        "export class Jar { async reset(n: number): Promise<void> {} }",
    )
    .unwrap();
    let wait =
        "  async reset(s: Step) {\n    await this.target.reset(s.state[\"n\"] as number);\n  }\n";
    assert!(ts.contains(wait), "{ts}");
}

#[test]
fn the_adapter_of_an_internal_type_of_kotlin_is_internal() {
    let internal = put("kt", "internal class Jar").unwrap();
    assert!(internal.contains("\ninternal class KotlinJarBinding(private val target: Jar)"));
    let public = put("kt", "class Jar").unwrap();
    assert!(public.contains("\n\nclass KotlinJarBinding("), "{public}");
}

#[test]
fn a_model_name_becomes_a_name_in_code() {
    let m = model("model \"3 jars\"\nvar n: 0..9 = 0\naction put:\n    n = 1\n");
    let source = "// @qedo.model _3_jars Jar\n// @qedo.state n\n// @qedo.reset reset\n\
                  // @qedo.observe see\n// @qedo.action put put\n";
    assert!(bind::generate(&m, "rs", source).is_ok());

    let m = model("model \"Jar-2\"\nvar n: 0..9 = 0\naction put:\n    n = 1\n");
    let named = |name: &str| bind::generate(&m, "rs", &source.replace("_3_jars", name));
    assert!(named("Jar_2").is_ok());
    for name in ["Jar", "Jar-2"] {
        assert_eq!(named(name).unwrap_err(), "expected model Jar_2");
    }
}

#[test]
fn the_package_is_read_from_the_source() {
    let m = model("model \"Jar\"\nvar n: 0..9 = 0\naction put:\n    n = 1\n");
    let source = "// @qedo.model Jar Jar\n// @qedo.state n\n// @qedo.reset reset\n\
                  // @qedo.observe see\n// @qedo.action put put\n";
    for (lang, declaration, package) in [
        ("go", "package jars\ntype Jar struct{}", "package jars\n"),
        (
            "java",
            "package jars.big;\nclass Jar {}",
            "package jars.big;\n",
        ),
        ("kt", "package jars.big\nclass Jar", "package jars.big\n"),
    ] {
        let generated = |directive: &str| {
            let source = format!("{declaration}\n{source}{directive}");
            bind::generate(&m, lang, &source).unwrap()
        };
        assert!(generated("").contains(package), "{lang}");
        assert!(generated("// @qedo.package other\n").contains("package other"));
        assert!(!generated("// @qedo.package other\n").contains(package));
    }
    assert!(bind::generate(&m, "go", source).is_err());
}

#[test]
fn a_method_of_kotlin_that_the_files_do_not_show_is_judged_by_its_result() {
    let code = put("kt", "class Jar : Base()").unwrap();
    assert!(
        code.contains("attempt(s, false) { target.put(a0) }"),
        "{code}"
    );
    assert!(code.contains("private fun attempt("), "{code}");
}
