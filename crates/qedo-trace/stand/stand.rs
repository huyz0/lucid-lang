//! `examples/stand.qed` in Rust: a struct whose methods say in different ways
//! that they refused.
use qedo_checker::conform::testgen::{generate_cases, Cover};
use qedo_trace::testing::{self, TestFile};

// @qedo.model Lemonade_stand Stand
// @qedo.state cups
// @qedo.reset reset
// @qedo.observe cups
// @qedo.action pour pour
// @qedo.action sell sell
// @qedo.action give give
// @qedo.action spill spill
#[derive(Default)]
struct Stand {
    cups: i64,
    /// Buggy: does not say that the cups did not fit.
    forgetful: bool,
}

/// There is no room for more cups.
struct Full;

impl Stand {
    fn reset(&mut self, cups: i64) {
        self.cups = cups;
    }
    fn cups(&self) -> i64 {
        self.cups
    }
    fn pour(&mut self, n: i64) -> Result<(), Full> {
        if self.cups + n <= 3 {
            self.cups += n;
        } else if !self.forgetful {
            return Err(Full);
        }
        Ok(())
    }
    /// The price of a cup, if there is one.
    fn sell(&mut self) -> Option<i64> {
        if self.cups == 0 {
            return None;
        }
        self.cups -= 1;
        Some(25)
    }
    fn give(&mut self, n: i64) -> Result<bool, String> {
        if n < 0 {
            return Err("cannot give fewer than no cups".into());
        }
        if n > self.cups {
            return Ok(false);
        }
        self.cups -= n;
        Ok(true)
    }
    fn spill(&mut self) {
        self.cups = 0;
    }
}

include!("binding.rs");

fn tests() -> TestFile {
    let src = include_str!("../../../examples/stand.qed");
    let parsed = qedo_core::parse(src);
    let model = qedo_checker::compile::compile(src, &parsed.model)
        .unwrap()
        .remove(0);
    let g = generate_cases(&model, Cover::Transitions, 200, true).unwrap();
    TestFile::parse(&g.doc.text()).unwrap()
}

#[test]
fn generated_tests_pass_on_the_stand() {
    testing::run(&tests(), || StandBinding(Stand::default())).assert_passed();
}

#[test]
fn generated_tests_find_the_forgetful_stand() {
    let forgetful = || Stand {
        forgetful: true,
        ..Stand::default()
    };
    let summary = testing::run(&tests(), || StandBinding(forgetful())).summary();
    assert!(
        summary.contains("(pour(n: 1)): refusal check failed: accepted disabled action"),
        "{summary}"
    );
}
