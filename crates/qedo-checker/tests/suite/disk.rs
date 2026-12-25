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

/// The report without the note that says the run was resumed or started over.
fn without_resume_note(r: &str) -> String {
    r.lines()
        .filter(|l| !l.contains("resumed from a checkpoint") && !l.contains(STARTED_OVER))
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

const STARTED_OVER: &str = "started over, because the earlier run had not saved any";

/// Stops at question `n`. There is one before each state, more in a step with
/// many choices, and one after each batch.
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

/// A run stopped in the middle and resumed reports exactly what an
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
    for (workers, questions, every) in [(1, 700, 3600), (1, 5000, 0), (3, 700, 0), (3, 8000, 3600)]
    {
        let dir = temp_dir(&format!("grid-{workers}-{questions}"));
        let every = Duration::from_secs(every);
        let first = Options {
            workers,
            ..stop_after(questions, disk(&dir, false, every))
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
        assert_eq!(
            without_resume_note(&resumed),
            whole,
            "{workers} {questions}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

/// Steps with many choices, some with several results, errors or the same
/// result as others.
const WIDE: &str = "var x: 0..19 = 0
action jump(a: 0..9, b: 0..9):
    when a * b != 42
    x = (x + a * b) mod 20
action count:
    for i in 0..69:
        if i mod 7 == x mod 7:
            x = i mod 20
action guess:
    pick a from 0..99
    when a > 70
    assert x < 18
    x = a mod 20
monitor \"M\":
    var seen: 0..3 = 0
    on jump:
        when x mod 5 == 0
        pick s from 0..3
        seen = s
expect \"all\": possible x == 19
expect \"small step\": always x - was x < 15
expect \"back\": always possible x == 0
";

/// Wherever the time ends, also in the middle of a step, the state counts as
/// not explored, and a resumed run finds what a whole one does.
#[test]
fn a_step_that_is_cut_is_done_again() {
    let (states, _) = WIDE.split_once("expect \"small step\"").unwrap();
    // Orders can be skipped if no rule or monitor watches the steps.
    let apart = "var x: 0..19 = 0
var y: 0..9 = 0
action jump(a: 0..9, b: 0..9):
    x = (x + a * b) mod 20
action turn(a: 0..99):
    when y < 9 and a > 90
    y += 1
action rare(a: 0..99):
    when a > 98 and x == 3
    assert y > 8
expect \"all\": possible x == 19
";
    for (n, src) in [WIDE, states, apart].into_iter().enumerate() {
        for skip in [None, Some(true)] {
            let options = |workers, o| Options {
                workers,
                skip_orders: skip,
                ..o
            };
            let whole = render(src, &options(1, Options::default()));
            assert!(whole.contains("reached in "), "{whole}");
            assert!(whole.contains("assertion on line"), "{whole}");
            let skipped = skip.is_some() && !whole.contains("no orders of steps were skipped");
            assert_eq!(skipped, skip.is_some() && src == apart, "{whole}");
            // The first ones end in the first state, with several workers too.
            let early = (2..10).map(|questions| (3, questions));
            let later = (0..20).map(|k| (1 + k % 3, 2 + k * 19));
            for (workers, questions) in early.chain(later) {
                let dir = temp_dir(&format!("wide-{n}-{}", skip.is_some()));
                let hour = Duration::from_secs(3600);
                let part = stop_after(questions, disk(&dir, false, hour));
                let part = render(src, &options(workers, part));
                assert!(part.contains("time limit"), "{questions}: {part}");
                let rest = render(src, &options(workers, disk(&dir, true, hour)));
                assert_eq!(without_resume_note(&rest), whole, "{workers} {questions}");
                std::fs::remove_dir_all(&dir).unwrap();
                // Without a disk, it reports the same as with one.
                let one = options(1, stop_after(questions, Options::default()));
                let part = stop_after(questions, disk(&dir, false, hour));
                let one = render(src, &one);
                assert_eq!(one, render(src, &options(1, part)));
                std::fs::remove_dir_all(&dir).unwrap();
                // More workers find the same, except the count of a later batch.
                let more = stop_after(questions, Options::default());
                if questions < 10 {
                    assert_eq!(one, render(src, &options(workers, more)), "{questions}");
                }
            }
        }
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
    // Only the one from the start is there, and it is enough to resume.
    let again = render(GRID, &disk(&dir, true, Duration::from_secs(3600)));
    assert!(again.contains(STARTED_OVER), "{again}");
    assert_eq!(without_resume_note(&again), r);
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

const SWEEP: &str = "const N = 2
var x: 0..5 = 0
action Up:
    when x < N
    x += 1
expect \"small\": always x <= N
check:
    N in 2..3
";

/// Each model of a sweep gets its own directory.
#[test]
fn sweeps_keep_each_model_apart() {
    let src = SWEEP;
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

/// Models that ended before a checkpoint was due, and models that the earlier
/// run never reached, do not stop a sweep from being resumed.
#[test]
fn a_sweep_resumes_whatever_each_model_had_reached() {
    let hour = Duration::from_secs(3600);
    let src = SWEEP.replace("2..3", "2..4");
    let whole = render(&src, &Options::default());
    let dir = temp_dir("sweep-parts");
    let fresh = || assert_eq!(render(&src, &disk(&dir, false, hour)), whole);
    let resume = |src: &str| render(src, &disk(&dir, true, hour));
    // As after a run that was killed in model `k`.
    let unreached = |k: usize| {
        for k in k + 1..=3 {
            std::fs::remove_dir_all(dir.join(format!("model-{k}"))).unwrap();
        }
    };
    // All of them ended.
    fresh();
    let r = resume(&src);
    assert_eq!(without_resume_note(&r), whole);
    assert_eq!(r.matches(STARTED_OVER).count(), 3, "{r}");
    // The later ones were not reached.
    for k in [2, 1] {
        fresh();
        unreached(k);
        let r = resume(&src);
        assert_eq!(without_resume_note(&r), whole);
        assert_eq!(r.matches(STARTED_OVER).count(), k, "{r}");
        // Now they can be resumed as well.
        assert_eq!(resume(&src).matches(STARTED_OVER).count(), 3);
    }
    // With another model or other settings, nothing is explored.
    fresh();
    unreached(1);
    let r = resume(&src.replace("0..5", "0..6"));
    assert_eq!(r.matches("for another model").count(), 1, "{r}");
    assert_eq!(r.matches("cannot resume from").count(), 3, "{r}");
    assert!(!dir.join("model-2").exists());
    std::fs::remove_dir_all(&dir).unwrap();
    // Nor in a directory without any run.
    let r = resume(&src);
    assert_eq!(r.matches("cannot resume from").count(), 3, "{r}");
    assert!(!dir.exists());
}

/// A new run forgets the checkpoints of an older one, also for the models it
/// does not reach.
#[test]
fn a_new_sweep_forgets_older_checkpoints() {
    let hour = Duration::from_secs(3600);
    let dir = temp_dir("sweep-old");
    render(SWEEP, &disk(&dir, false, hour));
    let new = SWEEP.replace("0..5", "0..6");
    // Ends in its first model, as if it were killed there.
    let killed = Options {
        progress: Some(Arc::new(|_| panic!("killed"))),
        ..disk(&dir, false, hour)
    };
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| render(&new, &killed)));
    assert!(r.is_err());
    assert!(dir.join("model-1/checkpoint.bin").exists());
    assert!(!dir.join("model-2/checkpoint.bin").exists());
    let r = render(&new, &disk(&dir, true, hour));
    assert_eq!(without_resume_note(&r), render(&new, &Options::default()));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Random runs use no files, so they leave those of another run alone.
#[test]
fn random_runs_keep_the_checkpoints_of_a_sweep() {
    let hour = Duration::from_secs(3600);
    let dir = temp_dir("sweep-random");
    let whole = render(SWEEP, &disk(&dir, false, hour));
    let random = Options {
        engine: Some(qedo_checker::ir::Engine::Simulate),
        ..disk(&dir, false, hour)
    };
    render(SWEEP, &random);
    // The same when the model itself asks for random runs.
    let source = format!("{SWEEP}    engine simulate\n");
    let r = render(&source, &disk(&dir, false, hour));
    assert!(r.contains("✓ \"small\""), "{r}");
    let r = render(SWEEP, &disk(&dir, true, hour));
    assert_eq!(without_resume_note(&r), whole);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// While a sweep runs, no other run touches the files of any of its models.
#[test]
fn a_sweep_in_use_is_left_alone() {
    let hour = Duration::from_secs(3600);
    let dir = temp_dir("sweep-busy");
    render(SWEEP, &disk(&dir, false, hour));
    let saved =
        || [1, 2].map(|k| std::fs::read(dir.join(format!("model-{k}/checkpoint.bin"))).ok());
    let before = saved();
    let other = SWEEP.replace("0..5", "0..6");
    let claim = qedo_checker::disk::claim(&dir).unwrap();
    for resume in [false, true] {
        let r = render(&other, &disk(&dir, resume, hour));
        assert_eq!(r.matches("another run is using").count(), 2, "{r}");
    }
    assert_eq!(saved(), before);
    drop(claim);
    // The same for a run that uses the files of one model only.
    let _claim = qedo_checker::disk::claim(&dir.join("model-2")).unwrap();
    let r = render(&other, &disk(&dir, false, hour));
    assert_eq!(r.matches("another run is using").count(), 1, "{r}");
    assert_eq!(saved()[1], before[1]);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A sweep holds the whole directory from its start to its end, also when it
/// has to make it first.
#[test]
fn a_sweep_holds_its_directory() {
    let dir = temp_dir("sweep-holds");
    let (calls, inside) = (Arc::new(AtomicUsize::new(0)), dir.clone());
    let seen = calls.clone();
    let opts = Options {
        progress: Some(Arc::new(move |_| {
            assert!(qedo_checker::disk::claim(&inside).is_err());
            seen.fetch_add(1, Ordering::Relaxed);
        })),
        ..disk(&dir, false, Duration::from_secs(3600))
    };
    assert_eq!(render(SWEEP, &opts), render(SWEEP, &Options::default()));
    assert!(calls.load(Ordering::Relaxed) >= 2);
    qedo_checker::disk::claim(&dir).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}
