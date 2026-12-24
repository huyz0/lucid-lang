//! Bank proofs use exactly the source files compiled by the native suites.
use qedo_checker::conform::{
    project,
    proof::{generate_for_project, Obligations},
};
use std::{fs, path::Path, process::Command};

const ACTION: &str = "Teller.transfer";
const BANKS: [(&str, &str, &str, &str); 5] = [
    (
        "crates/qedo-trace/tests/bank.rs",
        "Locked",
        "Racy",
        "Strict",
    ),
    ("libs/go/examples/bank/bank.go", "Locked", "Racy", "Strict"),
    (
        "web/qedo-trace/examples/bank.ts",
        "SafeBank",
        "RacyBank",
        "StrictBank",
    ),
    (
        "libs/jvm/examples/bank-kotlin/src/main/kotlin/bank/Bank.kt",
        "LockedBank",
        "RacyBank",
        "StrictBank",
    ),
    (
        "libs/jvm/examples/bank-kotlin/src/test/java/bank/JavaBankTest.java",
        "JavaBank",
        "RacyJavaBank",
        "StrictJavaBank",
    ),
];

fn copy_parts(path: &str, tmp: &Path) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    let project = qedo_checker::conform::project::load(&root, None).unwrap();
    for file in project.files.iter().skip(1) {
        let out = tmp.join(file.strip_prefix(root.parent().unwrap()).unwrap());
        fs::create_dir_all(out.parent().unwrap()).unwrap();
        fs::copy(file, out).unwrap();
    }
}
fn source(path: &str) -> String {
    fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path),
    )
    .unwrap()
}

#[test]
fn obligations_depend_on_code_and_contract() {
    let tmp = std::env::temp_dir().join(format!("qedo-lower-{}", std::process::id()));
    fs::create_dir(&tmp).unwrap();
    for (path, safe, racy, strict) in BANKS {
        let lang = path.rsplit('.').next().unwrap();
        let src = source(path);
        copy_parts(path, &tmp);
        let file = tmp.join(format!("input.{lang}"));
        let lower = |s: &str, ty: &str| {
            fs::write(&file, s).unwrap();
            let project = project::load(&file, None)?;
            generate_for_project(&project, ty, ACTION)
        };
        let plan = lower(&src, safe).unwrap();
        let p = project::load(&file, None).unwrap();
        check_plan(lang, &src, &p, &plan);
        check_runtime_guards(lang, &src, safe, &plan, &lower);
        if lang == "go" {
            check_bad_postings(&tmp, &src, safe, strict, &lower);
        }
        check_helpers_and_accounts(safe, &p, &plan, &lower);
        check_reassignment(safe, &p, &plan, &lower);
        check_account_keys(lang, &src, safe, &plan, &lower);
        assert!(!plan.partial);
        let delegated = lower(&src, strict).unwrap();
        assert!(!delegated.partial);
        let gate = &delegated
            .queries
            .iter()
            .find(|q| q.label == "early-refusal")
            .unwrap()
            .smt;
        assert!(gate.contains("(not (and (> pre_alice 10)))"), "{gate}");
        assert_eq!(
            delegated.sites.iter().filter(|s| s.role == "call").count(),
            4
        );
        assert!(delegated.sites.iter().any(|s| s.role == "delegate"));
        assert_eq!(
            delegated
                .sites
                .iter()
                .filter(|s| s.role == "helper")
                .count(),
            4
        );
        assert_ne!(plan.queries, lower(&src, racy).unwrap().queries);
        assert_ne!(
            plan.queries,
            lower(&src.replace("old(bob) + 10", "old(bob) + 9"), safe)
                .unwrap()
                .queries
        );
        assert!(lower(
            &src.replace("writer.post(", "sideEffect(); writer.post("),
            safe
        )
        .is_err());
        assert!(lower(&src.replace("writer.post(", "writer.unknown("), safe).is_err());
        assert!(lower(&src.replace("ReversePosting", "UnresolvedPosting"), safe).is_err());
        assert!(lower(&src, "Missing").is_err());
        assert!(lower(&src.replace("return false", "returnfalse"), safe).is_err());
    }
    fs::remove_dir_all(tmp).unwrap();
}

type Lower<'a> = dyn Fn(&str, &str) -> Result<Obligations, String> + 'a;
fn other_teller_key(lang: &str) -> &'static str {
    if lang == "go" {
        "3-teller"
    } else {
        "3 - teller"
    }
}

fn check_account_keys(lang: &str, src: &str, safe: &str, plan: &Obligations, lower: &Lower) {
    let key = other_teller_key(lang);
    assert!(plan
        .sites
        .iter()
        .any(|s| s.role == "lookup" && s.branch == Some(1)));
    assert!(plan
        .sites
        .iter()
        .any(|s| s.role == "reassign" && s.branch == Some(2)));
    assert!(lower(&src.replace(key, "4"), safe).is_err_and(|e| e.contains("missing account key")));
    assert!(lower(&src.replace(key, "unknownKey"), safe).is_err());
    assert!(lower(
        &src.replace("destination = first", "destination = unknownAccount"),
        safe
    )
    .is_err());
}

