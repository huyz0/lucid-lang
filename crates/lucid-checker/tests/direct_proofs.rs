//! Check the formulas and source coordinates even when no solver is installed.
use lucid_checker::conform::{
    contracts, instrument,
    proof::{self, Obligations},
};

const CONTRACT: &str = r#"// @lucid.model Wallet Ledger
// @lucid.state left right
// @lucid.var left: -5..30 = 20
// @lucid.var right: 0..30 = 0
// @lucid.reset reset
// @lucid.observe balances
// @lucid.actor User count 2
// @lucid.action User.moveFunds transfer
// @lucid.enabled left >= 10
// @lucid.ensures left == old(left) - 10
// @lucid.ensures right == old(right) + 10
// @lucid.invariant "sum": left + right == 20
// @lucid.possible "spent": right == 20
"#;

const RUST: &str = r#"impl Ledger for Wallet {
    fn transfer(&self, teller:u32) -> bool {
        let (left,right)=self.balances();
        if left < 10 { return false; }
        // @lucid.yield self.log teller
        let mut b=self.b.lock().unwrap();
        *b=(left-10,right+10);
        // @lucid.commit User.moveFunds self.log teller left=b.0 right=b.1
        true
    }
}"#;
const TS: &str = r#"class Wallet {
    async transfer(teller:number) {
        // @lucid.yield this.log teller
        if (this.left < 10) return false;
        this.left -= 10;
        this.right += 10;
        // @lucid.commit User.moveFunds this.log teller left=this.left right=this.right
        return true;
    }
}"#;

fn source(lang: &str, contract: &str, body: &str) -> String {
    let src = format!("{contract}\n{body}");
    let text = contracts::extract(&src).unwrap();
    let m = lucid_checker::compile::compile(&text, &lucid_core::parse(&text).model)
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
        assert_eq!(
            sites("action"),
            ["// @lucid.action User.moveFunds transfer"]
        );
        assert_eq!(sites("enabled"), ["// @lucid.enabled left >= 10"]);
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
    for invalid in [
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
    let src="// @lucid.commit User.moveFunds outside\n// @lucid.yield outside\n// @lucid.action other\n// @lucid.enabled false\n// @lucid.action User.moveFunds\n// @lucid.unchanged right\n// @lucid.commit other inside\n// @lucid.commit User.moveFunds inside\n// @lucid.yield inside\n";
    let start = src.find("// @lucid.commit other").unwrap();
    let found = proof::sites(src, "User.moveFunds", Some(start..src.len()));
    assert_eq!(
        found.iter().map(|s| s.role).collect::<Vec<_>>(),
        ["action", "unchanged", "commit", "yield"]
    );
    assert_eq!(
        &src[found[2].range.clone()],
        "// @lucid.commit User.moveFunds inside"
    );
}
