//! The questions for the solver stay as they are.
//!
//! `tests/questions.txt` holds the number of questions and a hash of their
//! text for each model in `tests/models`. No solver runs, so a change shows up
//! even if the answers would stay the same. After a change that is meant,
//! compare the questions with `qedo induct --smt-out`, make sure that the
//! verdicts in the other tests still hold, and run this with `UPDATE_GOLDEN=1`.

use qedo_induct::{prove, Answer, Limits};
use std::path::Path;

fn questions(src: &str) -> String {
    let parsed = qedo_core::parse(src);
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut count = 0;
    // Once as if every proof succeeds, and once as if none does, which asks
    // for examples at small sizes.
    for all in [Answer::Unsat, Answer::Unknown("".into())] {
        let mut ask = |scripts: &[String]| {
            for byte in scripts.iter().flat_map(|s| s.bytes()) {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
            }
            // The first questions are whether the model has an initial state.
            let first = count == 0;
            count += scripts.len();
            let answer = match first {
                true => Answer::Sat(String::new()),
                false => all.clone(),
            };
            Ok(vec![answer; scripts.len()])
        };
        let limits = Limits {
            size: 1,
            ..Limits::default()
        };
        let result = prove(src, &parsed.model, limits, &mut ask, &mut |_, _| true);
        if let Err((why, line)) = result.unwrap() {
            return format!("line {line}: {why}");
        }
    }
    format!("{count} questions, {hash:016x}")
}

#[test]
fn golden() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut lines = vec![];
    for entry in std::fs::read_dir(tests.join("models")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "qed") {
            let name = path.file_stem().unwrap().to_str().unwrap();
            let src = std::fs::read_to_string(&path).unwrap();
            lines.push(format!("{name}: {}\n", questions(&src)));
        }
    }
    lines.sort();
    let file = tests.join("questions.txt");
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(&file, lines.concat()).unwrap();
    }
    assert_eq!(std::fs::read_to_string(&file).unwrap(), lines.concat());
}
