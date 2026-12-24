//! Check the formulas and source coordinates even when no solver is installed.
use qedo_checker::conform::{
    contracts, instrument,
    proof::{self, Obligations},
};

const CONTRACT: &str = r#"// @qedo.model Wallet Ledger
// @qedo.state left right
// @qedo.var left: -5..30 = 20
// @qedo.var right: 0..30 = 0
// @qedo.reset reset
// @qedo.observe balances
// @qedo.actor User count 2
// @qedo.action User.moveFunds transfer
// @qedo.enabled left >= 10
// @qedo.ensures left == old(left) - 10
// @qedo.ensures right == old(right) + 10
// @qedo.invariant "sum": left + right == 20
// @qedo.possible "spent": right == 20
"#;

const RUST: &str = r#"impl Ledger for Wallet {
    fn transfer(&self, teller:u32) -> bool {
        let (left,right)=self.balances();
        if left < 10 { return false; }
        // @qedo.yield self.log teller
        let mut b=self.b.lock().unwrap();
        *b=(left-10,right+10);
        // @qedo.commit User.moveFunds self.log teller left=b.0 right=b.1
        true
    }
}"#;
const TS: &str = r#"class Wallet {
    async transfer(teller:number) {
        // @qedo.yield this.log teller
        if (this.left < 10) return false;
        this.left -= 10;
        this.right += 10;
        // @qedo.commit User.moveFunds this.log teller left=this.left right=this.right
        return true;
    }
}"#;

fn source(lang: &str, contract: &str, body: &str) -> String {
    let src = format!("{contract}\n{body}");
    let text = contracts::extract(&src).unwrap();
    let m = qedo_checker::compile::compile(&text, &qedo_core::parse(&text).model)
        .unwrap()
        .remove(0);
    instrument::generate(&m, lang, &src).unwrap()
}
fn generate(lang: &str, src: &str) -> Result<Obligations, String> {
    proof::generate(src, lang, "Wallet", "User.moveFunds")
}

#[test]
fn check_stale_reads_and_writes_at_their_real_source_locations() {
    for (lang, body, stale) in [("rs", RUST, true), ("ts", TS, false)] {
        let src = source(lang, CONTRACT, body);
        let plan = generate(lang, &src).unwrap();
        assert!(!plan.partial);
        let query = |key: &str| &plan.queries.iter().find(|q| q.label == key).unwrap().smt;
        assert!(query("initial-domain").contains("(<= (- 5) 20 30)"));
        assert!(query("update").contains("(define-fun actual_left () Int (+ pre_left (- 10)))"));
        assert!(query("update").contains("(define-fun actual_right () Int (+ pre_right 10))"));
        assert!(query("guard").contains("(distinct (>= pre_left 10) (>= pre_left 10))"));
        assert_eq!(
            plan.queries
                .iter()
                .any(|q| q.label == "interference-initial"),
            stale
        );
        let resumed = if stale {
            "(+ pre_right 10)"
        } else {
            "(+ (+ pre_right 10) 10)"
        };
        assert!(query("interference-update")
            .contains(&format!("(define-fun actual_right () Int {resumed})")));
        let sites = |role: &str| {
            plan.sites
                .iter()
                .filter(|s| s.role == role)
                .map(|s| src[s.range.clone()].trim())
                .collect::<Vec<_>>()
        };
        assert_eq!(sites("action"), ["// @qedo.action User.moveFunds transfer"]);
        assert_eq!(sites("enabled"), ["// @qedo.enabled left >= 10"]);
        assert_eq!(sites("ensures").len(), 2);
        assert_eq!(sites("read").len(), usize::from(stale));
        assert_eq!(sites("yield").len(), 1);
        assert_eq!(sites("commit").len(), 1);
        assert_eq!(sites("write").len(), if stale { 1 } else { 2 });
        assert_eq!(
            sites("return"),
            [if stale { "true" } else { "return true;" }]
        );
    }
}