fn check_plan(lang: &str, src: &str, p: &project::Project, plan: &Obligations) {
    let query = |label: &str| &plan.queries.iter().find(|q| q.label == label).unwrap().smt;
    for label in [
        "account-open-guard",
        "account-close-guard",
        "dynamic-reopen",
        "dynamic-interference",
    ] {
        assert!(query(label).ends_with("(check-sat)\n"));
    }
    assert!(query("helper-range").contains("(+ pre_alice (- 9))"));
    assert!(query("helper-range").contains("(+ pre_bob 9)"));
    let open = query("account-open");
    assert_eq!(open.contains("(assert (>= pre_id 0))"), lang == "rs");
    assert!(open.contains("(= pre_id pre_id)) 1 pre_present"));
    assert!(query("account-close").contains("(= pre_id pre_id)) 0 pre_present"));
    assert!(query("dynamic-transfer").contains("(- peer_source pre_amount)"));
    assert!(query("helper-range").contains("(=> (= dispatch_teller 2) (and (<= (- 2147483648)"));
    assert!(query("update").contains("(or (distinct (ite (= dispatch_teller 1)"));
    assert!(query("guard").contains("(= (+ pre_alice pre_bob) 30)"));
    for (role, count) in [
        ("invariant", 1),
        ("var", 2),
        ("ensures", 2),
        ("enabled", 1),
        ("identity", 2),
        ("capture", 2),
        ("source-lookup", 1),
        ("target-lookup", 1),
    ] {
        assert_eq!(
            plan.sites.iter().filter(|s| s.role == role).count(),
            count,
            "{lang} {role}"
        );
    }
    assert!(!plan.sites.iter().any(|s| s.role == "misdirected"));
    for role in ["lookup", "alias"] {
        assert!(plan
            .sites
            .iter()
            .filter(|s| s.role == role)
            .all(|s| matches!(s.branch, Some(1 | 2))));
    }
    for (role, key) in [("source-lookup", "from"), ("target-lookup", "to")] {
        let site = plan.sites.iter().find(|s| s.role == role).unwrap();
        assert!(src[site.range.clone()].contains(key));
    }
    assert_eq!(
        query("helper-range")
            .matches("(=> (= dispatch_teller")
            .count(),
        8
    );
    for site in plan.sites.iter().filter(|s| s.role == "helper") {
        let expr = &p.text(site.file)[site.range.clone()];
        assert!(
            expr.starts_with("value") || expr.ends_with("1"),
            "{lang}: {expr}"
        );
        assert_eq!(expr.trim(), expr);
    }
}

fn check_runtime_guards(lang: &str, src: &str, safe: &str, plan: &Obligations, lower: &Lower) {
    let mut weak = src
        .replace("amount <= 0", "amount < 0")
        .replace(" < amount", " <= amount");
    for site in plan.sites.iter().filter(|s| s.role == "identity") {
        let check = &src[site.range.clone()];
        let source = check.contains("ource");
        let name = if source { "Source" } else { "Target" };
        let test = match lang {
            "rs" => format!(
                "if old_{}.is_none() {{ return false; }}",
                name.to_lowercase()
            ),
            "go" => format!("if old{name} == nil {{ return false }}"),
            "ts" => format!("if (old{name} === undefined) return false;"),
            "kt" => format!("if (old{name} == null) return false"),
            _ => format!("if (old{name} == null) return false;"),
        };
        if lang == "go" && source {
            let single = lower(&src.replace(check, &test), safe).unwrap();
            let accepted = single
                .queries
                .iter()
                .find(|q| q.label == "dynamic-transfer")
                .unwrap()
                .smt
                .lines()
                .find(|l| l.starts_with("(define-fun actual_accepted"))
                .unwrap();
            assert!(
                accepted.contains("(> pre_sourceGen 0)")
                    && !accepted.contains("(> pre_targetGen 0)")
            );
        }
        weak = weak.replace(check, &test);
    }
    let changed = lower(&weak, safe).unwrap();
    assert_eq!(
        changed
            .sites
            .iter()
            .filter(|s| s.role == "presence-only")
            .count(),
        2
    );
    let smt = &changed
        .queries
        .iter()
        .find(|q| q.label == "dynamic-transfer")
        .unwrap()
        .smt;
    let accepted = smt
        .lines()
        .find(|l| l.starts_with("(define-fun actual_accepted"))
        .unwrap();
    for term in [
        "(> pre_sourceGen 0)",
        "(> pre_targetGen 0)",
        "(>= pre_amount 0)",
        "(> peer_source pre_amount)",
    ] {
        assert!(accepted.contains(term), "{lang}: {accepted}");
    }
}

