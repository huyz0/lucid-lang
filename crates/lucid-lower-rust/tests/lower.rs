//! Crates the translator must refuse, and the ways to compile one.
//! The meaning of translated methods is tested by `tools/lower/check.py`.
use std::{
    fs,
    path::{Path, PathBuf},
};

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("lucid-rs-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn lower(file: &Path, method: &str) -> serde_json::Value {
    let text = lucid_lower_rust::lower(file, "Acc", method).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// Reasons why the translation of `take` cannot be followed everywhere.
fn reasons(file: &Path) -> Vec<String> {
    let program = lower(file, "take");
    let functions = program["functions"].as_object().unwrap().values();
    let blocks = functions.flat_map(|f| f["blocks"].as_array().unwrap());
    let ops = blocks.flat_map(|b| b.as_array().unwrap());
    ops.filter(|op| op["op"] == "unsupported")
        .map(|op| op["why"].as_str().unwrap().to_owned())
        .collect()
}

const TAKE: &str = "impl Acc { pub fn take(&mut self) -> bool { self.n > 3 } }";

#[test]
fn a_file_without_a_package_is_compiled_alone() {
    let dir = Dir::new("alone");
    let file = dir.write("acc.rs", &format!("pub struct Acc {{ n: i32 }}\n{TAKE}"));
    let program = lower(&file, "take");
    let entry = &program["functions"]["entry"];
    assert_eq!(program["fields"], serde_json::json!(["n"]));
    assert_eq!(entry["file"], "acc.rs");
    assert_eq!(entry["line"], 2);
    assert_eq!(reasons(&file), [""; 0]);
    let missing = lucid_lower_rust::lower(&file, "Acc", "give").unwrap_err();
    assert_eq!(missing, "Acc has no method give");
    let broken = dir.write("broken.rs", "fn");
    let error = lucid_lower_rust::lower(&broken, "Acc", "take").unwrap_err();
    assert!(error.starts_with("rustc: error"), "{error}");
}

#[test]
fn the_target_that_contains_the_file_is_compiled() {
    let dir = Dir::new("targets");
    let manifest = "[package]\nname = \"a-b\"\nversion = \"0.0.0\"\nedition = \"2021\"\n";
    dir.write("Cargo.toml", manifest);
    let code = |n| {
        format!("pub struct Acc {{ {n}: i32 }}\nimpl Acc {{ pub fn take(&mut self) -> bool {{ self.{n} > 3 }} }}\n")
    };
    dir.write("src/lib.rs", "pub mod part;\n");
    dir.write(
        "src/main.rs",
        &format!("{}fn main() {{}}\n", code("program")),
    );
    dir.write("src/part.rs", "pub mod deep;\nmod inner { pub mod last; }\n#[path = \"odd.rs\"]\nmod renamed;\n#[cfg(windows)]\nmod absent;\n");
    dir.write("src/part/deep.rs", "pub struct Deep { pub module: i32 }\n");
    dir.write(
        "src/part/inner/last/mod.rs",
        &code("deep")
            .replace("i32", "super::super::deep::Deep")
            .replace("self.deep", "self.deep.module"),
    );
    dir.write("src/odd.rs", "pub struct Odd;\n");
    dir.write("tests/checks.rs", &code("test"));
    for (file, field) in [
        ("src/part/inner/last/mod.rs", "deep.module"),
        ("src/main.rs", "program"),
        ("tests/checks.rs", "test"),
    ] {
        let program = lower(&dir.0.join(file), "take");
        assert_eq!(program["fields"], serde_json::json!([field]), "{file}");
        assert_eq!(program["functions"]["entry"]["file"], file);
    }
}

#[test]
fn types_that_depend_on_the_build_are_refused() {
    let dir = Dir::new("build");
    let refused = |text: &str| {
        let file = dir.write("acc.rs", text);
        lucid_lower_rust::lower(&file, "Acc", "take").unwrap_err()
    };
    let unclear = "the crate has several types named Acc, or its parts depend on the build";
    let fields = "pub struct Acc { #[cfg(windows)] w: i32, n: i32 }\n";
    assert_eq!(refused(&format!("{fields}{TAKE}")), unclear);
    let twice = "pub struct Acc { n: i32 }\nmod m { pub struct Acc { k: i32 } }\n";
    assert_eq!(refused(&format!("{twice}{TAKE}")), unclear);
    let own = "pub struct Acc { n: i32 }\npub struct Mutex(i32);\n";
    assert_eq!(
        refused(&format!("{own}{TAKE}")),
        "the crate has a type of its own named Mutex"
    );
    // Another type of this kind only matters where it is used.
    let file = dir.write(
        "acc.rs",
        "pub enum Kind { #[cfg(windows)] A, B, C }
pub struct Acc { kind: Kind, n: i32 }
impl Acc { pub fn take(&mut self) -> bool { self.kind = Kind::C; self.n > 3 } }",
    );
    assert_eq!(lower(&file, "take")["fields"], serde_json::json!(["n"]));
}

#[test]
fn functions_with_one_name_in_several_modules_are_told_apart() {
    let dir = Dir::new("names");
    let file = dir.write(
        "acc.rs",
        "mod a { pub const K: i32 = 1; pub fn least() -> i32 { K } }
mod b { pub const K: i32 = 2; pub fn least() -> i32 { K } }
pub struct Acc { n: i32 }
impl Acc { pub fn take(&mut self) -> bool { self.n > a::least() + b::least() + a::K } }",
    );
    assert_eq!(reasons(&file), [""; 0]);
    let program = lower(&file, "take");
    let names: Vec<_> = program["functions"].as_object().unwrap().keys().collect();
    let shared = [
        "const a::K",
        "const b::K",
        "entry",
        "fn a::least",
        "fn b::least",
    ];
    for name in shared {
        assert!(names.iter().any(|n| *n == name), "{names:?}");
    }
}

#[test]
fn references_that_leave_the_method_are_refused() {
    let dir = Dir::new("escape");
    let refused = |body: &str| {
        let file = dir.write(
            "acc.rs",
            &format!(
                "use std::{{cell::Cell, fmt::Display}};
pub struct Slot<'a> {{ to: Option<&'a mut i32> }}
type Hidden = Cell<i32>;
pub struct Inner {{ hidden: Hidden }}
pub struct Acc {{ n: i32, inner: Inner }}
fn show(value: impl Display) {{ println!(\"{{value}}\") }}
impl Display for Inner {{
    fn fmt(&self, _: &mut std::fmt::Formatter) -> std::fmt::Result {{
        self.hidden.set(3);
        Ok(())
    }}
}}
impl Acc {{ {body} }}"
            ),
        );
        reasons(&file).join("; ")
    };
    let stored = refused(
        "pub fn take<'a>(&'a mut self, slot: &mut Slot<'a>) { slot.to = Some(&mut self.n) }",
    );
    assert!(stored.contains("is stored"), "{stored}");
    let shown = refused("pub fn take(&mut self) { println!(\"{}\", self.inner) }");
    assert!(shown.contains("gets a value of type &Inner"), "{shown}");
    let generic = refused("pub fn take(&mut self) { show(&self.inner) }");
    assert!(
        generic.contains("is generic") || generic.contains("impl Display"),
        "{generic}"
    );
    let boxed = refused("pub fn take(&mut self) { let mut v = vec![&mut self.n]; *v[0] = 3 }");
    assert!(!boxed.is_empty());
}
