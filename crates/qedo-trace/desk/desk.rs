//! `examples/desk.qed` in Rust: a struct without methods for tests.
use qedo_checker::conform::testgen::{generate_cases, Cover};
use qedo_trace::testing::{self, TestFile};
use std::collections::{BTreeSet, VecDeque};

// @qedo.model Help_desk Desk
// @qedo.field now helping
// @qedo.action Kid.join join
// @qedo.action call call
// @qedo.action finish finish
// @qedo.action close close
struct Desk {
    open: bool,
    line: VecDeque<String>,
    helping: Option<String>,
    helped: BTreeSet<String>,
    /// Buggy: a kid that leaves is not noted.
    forgetful: bool,
}

impl Desk {
    fn new() -> Self {
        Self {
            open: true,
            line: VecDeque::new(),
            helping: None,
            helped: BTreeSet::new(),
            forgetful: false,
        }
    }
    /// Puts a kid at the end of the line.
    fn join(&mut self, kid: &str) -> bool {
        let fits = self.open && !self.line.iter().any(|other| other == kid);
        if fits {
            self.line.push_back(kid.to_owned());
        }
        fits
    }
    /// Helps the first kid of the line.
    fn call(&mut self) -> Option<&str> {
        if self.helping.is_some() {
            return None;
        }
        self.helping = self.line.pop_front();
        self.helping.as_deref()
    }
    /// Says goodbye to the kid.
    fn finish(&mut self) -> bool {
        let Some(kid) = self.helping.take() else {
            return false;
        };
        if !self.forgetful {
            self.helped.insert(kid);
        }
        true
    }
    /// Lets nobody else join.
    fn close(&mut self) -> bool {
        std::mem::take(&mut self.open)
    }
}

include!("binding.rs");

fn tests() -> TestFile {
    let src = include_str!("../../../examples/desk.qed");
    let parsed = qedo_core::parse(src);
    let model = qedo_checker::compile::compile(src, &parsed.model)
        .unwrap()
        .remove(0);
    let g = generate_cases(&model, Cover::Transitions, 1000, true).unwrap();
    TestFile::parse(&g.doc.text()).unwrap()
}

#[test]
fn generated_tests_pass_on_the_desk() {
    testing::run(&tests(), || DeskBinding(Desk::new())).assert_passed();
}

#[test]
fn generated_tests_find_the_desks_with_mistakes() {
    let forgetful = || Desk {
        forgetful: true,
        ..Desk::new()
    };
    let summary = testing::run(&tests(), || DeskBinding(forgetful())).summary();
    assert!(
        summary.contains("(finish): expected helped = [\"ana\"], the code has []"),
        "{summary}"
    );
    // Without `reset`, a wrong start must fail.
    let closed = || Desk {
        open: false,
        ..Desk::new()
    };
    let summary = testing::run(&tests(), || DeskBinding(closed())).summary();
    assert!(
        summary.contains("initial state: expected open = true, the code has false"),
        "{summary}"
    );
}