fn check_bad_postings(tmp: &Path, src: &str, safe: &str, strict: &str, lower: &Lower) {
    for bad in [
        src.replace("amount <= 0 || ", ""),
        src.replace(
            "amount <= 0",
            "!Number.isSafeInteger(amount) || amount <= 0",
        ),
        src.replace("source.balance -= amount", "source.balance = 0"),
        src.replace(
            "type Strict struct{ *Locked }",
            "type Strict struct{ *Strict }",
        ),
    ] {
        assert_ne!(src, bad);
        let ty = if bad.contains("*Strict }") {
            strict
        } else {
            safe
        };
        assert!(lower(&bad, ty).is_err(), "{ty}");
    }
    let state = tmp.join("state.go");
    let original = fs::read_to_string(&state).unwrap();
    fs::write(&state, original.replace("count 2", "count 3")).unwrap();
    assert!(lower(src, safe).is_err_and(|e| e.contains("two tellers")));
    fs::write(state, original).unwrap();
    let bad = src.replace("destination := second", "destination := first");
    let alias = lower(&bad, safe).unwrap();
    assert!(alias.queries.iter().any(|q| q.label == "alias-update"));
    assert!(alias.sites.iter().any(|s| s.role == "misdirected"));
    let part = tmp.join("standard.go");
    let posting = fs::read_to_string(&part).unwrap();
    fs::write(&part, posting.replace("credit(b)", "b-10")).unwrap();
    let debit = lower(src, safe).unwrap();
    assert!(!debit.sites.iter().any(|s| s.role == "misdirected"));
    fs::write(
        &part,
        posting
            .replace("payer := source", "payer := destination")
            .replace("payee := destination", "payee := source"),
    )
    .unwrap();
    let swapped = lower(src, safe).unwrap();
    assert!(swapped.queries.iter().any(|q| q.label == "alias-update"));
    for invalid in [
        posting.replace("struct{}", "struct{ extra int }"),
        format!("{posting}\nvar extra int\n"),
    ] {
        fs::write(&part, invalid).unwrap();
        assert!(lower(src, safe).is_err());
    }
    fs::write(&part, posting).unwrap();
    let duplicated = src.replace(
        "// @qedo.include accounts.go",
        "// @qedo.include accounts.go\n// @qedo.include duplicate.go",
    );
    fs::copy(tmp.join("accounts.go"), tmp.join("duplicate.go")).unwrap();
    assert!(lower(&duplicated, safe).is_err_and(|e| e.contains("ambiguous account map")));
}

fn check_helpers_and_accounts(safe: &str, p: &project::Project, plan: &Obligations, lower: &Lower) {
    let lang = p.language();
    let src = p.source.as_str();
    let helper = &p.files[plan.sites.iter().find(|s| s.role == "helper").unwrap().file];
    let original = fs::read_to_string(helper).unwrap();
    fs::write(helper, original.replace("value", "balance")).unwrap();
    assert_eq!(plan.queries, lower(src, safe).unwrap().queries);
    if lang == "java" {
        let simple = original.replace("private JavaLedger() {}", "");
        assert_ne!(simple, original);
        fs::write(helper, simple).unwrap();
        assert_eq!(plan.queries, lower(src, safe).unwrap().queries);
    }
    fs::write(helper, original).unwrap();
    let accounts = &p.files[plan
        .sites
        .iter()
        .find(|s| s.role == "allocation")
        .unwrap()
        .file];
    let original = fs::read_to_string(accounts).unwrap();
    let invalid = original
        .replace("Cell::new(0)", "shared()")
        .replace("2: {balance: 0}", "2: shared")
        .replace("Account(0)", "existing");
    assert_ne!(invalid, original);
    fs::write(accounts, invalid).unwrap();
    assert!(lower(src, safe).is_err());
    let duplicate = original
        .replace(" 2,", " 1,")
        .replace("[2,", "[1,")
        .replace("2: {", "1: {")
        .replace("2 to Account", "1 to Account");
    fs::write(accounts, duplicate).unwrap();
    assert!(lower(src, safe).is_err());
    if lang == "go" {
        for bad in [
            original.replace("openAccount(id int)", "openAccount(id uint)"),
            original.replace("closeAccount", "openAccount"),
            original
                .split("func (b *Book) closeAccount")
                .next()
                .unwrap()
                .to_string(),
        ] {
            assert_ne!(original, bad);
            fs::write(accounts, bad).unwrap();
            assert!(lower(src, safe).is_err());
        }
        fs::write(accounts, original.replace("delete(b.accounts, id)", "")).unwrap();
        let missing = lower(src, safe).unwrap();
        assert!(!missing.sites.iter().any(|s| s.role == "delete"));
        assert_ne!(missing.queries, plan.queries);
    }
    fs::write(accounts, original).unwrap();
}

fn check_reassignment(safe: &str, p: &project::Project, plan: &Obligations, lower: &Lower) {
    let lang = p.language();
    let src = p.source.as_str();
    // A second name for the same account preserves identity.
    let posting = &p.files[plan.sites.iter().find(|s| s.role == "write").unwrap().file];
    let original = fs::read_to_string(posting).unwrap();
    let binding = original
        .lines()
        .find(|l| l.contains("payee ") && l.contains("destination"))
        .unwrap();
    let chain = format!(
        "{}\n{}",
        binding.replace("payee", "recipient"),
        binding.replace("destination", "recipient")
    );
    fs::write(posting, original.replace(binding, &chain)).unwrap();
    assert_eq!(plan.queries, lower(src, safe).unwrap().queries);
    // Reuse one cursor across two stores. Rebinding must not move the
    // first store to the cursor's final target.
    let cursor = original
        .replace("let payer =", "let mut payer =")
        .replace("val payer =", "var payer =")
        .replace("const payer =", "let payer =")
        .replace(
            "payee.balance",
            if matches!(lang, "kt" | "go") {
                "payer = payee\n        payer.balance"
            } else {
                "payer = payee;\n        payer.balance"
            },
        );
    fs::write(posting, cursor).unwrap();
    assert_eq!(plan.queries, lower(src, safe).unwrap().queries);
    fs::write(posting, original).unwrap();
}