#[test]
fn direct_proofs_reject_unsupported_effects_and_handle_single_actors() {
    // A field name alone does not imply the two-slot map projection.
    let partial = source("ts", CONTRACT, &TS.replace("this.right", "afterBob"));
    generate("ts", &partial).unwrap();
    let src = source("ts", CONTRACT, TS);
    for invalid in [
        src.replace("this.left -=", "this.right -="),
        src.replace("this.right +=", "this.right *="),
        src.replace("return true;", "return accepted;"),
        src.replace("return true;", "return true; work();"),
        src.replace("async transfer", "async *transfer"),
        src.replace("teller:number", "teller:number=1"),
        src.replace("10;", "10; work();"),
        src.replace("old(left) - 10", "old(left) * 10"),
    ] {
        assert!(generate("ts", &invalid).is_err(), "{invalid}");
    }
    let rejected = generate("ts", &src.replace("return true;", "return false;")).unwrap();
    assert!(rejected
        .queries
        .iter()
        .any(|q| q.label == "refusal-after-write"));
    let one = source("ts", &CONTRACT.replace("count 2", "count 1"), TS);
    let plan = generate("ts", &one).unwrap();
    assert!(plan.scope.contains("without interference"));
    assert!(!plan
        .queries
        .iter()
        .any(|q| q.label.starts_with("interference")));
    let src = source("rs", CONTRACT, RUST);
    let refusal = generate("rs", &src.replace("true", "false")).unwrap();
    assert!(refusal
        .queries
        .iter()
        .any(|q| q.label == "refusal-after-write"));
    assert_eq!(
        refusal.sites.iter().filter(|s| s.role == "write").count(),
        1
    );
    for invalid in [
        src.replace("b.1", "b.2"),
        src.replace("b.0", "b.2"),
        src.replace("true", "return true;"),
        src.replace("b.1", "b.0"),
        src.replace("left-10", "right-10"),
        src.replace("true", "ok"),
        src.replace("*b=", "*c="),
    ] {
        assert!(generate("rs", &invalid).is_err());
    }
}

#[test]
fn markers_only_belong_to_the_selected_method_and_action() {
    let src="// @qedo.commit User.moveFunds outside\n// @qedo.yield outside\n// @qedo.action other\n// @qedo.ensures left == 0\n// @qedo.unchanged right\n// @qedo.enabled false\n// @qedo.action User.moveFunds\n// @qedo.unchanged right\n// @qedo.commit other inside\n// @qedo.commit User.moveFunds inside\n// @qedo.yield inside\n";
    let start = src.find("// @qedo.commit other").unwrap();
    let found = proof::sites(src, "User.moveFunds", Some(start..src.len()));
    assert_eq!(
        found.iter().map(|s| s.role).collect::<Vec<_>>(),
        ["action", "unchanged", "commit", "yield"]
    );
    assert_eq!(
        &src[found[2].range.clone()],
        "// @qedo.commit User.moveFunds inside"
    );
}
#[test]
fn top_level_action_is_selected_by_name() {
    let contract = CONTRACT
        .replace("// @qedo.actor User count 2\n", "")
        .replace("User.moveFunds", "moveFunds");
    let contract=format!("{contract}// @qedo.action stay stay\n// @qedo.enabled false\n// @qedo.unchanged left right\n");
    let src = source(
        "ts",
        &contract,
        &TS.replace("User.moveFunds this.log teller", "moveFunds this.log"),
    );
    let plan = proof::generate(&src, "ts", "Wallet", "moveFunds").unwrap();
    assert!(plan
        .queries
        .iter()
        .find(|q| q.label == "guard")
        .unwrap()
        .smt
        .contains("(distinct (>= pre_left 10) (>= pre_left 10))"));
}

