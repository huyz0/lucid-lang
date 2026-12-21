//! Cross-language fixtures also protect the checked-in adapters against drift.
use lucid_checker::{
    compile,
    conform::{
        bind, instrument,
        jsonv::Json,
        testgen::{generate_cases, Cover},
    },
    ir::Model,
};
use std::{fs, path::Path, process::Command};

const BANK: &str = include_str!("../../../examples/bank.lucid");
const SOURCE: &str = include_str!("../../lucid-trace/tests/bank.rs");

fn model(src: &str) -> Model {
    let parsed = lucid_core::parse(src);
    assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
    compile::compile(src, &parsed.model).unwrap().remove(0)
}

#[test]
fn bank_bindings_are_current() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (src, out) in [
        (
            "crates/lucid-trace/tests/bank.rs",
            "crates/lucid-trace/tests/generated/bank.rs",
        ),
        (
            "libs/go/examples/bank/bank.go",
            "libs/go/examples/bank/binding_test.go",
        ),
        (
            "web/lucid-trace/examples/bank.ts",
            "web/lucid-trace/examples/binding.ts",
        ),
        (
            "libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/Bank.kt",
            "libs/jvm/examples/bank-kotlin/src/test/kotlin/bank/KotlinBankBinding.kt",
        ),
        (
            "libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaBankTest.java",
            "libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaBankBinding.java",
        ),
    ] {
        let run = Command::new(env!("CARGO_BIN_EXE_lucid"))
            .current_dir(&root)
            .args(["bind", "examples/bank.lucid", src])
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
        ("// @lucid.reset", "// reset"),
        ("state alice bob", "state alice extra"),
        ("reset set", "reset set\n// @lucid.reset set"),
        (
            "action Teller.transfer transfer",
            "action Teller.transfer transfer\n// @lucid.action Teller.transfer other",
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
        "// @lucid.package bank\n{}",
        lucid_checker::conform::project::load(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../lucid-trace/tests/bank.rs"),
            Some("Bank"),
        )
        .unwrap()
        .bindings
        .replace("Teller.transfer", "flip")
    );
    for (lang, cast) in [
        ("rs", "as_bool()"),
        ("kt", "as Boolean"),
        ("java", "(Boolean)"),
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
    let limited = model(include_str!("cases/limits.lucid"));
    assert!(generate_cases(&limited, Cover::Transitions, 100, true).is_err());
}

#[test]
fn multiple_actions_including_a_permanently_disabled_one() {
    let m=model("model \"Counter\"\nvar n: 0..1 = 0\naction up:\n    when n == 0\n    n += 1\naction stopHere:\n    when n > 1\n    n = 0\n");
    let source="// @lucid.model Counter Counter\n// @lucid.state n\n// @lucid.reset reset\n// @lucid.observe value\n// @lucid.action up increment\n// @lucid.action stopHere stopHere";
    let code = bind::generate(&m, "java", source).unwrap();
    assert!(code.contains("target.increment()") && code.contains("target.stopHere()"));
    assert!(code.contains("snapshot[0]"));
    let file = generate_cases(&m, Cover::Transitions, 10, true).unwrap();
    assert_eq!(file.tests, 4);
    assert_eq!(file.doc.text().matches("\"refuse\":true").count(), 3);
}

#[test]
fn instrumented_sources_are_current() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for src in [
        "crates/lucid-trace/tests/bank/racy.rs",
        "libs/go/examples/bank/racy.go",
        "web/lucid-trace/examples/racy-bank.ts",
        "libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/RacyBank.kt",
        "libs/jvm/examples/bank-kotlin/src/test/java/bank/RacyJavaBank.java",
        "crates/lucid-trace/examples/bank.rs",
        "crates/lucid-trace/tests/bank.rs",
        "libs/go/examples/bank/bank.go",
        "web/lucid-trace/examples/bank.ts",
        "libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/Bank.kt",
        "libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaBankTest.java",
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_lucid"))
            .current_dir(&root)
            .args(["instrument", "examples/bank.lucid", src, "--check"])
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
    let source = "if ok {\r\n    // @lucid.commit Teller.transfer log id alice=account.a\r\n}\r\n";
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
        assert_eq!(updated.matches("lucid:generated").count(), 1);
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
        let invalid = format!("code\n// @lucid.commit {body}\n");
        assert!(instrument::generate(&m, "java", &invalid)
            .unwrap_err()
            .contains("line 2"));
    }
    assert!(instrument::generate(&m, "rs", "old(); // lucid:generated").is_err());
    assert!(instrument::generate(&m, "rs", "no markers").is_err());
    let broken = "// @lucid.commit Teller.transfer log id\nlog // lucid:begin\n";
    assert!(instrument::generate(&m, "rs", broken).is_err());
    assert!(instrument::generate(&m, "rs", &format!("{broken}do_work();")).is_err());
}