#[test]
fn bank_solver_matrix() {
    let tmp = std::env::temp_dir().join(format!("qedo-proof-{}", std::process::id()));
    fs::create_dir(&tmp).unwrap();
    for solver in ["z3", "cvc5"] {
        if Command::new(solver).arg("--version").output().is_err() {
            eprintln!("skipping {solver}: unavailable");
            continue;
        }
        for (path, safe, racy, strict) in BANKS {
            let src = source(path);
            let lang = path.rsplit('.').next().unwrap();
            copy_parts(path, &tmp);
            let file = tmp.join(format!("input.{lang}"));
            let fixed_gate = src
                .replace("> 10 &&", ">= 10 &&")
                .replace("a <= 10 {", "a < 10 {");
            let bank = BankProof {
                file: &file,
                lang,
                src: &src,
                fixed_gate,
                safe,
                racy,
                strict,
                solver,
            };
            bank.check_transfers();
            bank.check_callees();
            let project = project::load(&file, None).unwrap();
            let plan = generate_for_project(&project, safe, ACTION).unwrap();
            bank.check_dynamic_transfer(&plan);
            bank.check_lifecycle(&project, &plan);
            bank.check_second_teller(&project, &plan);
            bank.check_routes_and_returns();
        }
    }
    fs::remove_dir_all(tmp).unwrap();
}

struct BankProof<'a> {
    file: &'a Path,
    lang: &'a str,
    src: &'a str,
    fixed_gate: String,
    safe: &'a str,
    racy: &'a str,
    strict: &'a str,
    solver: &'a str,
}

