//! Runs the test command of the project that a model describes.
use super::receipt;
use std::{path::Path, process::Command};

/// Runs a program with the terminal's input and output, without a shell. Its
/// tests note in `receipt` what passed.
/// `Ok` says whether it succeeded, `Err` why it did not start.
pub(super) fn run(command: &[String], receipt: &Path) -> Result<bool, String> {
    let (program, args) = command.split_first().expect("a program");
    let mut reason = None;
    for name in names(program, cfg!(windows)) {
        let status = Command::new(name)
            .args(args)
            .env(receipt::VARIABLE, receipt)
            .status();
        match status {
            Ok(status) => {
                if !status.success() {
                    eprintln!("{program} failed: {status}");
                }
                return Ok(status.success());
            }
            Err(e) => reason = reason.or(Some(e)),
        }
    }
    Err(format!("{program}: {}", reason.expect("one name")))
}

/// Windows finds `go.exe` as `go`, but not `npm.cmd` as `npm`. `./gradlew`
/// there is a script for other systems, beside `gradlew.bat`.
fn names(program: &str, windows: bool) -> Vec<String> {
    let endings: &[&str] = if windows {
        &["", ".cmd", ".bat"]
    } else {
        &[""]
    };
    endings.iter().map(|e| format!("{program}{e}")).collect()
}

#[cfg(test)]
mod tests {
    use super::names;

    #[test]
    fn windows_scripts_are_found_without_their_ending() {
        assert_eq!(names("npm", false), ["npm"]);
        assert_eq!(names("npm", true), ["npm", "npm.cmd", "npm.bat"]);
    }
}
