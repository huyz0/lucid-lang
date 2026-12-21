//! Shared CLI option parsing and input selection.
use std::process::ExitCode;

pub(super) fn usage() -> ExitCode {
    eprint!("{}", include_str!("usage.txt"));
    ExitCode::from(2)
}

/// Options and positional arguments. `flags` take no value; `valued` take one.
pub(super) struct Args {
    flags: Vec<String>,
    pub(super) values: Vec<(String, String)>,
    pub(super) files: Vec<String>,
}

pub(super) fn parse_args(rest: &[String], flags: &[&str], valued: &[&str]) -> Option<Args> {
    let mut out = Args {
        flags: vec![],
        values: vec![],
        files: vec![],
    };
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        if flags.contains(&a.as_str()) {
            out.flags.push(a.clone());
        } else if valued.contains(&a.as_str()) {
            if a == "--model" && !flags.contains(&"--all") && out.value(a).is_some() {
                return None;
            }
            out.values.push((a.clone(), it.next()?.clone()));
        } else if a.starts_with('-') {
            return None;
        } else {
            out.files.push(a.clone());
        }
    }
    Some(out)
}

impl Args {
    pub(super) fn flag(&self, f: &str) -> bool {
        self.flags.iter().any(|x| x == f)
    }

    pub(super) fn value(&self, k: &str) -> Option<&str> {
        self.values
            .iter()
            .rev()
            .find(|(x, _)| x == k)
            .map(|(_, v)| v.as_str())
    }

    pub(super) fn number(&self, k: &str, default: usize) -> Option<usize> {
        match self.value(k) {
            None => Some(default),
            Some(v) => v.parse().ok(),
        }
    }

    #[cfg(not(target_family = "wasm"))]
    pub(super) fn model_path(&self) -> Option<&str> {
        match self.files.as_slice() {
            [path] if path.ends_with(".lucid") => Some(path),
            _ => None,
        }
    }
}

/// A single host file can describe both the model and the implementation.
pub(super) fn binding_inputs(args: &Args) -> Option<(&String, &String)> {
    match args.files.as_slice() {
        [source] if host_source(source) => Some((source, source)),
        [path, source] => Some((path, source)),
        _ => None,
    }
}

pub(super) fn host_source(path: &str) -> bool {
    matches!(
        std::path::Path::new(path)
            .extension()
            .and_then(|s| s.to_str()),
        Some("java" | "kt" | "rs" | "ts" | "go")
    )
}

#[cfg(test)]
mod tests {
    use super::parse_args;

    #[test]
    fn repeated_options_use_the_last_value() {
        let input = ["--max", "2", "--max", "5"].map(String::from);
        let args = parse_args(&input, &[], &["--max"]).unwrap();
        assert_eq!(args.number("--max", 1), Some(5));
        assert_eq!(args.number("--gap", 3), Some(3));
    }

    #[test]
    fn only_batch_commands_allow_multiple_models() {
        let input = ["--model", "One", "--model", "Two"].map(String::from);
        assert!(parse_args(&input, &[], &["--model"]).is_none());
        let args = parse_args(&input, &["--all"], &["--model"]).unwrap();
        assert_eq!(args.values.len(), 2);
    }
}