impl BankProof<'_> {
    fn prove(&self, s: &str, ty: &str, code: i32, expected: &str) -> String {
        let file = self.file;
        let solver = self.solver;
        let path = file.display();
        fs::write(file, s).unwrap();
        let report = file.with_file_name("result.json");
        let output = Command::new(env!("CARGO_BIN_EXE_qedo"))
            .arg("prove")
            .arg("--studio")
            .arg(&report)
            .arg(file)
            .args(["--action", ACTION, "--impl", ty, "--solver", solver])
            .output()
            .unwrap();
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(output.status.code(), Some(code), "{path} {log}");
        assert!(log.contains(expected), "{path} {log}");
        let json: serde_json::Value = serde_json::from_slice(&fs::read(&report).unwrap()).unwrap();
        fs::remove_file(report).unwrap();
        assert_eq!(json["source"], s);
        if code == 1 {
            self.check_diagnostics(&json, &log, ty, expected);
        }
        log
    }

    fn check_diagnostics(&self, json: &serde_json::Value, log: &str, ty: &str, expected: &str) {
        let sites = json["actions"][ACTION].as_array().unwrap();
        let line = |role: &str| {
            let site = sites.iter().find(|site| site["role"] == role).unwrap();
            let n = site["line"].as_u64().unwrap() as usize;
            assert!(log.contains(&format!(":{n}:")), "{log}");
            let file = site["file"].as_u64().unwrap() as usize;
            let text = if file == 0 {
                json["source"].as_str().unwrap()
            } else {
                json["parts"][file - 1]["source"].as_str().unwrap()
            };
            text.lines().nth(n - 1).unwrap()
        };
        assert!(line("action").contains("@qedo.action"));
        if ty == self.strict && expected.ends_with("early-refusal") {
            assert!(line("guard").contains("10"));
            assert!(line("enabled").contains("@qedo.enabled"));
        }
        if expected.ends_with("alias-update") {
            check_alias_steps(json, log);
        }
        if ty == self.racy {
            assert!(line("yield").contains("@qedo.yield"));
            assert!(line("commit").contains("@qedo.commit"));
            assert!(line("write").contains("debit"));
            assert_eq!(json["runs"][0]["steps"][3]["values"]["alice"], 20);
        }
        if expected.ends_with(" update") && sites.iter().any(|s| s["role"] == "helper") {
            assert!(line("helper").contains("value + 8"));
            assert_eq!(
                sites.iter().find(|s| s["role"] == "helper").unwrap()["field"],
                1
            );
            assert!(line("write").contains("credit"));
            if ty == self.strict {
                assert!(line("delegate").to_lowercase().contains("transfer"));
            }
        }
    }

    fn check_transfers(&self) {
        self.prove(self.src, self.safe, 0, "PROVED");
        self.prove(&self.fixed_gate, self.strict, 0, "PROVED");
        let lost = self.prove(
            self.src,
            self.racy,
            1,
            "COUNTEREXAMPLE interference-initial",
        );
        for value in [
            "pre_alice 30",
            "peer_alice 20",
            "expected_alice 10",
            "actual_alice 20",
            "expected_bob 20",
            "actual_bob 10",
        ] {
            assert!(lost.contains(value), "{lost}");
        }
        let refusal = self.prove(self.src, self.strict, 1, "COUNTEREXAMPLE early-refusal");
        assert!(refusal.contains("pre_alice 10") && refusal.contains("pre_bob 20"));
    }

    fn check_callees(&self) {
        // Mutate only the callee. Both direct and delegated proofs must fail.
        let helper = project::load(self.file, None)
            .unwrap()
            .files
            .into_iter()
            .find(|p| fs::read_to_string(p).unwrap().contains("value + 9"))
            .unwrap();
        let original = fs::read_to_string(&helper).unwrap();
        fs::write(&helper, original.replace("value + 9", "value + 8")).unwrap();
        self.prove(self.src, self.safe, 1, "COUNTEREXAMPLE update");
        self.prove(&self.fixed_gate, self.strict, 1, "COUNTEREXAMPLE update");
        for bad in [
            "value * 2",
            "credit(value)",
            "sideEffect(); return value + 9",
        ] {
            fs::write(&helper, original.replace("value + 9", bad)).unwrap();
            self.prove(self.src, self.safe, 2, "UNSUPPORTED");
        }
        // The net effect is still +10. An overflowing intermediate
        // result cannot be justified by a later subtraction.
        let math = project::load(self.file, None)
            .unwrap()
            .files
            .into_iter()
            .find(|p| fs::read_to_string(p).unwrap().contains("(value) + 1"))
            .unwrap();
        let wrapper = fs::read_to_string(&math).unwrap();
        fs::write(
            &math,
            wrapper.replace("(value) + 1", "(value) - 2147483637"),
        )
        .unwrap();
        fs::write(&helper, original.replace("value + 9", "value + 2147483647")).unwrap();
        self.prove(self.src, self.safe, 1, "COUNTEREXAMPLE helper-range");
        fs::write(&math, wrapper).unwrap();
        fs::write(&helper, original).unwrap();
    }

    fn check_dynamic_transfer(&self, plan: &Obligations) {
        let site_text = |role: &str| {
            let site = plan.sites.iter().rev().find(|s| s.role == role).unwrap();
            &self.src[site.range.clone()]
        };
        let credit = site_text("dynamic-credit");
        let wrong = self.src.replace(credit, &credit.replace('+', "-"));
        let log = self.prove(&wrong, self.safe, 1, "COUNTEREXAMPLE dynamic-transfer");
        assert!(log.contains("dynamic-credit |"));
        let identity = site_text("identity");
        let missing = self.src.replace(identity, "");
        let log = self.prove(&missing, self.safe, 1, "COUNTEREXAMPLE dynamic-reopen");
        assert!(
            log.contains("expected_accepted 0") && log.contains("actual_accepted 1"),
            "{log}"
        );
        let guard = site_text("transfer-guard");
        let relaxed = self
            .src
            .replace(guard, &guard.replace(" < amount", " <= amount"));
        self.prove(&relaxed, self.safe, 1, "COUNTEREXAMPLE dynamic-transfer");
    }

    fn check_lifecycle(&self, project: &project::Project, plan: &Obligations) {
        // Mutate only the book. A duplicate open must not replace a
        // live account, and closing cannot discard a funded one.
        for (role, label) in [
            ("insert", "account-open"),
            ("delete", "account-close"),
            ("open-guard", "account-open-guard"),
            ("close-guard", "account-close-guard"),
        ] {
            let site = plan.sites.iter().rev().find(|s| s.role == role).unwrap();
            let original = project.text(site.file);
            let line = &original[site.range.clone()];
            let bad = lifecycle_fault(role, line);
            assert_ne!(line, bad);
            let account_file = &project.files[site.file];
            let counterexample = |replacement: &str| {
                let mut changed = original.to_owned();
                changed.replace_range(site.range.clone(), replacement);
                fs::write(account_file, changed).unwrap();
                self.prove(self.src, self.safe, 1, &format!("COUNTEREXAMPLE {label}"))
            };
            check_lifecycle_witness(role, &counterexample(&bad));
            if matches!(role, "insert" | "delete") {
                // Returning success without a map change leaves a missing or stale entry.
                counterexample("");
            }
            if role == "insert" && self.lang != "rs" {
                let alias = match self.lang {
                    "go" => "b.accounts[id] = b.accounts[2]",
                    "java" => "accounts.put(id, accounts.get(2));",
                    "kt" => "accounts[id] = accounts.getValue(2)",
                    _ => "this.accounts.set(id, this.accounts.get(2)!);",
                };
                let failure = counterexample(alias);
                assert!(failure.contains("actual_identity 2"), "{failure}");
            }
            fs::write(account_file, original).unwrap();
        }
    }

    fn check_second_teller(&self, project: &project::Project, plan: &Obligations) {
        // Only teller 2 takes the faulty path. A first-target-only
        // analysis would incorrectly certify both implementations.
        let site = plan
            .sites
            .iter()
            .find(|s| s.role == "write" && s.field == Some(1) && s.branch == Some(2))
            .unwrap();
        let path = &project.files[site.file];
        let good = project.text(site.file);
        let statement = &good[site.range.clone()];
        let bad = if self.lang == "rs" {
            statement.replace("crate::math::credit(b)", "b + 9")
        } else {
            format!(
                "{}= b + 9{}",
                statement.split_once('=').unwrap().0,
                if statement.ends_with(';') { ";" } else { "" }
            )
        };
        fs::write(path, good.replace(statement, &bad)).unwrap();
        let failure = self.prove(self.src, self.safe, 1, "COUNTEREXAMPLE update");
        assert!(
            failure.contains("dispatch_teller 2") && failure.contains("b + 9"),
            "{failure}"
        );
        self.prove(&self.fixed_gate, self.strict, 1, "COUNTEREXAMPLE update");
        fs::write(path, good.replace(statement, "")).unwrap();
        self.prove(self.src, self.safe, 1, "COUNTEREXAMPLE update");
        fs::write(
            path,
            good.replace(statement, &format!("{statement}\n{statement}")),
        )
        .unwrap();
        self.prove(self.src, self.safe, 2, "UNSUPPORTED");
        let binding = if self.lang == "go" {
            "payee := destination"
        } else {
            "payee = destination"
        };
        fs::write(
            path,
            good.replace(binding, &binding.replace("destination", "source")),
        )
        .unwrap();
        let fault = self.prove(self.src, self.safe, 1, "COUNTEREXAMPLE alias-update");
        assert!(
            fault.contains("dispatch_teller 2") && fault.contains("misdirected |"),
            "{fault}"
        );
        fs::write(
            path,
            good.replace(binding, &binding.replace("destination", "unknown")),
        )
        .unwrap();
        self.prove(self.src, self.safe, 2, "UNSUPPORTED");
        fs::write(path, good).unwrap();
    }

    fn check_routes_and_returns(&self) {
        self.prove(
            &self.src.replacen("destination,", "source,", 1),
            self.safe,
            1,
            "COUNTEREXAMPLE alias-update",
        );
        let key = other_teller_key(self.lang);
        for (bad, id, highlight) in [
            (self.src.replace(key, "1"), 1, "second"),
            (
                self.src
                    .replace("destination = first", "destination = source"),
                2,
                "destination = source",
            ),
        ] {
            let failure = self.prove(&bad, self.safe, 1, "COUNTEREXAMPLE alias-update");
            assert!(
                failure.contains(&format!("dispatch_teller {id}"))
                    && failure
                        .lines()
                        .any(|l| l.contains("route |") && l.contains(highlight)),
                "{failure}"
            );
        }
        let permissive = self
            .src
            .replace("< 10) return false", "< 0) return false")
            .replace("< 10 {", "< 0 {");
        self.prove(&permissive, self.safe, 1, "COUNTEREXAMPLE guard");
        let rejected = if self.lang == "rs" {
            self.src.replacen("        true", "        false", 1)
        } else {
            self.src.replacen("return true", "return false", 1)
        };
        self.prove(
            &rejected,
            self.safe,
            1,
            "COUNTEREXAMPLE refusal-after-write",
        );
        self.prove(
            &self.src.replace("writer.post(", "writer.unknown("),
            self.safe,
            2,
            "UNSUPPORTED",
        );
    }
}

