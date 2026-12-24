//! `examples/wallet.qed` in Rust: actions with arguments.
use qedo_checker::conform::testgen::{generate_cases, Cover};
use qedo_trace::testing::{self, TestFile};

// @qedo.model Wallet Wallet
// @qedo.state coins unlocked
// @qedo.reset reset
// @qedo.observe observe
// @qedo.action spend spend
// @qedo.action earn earn
// @qedo.action flip flip
trait Wallet {
    fn reset(&mut self, coins: i64, unlocked: bool);
    fn observe(&self) -> (i64, bool);
    fn spend(&mut self, n: u8) -> bool;
    fn earn(&mut self, lucky: bool, n: i64) -> bool;
    fn flip(&mut self) -> bool;
}

#[derive(Default)]
struct Purse {
    coins: i64,
    unlocked: bool,
    /// Buggy: looks for a single coin, whatever it spends.
    careless: bool,
}

impl Wallet for Purse {
    fn reset(&mut self, coins: i64, unlocked: bool) {
        self.coins = coins;
        self.unlocked = unlocked;
    }
    fn observe(&self) -> (i64, bool) {
        (self.coins, self.unlocked)
    }
    fn spend(&mut self, n: u8) -> bool {
        let n = i64::from(n);
        let needed = if self.careless { 1 } else { n };
        if !self.unlocked || needed > self.coins {
            return false;
        }
        self.coins = (self.coins - n).max(0);
        true
    }
    fn earn(&mut self, lucky: bool, n: i64) -> bool {
        let gain = if lucky { 2 * n } else { n };
        if !self.unlocked || self.coins + gain > 4 {
            return false;
        }
        self.coins += gain;
        true
    }
    fn flip(&mut self) -> bool {
        self.unlocked = !self.unlocked;
        true
    }
}

include!("binding.rs");

fn tests() -> TestFile {
    let src = include_str!("../../../examples/wallet.qed");
    let parsed = qedo_core::parse(src);
    let model = qedo_checker::compile::compile(src, &parsed.model)
        .unwrap()
        .remove(0);
    let g = generate_cases(&model, Cover::Transitions, 200, true).unwrap();
    TestFile::parse(&g.doc.text()).unwrap()
}

#[test]
fn generated_tests_pass_on_the_purse() {
    testing::run(&tests(), || WalletBinding(Box::<Purse>::default())).assert_passed();
}

#[test]
fn generated_tests_find_the_careless_purse() {
    let careless = || Purse {
        careless: true,
        ..Purse::default()
    };
    let report = testing::run(&tests(), || WalletBinding(Box::new(careless())));
    let summary = report.summary();
    assert!(
        summary.contains("(spend(n: 3)): refusal check failed: accepted disabled action"),
        "{summary}"
    );
}
