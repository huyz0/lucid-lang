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
            "examples/desk.qed",
            "crates/qedo-trace/desk/desk.rs",
            "crates/qedo-trace/desk/binding.rs",
        ),
        (
            "examples/desk.qed",
            "libs/go/examples/desk/desk.go",
            "libs/go/examples/desk/binding_test.go",
        ),
        (
            "examples/desk.qed",
            "web/qedo-trace/desk/desk.ts",
            "web/qedo-trace/desk/binding.ts",
        ),
        (
            "examples/desk.qed",
            "libs/jvm/examples/bank-kotlin/src/main/kotlin/desk/Desk.kt",
            "libs/jvm/examples/bank-kotlin/src/test/kotlin/desk/KotlinDeskBinding.kt",
        ),
        (
            "examples/desk.qed",
            "libs/jvm/examples/bank-kotlin/src/test/java/desk/Counter.java",
            "libs/jvm/examples/bank-kotlin/src/test/java/desk/JavaCounterBinding.java",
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
    let e = bind::generate(&wide, "go", &source.replace("flip", "Teller.transfer")).unwrap_err();
    assert!(e.contains("32-bit"), "{e}");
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
    let two = model(&BANK.replace("model \"Bank\"", "model \"My bank\""));
    for lang in ["java", "kt", "go", "rs", "ts"] {
        let input = format!("{prefix}{body}{suffix}");
        let updated = instrument::generate(&m, lang, &input).unwrap();
        // A name of two words is one word in the code.
        let as_one = |code: &str| code.replace("Bank Bank", "My_bank Bank");
        let same = instrument::generate(&two, lang, &as_one(&input)).unwrap();
        assert_eq!(same, as_one(&updated));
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
        // One variable has only one order, and this model starts in one state.
        let optional = ["@qedo.state", "@qedo.reset"];
        let optional = optional.iter().any(|name| line.contains(name));
        let without = bind::generate(&m, "ts", &source.replace(line, ""));
        assert_eq!(without.is_ok(), optional, "missing {line}");
        let twice = source.replace(line, &format!("{line}\n{line}"));
        assert!(
            bind::generate(&m, "ts", &twice).is_err(),
            "duplicate {line}"
        );
    }
    for (original, invalid) in [
        ("Relay", "1Relay"),
        ("demo", "demo..sub"),
        ("demo", "a/b"),
        ("demo", "a\"b"),
        ("demo", ".."),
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

/// The adapter for a type `Jar` with a counted actor.
fn kids(lang: &str, copies: u32, range: &str, declaration: &str) -> Result<String, String> {
    let m = model(&format!(
        "model \"Jar\"\nvar n: int = 0\nactor Kid count {copies}:\n    \
         action put(k: {range}, big: bool):\n        n = k if big else 0\n    \
         action shake:\n        n = 0\n"
    ));
    let source = "// @qedo.package jar\n// @qedo.model Jar Jar\n// @qedo.state n\n\
                  // @qedo.reset reset\n// @qedo.observe see\n\
                  // @qedo.action Kid.put put\n// @qedo.action Kid.shake shake\n";
    bind::generate(&m, lang, &format!("{source}{declaration}"))
}

#[test]
fn arguments_go_where_their_names_are_in_the_declared_types() {
    let int = |lang: &str| match lang {
        "java" => r#"Math.toIntExact((Long) s.arg("k"))"#,
        "kt" => r#"Math.toIntExact(s.arg("k") as Long)"#,
        "rs" => r#"s.arg("k")?.as_i64().ok_or("expected a number")?"#,
        _ => r#"arg(s, "k") as number"#,
    };
    for (lang, ty, k, id) in [
        ("go", "int", r#"int(s.Arg("k").(float64))"#, "s.IntID()"),
        ("go", "any", r#"int(s.Arg("k").(float64))"#, "s.IntID()"),
        (
            "go",
            "uint8",
            r#"uint8(s.Arg("k").(float64))"#,
            "uint8(s.IntID())",
        ),
        (
            "go",
            "Coins",
            r#"Coins(s.Arg("k").(float64))"#,
            "Coins(s.IntID())",
        ),
        ("java", "int", "INT", "s.intId()"),
        ("java", "Integer", "(Integer) INT", "(Integer) s.intId()"),
        ("java", "Object", "INT", "s.intId()"),
        ("java", "long", r#"(long) s.arg("k")"#, "(long) s.intId()"),
        (
            "java",
            "Long",
            r#"(Long) s.arg("k")"#,
            "(Long) (long) s.intId()",
        ),
        (
            "java",
            "Short",
            "(Short) (short) INT",
            "(Short) (short) s.intId()",
        ),
        (
            "java",
            "Byte",
            "(Byte) (byte) INT",
            "(Byte) (byte) s.intId()",
        ),
        (
            "java",
            "Double",
            "(Double) (double) INT",
            "(Double) (double) s.intId()",
        ),
        (
            "java",
            "Float",
            "(Float) (float) INT",
            "(Float) (float) s.intId()",
        ),
        ("java", "double", "(double) INT", "(double) s.intId()"),
        ("kt", "Int", "INT", "s.intId()"),
        ("kt", "Any", "INT", "s.intId()"),
        (
            "kt",
            "Long",
            r#"s.arg("k") as Long"#,
            "(s.intId()).toLong()",
        ),
        ("kt", "Short", "(INT).toShort()", "(s.intId()).toShort()"),
        ("ts", "number", "INT", "s.id as number"),
        ("ts", "unknown", "INT", "s.id as number"),
        ("ts", "bigint", "BigInt(INT)", "BigInt(s.id as number)"),
        ("rs", "i64", "INT", r#"map_err(|_| "invalid ID")? as i64"#),
        ("rs", "u32", "INT as u32", r#"map_err(|_| "invalid ID")?"#),
        (
            "rs",
            "Coins",
            "INT as u16",
            r#"map_err(|_| "invalid ID")? as u16"#,
        ),
    ] {
        let declaration = match lang {
            "go" => format!("type Coins int32\ntype Jar interface {{ put(big bool, kid, k {ty}) bool; shake() bool }}"),
            "java" => format!("interface Jar {{ boolean put(boolean big, {ty} kidId, {ty} k); boolean shake(); }}"),
            "kt" => format!("interface Jar {{\n fun put(big: Boolean, kid: {ty}, k: {ty}): Boolean\n fun shake(): Boolean\n}}"),
            "ts" => format!("export interface Jar {{ put(big: boolean, id: {ty}, k: {ty}): boolean; shake(): boolean }}"),
            _ => format!("type Coins = u16;\ntrait Jar {{ fn put(&mut self, big: bool, kid: {ty}, k: {ty}) -> bool; fn shake(&mut self) -> bool; }}"),
        };
        let code = kids(lang, 2, "1..2", &declaration).unwrap();
        let start = code.find("put(").expect(&code);
        let line = code[start..].lines().next().unwrap();
        let k = k.replace("INT", int(lang));
        assert!(line.contains(&format!("{id}, {k})")), "{lang} {ty}: {line}");
        let big = line.find("\"big\"").unwrap();
        assert!(big < line.find("\"k\"").unwrap(), "{line}");
        assert!(code.contains("shake()"), "{code}");
        assert!(
            code.contains("// shake does not take the number of the Kid."),
            "{code}"
        );
        assert!(!code.contains("// put does not"), "{code}");
        assert!(!code.contains("context"), "{code}");
    }
}

#[test]
fn a_boolean_object_of_java_is_not_unboxed() {
    // Of several methods, Java prefers one for `boolean`.
    for ty in ["boolean", "Boolean"] {
        let jar = format!("interface Jar {{ void put(int k, {ty} big); void shake(); }}");
        let code = kids("java", 2, "1..2", &jar).unwrap();
        assert!(code.contains(&format!("({ty}) s.arg(\"big\")")), "{code}");
    }
}

#[test]
fn numbers_that_a_type_cannot_hold_are_refused() {
    let go = |ty: &str| format!("type Jar interface {{ put(kid, k {ty}, big bool); shake() }}");
    let java = |ty: &str| {
        format!("interface Jar {{ void put({ty} id, {ty} k, boolean big); void shake(); }}")
    };
    let rust = |ty: &str| {
        format!(
            "trait Jar {{ fn put(&mut self, id: {ty}, k: {ty}, big: bool); fn shake(&mut self); }}"
        )
    };
    let refused = |lang: &str, copies: u32, range: &str, declaration: &str| {
        kids(lang, copies, range, declaration).err()
    };
    for (lang, ty, fits, over) in [
        ("go", "uint8", "0..255", "0..256"),
        ("go", "byte", "0..255", "-1..1"),
        ("go", "uint16", "0..65535", "0..65536"),
        ("go", "uint", "0..99999", "-1..1"),
        ("go", "int8", "-128..127", "-129..1"),
        ("go", "int16", "-32768..32767", "0..32768"),
        ("go", "float32", "16777215..16777216", "16777216..16777217"),
        ("java", "byte", "-128..127", "0..128"),
        ("java", "Short", "-3..32767", "0..32768"),
        (
            "java",
            "float",
            "-16777216..-16777215",
            "-16777217..-16777216",
        ),
        ("rs", "u8", "0..255", "0..256"),
        ("rs", "u16", "0..65535", "0..65536"),
        ("rs", "usize", "0..99999", "-1..1"),
        ("rs", "i8", "-128..127", "0..128"),
        ("rs", "i16", "-32768..1", "-32769..1"),
        ("rs", "f32", "16777215..16777216", "16777216..16777217"),
    ] {
        let declaration = match lang {
            "go" => go(ty),
            "java" => java(ty),
            _ => rust(ty),
        };
        assert_eq!(refused(lang, 2, fits, &declaration), None, "{lang} {ty}");
        let (from, to) = over.split_once("..").unwrap();
        assert_eq!(
            refused(lang, 2, over, &declaration).unwrap(),
            format!(
                "Kid.put: Jar.put takes {ty}, which cannot hold every value of k, from {from} to {to}. \
                 Give it a smaller range in the model, or bind a small method that takes a larger type"
            )
        );
    }
    assert_eq!(refused("java", 127, "1..2", &java("byte")), None);
    assert_eq!(
        refused("java", 128, "1..2", &java("byte")).unwrap(),
        "Kid.put: Jar.put takes byte, which cannot hold every value of the number of the \
         Kid, from 1 to 128. \
                 Give it a smaller range in the model, or bind a small method that takes a larger type"
    );
}

#[test]
fn go_methods_can_take_a_context() {
    let jar = |reset: &str, see: &str, put: &str| {
        let declaration = format!(
            "type Jar struct{{}}\nfunc (j *Jar) reset({reset}n int) {{}}\n\
             func (j *Jar) see({see}) int {{ return 0 }}\n\
             func (j *Jar) put({put}id, k int, big bool) {{}}\nfunc (j *Jar) shake() {{}}\n"
        );
        kids("go", 2, "1..2", &declaration).unwrap()
    };
    let import = "import (\n\t\"context\"\n\t\"fmt\"\n";
    assert!(!jar("", "", "").contains("context"));
    let ctx = "ctx context.Context, ";
    for (code, call) in [
        (jar(ctx, "", ""), "reset(context.Background(), int(s.State"),
        (jar("", ctx, ""), "see(context.Background())"),
        (jar("", "", ctx), "put(context.Background(), s.IntID(), "),
    ] {
        assert!(code.contains(import) && code.contains(call), "{code}");
        assert_eq!(code.matches("context.Background()").count(), 1, "{code}");
    }
}

#[test]
fn arguments_without_a_clear_place_are_refused_with_advice() {
    let error = |declaration: &str| kids("ts", 2, "1..2", declaration).unwrap_err();
    assert_eq!(
        error("export class Jar { put(kid: number, x: number, y: boolean): void {} shake() {} }"),
        "Kid.put: Jar.put takes kid, x, y, so it is not clear where the parameter k of the \
         action goes. Give both the same name"
    );
    assert_eq!(
        error("export class Jar { put(k: number, big: boolean, a: Date, b: Date): void {} shake() {} }"),
        "Kid.put: Jar.put also takes a, b, which the action does not have. \
         Bind a small method without it"
    );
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
    for ty in [
        "bool",
        "Mood",
        "-2147483648..-2147483647",
        "2147483646..2147483647",
    ] {
        assert!(generate(ty).is_ok(), "{ty}");
    }
    for ty in ["2147483647..2147483648", "(bool, bool)", "0..1 or none"] {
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
            "put: Jar has several methods called put that could take these arguments, and they differ",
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
fn reset_takes_numbers_of_the_types_that_it_declares() {
    for (lang, declaration, expected) in [
        (
            "go",
            "type N uint8\ntype Jar struct{}\nfunc (j *Jar) reset(n N) {}",
            "a.target.reset(N(s.State[\"n\"].(float64)))",
        ),
        (
            "rs",
            "struct Jar; impl Jar { fn reset(&mut self, n: u32) {} }",
            "self.0.reset(s.state[\"n\"].as_i64().unwrap() as u32)",
        ),
        (
            "java",
            "class Jar { void reset(short n) {} }",
            "target.reset((short) Math.toIntExact((Long) s.state().get(\"n\")))",
        ),
        (
            "kt",
            "class Jar { fun reset(n: Long) {} }",
            "target.reset(s.state()[\"n\"] as Long)",
        ),
        (
            "ts",
            "class Jar { reset(n: bigint) {} }",
            "this.target.reset(BigInt(s.state[\"n\"] as number))",
        ),
    ] {
        let code = put(lang, declaration).unwrap();
        assert!(code.contains(expected), "{code}");
    }
    let m = model(
        "model \"Jar\"\nvar n: 0..300 = 0\nvar lid: bool = true\naction shut:\n    lid = false\n",
    );
    let bind = |reset: &str| {
        let source = format!(
            "// @qedo.model Jar Jar\n// @qedo.state n lid\n// @qedo.reset reset\n\
             // @qedo.observe see\n// @qedo.action shut shut\n\
             struct Jar; impl Jar {{ fn reset(&mut self, {reset}) {{}} }}"
        );
        bind::generate(&m, "rs", &source)
    };
    let code = bind("lid: bool, n: i64").unwrap();
    let expected =
        "self.0.reset(s.state[\"lid\"].as_bool().unwrap(), s.state[\"n\"].as_i64().unwrap())";
    assert!(code.contains(expected), "{code}");
    assert_eq!(
        bind("n: u8, lid: bool").unwrap_err(),
        "Jar.reset takes u8, which cannot hold every value of n, from 0 to 300. \
                 Give it a smaller range in the model, or bind a small method that takes a larger type"
    );
    assert!(bind("lid: bool, x: i64")
        .unwrap_err()
        .starts_with("Jar.reset takes lid, but no parameter has the name of the variable n"));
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
    for (name, word) in [("", "_"), ("3", "_3"), ("é 1", "__1"), ("_x", "_x")] {
        assert_eq!(bind::word(name), word);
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
    for (lang, what) in [("go", "the package of Jar"), ("ts", "the module of Jar")] {
        let e = bind::generate(&m, lang, source).unwrap_err();
        assert!(e.starts_with(what) && e.contains("`package:`"), "{e}");
    }
    let named = |lang, name| {
        bind::generate(&m, lang, &format!("{source}// @qedo.package {name}\n")).map(|_| ())
    };
    for lang in ["go", "java", "kt"] {
        for name in ["my-jar", "2jars"] {
            let e = named(lang, name).unwrap_err();
            assert_eq!(e, format!("{name} is not the name of a package"));
        }
    }
    assert!(named("go", "jars.big").is_err());
}

#[test]
fn an_adapter_imports_the_file_with_the_type() {
    let m = model("model \"Jar\"\nvar n: 0..9 = 0\naction put:\n    n = 1\n");
    let source = "// @qedo.model Jar Jar\n// @qedo.action put put\n\
                  export class Jar { n = 0; put(): boolean { return true } }\n";
    let from = |source: &str, file: &str| {
        let file = std::path::Path::new(file);
        bind::generate_for(
            &m,
            "ts",
            source,
            &["", source],
            &["other.ts".as_ref(), file],
        )
    };
    for name in ["jar", "my-jar", "jar.service", "2048", "_jar"] {
        let import = format!("import type {{ Jar }} from \"./{name}\";");
        let file = format!("src/{name}.ts");
        assert!(from(source, &file).unwrap().contains(&import), "{name}");
        // The name given in the code comes first.
        let given = format!("// @qedo.package {name}\n{source}");
        assert!(from(&given, "other.ts").unwrap().contains(&import));
    }
    for name in ["my jar", "a\"b", "jar..x", "$Host"] {
        let e = from(source, &format!("{name}.ts")).unwrap_err();
        assert!(e.contains("cannot import a file called"), "{e}");
    }
    // The type is somewhere else, and nobody says where.
    let only = &source[..source.find("export").unwrap()];
    let only = format!("{only}// @qedo.observe see\n");
    let e = from(&only, "jar.ts").unwrap_err();
    assert!(e.starts_with("the module of Jar is not known"), "{e}");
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

#[test]
fn what_the_names_do_not_say_is_in_the_adapter() {
    let shake = |lang: &str, declaration: &str| kids(lang, 2, "1..2", declaration).unwrap();
    let guess = "// child is the number of the Kid.\n";
    let code = shake(
        "go",
        "type Jar interface { put(kid, k int, big bool); shake(child int) }",
    );
    assert!(
        code.contains(&format!("\n\t{guess}\tcase \"Kid.shake\"")),
        "{code}"
    );
    for lang in ["java", "ts"] {
        let params = if lang == "java" {
            ("int child", "void ")
        } else {
            ("child: number", "")
        };
        let code = shake(
            lang,
            &format!("class Jar {{ {}shake({}) {{}} }}", params.1, params.0),
        );
        assert!(
            code.contains(&format!("\n      {guess}      case \"Kid.shake\"")),
            "{code}"
        );
        // `put` is inherited.
        let order = "\n      // The parameters of put were not found, so its arguments are in the order of the model.\n";
        assert!(code.contains(order), "{code}");
    }
    let id = shake(
        "ts",
        "class Jar { put(id: number, k: number, big: boolean) {} shake(id: number) {} }",
    );
    assert!(
        !id.contains("is the number") && !id.contains("in the order"),
        "{id}"
    );
}

#[test]
fn go_types_made_from_bool_are_converted() {
    let code = kids(
        "go",
        2,
        "1..2",
        "type Flag bool\ntype Jar interface { put(id, k int, big Flag); shake() }",
    )
    .unwrap();
    assert!(code.contains("Flag(s.Arg(\"big\").(bool)))"), "{code}");
}

#[test]
fn an_order_that_the_names_do_not_confirm_is_in_the_adapter() {
    let kids = |lang: &str, declaration: &str| kids(lang, 2, "199..200", declaration).unwrap();
    let seen = "export class Jar { put = locked((id: number, k: number) => true); shake() {} }";
    assert!(kids("ts", seen).contains("// The parameters of put were not found, so its"));
    let nameless = kids(
        "go",
        "type Jar interface { put(int, int, bool); shake(int) }",
    );
    let order = "\n\t// The parameters of put have no names, so its arguments are in the order of the model.\n";
    assert!(nameless.contains(order), "{nameless}");
    assert!(!nameless.contains("of shake"), "{nameless}");
    let context = kids(
        "go",
        "type Jar interface { put(id, k int, big bool); shake(context.Context, int) }",
    );
    assert!(!context.contains("in the order"), "{context}");
    let other = kids(
        "go",
        "type Jar interface { put(id, k int, force bool); shake() }",
    );
    assert!(
        other.contains("\n\t// force is big of the action.\n"),
        "{other}"
    );
    let overloads = "interface Jar { void put(byte k, int id, boolean big); \
                     void put(long k, int id, boolean big); void shake(); }";
    let code = kids("java", overloads);
    assert!(code.contains("(long) s.arg(\"k\")"), "{code}");
}

#[test]
fn a_parameter_without_a_use_or_with_a_default_is_understood() {
    let blank =
        "type Jar struct{}\nfunc (j *Jar) put(_ int, k int, big bool) {}\nfunc (j *Jar) shake() {}";
    let code = kids("go", 2, "1..2", blank).unwrap();
    assert!(
        code.contains("\n\t// The method does not use the number of the Kid.\n\tcase \"Kid.put\""),
        "{code}"
    );
    let big = "class Jar { put(id: number, k = 1n, big = false) {} shake() {} }";
    let code = kids("ts", 2, "1..2", big).unwrap();
    assert!(code.contains("BigInt(arg(s, \"k\") as number)"), "{code}");
}

/// The adapter for a type `Jar` with the variable `n` of this type, whose
/// comments and declaration are given.
fn read(lang: &str, ty: &str, comments: &str, declaration: &str) -> Result<String, String> {
    let m = model(&format!(
        "model \"Jar\"\nvar n: {ty}\naction put:\n    n = n\n"
    ));
    let source = "// @qedo.package jar\n// @qedo.model Jar Jar\n// @qedo.action put put\n";
    bind::generate(&m, lang, &format!("{source}{comments}{declaration}"))
}

#[test]
fn variables_are_read_from_fields_and_getters() {
    for (lang, declaration, wanted) in [
        ("java", "class Jar { int n; }", "target.n)"),
        ("java", "class Jar { int a, n = 1; }", "target.n)"),
        (
            "java",
            "class Jar { private int n; int getN() { return n; } }",
            "target.getN())",
        ),
        (
            "java",
            "class Jar { static int n; int getN() { return 1; } }",
            "target.getN())",
        ),
        (
            "java",
            "class Jar { private int n; boolean isN() { return n > 0; } }",
            "target.isN())",
        ),
        (
            "java",
            "class Jar { int getN() throws Exception { return 1; } }",
            "checked(() -> target.getN())",
        ),
        ("kt", "class Jar { var n = 1 }", "\"n\" to target.n)"),
        ("kt", "class Jar(val n: Int)", "\"n\" to target.n)"),
        (
            "kt",
            "class Jar { private val _n = 1\n val n get() = _n }",
            "\"n\" to target.n)",
        ),
        (
            "kt",
            "class Jar { private val n = 1\n fun getN() = n }",
            "\"n\" to target.getN())",
        ),
        ("ts", "class Jar { n = 1; }", "this.target.n }"),
        ("ts", "class Jar { private n = 1; }", "this.target[\"n\"] }"),
        (
            "ts",
            "class Jar { protected n = 1; }",
            "this.target[\"n\"] }",
        ),
        ("ts", "class Jar { _n = 1; }", "this.target._n }"),
        (
            "ts",
            "class Jar { private _n = 1; get n() { return this._n; } }",
            "this.target.n }",
        ),
        (
            "ts",
            "class Jar { constructor(private readonly n: number) {} }",
            "this.target[\"n\"] }",
        ),
        (
            "ts",
            "class Jar { constructor(readonly n: number) {} }",
            "this.target.n }",
        ),
        (
            "ts",
            "class Jar { static n = 1; getN() { return 1; } }",
            "this.target.getN() }",
        ),
        ("ts", "interface Jar { n: number }", "this.target.n }"),
        (
            "ts",
            "interface Jar { getN: () => number }",
            "this.target.getN() }",
        ),
        ("go", "type Jar struct { n int }", "a.target.n}"),
        ("go", "type Jar struct { a, N int }", "a.target.N}"),
        (
            "go",
            "type Jar struct { n atomic.Int32 }",
            "a.target.n.Load()}",
        ),
        (
            "go",
            "type Jar struct { n *atomic.Int32 }",
            "a.target.n.Load()}",
        ),
        (
            "go",
            "type Jar struct{}\nfunc (j *Jar) GetN() int { return 1 }",
            "a.target.GetN()}",
        ),
        (
            "go",
            "type Jar interface { GetN() int }",
            "a.target.GetN()}",
        ),
        ("rs", "struct Jar { n: i64 }", "json!(self.0.n)"),
        (
            "rs",
            "struct Jar;\nimpl Jar { fn n(&self) -> i64 { 1 } }",
            "json!(self.0.n())",
        ),
        (
            "rs",
            "struct Jar;\nimpl Jar { fn get_n(&self) -> i64 { 1 } }",
            "json!(self.0.get_n())",
        ),
        (
            "ts",
            "class Jar { private _n = 1; getN() { return this._n; } }",
            "this.target.getN() }",
        ),
        (
            "ts",
            "abstract class Jar { abstract get n(): number; }",
            "this.target.n }",
        ),
    ] {
        let code = read(lang, "0..3 = 0", "", declaration).expect(declaration);
        assert!(code.contains(wanted), "{declaration}\n{code}");
        assert!(code.contains("each test starts with a new Jar"), "{code}");
        assert!(!code.contains("snapshot"), "{code}");
        let checked = code.contains("T checked(");
        assert_eq!(checked, declaration.contains("throws"), "{code}");
    }
}

#[test]
fn variables_without_a_clear_place_are_refused_with_advice() {
    let missing = "Jar has no field or getter called n. Add a method that returns it";
    for (lang, declaration, wanted) in [
        (
            "java",
            "class Jar { private int n; }",
            "Jar keeps n private. Add a method",
        ),
        ("java", "class Jar { static int n; }", missing),
        (
            "java",
            "class Jar { int getter; int gettin() { return 1; } }",
            missing,
        ),
        ("java", "class Jar { class Lid { int n; } }", missing),
        ("kt", "class Jar(n: Int)", missing),
        ("kt", "class Jar(private val n: Int)", "Jar keeps n private"),
        (
            "kt",
            "class Jar { protected val n = 1 }",
            "Jar keeps n private",
        ),
        (
            "kt",
            "class Jar {\n companion object { val n = 1 }\n}",
            missing,
        ),
        ("kt", "class Jar { fun f() { val n = 1 } }", missing),
        ("ts", "class Jar { #n = 1; }", "Jar keeps #n private"),
        ("ts", "class Jar { set n(to: number) {} }", missing),
        ("ts", "class Jar { constructor(n: number) {} }", missing),
        (
            "ts",
            "class Jar { lid: { n: number } = { n: 1 }; }",
            missing,
        ),
        ("go", "type Jar struct { lid struct { n int } }", missing),
        ("rs", "enum Jar { Full { n: i64 } }", missing),
        (
            "rs",
            "struct Lid;",
            "Jar is not declared in the file with the comments",
        ),
    ] {
        let e = read(lang, "0..3 = 0", "", declaration).unwrap_err();
        assert!(e.contains(wanted), "{declaration}\n{e}");
    }
    // An action must not run for a look at the state.
    let m = model("model \"Jar\"\nvar n: 0..3 = 0\naction add:\n    n = 1\n");
    let source = "// @qedo.model Jar Jar\n// @qedo.action add n\n\
                  class Jar { boolean n() { return true; } }";
    let e = bind::generate(&m, "java", source).unwrap_err();
    assert!(e.contains(missing), "{e}");
}

#[test]
fn a_binding_can_name_the_member_or_leave_out_the_variable() {
    let jar = "class Jar { int count; int n; int size() { return 1; } }";
    for (member, wanted) in [("count", "target.count)"), ("size", "target.size())")] {
        let comment = format!("// @qedo.field n {member}\n");
        let code = read("java", "0..3 = 0", &comment, jar).unwrap();
        assert!(code.contains(wanted), "{code}");
    }
    for (comments, wanted) in [
        // The very name, not one like it.
        (
            "// @qedo.field n Count\n",
            "Jar has no field or getter called Count",
        ),
        (
            "// @qedo.field m count\n",
            "m is not one of the variables {\"n\"}",
        ),
        (
            "// @qedo.field n count\n// @qedo.field n n\n",
            "duplicate directive",
        ),
        ("// @qedo.field n count()\n", "invalid"),
        ("// @qedo.field n\n", "invalid"),
        (
            "// @qedo.field n count\n// @qedo.observe see\n",
            "see already gives every variable",
        ),
        ("// @qedo.ignore n\n", "every variable is ignored"),
        ("// @qedo.ignore\n", "invalid"),
        ("// @qedo.ignore n n\n", "duplicate"),
        ("// @qedo.ignore m\n", "m is not one of the variables"),
        (
            "// @qedo.ignore n\n// @qedo.field n count\n",
            "n is ignored, so it needs no field",
        ),
    ] {
        let e = read("java", "0..3 = 0", comments, jar).unwrap_err();
        assert!(e.contains(wanted), "{comments}{e}");
    }

    let m = model("model \"Jar\"\nvar n: 0..3 = 0\nvar lid: bool = true\naction put:\n    n = 1\n");
    let source = "// @qedo.model Jar Jar\n// @qedo.action put put\n// @qedo.ignore lid\n";
    for (lang, jar) in [
        ("java", "class Jar { int n; }"),
        ("kt", "class Jar { val n = 1 }"),
        ("rs", "struct Jar { n: i64 }"),
    ] {
        let code = bind::generate(&m, lang, &format!("{source}{jar}")).unwrap();
        assert!(code.contains("// Not compared: lid.\n"), "{code}");
        assert!(!code.contains("\"lid\""), "{code}");
    }
    let listed = format!("{source}// @qedo.state n lid\nclass Jar {{ int n; }}");
    let e = bind::generate(&m, "java", &listed).unwrap_err();
    assert_eq!(e, "state must list each of {\"n\"} exactly once");
}

#[test]
fn go_gives_empty_lists_and_sets_for_nil() {
    let go = |ty: &str, field: &str| {
        read("go", ty, "", &format!("type Jar struct {{ n {field} }}")).unwrap()
    };
    let set = "set of 1..2 = {}";
    for (ty, field, wanted) in [
        ("list of 1..2 max 2 = []", "[]int", "listedJar(a.target.n)"),
        (set, "[]int", "listedJar(a.target.n)"),
        (
            set,
            "map[int]struct{}",
            "keysJar(a.target.n, func(struct{}) bool { return true })",
        ),
        (
            set,
            "map[int]bool",
            "keysJar(a.target.n, func(in bool) bool { return in })",
        ),
        (
            "map 1..2 to bool = map k in 1..2: true",
            "map[int]bool",
            "mappedJar(a.target.n)",
        ),
    ] {
        let code = go(ty, field);
        assert!(code.contains(&format!("\"n\": {wanted}")), "{code}");
        let helper = wanted.split('(').next().unwrap();
        assert_eq!(
            code.matches(&format!("func {helper}[")).count(),
            1,
            "{code}"
        );
    }
    for named in [
        "type Queue []int\ntype Jar interface { GetN() Queue }",
        "type Jar struct{}\nfunc (j *Jar) GetN() (n []int) { return nil }",
    ] {
        let code = read("go", "list of 1..2 max 2 = []", "", named).unwrap();
        assert!(code.contains("listedJar(a.target.GetN())"), "{code}");
    }
    // Another type is read as it is, and only the values decide.
    let code = go("map 1..2 to bool = map k in 1..2: true", "scores.Table");
    assert!(code.contains("\"n\": a.target.n}"), "{code}");
    // Here nil is `none`.
    let code = go("(list of 1..2 max 2) or none = none", "[]int");
    assert!(code.contains("\"n\": a.target.n}"), "{code}");
}

#[test]
fn a_test_without_the_state_needs_a_model_with_one_start() {
    let jar = "class Jar { int n; void reset() {} }";
    let calls = |comments: &str| read("java", "0..3 = 0", comments, jar).unwrap();
    assert!(calls("// @qedo.reset reset\n").contains("    target.reset();\n"));
    for comments in ["", "// @qedo.reset reset\n"] {
        let e = read("java", "0..3 = any", comments, jar).unwrap_err();
        assert_eq!(
            e,
            "n has several initial values in the model, and nothing sets it in Jar. \
             Bind a method with a name of its own and a parameter for each variable (`reset`)"
        );
    }
    // One that takes the state comes first.
    let both = "class Jar { int n; void reset() {} void reset(int n) {} }";
    let code = read("java", "0..3 = any", "// @qedo.reset reset\n", both).unwrap();
    assert!(code.contains("target.reset(Math.toIntExact("), "{code}");

    for (lang, jar, wanted) in [
        (
            "rs",
            "struct Jar { n: i64 }\nimpl Jar { fn reset(&mut self) {} }",
            "let _ = s;\n        self.0.reset();",
        ),
        (
            "ts",
            "class Jar { n = 1; reset() {} }",
            "void s;\n    await this.target.reset();",
        ),
        (
            "go",
            "type Jar struct { n int }\nfunc (j *Jar) reset() {}",
            "\ta.target.reset()\n",
        ),
        (
            "kt",
            "class Jar { val n = 1\n fun reset() {} }",
            "        target.reset()\n",
        ),
    ] {
        let code = read(lang, "0..3 = 0", "// @qedo.reset reset\n", jar).unwrap();
        assert!(code.contains(wanted), "{code}");
    }

    let m = model("model \"Jar\"\nvar n: 0..3 = 0\nvar lid: bool = any\naction put:\n    n = 1\n");
    let source = "// @qedo.model Jar Jar\n// @qedo.action put put\n// @qedo.ignore lid\n";
    let e = bind::generate(&m, "java", &format!("{source}class Jar {{ int n; }}")).unwrap_err();
    assert!(
        e.ends_with("Do not ignore it, or give it one initial value in the model"),
        "{e}"
    );
}

#[test]
fn variables_that_no_method_takes_can_have_any_type() {
    let list = "list of 1..2 max 2 = []";
    let fixed = "class Jar { int[] n; void reset() {} void reset(int[] n) {} }";
    let code = read("java", list, "// @qedo.reset reset\n", fixed).unwrap();
    assert!(code.contains("target.reset();"), "{code}");
    let taken = "class Jar { int[] n; void reset(int[] n) {} }";
    assert_eq!(
        read("java", list, "// @qedo.reset reset\n", taken).unwrap_err(),
        "n: expected integer or boolean state, as reset takes it. \
         If the model starts in one state, leave out `reset`"
    );
}

#[test]
fn the_order_of_the_variables_is_needed_only_without_names() {
    let m = model("model \"Jar\"\nvar n: 0..3 = 0\nvar lid: bool = true\naction put:\n    n = 1\n");
    let bind = |comments: &str, methods: &str| {
        let source = "// @qedo.model Jar Jar\n// @qedo.action put put\n";
        let jar = format!("{source}{comments}class Jar {{ int n; boolean lid; {methods} }}");
        bind::generate(&m, "java", &jar)
    };
    let reset = "// @qedo.reset reset\n";
    let named = bind(reset, "void reset(boolean lid, int n) {}").unwrap();
    assert!(
        named.contains("target.reset((boolean) s.state().get(\"lid\"), Math"),
        "{named}"
    );
    let order = "List the variables in that order with `state`";
    let e = bind(reset, "void reset(int count, boolean shut) {}").unwrap_err();
    assert!(e.ends_with(order), "{e}");
    bind(
        "// @qedo.reset reset\n// @qedo.state n lid\n",
        "void reset(int count, boolean shut) {}",
    )
    .unwrap();
    let e = bind("// @qedo.observe see\n", "Object[] see() { return null; }").unwrap_err();
    assert_eq!(
        e,
        "see can give several values. List the variables that it gives, in that order, \
         with `state`, or leave out `observe`"
    );
}

#[test]
fn an_observed_value_of_kotlin_can_be_null() {
    let see = "// @qedo.observe see\n";
    let jar = |ty: &str| {
        let jar = format!("class Jar {{ fun see(): {ty} = 1 }}");
        read(
            "kt",
            if ty == "Int" {
                "0..3 = 0"
            } else {
                "0..3 or none = none"
            },
            see,
            &jar,
        )
    };
    assert!(jar("Int").unwrap().contains("Map<String, Any> {"));
    assert!(jar("Int?").unwrap().contains("Map<String, Any?> {"));
}

#[test]
fn a_member_that_could_be_something_else_is_not_guessed() {
    let more =
        |method: &str| format!("Jar has a method {method}, which may do more than return it");
    let both = |names: &str| format!("Jar has {names}, and it is not clear which one holds it");
    for (lang, declaration, wanted) in [
        (
            "java",
            "class Jar { boolean n() { return true; } }",
            more("n"),
        ),
        ("go", "type Jar interface { N() int }", more("N")),
        ("kt", "class Jar { fun n() = 1 }", more("n")),
        ("ts", "class Jar { n() { return 1; } }", more("n")),
        ("java", "class Jar { int N; int n_; }", both("N and n_")),
        (
            "java",
            "class Jar { int getN() { return 1; } boolean isN() { return true; } }",
            both("getN and isN"),
        ),
        (
            "ts",
            "class Jar { private _n = 0; readonly N = 3; }",
            both("N and _n"),
        ),
        // Not the field of nearly the same name.
        (
            "java",
            "class Jar { private int n; int N = 5; }",
            "Jar keeps n private".to_owned(),
        ),
    ] {
        let e = read(lang, "0..3 = 0", "", declaration).unwrap_err();
        assert!(e.contains(&wanted), "{declaration}\n{e}");
    }
    for (lang, declaration, wanted) in [
        ("java", "class Jar { boolean n() { return true; } boolean isN() { return true; } }", "target.isN())"),
        ("java", "class Jar { private int n; int N = 5; int getN() { return n; } }", "target.getN())"),
        ("java", "class Jar { int n; int getN() { return n; } }", "target.n)"),
        ("java", "class Jar { int isN; }", "target.isN)"),
        ("ts", "class Jar { private n = 0; _n = 0; }", "this.target[\"n\"] }"),
        ("ts", "class Jar { private _n = 0; get isN() { return this._n; } }", "this.target.isN }"),
        ("ts", "class Jar { private getN() { return 1; } isN() { return 1; } }", "this.target.isN() }"),
        ("rs", "struct Jar;\nimpl Jar { fn n(&self) -> bool { true } fn is_n(&self) -> bool { true } }", "json!(self.0.is_n())"),
    ] {
        let code = read(lang, "0..3 = 0", "", declaration).expect(declaration);
        assert!(code.contains(wanted), "{declaration}\n{code}");
    }
    let both = "class Jar { private int n; int n() { return n; } int getN() { return 1; } }";
    let code = read("java", "0..3 = 0", "// @qedo.field n n\n", both).unwrap();
    assert!(code.contains("target.n())"), "{code}");
    let hidden = "class Jar { private int count; int getCount() { return 1; } }";
    let code = read("java", "0..3 = 0", "// @qedo.field n count\n", hidden);
    assert!(code.unwrap().contains("target.getCount())"));
    let code = read(
        "go",
        "0..3 = 0",
        "// @qedo.field n N\n",
        "type Jar interface { N() int }",
    );
    assert!(code.unwrap().contains("a.target.N()}"));

    // One member cannot hold two variables.
    let m = model("model \"Jar\"\nvar n: 0..3 = 0\nvar N: 0..3 = 0\naction put:\n    n = 1\n");
    let source =
        "// @qedo.model Jar Jar\n// @qedo.action put put\nclass Jar { int getN() { return 1; } }";
    assert_eq!(
        bind::generate(&m, "java", source).unwrap_err(),
        "the variables n and N would both be read from one member of Jar. \
         Name another one for one of them (`field`)"
    );
}

#[test]
fn methods_that_a_look_at_the_state_cannot_call_are_passed_over() {
    for (lang, declaration) in [
        ("ts", "class Jar { private getN() { return 1; } }"),
        ("ts", "class Jar { protected getN() { return 1; } }"),
        ("ts", "class Jar { static getN() { return 1; } }"),
        ("ts", "class Jar { getN = async () => 1; }"),
        ("ts", "class Jar { static n = 1; }"),
        ("java", "class Jar { int getN(int of) { return 1; } }"),
        ("kt", "class Jar { suspend fun n() = 1 }"),
        ("java", "class Jar { void n() {} }"),
        ("ts", "class Jar { *n() {} }"),
        (
            "go",
            "type Jar struct{}\nfunc (j *Jar) N() (int, error) { return 1, nil }",
        ),
        (
            "go",
            "type Jar struct{}\nfunc (j *Jar) GetN(ctx context.Context) int { return 1 }",
        ),
        ("java", "class Jar { static int getN() { return 1; } }"),
        ("ts", "class Jar { async getN() { return 1; } }"),
        ("ts", "interface Jar { getN(): Promise<number> }"),
        (
            "java",
            "class Jar { Future<Integer> getN() { return null; } }",
        ),
        ("java", "class Jar { <T> T getN() { return null; } }"),
        ("kt", "class Jar { fun <T> getN(): Int = 1 }"),
        ("go", "type Jar interface { GetN() ([]int, map[int]int) }"),
        ("go", "type Jar interface { GetN() (a, b []int) }"),
        (
            "rs",
            "struct Jar;\nimpl Jar { fn n(self: &mut Self) -> i64 { 1 } }",
        ),
        ("rs", "struct Jar;\nimpl Jar { fn n(self) -> i64 { 1 } }"),
        (
            "rs",
            "struct Jar;\nimpl Jar { fn n(&mut self) -> i64 { 1 } }",
        ),
        ("rs", "struct Jar;\nimpl Jar { fn n() -> i64 { 1 } }"),
        (
            "rs",
            "struct Jar;\nimpl Jar { unsafe fn n(&self) -> i64 { 1 } }",
        ),
        (
            "rs",
            "struct Jar;\nimpl Jar { fn n<T>(&self) -> i64 { 1 } }",
        ),
    ] {
        let e = read(lang, "0..3 = 0", "", declaration).unwrap_err();
        assert!(e.contains("a test cannot use it"), "{declaration}\n{e}");
    }
    for receiver in ["(&self)", "(self: &Self)", "<'a>(&'a self)"] {
        let jar = format!("struct Jar;\nimpl Jar {{ fn n{receiver} -> i64 {{ 1 }} }}");
        assert!(read("rs", "0..3 = 0", "", &jar).is_ok(), "{receiver}");
    }
    let own = "type Num atomic.Int32\ntype Jar struct { n Num }";
    assert!(read("go", "0..3 = 0", "", own)
        .unwrap()
        .contains("a.target.n}"));
}

#[test]
fn a_method_that_observes_gives_no_wrong_variable_when_one_is_ignored() {
    let m = model(
        "model \"Lamp\"\nvar asked: bool = false\nvar lit: bool = false\naction light:\n    lit = true\n",
    );
    let source = "// @qedo.model Lamp Lamp\n// @qedo.action light light\n// @qedo.ignore asked\n";
    let lamp = "class Lamp { Object[] see() { return null; } void reset(boolean a) {} }";
    let bind = |comments: &str| bind::generate(&m, "java", &format!("{source}{comments}{lamp}"));
    let e = bind("// @qedo.observe see\n").unwrap_err();
    assert!(e.starts_with("see can give several values"), "{e}");
    let listed = bind("// @qedo.observe see\n// @qedo.state lit\n").unwrap();
    assert!(
        listed.contains("values.put(\"lit\", snapshot[0]);"),
        "{listed}"
    );
    let both = lamp.replace("boolean a", "boolean asked, boolean lit");
    let e = bind::generate(&m, "java", &format!("{source}// @qedo.reset reset\n{both}"));
    let e = e.unwrap_err();
    assert!(e.ends_with("It cannot take ignored variables"), "{e}");
    let e = bind("// @qedo.reset reset\n").unwrap_err();
    assert!(e.contains("its parameters do not have the names"), "{e}");
}

#[test]
fn reset_knows_names_that_differ_only_in_style() {
    let m = model(
        "model \"Jar\"\nvar the_cap: 0..3 = any\nvar n: 0..3 = any\naction put:\n    n = 1\n",
    );
    let source = "// @qedo.model Jar Jar\n// @qedo.action put put\n// @qedo.reset r\n\
                  class Jar { int n, theCap; void r(int n, int theCap) {} }";
    let code = bind::generate(&m, "java", source).unwrap();
    let call = &code[code.find("target.r(").unwrap()..];
    assert!(call.find("\"n\"") < call.find("\"the_cap\""), "{code}");
}

const NAMES: &str = "model \"Jar\"
type Name = ana | ben
var n: 0..3 = 3
var last: Name = any
actor Kid in Name:
    action take(to: Name):
        when n > 0
        last = to
actor Seat in {3, -1}:
    action sit:
        n = 0
";

/// The adapter for [`NAMES`] and a type with these members.
fn names(lang: &str, members: &str) -> Result<String, String> {
    let [reset, take, sit] = match lang {
        "go" => ["Reset", "Take", "Sit"],
        _ => ["reset", "take", "sit"],
    };
    let source = format!(
        "// @qedo.model Jar Jar\n// @qedo.package jar\n// @qedo.reset {reset}\n\
         // @qedo.action Kid.take {take}\n// @qedo.action Seat.sit {sit}\n{members}"
    );
    bind::generate(&model(NAMES), lang, &source)
}

#[test]
fn names_go_into_text_and_enums() {
    for (lang, members, lines) in [
        (
            "java",
            "class Jar { int n; String last; void reset(int n, String last) {}
             boolean take(String to, CharSequence kid) { return true; } boolean sit(int id) { return true; } }",
            [
                "target.reset(Math.toIntExact((Long) s.state().get(\"n\")), (String) s.state().get(\"last\"));",
                "target.take((String) s.arg(\"to\"), (String) s.id());",
                "target.sit(Math.toIntExact((Long) s.id()));",
            ],
        ),
        (
            "java",
            "class Jar { enum Name { ana, ben } int n; Name last; void reset(int n, Name last) {}
             boolean take(Jar.Name kid, Other to) { return true; } boolean sit(long seat) { return true; } }",
            [
                "Jar.Name.valueOf((String) s.state().get(\"last\")));",
                "target.take(Jar.Name.valueOf((String) s.id()), Other.valueOf((String) s.arg(\"to\")));",
                "target.sit((long) s.id());",
            ],
        ),
        (
            "kt",
            "enum class Name { ana, ben }
             class Jar(var n: Int, var last: Name) { fun reset(n: Int, last: Name?) {}
             fun take(kid: String?, to: Name): Boolean = true\n fun sit(seat: Int): Boolean = true }",
            [
                " Name.valueOf(s.state()[\"last\"] as String))",
                "target.take(s.id() as String, Name.valueOf(s.arg(\"to\") as String))",
                "target.sit(Math.toIntExact(s.id() as Long))",
            ],
        ),
        (
            "ts",
            "type Name = \"ana\" | 'ben';
             class Jar { n = 1; last = \"\"; reset(n: number, last: Name) {}
             take(kid: string, to?: Name | undefined): boolean { return true } sit(seat: number): boolean { return true } }",
            [
                "s.state[\"last\"] as \"ana\" | \"ben\");",
                "take(s.id as \"ana\" | \"ben\", arg(s, \"to\") as \"ana\" | \"ben\");",
                "sit(s.id as number);",
            ],
        ),
        (
            "go",
            "type Name string\ntype Jar struct { n int; last Name }\nfunc (j *Jar) Reset(n int, last Name) {}
             func (j *Jar) Take(name string, to Name) bool { return true }\nfunc (j *Jar) Sit(seat int8) bool { return true }",
            [
                " Name(s.State[\"last\"].(string)))",
                "Take(s.ID.(string), Name(s.Arg(\"to\").(string)))",
                "Sit(int8(s.ID.(float64)))",
            ],
        ),
        (
            "rs",
            "struct Jar { n: i64, last: String }\nimpl Jar { fn reset(&mut self, n: i64, last: &str) {}
             fn take<'a>(&mut self, kid: &'a str, to: String) -> bool { true } fn sit(&mut self, seat: i8) -> bool { true } }",
            [
                "s.state[\"last\"].as_str().unwrap());",
                "take(s.id.as_ref().ok_or(\"missing ID\")?.as_str().ok_or(\"expected a name\")?, \
                 s.arg(\"to\")?.as_str().ok_or(\"expected a name\")?.to_owned())",
                "ok_or(\"expected a number\")? as i8)",
            ],
        ),
    ] {
        let code = names(lang, members).unwrap();
        for line in lines {
            assert!(code.contains(line), "{line}\n{code}");
        }
        assert!(!code.contains(" is the name of"), "{code}");
    }
}

#[test]
fn a_union_with_text_still_takes_numbers() {
    for (ty, id, k) in [
        (
            "string | number",
            "s.id as number",
            "arg(s, \"k\") as number",
        ),
        (
            "bigint | \"all\"",
            "BigInt(s.id as number)",
            "BigInt(arg(s, \"k\") as number)",
        ),
    ] {
        let jar = format!("export class Jar {{ put(id?: {ty}, k: {ty}, big: 'x' | boolean): void {{}} shake() {{}} }}");
        let code = kids("ts", 2, "1..2", &jar).unwrap();
        assert!(
            code.contains(&format!("const a0 = {id}; const a1 = {k};")),
            "{code}"
        );
    }
    // An optional one takes a name too, but not a type that nobody knows.
    let take = |id: &str| {
        let jar = format!("class Jar {{ n = 1; last = \"\"; reset(n: number, last: string) {{}} take(to: string, id?: {id}): boolean {{ return true }} sit(id: number): boolean {{ return true }} }}");
        names("ts", &jar).unwrap()
    };
    for id in [
        "string | number",
        "\"ana\" | \"ben\" | 3",
        "boolean | string",
        "string",
    ] {
        assert!(take(id).contains(", s.id as "), "{id}");
    }
    for id in ["number", "Key"] {
        assert!(
            take(id).contains("// take does not take the name of the Kid."),
            "{id}"
        );
    }
}

#[test]
fn an_enum_is_found_where_the_code_finds_it() {
    let java = |around: &str, within: &str, ty: &str| {
        let jar = format!("{around} class Jar {{ {within} int n; String last; void reset(int n, String last) {{}} boolean take({ty} kid, String to) {{ return true; }} boolean sit(int id) {{ return true; }} }}");
        names("java", &jar)
    };
    let (kid, zoo) = ("enum Kid { ana, ben }", "class Zoo { enum Kid { cem } }");
    for (around, within, ty, path) in [
        (format!("{kid} {zoo}"), "", "Kid", "Kid.valueOf("),
        (format!("{kid} {zoo}"), "", "Zoo.Kid", "Zoo.Kid.valueOf("),
        (format!("{kid} {zoo}"), kid, "Kid", "Jar.Kid.valueOf("),
        (zoo.to_owned(), "", "Kid", "Zoo.Kid.valueOf("),
        (String::new(), "", "KID", "(String)"),
        (String::new(), "", "java.lang.Object", "(String)"),
        (String::new(), "", "java.io.Serializable", "(String)"),
    ] {
        let code = java(&around, within, ty).unwrap();
        assert!(
            code.contains(&format!("target.take({path}")),
            "{path} {code}"
        );
    }
    let two = format!("{zoo} class Farm {{ enum Kid {{ dana }} }}");
    assert!(java(&two, "", "Kid")
        .unwrap_err()
        .contains("takes kid as Kid"));
    for (companion, path) in [
        ("", "Jar.Companion.Kid.valueOf"),
        (" Kids", "Jar.Kids.Kid.valueOf"),
    ] {
        let code = names("kt", &format!(
            "class Jar(var n: Int, var last: String) {{ companion object{companion} {{ enum class Kid {{ ana, ben }} }}
             fun reset(n: Int, last: String) {{}}
             fun take(kid: Kid, to: String): Boolean = true
             fun sit(seat: Int): Boolean = true\n}}"
        ));
        assert!(code.as_ref().unwrap().contains(path), "{code:?}");
    }
    let alias = "type Name = String;\nstruct Jar { n: i64, last: String }\nimpl Jar { fn reset(&mut self, n: i64, last: &str) {}
                 fn take(&mut self, kid: Name, to: &str) -> bool { true } fn sit(&mut self, seat: i8) -> bool { true } }";
    let code = names("rs", alias).unwrap();
    assert!(
        code.contains("ok_or(\"expected a name\")?.to_owned(), s.arg"),
        "{code}"
    );
}

#[test]
fn names_do_not_go_into_other_types() {
    let java = |take: &str| {
        format!("class Jar {{ int n; String last; void reset(int n, String last) {{}} {take} boolean sit(int id) {{ return true; }} }}")
    };
    let go = |take: &str| {
        format!(
            "type Name int\ntype Jar struct {{ n int; last string }}
             func (j *Jar) Reset(n int, last string) {{}}
             func (j *Jar) Take({take}) bool {{ return true }}
             func (j *Jar) Sit(seat int) bool {{ return true }}"
        )
    };
    let that = "Bind a small method that takes that";
    for (lang, code, wanted, advice) in [
        (
            "java",
            java("boolean take(int kid, String to) { return true; }"),
            "takes kid as int, but the name of the Kid is text",
            that,
        ),
        (
            "java",
            java("boolean take(String kid, char to) { return true; }"),
            "takes to as char, but the parameter to of the action is text",
            that,
        ),
        (
            "go",
            go("kid, to Name"),
            "takes kid as Name, but the name of the Kid is text",
            that,
        ),
        (
            "go",
            go("kid model.Name, to string"),
            "takes model.Name, but the name of the Kid is text",
            "Bind a small method that takes a string",
        ),
        (
            "java",
            java("boolean take(String who, String to) { return true; }"),
            "also takes who, which the action does not have",
            "If that is the name of the Kid, call it kid. Otherwise bind a small method without it",
        ),
    ] {
        let method = if lang == "go" { "Take" } else { "take" };
        let error = names(lang, &code).unwrap_err();
        assert_eq!(error, format!("Kid.take: Jar.{method} {wanted}. {advice}"));
    }
    for string in ["std::string::String", "impl ToString"] {
        let code = format!(
            "struct Jar {{ n: i64, last: String }} impl Jar {{
             fn reset(&mut self, n: i64, last: String) {{}}
             fn take(&mut self, kid: {string}, to: &str) -> bool {{ true }}
             fn sit(&mut self, seat: i64) -> bool {{ true }} }}"
        );
        let code = names("rs", &code).unwrap();
        assert!(!code.contains("does not take"), "{code}");
    }
    for no_text in ["&i64", "&mut str", "&mut String", "Box<str>"] {
        let code = format!(
            "struct Jar {{ n: i64, last: String }} impl Jar {{
             fn reset(&mut self, n: i64, last: String) {{}}
             fn take(&mut self, kid: {no_text}, to: &str) -> bool {{ true }}
             fn sit(&mut self, seat: i64) -> bool {{ true }} }}"
        );
        assert!(names("rs", &code).is_err(), "{no_text}");
    }
    // Only an enum has a constant for each name.
    for (declared, constant) in [
        ("enum Name { ana, ben }", true),
        ("@Deprecated enum Name { ana, ben }", true),
        ("class Name {}", false),
        ("final class Name {}", false),
        ("interface Name {}", false),
    ] {
        let code = java("boolean take(Name kid, String to) { return true; }");
        let found = names("java", &format!("{declared} {code}"));
        assert_eq!(found.is_ok(), constant, "{declared} {found:?}");
        assert!(!constant || found.unwrap().contains("Name.valueOf("));
    }
    for (declared, constant) in [
        ("enum class Name { ana, ben }", true),
        ("internal enum class Name { ana, ben }", true),
        ("class Name", false),
        ("data class Name(val text: String)", false),
        ("interface Name", false),
    ] {
        let code = "class Jar { var n = 3; var last = \"\"\n fun reset(n: Int, last: String) {}\n\
                    fun take(kid: Name, to: String): Boolean = true\n\
                    fun sit(id: Int): Boolean = true\n}";
        let found = names("kt", &format!("{declared}\n{code}"));
        assert_eq!(found.is_ok(), constant, "{declared} {found:?}");
        assert!(!constant || found.unwrap().contains("Name.valueOf("));
    }
    // It takes numbers too, and a `String` object of TypeScript does not.
    let take = |lang: &str, code: &str| {
        let m = model(
            "model \"Jar\"\nvar n: 0..3 = 3\nactor Kid count 2:\n    action take:\n        n = 1\n",
        );
        let source =
            "// @qedo.package jar\n// @qedo.model Jar Jar\n// @qedo.action Kid.take take\n";
        bind::generate(&m, lang, &format!("{source}{code}"))
    };
    // Nothing tells one actor apart from others.
    let one =
        model("model \"Jar\"\nvar n: 0..3 = 3\nactor Kid:\n    action take:\n        n = 1\n");
    let source = "// @qedo.model Jar Jar\n// @qedo.action Kid.take take\n";
    let bind = |take: &str| {
        bind::generate(
            &one,
            "java",
            &format!("{source}class Jar {{ int n; void take({take}) {{}} }}"),
        )
    };
    let code = bind("").unwrap();
    assert!(!code.contains("does not take"), "{code}");
    assert!(bind("int kid").is_err());
    let rust = "struct Jar { n: i64 } impl Jar { fn take(&mut self, kid: impl ToString) {} }";
    let code = take("rs", rust).unwrap();
    assert!(code.contains("self.0.take(u32::"), "{code}");
    let error = take("ts", "class Jar { n = 3; take(kid: String) {} }").unwrap_err();
    assert!(error.contains("takes kid as String"), "{error}");
    let code = names("java", &java("boolean take(String to) { return true; }")).unwrap();
    assert!(
        code.contains("// take does not take the name of the Kid.\n"),
        "{code}"
    );
    let code = names("go", &go("kid any, to string")).unwrap();
    assert!(code.contains("Take(s.ID.(string), "), "{code}");
}