fn check_lifecycle_witness(role: &str, log: &str) {
    assert!(log.contains("pre_id"), "{log}");
    match role {
        "insert" => assert!(log.contains("actual_balance 9") && log.contains("expected_balance 0")),
        "delete" => {
            assert!(log.contains("actual_present 1") && log.contains("expected_present 0"));
            assert!(!log.contains("(pre_identity 1)") && !log.contains("(pre_identity 2)"));
        }
        _ => {}
    }
}

fn lifecycle_fault(role: &str, line: &str) -> String {
    match role {
        "insert" => line.replace('0', "9"),
        "delete" => line.replace("id", "1"),
        "open-guard" => line
            .replace(" || self.accounts.contains_key(&id)", "")
            .replace(" || b.accounts[id] != nil", "")
            .replace(" || this.accounts.has(id)", "")
            .replace(" || accounts.containsKey(id)", ""),
        _ => String::new(),
    }
}

fn check_alias_steps(json: &serde_json::Value, log: &str) {
    let steps = json["runs"][0]["steps"].as_array().unwrap();
    assert_eq!(steps[0]["values"]["bob"], steps[2]["values"]["bob"]);
    let last_field = if log.contains("dispatch_teller 2") {
        "alice"
    } else {
        "bob"
    };
    assert_eq!(steps[1]["values"][last_field], steps[2]["values"]["alice"]);
    assert_ne!(steps[1]["values"]["bob"], steps[2]["values"]["bob"]);
}

