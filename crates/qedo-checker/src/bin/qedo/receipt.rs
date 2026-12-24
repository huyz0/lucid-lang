//! What the project's tests say about the generated tests that passed.
use std::{collections::HashSet, fs, io, path::Path, path::PathBuf, time::SystemTime};

/// Names the file in which a Qedo library notes each passed test, as a line
/// with the id of the tests file, a tab and the name of the test.
pub(super) const VARIABLE: &str = "QEDO_RECEIPT";

/// An empty file that is removed at the end, unless Qedo itself is stopped.
pub(super) struct Receipt(PathBuf);

impl Receipt {
    /// The path is new in each run, or Go would reuse an older result. It is
    /// absolute, because tests run in folders of their own.
    pub(super) fn new() -> Result<Self, String> {
        let time = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let name = format!("qedo-receipt-{}-{time}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let make = || -> io::Result<PathBuf> {
            let path = std::path::absolute(&path)?;
            fs::File::create_new(&path)?;
            Ok(path)
        };
        make()
            .map(Self)
            .map_err(|e| format!("{}: {e}", path.display()))
    }

    pub(super) fn path(&self) -> &Path {
        &self.0
    }

    /// What to say when the command succeeded; an error unless each test passed.
    /// `program` is what ran.
    pub(super) fn verdict(
        &self,
        id: &str,
        names: &[String],
        file: &str,
        program: &str,
    ) -> Result<String, String> {
        let notes = fs::read(&self.0).map_err(|e| format!("its notes for qedo are gone: {e}"))?;
        let gradle = program.contains("gradle");
        judge(&String::from_utf8_lossy(&notes), id, names, file, gradle)
    }
}

impl Drop for Receipt {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn judge(
    notes: &str,
    id: &str,
    names: &[String],
    file: &str,
    gradle: bool,
) -> Result<String, String> {
    let passed: HashSet<&str> = notes
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .filter(|(of, _)| *of == id)
        .map(|(_, name)| name)
        .collect();
    let missing: Vec<&str> = names
        .iter()
        .map(String::as_str)
        .filter(|n| !passed.contains(n))
        .collect();
    let all = names.len();
    if missing.is_empty() {
        return Ok(format!("{all} of {all} tests in {file} ran and passed"));
    }
    let mut list = missing[..missing.len().min(3)].join(", ");
    if missing.len() > 3 {
        list += ", ...";
    }
    let hint = if missing.len() < all {
        "does the command select only some of them?"
    } else if !notes.is_empty() {
        "generated tests from another file or an older version ran; which file does your test load?"
    } else if gradle {
        "Gradle skips tests that passed before: write --rerun directly after the test task, \
         and add --no-configuration-cache if the project uses that cache"
    } else {
        "does the command run a test that loads this file, with a current Qedo library, \
         where it can see the variable QEDO_RECEIPT?"
    };
    Err(format!(
        "{} of {all} tests in {file} did not run or did not pass: {list}\n{hint}",
        missing.len()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(n: usize) -> Vec<String> {
        (1..=n).map(|i| format!("test {i}")).collect()
    }

    #[test]
    fn every_test_must_pass_once() {
        let judge = |notes: &str, n| judge(notes, "ab", &names(n), "x.json", false);
        let all = Ok("2 of 2 tests in x.json ran and passed".to_string());
        assert_eq!(judge("ab\ttest 1\nab\ttest 2\n", 2), all);
        // In any order, more than once, beside others, with Windows lines.
        let many = "cd\ttest 1\r\nab\ttest 2\r\nab\ttest 2\r\nab\ttest 1\r\nab\tmore\r\n";
        assert_eq!(judge(many, 2), all);

        let error = |notes: &str, n| judge(notes, n).unwrap_err();
        assert!(error("ab\ttest 1\n", 2).starts_with(
            "1 of 2 tests in x.json did not run or did not pass: test 2\ndoes the command select"
        ));
        let none = error("", 3);
        assert!(none.starts_with(
            "3 of 3 tests in x.json did not run or did not pass: test 1, test 2, test 3\n"
        ));
        assert!(none.contains("current Qedo library"), "{none}");
        assert!(error("", 4).contains(": test 1, test 2, test 3, ...\n"));
        // The same names under another id are other tests.
        let other = error("cd\ttest 1\ncd\ttest 2\n", 2);
        assert!(
            other.contains("2 of 2") && other.contains("another file"),
            "{other}"
        );
    }

    #[test]
    fn the_file_is_new_absolute_and_removed() {
        let receipt = Receipt::new().unwrap();
        let path = receipt.path().to_owned();
        assert!(path.is_absolute());
        assert_eq!(fs::read(&path).unwrap(), b"");
        let none = receipt
            .verdict("ab", &names(1), "x.json", "./gradlew")
            .unwrap_err();
        assert!(
            none.starts_with("1 of 1 tests") && none.contains("--rerun"),
            "{none}"
        );
        fs::write(&path, "ab\ttest 1\n").unwrap();
        assert!(receipt.verdict("ab", &names(1), "x.json", "go").is_ok());
        fs::remove_file(&path).unwrap();
        let gone = receipt
            .verdict("ab", &names(1), "x.json", "go")
            .unwrap_err();
        assert!(gone.starts_with("its notes for qedo are gone: "), "{gone}");
        fs::write(&path, "").unwrap();
        drop(receipt);
        assert!(!path.exists());
    }
}