#[test]
fn instrument_top_level_and_single_actor_actions() {
    let m = model(
        "var n: 0..1 = 0\naction clear:\n    n = 0\nactor Agent:\n    action raiseValue:\n        n = 1\n",
    );
    let source = "// @lucid.commit clear tr\n// @lucid.commit Agent.raiseValue tr";
    for (lang, method) in [
        ("go", "Single"),
        ("rs", "single"),
        ("kt", "actor"),
        ("ts", "actor"),
        ("java", "actor"),
    ] {
        let out = instrument::generate(&m, lang, source).unwrap();
        assert!(out.contains(&format!(".{method}(\"Agent\")")));
        assert_eq!(out.matches("lucid:generated").count(), 2);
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
        let src = "// @lucid.yield tr id\n";
        let out = instrument::generate(&m, lang, src).unwrap();
        assert_eq!(out, format!("{src}{call} // lucid:generated\n"));
        assert_eq!(instrument::generate(&m, lang, &out).unwrap(), out);
    }
    for src in [
        "// @lucid.yield tr",
        "// @lucid.yield tr id()",
        "// @lucid.yield",
    ] {
        assert!(instrument::generate(&m, "go", src).is_err());
    }
}

#[test]
fn instrumentation_only_refreshes_selected_sections() {
    let m = model(BANK);
    let prefix = "// @lucid.model Other\n// @lucid.commit unrelated tr\n";
    let body = "  // @lucid.model Bank Bank\n// @lucid.commit Teller.transfer log id\n";
    let suffix = "// @lucid.part OtherPart\n// @lucid.yield invalid\n";
    for lang in ["java", "kt", "go", "rs", "ts"] {
        let input = format!("{prefix}{body}{suffix}");
        let updated = instrument::generate(&m, lang, &input).unwrap();
        assert!(updated.starts_with(prefix));
        assert!(updated.ends_with(suffix));
        assert_eq!(updated.matches("lucid:generated").count(), 1);
        assert_eq!(updated, instrument::generate(&m, lang, &updated).unwrap());
    }
}

const SINGLE: &str = "// @lucid.model Switch Relay
// @lucid.state lit
// @lucid.reset reset
// @lucid.observe value
// @lucid.action flip toggle";

#[test]
fn adapters_require_one_complete_binding_per_member() {
    let m = model("model \"Switch\"\nvar lit: bool = true\naction flip:\n    lit = not lit\n");
    let source = format!("// @lucid.package demo\n{SINGLE}");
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
    use lucid_checker::conform::schedules::{plans, Mode};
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
        ("log // lucid:begin", "orphaned"),
        ("// @lucid.yield", "missing action"),
        ("// @lucid.commit", "missing action"),
    ] {
        assert!(instrument::generate(&m, "rs", text)
            .unwrap_err()
            .contains(msg));
    }
    for line in [".actor(id", ".actor(id); call()", ".other()"] {
        let src = format!(
            "// @lucid.yield tr id\ntr // lucid:begin\n{line}\n.emit(); // lucid:generated\n"
        );
        assert!(instrument::generate(&m, "rs", &src)
            .unwrap_err()
            .contains("unexpected code"));
    }
}