#[test]
fn linked_log_includes_the_deviating_event() {
    let tmp = std::env::temp_dir().join(format!("qedo-log-links-{}", std::process::id()));
    fs::create_dir(&tmp).unwrap();
    let log = tmp.join("run.log");
    fs::write(
        &log,
        r#"{"qedo":{"actor":"Teller","id":1,"step":"transfer","state":{"alice":20,"bob":10}}}
{"qedo":{"actor":"Teller","id":2,"step":"transfer","state":{"alice":20,"bob":10}}}"#,
    )
    .unwrap();
    for (path, _, racy, _) in BANKS {
        let lang = path.rsplit('.').next().unwrap();
        copy_parts(path, &tmp);
        let file = tmp.join(format!("linked.{lang}"));
        let out = tmp.join(format!("{lang}.json"));
        let src = format!(
            "// 🏦\r\n{}",
            source(path).replace('\r', "").replace('\n', "\r\n")
        );
        fs::write(&file, &src).unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_qedo"))
            .arg("verify")
            .arg(&file)
            .arg(&log)
            .args(["--impl", racy, "--studio"])
            .arg(&out)
            .output()
            .unwrap();
        assert_eq!(
            result.status.code(),
            Some(1),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let doc: serde_json::Value = serde_json::from_slice(&fs::read(out).unwrap()).unwrap();
        assert_eq!(doc["runs"][0]["steps"][0]["failed"], false);
        assert_eq!(doc["runs"][0]["steps"][1]["failed"], true);
        let sites = doc["actions"][ACTION].as_array().unwrap();
        let site = sites.iter().find(|s| s["role"] == "commit").unwrap();
        let file = site["file"].as_u64().unwrap() as usize;
        assert!(file > 0);
        let line = doc["parts"][file - 1]["source"]
            .as_str()
            .unwrap()
            .lines()
            .nth(site["line"].as_u64().unwrap() as usize - 1)
            .unwrap();
        assert!(line.trim_start().starts_with("// @qedo.commit"));
        assert_eq!(site["column"], line.len() - line.trim_start().len() + 1);
    }
    fs::remove_dir_all(tmp).unwrap();
}

#[test]
fn linked_log_shows_the_end_of_a_run() {
    let tmp = std::env::temp_dir().join(format!("qedo-log-end-{}", std::process::id()));
    fs::create_dir(&tmp).unwrap();
    let (log, out) = (tmp.join("run.log"), tmp.join("out.json"));
    fs::write(
        &log,
        r#"{"qedo":{"init":true}}
{"qedo":{"actor":"Teller","id":1,"step":"transfer","state":{"alice":20}}}
{"qedo":{"end":true,"state":{"alice":10}}}"#,
    )
    .unwrap();
    let (path, _, racy, _) = BANKS[0];
    let entry = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    let result = Command::new(env!("CARGO_BIN_EXE_qedo"))
        .args([Path::new("verify"), &entry, &log])
        .args(["--impl", racy, "--studio"])
        .arg(&out)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1));
    // Neither event is a method to look for.
    assert_eq!(String::from_utf8_lossy(&result.stderr), "");
    let doc: serde_json::Value = serde_json::from_slice(&fs::read(out).unwrap()).unwrap();
    let steps = doc["runs"][0]["steps"].as_array().unwrap();
    let names: Vec<_> = steps
        .iter()
        .map(|s| s["action"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["initial state", ACTION, "final state"]);
    assert_eq!(steps[2]["failed"], true);
    assert_eq!(steps[2]["roles"], serde_json::json!(["var"]));
    // A run that may lack events has a status of its own.
    fs::write(&log, r#"{"qedo":{"init":true}}"#).unwrap();
    let out = tmp.join("lacks.json");
    let result = Command::new(env!("CARGO_BIN_EXE_qedo"))
        .args([Path::new("verify"), Path::new("--complete"), &entry, &log])
        .arg("--studio")
        .arg(&out)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1));
    let doc: serde_json::Value = serde_json::from_slice(&fs::read(out).unwrap()).unwrap();
    assert_eq!(doc["runs"][0]["status"], "INCOMPLETE");
    fs::remove_dir_all(tmp).unwrap();
}

#[test]
fn typed_location_must_match_the_implementation_and_action() {
    use qedo_checker::conform::symbols::{locate, validate_markers, Declaration};
    for (path, safe, racy, _) in BANKS {
        let entry = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path);
        let p = project::load(&entry, None).unwrap();
        let target = locate(&p, racy, ACTION, None).unwrap();
        assert_ne!(target.file, 0);
        let text = p.text(target.file);
        let start = text[..target.range.start].matches('\n').count() + 1;
        let method = p.method(ACTION).unwrap();
        assert!(text.lines().nth(target.line - 1).unwrap().contains(method));
        let line = if p.language() == "rs" {
            text.lines()
                .position(|s| s.contains(&format!("impl Bank for {racy}")))
                .unwrap()
                + 1
        } else {
            start
        };
        let mut declaration = Declaration {
            path: p.files[target.file].canonicalize().unwrap(),
            line,
            contract: "Bank".into(),
        };
        assert_eq!(
            locate(&p, racy, ACTION, Some(&declaration))
                .unwrap()
                .location(),
            target.location()
        );
        for invalid in [line - 1, text.lines().count() + 1] {
            declaration.line = invalid;
            assert!(locate(&p, racy, ACTION, Some(&declaration)).is_err());
        }
        validate_markers(&p, &target, ACTION).unwrap();
        assert!(validate_markers(&p, &target, "Teller.other").is_err());
        let wrong = Declaration {
            path: entry.canonicalize().unwrap(),
            line: target.line,
            contract: "Bank".into(),
        };
        assert!(locate(&p, racy, ACTION, Some(&wrong)).is_err());
        assert_eq!(locate(&p, safe, ACTION, None).unwrap().file, 0);
        assert!(locate(&p, racy, "Teller.other", None).is_err());
    }
}