#[test]
fn models_that_a_test_cannot_follow_are_refused_with_advice() {
    let error = |src: &str| {
        let m = model(&format!("model \"Jar\"\nvar n: 0..3 = 3\n{src}"));
        let source = "// @qedo.model Jar Jar\n// @qedo.action Kid.take take\n\
                      class Jar { int n; boolean take(int id) { return true; } }";
        bind::generate(&m, "java", source).unwrap_err()
    };
    let handler = "type Msg = Hello | Bye\nchannel net: Msg max 1\nactor Kid count 2:\n    \
                   action take:\n        send Hello on net\n    on Hello from net:\n        n = 1\n";
    for (src, start, end) in [
        (
            "actor Kid count 2:\n    process:\n        n = 1\n",
            "Kid has a process, whose steps other actors can come between. ",
            " with `qedo verify`",
        ),
        (
            handler,
            "Kid has steps for messages, crashes or time. ",
            " with `qedo verify`",
        ),
        (
            "actor Kid count 2:\n    var had: 0..1 = 0\n    action take:\n        had = 1\n",
            "code cannot be bound to Kid[1].had, a variable of an actor: ",
            "as a map if the actor has several copies",
        ),
        (
            "actor Kid in {(1, 2), (2, 1)}:\n    action take:\n        n = 0\n",
            "the copies of Kid are neither names nor whole numbers of 32 bits",
            "or write the adapter by hand",
        ),
        (
            "actor Kid in {true, false}:\n    action take:\n        n = 0\n",
            "the copies of Kid are neither names",
            "by hand",
        ),
    ] {
        let error = error(src);
        assert!(error.starts_with(start), "{error}");
        assert!(error.ends_with(end), "{error}");
    }
}
