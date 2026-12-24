//! Tells `qedo tests … -- COMMAND` which tests passed.
use super::TestFile;
use std::{fs::OpenOptions, io::Write, path::Path};

/// Notes a passed test in the file that Qedo names, if it started the tests.
pub(super) fn passed(file: &TestFile, test: &str) {
    if let Some(path) = std::env::var_os("QEDO_RECEIPT") {
        note(Path::new(&path), file, test);
    }
}

/// Without the note, Qedo reports the test as not run, so errors need no word.
fn note(path: &Path, file: &TestFile, test: &str) {
    if let Ok(mut out) = OpenOptions::new().append(true).open(path) {
        let _ = out.write_all(format!("{}\t{test}\n", file.id).as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{run, Adapter, Step};
    use serde_json::{json, Map, Value};

    const FILE: &str = r#"{"qedo_tests":1,"id":"ab12","types":{"n":"int"},"tests":[
        {"name":"test 1","steps":[{"init":true,"state":{"n":0}}]},
        {"name":"test 2","steps":[{"init":true,"state":{"n":1}}]}]}"#;

    struct Zero;
    impl Adapter for Zero {
        fn reset(&mut self, _: &Step) {}
        fn run(&mut self, _: &Step) -> Result<(), String> {
            Ok(())
        }
        fn observe(&self) -> Map<String, Value> {
            Map::from_iter([("n".to_string(), json!(0))])
        }
    }

    /// Runs itself again with the variable, which must not change while other
    /// tests run.
    #[test]
    fn only_passed_tests_are_noted() {
        let file = TestFile::parse(FILE).unwrap();
        if std::env::var_os("QEDO_RECEIPT").is_some() {
            let report = run(&file, || Zero);
            assert!(!report.passed());
            return;
        }
        let path = std::env::temp_dir().join(format!("qedo-note-{}", std::process::id()));
        std::fs::write(&path, "").unwrap();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "testing::receipt::tests::only_passed_tests_are_noted",
            ])
            .env("QEDO_RECEIPT", &path)
            .status()
            .unwrap();
        assert!(status.success());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "ab12\ttest 1\n");
        note(&path, &file, "more");
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "ab12\ttest 1\nab12\tmore\n"
        );
        std::fs::remove_file(&path).unwrap();
        // Qedo makes the file, so nobody else does.
        note(&path, &file, "late");
        assert!(!path.exists());
    }
}
