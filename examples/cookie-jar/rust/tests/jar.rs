use jar::Jar;
use qedo_trace::testing::{run, TestFile};

include!("generated/binding.rs");

#[test]
fn the_jar_follows_the_model() {
    let file = TestFile::parse(include_str!("generated/tests.json")).unwrap();
    let new_jar = || JarBinding(Jar { cookies: 3, eaten: 0 });
    run(&file, new_jar).assert_passed();
}
