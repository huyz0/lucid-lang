//! States kept on disk, checkpoints and resuming (Unix only).
#![cfg(unix)]

use qedo_checker::explore::{DiskOptions, Options};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("qedo-suite-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn render(src: &str, opts: &Options) -> String {
    match qedo_checker::check_with(src, opts) {
        Ok(reports) => reports.iter().map(qedo_checker::render).collect(),
        Err(diags) => diags
            .iter()
            .map(|d| format!("{}\n", d.render(src)))
            .collect(),
    }
}

/// The report without the note that says the run was resumed.
fn without_resume_note(r: &str) -> String {
    r.lines()
        .filter(|l| !l.contains("resumed from a checkpoint"))
        .map(|l| format!("{l}\n"))
        .collect()
}

fn disk(dir: &Path, resume: bool, every: Duration) -> Options {
    Options {
        disk: Some(DiskOptions {
            dir: dir.to_path_buf(),
            resume,
            every,
            model: 0,
        }),
        ..Options::default()
    }
}

/// Stops after `n` batches.
fn stop_after(n: usize, mut o: Options) -> Options {
    let calls = Arc::new(AtomicUsize::new(0));
    o.stop = Some(Arc::new(move || {
        calls.fetch_add(1, Ordering::Relaxed) + 1 >= n
    }));
    o
}

const GRID: &str = "var x: 0..30 = 0
var y: 0..30 = 0
var z: 0..9 = 0
action IncX:
    when x < 30
    x += 1
action IncY:
    when y < 30
    y += 1
action Spin:
    z = (z + 1) mod 10
expect \"x and y small\": always x + y < 55
expect \"corner\": possible x == 29 and y == 29
expect \"come back\": always possible z == 0
expect \"z moves\": eventually z == 5
";

/// A run stopped after some batches and resumed reports exactly what an
/// uninterrupted run does, on one thread or several.
#[test]
fn a_resumed_run_reports_the_same() {
    resumes(GRID);
    // Without rules that follow steps, the steps are not stored.
    let (rules, _) = GRID.split_once("expect \"come back\"").unwrap();
    resumes(&format!(
        "{rules}expect \"start\": conserved 1 if x + y > 50 else 0\n"
    ));
}