#[test]
fn parallel_snapshot_assignments_retain_both_old_values() {
    let ts = TS
        .replace("if (this.left < 10) return false;", "")
        .replace(
            "// @qedo.yield",
            "const [a,b]=[this.left,this.right];\n if(a<10) return false;\n // @qedo.yield",
        )
        .replace(
            "this.left -= 10;\n        this.right += 10;",
            "[this.left,this.right]=[a-10,b+10];",
        );
    let go = r#"package bank
type Wallet struct{}
func (b *Wallet) transfer(teller int) bool {
 b.mu.Lock()
 a,c:=b.left,b.right
 b.mu.Unlock()
 if a < 10 {return false}
 // @qedo.yield b.log teller
 b.mu.Lock()
 defer b.mu.Unlock()
 b.left,b.right=a-10,c+10
 // @qedo.commit User.moveFunds b.log teller left=b.left right=b.right
 return true
}"#;
    for (lang, body) in [("ts", ts.as_str()), ("go", go)] {
        let src = source(lang, CONTRACT, body);
        let plan = generate(lang, &src).unwrap();
        let read = plan.sites.iter().find(|s| s.role == "read").unwrap();
        assert!(src[read.range.clone()].starts_with(if lang == "go" {
            "a,c:="
        } else {
            "const [a,b]"
        }));
        assert_eq!(plan.sites.iter().filter(|s| s.role == "write").count(), 1);
        assert!(plan
            .queries
            .iter()
            .any(|q| q.label == "interference-update"));
    }
}
#[test]
fn locked_field_writes_must_be_distinct_and_inside_the_lock() {
    let body = r#"class Wallet {
    boolean transfer(int teller){
        // @qedo.yield log teller
        synchronized(this) {
            if(left < 10) return false;
            left -= 10;
            right += 10;
            // @qedo.commit User.moveFunds log teller
            return true;
        }
    }
}"#;
    let src = source("java", CONTRACT, body);
    let plan = generate("java", &src).unwrap();
    assert_eq!(plan.sites.iter().filter(|s| s.role == "write").count(), 2);
    let nested = src.replace("left -= 10;", "{ left -= 10; }");
    assert!(generate("java", &nested).is_err());
    let aliased = source(
        "java",
        CONTRACT,
        &body
            .replace(
                "log teller\n            return",
                "log teller right=left\n            return",
            )
            .replace("right +=", "left +="),
    );
    assert!(generate("java", &aliased).is_err_and(|e| e.contains("aliased state")));
}

#[test]
fn rust_cell_projections_require_both_observed_slots() {
    let body = r#"impl Ledger for Wallet {
    fn transfer(&self, teller:u32) -> bool {
        // @qedo.yield self.log teller
        let b=self.b.lock().unwrap();
        if b.alice.balance.get() < 10 { return false; }
        b.alice.balance.set(b.alice.balance.get()-10);
        b.bob.balance.set(b.bob.balance.get()+10);
        let after=(b.alice.balance.get(),b.bob.balance.get());
        // @qedo.commit User.moveFunds self.log teller left=after.0 right=after.1
        true
    }
}"#;
    // Cell writes require the verified posting implementation.
    assert!(generate("rs", &source("rs", CONTRACT, body))
        .is_err_and(|e| e.contains("unexpected assignment")));
    for bad in ["after.0", "after.1"] {
        let broken = source("rs", CONTRACT, &body.replace(bad, "unknown"));
        assert!(generate("rs", &broken).is_err_and(|e| e.contains("expected let mut b")));
    }
}

#[test]
fn proofs_refuse_what_only_tests_can_leave_out_or_rename() {
    let src = source("ts", CONTRACT, TS);
    generate("ts", &src).unwrap();
    for (line, wanted) in [
        ("// @qedo.ignore right", "right is ignored, which only"),
        (
            "// @qedo.field right spent",
            "right has a `field`, which only",
        ),
    ] {
        let e = generate("ts", &format!("{line}\n{src}")).err().unwrap();
        assert!(e.contains(wanted), "{e}");
    }
    for line in ["// @qedo.state left right\n", "// @qedo.reset reset\n"] {
        let e = generate("ts", &src.replace(line, "")).err().unwrap();
        assert!(e.contains("required directives"), "{e}");
    }
}