#[test]
fn compiler_proofs_require_every_nested_edge() {
    use qedo_checker::conform::{
        proof::generate_at,
        symbols::{locate, CallGraph},
    };
    for (path, safe, _, strict) in BANKS {
        let entry = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path);
        let p = project::load(&entry, None).unwrap();
        let mut target = locate(&p, strict, ACTION, None).unwrap();
        let direct = locate(&p, safe, ACTION, None).unwrap();
        let plan = generate_for_project(&p, strict, ACTION).unwrap();
        let mut graph = CallGraph::default();
        graph.0.insert((
            target.location(),
            p.method(ACTION).unwrap().into(),
            direct.location(),
        ));
        let decl = |role, field, name: &str| {
            let file = plan
                .sites
                .iter()
                .find(|s| s.role == role && s.field == Some(field))
                .unwrap()
                .file;
            (
                file,
                p.text(file)
                    .lines()
                    .position(|l| l.contains(&format!("{name}(")))
                    .unwrap()
                    + 1,
            )
        };
        let location = |site: &qedo_checker::conform::proof::Site| {
            (
                site.file,
                p.text(site.file)
                    .lines()
                    .position(|l| l.contains("post("))
                    .unwrap()
                    + 1,
            )
        };
        let iface = location(plan.sites.iter().find(|s| s.role == "interface").unwrap());
        graph.0.insert((direct.location(), "post".into(), iface));
        let implementations: Vec<_> = plan
            .sites
            .iter()
            .filter(|s| s.role == "implementation")
            .map(location)
            .collect();
        assert_eq!(implementations.len(), 2);
        for &at in &implementations {
            graph.0.insert((iface, "dispatch".into(), at));
        }
        for (i, name) in ["debit", "credit"].iter().enumerate() {
            let leaf = match (p.language(), i) {
                ("rs", 0) => "subtract_funds",
                ("rs", _) => "add_funds",
                (_, 0) => "subtractFunds",
                _ => "addFunds",
            };
            let outer = decl("call", i, name);
            let inner = decl("helper", i, leaf);
            for &at in &implementations {
                graph.0.insert((at, name.to_string(), outer));
            }
            graph.0.insert((outer, leaf.into(), inner));
        }
        target.graph = Some(graph.into());
        assert_eq!(
            generate_at(&p, strict, ACTION, &target).unwrap().queries,
            plan.queries
        );
        let edge = (iface, "dispatch".to_owned(), implementations[1]);
        std::sync::Arc::get_mut(target.graph.as_mut().unwrap())
            .unwrap()
            .0
            .remove(&edge);
        assert!(generate_at(&p, strict, ACTION, &target)
            .err()
            .unwrap()
            .contains("missing compiler dispatch"));
        std::sync::Arc::get_mut(target.graph.as_mut().unwrap())
            .unwrap()
            .0
            .insert(edge);
        let removed = target
            .graph
            .as_ref()
            .unwrap()
            .0
            .iter()
            .find(|(_, id, _)| id.starts_with("add"))
            .unwrap()
            .clone();
        std::sync::Arc::get_mut(target.graph.as_mut().unwrap())
            .unwrap()
            .0
            .remove(&removed);
        assert!(generate_at(&p, strict, ACTION, &target)
            .err()
            .unwrap()
            .contains("missing compiler edge"));
        let (src, id, mut dest) = removed;
        dest.1 += 1;
        std::sync::Arc::get_mut(target.graph.as_mut().unwrap())
            .unwrap()
            .0
            .insert((src, id, dest));
        assert!(generate_at(&p, strict, ACTION, &target)
            .err()
            .unwrap()
            .contains("location mismatch"));
    }
}
#[test]
fn delegation_depth_counts_edges_and_rejects_cycles() {
    let (path, _, _, _) = BANKS[1];
    let tmp = std::env::temp_dir().join(format!("qedo-delegate-{}", std::process::id()));
    fs::create_dir(&tmp).unwrap();
    copy_parts(path, &tmp);
    let root = tmp.join("root.go");
    let check = |count: usize, base: &str| {
        let mut body = String::new();
        for i in 0..count {
            let next = if i + 1 == count {
                base.to_owned()
            } else {
                format!("Gate{}", i + 1)
            };
            body.push_str(&format!("type Gate{i} struct{{ *{next} }}\nfunc (b Gate{i}) Transfer(teller int) bool {{\n if a, _ := b.Balances(); a <= 10 {{ return false }}\n return b.{next}.Transfer(teller)\n}}\n"));
        }
        fs::write(
            &root,
            source(path).replace(
                "// @qedo.model BankLimit",
                &format!("{body}// @qedo.model BankLimit"),
            ),
        )
        .unwrap();
        let p = project::load(&root, None).unwrap();
        generate_for_project(&p, "Gate0", ACTION)
    };
    let limit = check(32, "Locked").unwrap();
    assert_eq!(
        limit.sites.iter().filter(|s| s.role == "delegate").count(),
        32
    );
    assert!(check(33, "Locked").is_err_and(|e| e.contains("depth exceeds")));
    assert!(check(2, "Gate0").is_err_and(|e| e.contains("recursive delegation")));
    assert!(check(1, "Gate0").is_err_and(|e| e.contains("recursive delegate")));
    fs::remove_dir_all(tmp).unwrap();
}