fn resumes(src: &str) {
    let whole = render(src, &Options::default());
    assert!(whole.contains("✗ \"x and y small\""), "{whole}");
    // Checkpoints only when stopped, or after every batch until then.
    for (workers, batches, every) in [(1, 1, 3600), (1, 2, 0), (3, 1, 0), (3, 2, 3600)] {
        let dir = temp_dir(&format!("grid-{workers}-{batches}"));
        let every = Duration::from_secs(every);
        let first = Options {
            workers,
            ..stop_after(batches, disk(&dir, false, every))
        };
        let cut = render(src, &first);
        assert!(cut.contains("time limit"), "{cut}");
        assert!(dir.join("states.bin").exists());
        let again = Options {
            workers,
            ..disk(&dir, true, Duration::from_secs(3600))
        };
        let resumed = render(src, &again);
        assert!(
            resumed.contains("resumed from a checkpoint with"),
            "{resumed}"
        );
        assert_eq!(without_resume_note(&resumed), whole, "{workers} {batches}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

/// Every golden model, checkpointed after each batch and resumed from the
/// last checkpoint, gives its saved report.
#[test]
fn every_golden_model_survives_a_checkpoint() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dirs = [
        (root.join("tests/cases"), root.join("tests/cases")),
        (
            root.join("../qedo-core/tests/scenarios"),
            root.join("tests/expected"),
        ),
    ];
    let mut checked = 0;
    for (models, expected) in dirs {
        let mut files: Vec<PathBuf> = std::fs::read_dir(&models)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "qed"))
            .collect();
        files.sort();
        for path in files {
            let name = path.file_stem().unwrap().to_str().unwrap().to_string();
            if cfg!(debug_assertions) && name == "paxos" {
                continue;
            }
            let src = std::fs::read_to_string(&path).unwrap();
            let want = std::fs::read_to_string(expected.join(format!("{name}.out"))).unwrap();
            let dir = temp_dir(&format!("golden-{name}"));
            let first = render(&src, &disk(&dir, false, Duration::ZERO));
            assert_eq!(first, want, "{name}");
            if !dir.join("checkpoint.bin").exists() {
                // Not explored: the model has errors.
                continue;
            }
            let resumed = render(&src, &disk(&dir, true, Duration::ZERO));
            assert_eq!(without_resume_note(&resumed), want, "{name}");
            checked += 1;
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
    assert!(checked > 40, "{checked}");
}

/// Checkpoints are written only when due; one that cannot be written is
/// reported once, and the run goes on.
#[test]
fn checkpoints_when_due_and_failures_once() {
    let dir = temp_dir("due");
    let r = render(GRID, &disk(&dir, false, Duration::from_secs(3600)));
    assert_eq!(r, render(GRID, &Options::default()));
    assert!(!dir.join("checkpoint.bin").exists());
    std::fs::remove_dir_all(&dir).unwrap();
    // The temporary file is in the way: every write fails.
    let dir = temp_dir("blocked");
    std::fs::create_dir_all(dir.join("checkpoint.tmp/x")).unwrap();
    let r = render(GRID, &disk(&dir, false, Duration::ZERO));
    assert_eq!(
        r.matches("a checkpoint could not be written").count(),
        1,
        "{r}"
    );
    assert!(r.contains("✗ \"x and y small\""), "{r}");
    std::fs::remove_dir_all(&dir).unwrap();
    // An old checkpoint that cannot be removed stops a new run.
    let dir = temp_dir("stuck");
    std::fs::create_dir_all(dir.join("checkpoint.bin/x")).unwrap();
    let r = render(GRID, &disk(&dir, false, Duration::ZERO));
    assert!(r.contains("cannot keep states in"), "{r}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn resuming_needs_a_matching_checkpoint() {
    let dir = temp_dir("refuse");
    // Nothing to resume from.
    let r = render(GRID, &disk(&dir, true, Duration::ZERO));
    assert!(r.contains("cannot resume from"), "{r}");
    let r = render(
        GRID,
        &stop_after(1, disk(&dir, false, Duration::from_secs(3600))),
    );
    assert!(r.contains("time limit"));
    // Another model, or other settings.
    let other = GRID.replace("0..9", "0..8");
    let r = render(&other, &disk(&dir, true, Duration::ZERO));
    assert!(r.contains("for another model or other settings"), "{r}");
    let fewer = Options {
        max_states: Some(1_000_000),
        ..disk(&dir, true, Duration::ZERO)
    };
    let r = render(GRID, &fewer);
    assert!(r.contains("for another model or other settings"), "{r}");
    // A damaged checkpoint.
    let path = dir.join("checkpoint.bin");
    let mut bytes = std::fs::read(&path).unwrap();
    let k = bytes.len() / 2;
    bytes[k] ^= 1;
    std::fs::write(&path, &bytes).unwrap();
    let r = render(GRID, &disk(&dir, true, Duration::ZERO));
    assert!(r.contains("damaged checkpoint"), "{r}");
    std::fs::remove_dir_all(&dir).unwrap();
    // A directory that cannot be made.
    let file = temp_dir("a-file");
    std::fs::write(&file, "").unwrap();
    let r = render(GRID, &disk(&file.join("sub"), false, Duration::ZERO));
    assert!(r.contains("cannot keep states in"), "{r}");
    std::fs::remove_file(&file).unwrap();
}

/// Each model of a sweep gets its own directory.
#[test]
fn sweeps_keep_each_model_apart() {
    let src = "const N = 2
var x: 0..5 = 0
action Up:
    when x < N
    x += 1
expect \"small\": always x <= N
check:
    N in 2..3
";
    let dir = temp_dir("sweep");
    let whole = render(src, &Options::default());
    let first = render(src, &disk(&dir, false, Duration::ZERO));
    assert_eq!(first, whole);
    for k in [1, 2] {
        assert!(dir.join(format!("model-{k}/checkpoint.bin")).exists());
    }
    let resumed = render(src, &disk(&dir, true, Duration::ZERO));
    assert_eq!(without_resume_note(&resumed), whole);
    assert_eq!(resumed.matches("resumed from").count(), 2);
    std::fs::remove_dir_all(&dir).unwrap();
}
