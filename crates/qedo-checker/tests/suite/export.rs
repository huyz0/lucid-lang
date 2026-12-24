//! `qedo export --tla`: the text for each model, compared with a saved file.
//!
//! `tests/tlc/export_check.py` runs TLC on the same models and compares its
//! verdicts with Qedo's. The files in `tests/export` were written by
//! `tests/tlc/random_models.py`, and chosen because each uses something that
//! the others do not.
//!
//! Run with `UPDATE_GOLDEN=1` to rewrite the files, then compare with TLC.

use crate::golden::qedo_files;
use qedo_checker::tla;
use std::path::Path;

/// The module and configurations of every check of the model.
fn text(src: &str, name: &str) -> String {
    text_in(src, name, Path::new("."))
}

/// The same for a model that may use other files of a folder.
fn text_in(src: &str, name: &str, dir: &Path) -> String {
    let load = |file: &str| std::fs::read_to_string(dir.join(file)).map_err(|e| e.to_string());
    let parsed = qedo_core::refine::parse(src, Some(&load));
    let models = match qedo_checker::compile::compile(src, &parsed.model) {
        Ok(models) if !parsed.has_errors() => models,
        _ => return String::new(),
    };
    let mut out = String::new();
    for m in &models {
        match tla::export(m, name) {
            Ok(e) => {
                out += &e.module;
                out += &format!("\n---- {name}.cfg\n{}", e.config);
                for (rule, title, config) in &e.possible {
                    out += &format!("\n---- {name}_{rule}.cfg: {title}\n{config}");
                }
                for (rule, why) in &e.left_out {
                    out += &format!("\n---- left out: {rule}: {why}\n");
                }
            }
            Err(why) => {
                let at = qedo_core::LineIndex::new(src).line_col(src, why.span.start);
                out += &format!("line {}: {}\n", at.0, why.message);
            }
        }
    }
    out
}

fn golden(dir: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let saved = root.join("tests/expected/tla");
    let mut failures = String::new();
    for path in qedo_files(&root.join(dir)) {
        let name = path.file_stem().unwrap().to_str().unwrap();
        let got = text_in(
            &std::fs::read_to_string(&path).unwrap(),
            name,
            &root.join(dir),
        );
        let file = saved.join(format!("{name}.tla"));
        if std::env::var_os("UPDATE_GOLDEN").is_some() {
            match got.is_empty() {
                true => drop(std::fs::remove_file(&file)),
                false => std::fs::write(&file, &got).unwrap(),
            }
            continue;
        }
        let want = std::fs::read_to_string(&file).unwrap_or_default();
        if got != want {
            let line = got.lines().zip(want.lines()).position(|(g, w)| g != w);
            let line = line.unwrap_or(got.lines().count().min(want.lines().count()));
            failures += &format!(
                "{name}.tla:{}: expected\n{}\ngot\n{}\n",
                line + 1,
                want.lines().nth(line).unwrap_or("(the end)"),
                got.lines().nth(line).unwrap_or("(the end)"),
            );
        }
    }
    assert!(
        failures.is_empty(),
        "the export changed (UPDATE_GOLDEN=1 to accept):\n{failures}"
    );
}

#[test]
fn cases() {
    golden("tests/cases");
}

#[test]
fn scenarios() {
    golden("../qedo-core/tests/scenarios");
}

#[test]
fn tlc_mirrors() {
    golden("tests/tlc");
}

#[test]
fn random_models() {
    golden("tests/export");
}

/// Runs `qedo export` with a scratch folder that holds `model.qed`.
fn export(name: &str, src: &str, args: &[&str]) -> (i32, String, String, Vec<String>) {
    let dir = std::env::temp_dir().join(format!("qedo-export-{}-{name}", std::process::id()));
    drop(std::fs::remove_dir_all(&dir));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("3 cups.qed"), src).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_qedo"))
        .arg("export")
        .args(args)
        .current_dir(&dir)
        .output()
        .unwrap();
    let folder = |d: &Path| match std::fs::read_dir(d) {
        Ok(files) => files
            .map(|f| f.unwrap().file_name().into_string().unwrap())
            .collect(),
        Err(_) => vec![],
    };
    let mut files = folder(&dir.join("out"));
    files.sort();
    std::fs::remove_dir_all(&dir).unwrap();
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap().replace('\\', "/");
    (
        out.status.code().unwrap(),
        text(out.stdout),
        text(out.stderr),
        files,
    )
}

const CUPS: &str = "const N = 1
var x: 0..3 = 0
action A:
    x = (x + N) mod 4
expect \"low\": always x < 4
expect \"full\": possible x == 3
expect \"empty again\": always possible x == 0
";

#[test]
fn writes_a_module_and_a_configuration_for_each_goal() {
    let (code, out, err, files) = export("one", CUPS, &["--tla", "3 cups.qed", "--out", "out"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        out,
        "out/M3_cups.tla\nout/M3_cups.cfg\nout/M3_cups_full.cfg\n"
    );
    assert_eq!(
        err,
        "LEFT OUT empty again: TLA+ cannot say that something stays possible\n"
    );
    assert_eq!(files, ["M3_cups.cfg", "M3_cups.tla", "M3_cups_full.cfg"]);
}

#[test]
fn module_names_are_not_those_of_tlc() {
    let dir = std::env::temp_dir().join(format!("qedo-export-{}-names", std::process::id()));
    drop(std::fs::remove_dir_all(&dir));
    std::fs::create_dir_all(&dir).unwrap();
    for (file, module) in [
        ("Bags", "MBags"),
        ("bags", "bags"),
        ("TLC", "MTLC"),
        ("WF_x", "MWF_x"),
        ("SF_x", "MSF_x"),
        ("THEOREM", "MTHEOREM"),
        ("msg", "Mmsg"),
    ] {
        let path = dir.join(format!("{file}.qed"));
        std::fs::write(&path, CUPS).unwrap();
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_qedo"))
            .args(["export", "--tla", path.to_str().unwrap(), "--out"])
            .arg(&dir)
            .output()
            .unwrap();
        assert!(out.status.success());
        assert!(dir.join(format!("{module}.tla")).exists(), "{module}");
        std::fs::remove_file(path).unwrap();
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_rule_about_runs_can_use_a_definition_without_an_end() {
    // TLC gives up on this rule, so it is no model for the comparison.
    let src = "var x: 0..2 = 0
def low = x < 3 or low
action A:
    x = (x + 1) mod 3
expect \"again\": always eventually low
";
    let module = text(src, "again");
    assert!(
        module.contains("again == [](<>(low /\\ vars = vars))"),
        "{module}"
    );
}

#[test]
fn a_name_stays_on_its_line() {
    let src = CUPS
        .replace("\"low\"", "\"lo\rw\"")
        .replace("empty again", "empty\ragain");
    let module = text(&format!("model \"a\rb\"\n{src}"), "lines");
    assert!(module.contains("\\* a b\n"), "{module}");
    assert!(module.contains("\\* lo w\n"), "{module}");
    assert!(!module.contains('\r'), "{module}");
    let (_, _, err, _) = export("lines", &src, &["--tla", "3 cups.qed", "--out", "out"]);
    assert!(err.starts_with("LEFT OUT empty again: "), "{err}");
}

#[test]
fn numbers_the_modules_of_a_sweep() {
    let src = CUPS.replace("expect \"full\"", "check:\n    N in 1..2\nexpect \"full\"");
    let (code, _, err, files) = export("sweep", &src, &["--tla", "3 cups.qed", "--out", "out"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        files,
        [
            "M3_cups_1.cfg",
            "M3_cups_1.tla",
            "M3_cups_1_full.cfg",
            "M3_cups_2.cfg",
            "M3_cups_2.tla",
            "M3_cups_2_full.cfg"
        ]
    );
}

#[test]
fn names_a_variable_whose_type_mixes_values() {
    for (start, place) in [("any", "3 cups.qed"), ("0", "3 cups.qed:3")] {
        let src = format!(
            "const V = {{0, true}}\nmonitor \"m\":\n    var k: V = {start}\n\
             var x: 0..1 = 0\naction A:\n    x = 1 - x\n"
        );
        let (code, _, err, _) = export("mixed", &src, &["--tla", "3 cups.qed", "--out", "out"]);
        assert_eq!(code, 2);
        assert_eq!(
            err,
            format!("UNSUPPORTED {place}: the type of `k (monitor)` mixes different kinds of values, which TLA+ tools may not compare\n")
        );
    }
}

#[test]
fn says_which_step_has_no_translation() {
    let src = "var x: 0..1 = 0
var row: list of 0..1 max 40 = []
action A:
    for r in row:
        x = r
";
    let (code, out, err, files) = export("no", src, &["--tla", "3 cups.qed", "--out", "out"]);
    assert_eq!((code, out.as_str()), (2, ""));
    assert_eq!(
        err,
        "UNSUPPORTED 3 cups.qed:4: a loop inside one step may go through at most 32 elements, and there could be more here\n"
    );
    assert!(files.is_empty());
}

#[test]
fn says_where_in_a_module_it_fails() {
    let row = "var x: 0..1 = 0
var row: list of 0..1 max 40 = []
action A:
    for r in row:
        x = r
";
    let long =
        "a loop inside one step may go through at most 32 elements, and there could be more here";
    let guess = "var x: 0..2 = 0
monitor \"guess\":
    var seen: 0..2 = 0
    on A:
        pick i from 0..1
        seen = i
action A:
    x = 1
";
    let choice = "a monitor that makes a choice has no counterpart in TLA+";
    for (other, line, why) in [(row, 4, long), (guess, 5, choice)] {
        let err = refused_in_a_module(other);
        let place = format!("UNSUPPORTED model.qed:2: other.qed, line {line}: ");
        assert_eq!(err, format!("{place}{why}\n"));
    }
}

/// What `qedo export` says about a model that uses `other`.
fn refused_in_a_module(other: &str) -> String {
    let src = "var own: bool = true\nuse \"other.qed\" as Other\n";
    let dir = std::env::temp_dir().join(format!("qedo-export-{}-module", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("model.qed"), src).unwrap();
    std::fs::write(dir.join("other.qed"), other).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_qedo"))
        .args(["export", "--tla", "model.qed", "--out", "out"])
        .current_dir(&dir)
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(out.status.code(), Some(2));
    String::from_utf8(out.stderr).unwrap()
}

#[test]
fn reports_mistakes_in_the_model_and_the_command() {
    let usage = include_str!("../../src/bin/qedo/usage.txt");
    let bad = CUPS.replace("x < 4", "y < 4");
    let (code, _, err, _) = export("name", &bad, &["--tla", "3 cups.qed"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("error: `y` is not defined"), "{err}");
    let (code, _, err, _) = export("syntax", "var x\n", &["--tla", "3 cups.qed"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("error: "), "{err}");
    let (code, _, err, _) = export("file", CUPS, &["--tla", "none.qed"]);
    assert_eq!(code, 2);
    assert!(err.contains("none.qed"), "{err}");
    let wrong: [&[&str]; 4] = [
        &["3 cups.qed"],
        &["--tla"],
        &["--tla", "3 cups.qed", "3 cups.qed"],
        &["--tla", "3 cups.qed", "--other"],
    ];
    for args in wrong {
        let (code, _, err, _) = export("usage", CUPS, args);
        assert_eq!((code, err.as_str()), (2, usage), "{args:?}");
    }
    // The folder's name is taken by a file.
    let args = ["--tla", "3 cups.qed", "--out", "3 cups.qed"];
    let (code, _, err, _) = export("taken", CUPS, &args);
    assert_eq!(code, 2);
    assert!(
        err.starts_with("ERROR cannot write 3 cups.qed/M3_cups.tla: "),
        "{err}"
    );
}

/// What Qedo reports as an error of the model must not get a meaning in TLA+,
/// where a copy of an actor is written like a number.
#[test]
fn refuses_values_of_the_wrong_kind() {
    let model = "\
const N = {ana, ben}
type Phase = low | mid | high
type M = Data(id: 1..2, n: 0..2) | Ping
type R = { f: 0..2 }
channel q: M max 1
channel r per P: M max 1
var ph: Phase = mid
var on_: 0..3 or none = none
var ids: set of 1..2 = {}
var li: list of 1..2 max 2 = []
var mm: map 1..2 to 0..2 = {1: 0, 2: 0}
var nm: map N to 0..1 = {ana: 0, ben: 1}
var win: 0..2 = 0
var both: (0..2, 0..2) = (0, 1)
var pp: P or none = none
var ps: set of P = {}
var who: N = ana
var cc: C or none = none
var msg: M = Ping
var edges: set of (1..2, 1..2) = {}
var rec: R = R { f: 0 }
actor C in N:
    var z: 0..1 = 0
actor D count 2:
    var y: 0..1 = 0
actor P count 2:
    var x: 0..2 = 0
    action A:
        ";
    let place = "this value is of another kind than its place, and may be written the same in TLA+";
    let mixed = "this mixes copies of an actor with other values that are written the same in TLA+";
    let kinds = "this mixes different kinds of values, which TLA+ tools cannot compare";
    let empty = "`{}` stands for the empty map here, which TLA+ tools cannot compare with a set";
    let number = "a number is needed here";
    let size = "these have no size to compare";
    let other = "this is a copy of another actor";
    let field = "only a field of a variable whose type is a record can be changed on its own";
    let fits = "";
    let cases = [
        ("win = me", place),
        ("on_ = me", place),
        ("li = [me]", place),
        ("mm[me] = 1", place),
        ("win = mm[me]", place),
        ("pp = 1", place),
        ("pp = me.id", place),
        ("pp = D[1]", place),
        ("cc = ana", place),
        ("send Data(id: me, n: 0) on q", place),
        ("both = (me, 1)", place),
        ("both = [0, 1]", place),
        ("ids = {me}", place),
        ("who = me", place),
        ("who = cc", fits),
        ("who = C[ana]", fits),
        ("pp = me", fits),
        ("when me in ids", mixed),
        ("when me not in ids", mixed),
        ("when me in li", mixed),
        ("when me in mm", mixed),
        ("when me in 1..2", mixed),
        ("when me.id in ps", mixed),
        ("when {me} subset of ids", mixed),
        ("ids = ids - {me}", mixed),
        ("ids = with(ids, me)", mixed),
        ("when me in ps and me.id in ids", fits),
        ("when me == P[1] and cc == none", fits),
        ("when {mm, {}} != {}", empty),
        ("when [{}, mm] != []", empty),
        ("win = me mod 2", number),
        ("win = 1 + me", number),
        ("win = P[2] - me", number),
        ("win = me * 1", number),
        ("win = me / 2", number),
        ("when 1..me == {1}", number),
        ("when -me < 0", number),
        ("win = abs(me)", number),
        ("win = max(ps)", number),
        ("win = max(me, 1)", number),
        ("win = min(1, me)", number),
        ("win = len(range(1, me))", number),
        ("win = len(range(me, 2))", number),
        ("win = li[me]", number),
        ("win = both[me]", number),
        ("win = sum p in P: p", number),
        ("win = sum p in P: p.x", fits),
        ("win = on_ mod 2", fits),
        ("when me < P[2]", size),
        ("when ph >= high", size),
        ("when (me, 1) < (me, 2)", size),
        ("when (1, 1) < (me, 1)", size),
        ("both[2] = 1", ""),
        ("when C[ana] in nm", mixed),
        ("when me in nm", kinds),
        ("when ps subset of {ana}", kinds),
        ("when (win, 1) < (1, win)", fits),
        ("when both < (1, win) and on_ > 1", fits),
        ("when P[D[1]].x == 0", other),
        ("win = P[me].x", fits),
        ("send Ping on r[D[1]]", other),
        ("msg.n = 1", field),
        (
            "let q = rec\n        q.f = 1",
            "only variables can be assigned",
        ),
        (
            "when (map a, b in 1..2: 0) == mm",
            "`map` with several names has no counterpart in TLA+",
        ),
        ("msg = Data(id: 1, n: 2)", fits),
    ];
    let mut failures = String::new();
    for (line, want) in cases {
        let got = text(&format!("{model}{line}\n"), "kinds");
        let why = match got.starts_with("line ") {
            true => got.trim_end().split_once(": ").expect("a reason").1,
            false => "",
        };
        let why = if got.is_empty() {
            "no valid model"
        } else {
            why
        };
        if why != want {
            failures += &format!("{line}\n  want: {want}\n  got:  {why}\n");
        }
    }
    assert!(failures.is_empty(), "{failures}");
}

/// Where a number can only be that of a copy, no test for it is written.
#[test]
fn knows_which_numbers_are_possible() {
    let model = "\
type Three = red | green | blue
type Four = north | east | south | west
var k: 1..2 = 1
var low: -5..-1 = -1
var neg: -2..-1 = -1
var z: -2..1 = 0
var one: 1..1 = 1
var two: 2..2 = 2
var u: int = 0
var li: list of 0..1 max 3 = []
var li2: list of 0..1 max 2 = []
var o: 1..2 or none = 1
var bools: set of bool = {true}
actor P count 4:
    var x: 0..2 = 0
    action A:
        x = P[";
    let cases = [
        ("k", true),
        ("z", false),
        ("u", false),
        ("k + 2", true),
        ("k + 3", false),
        ("neg + 3", true),
        ("k - neg", true),
        ("5 - k", true),
        ("6 - k", false),
        ("k * 2", true),
        ("k * 3", false),
        ("neg * -2", true),
        ("-neg", true),
        ("-z", false),
        ("-low", false),
        ("abs(neg)", true),
        ("abs(z)", false),
        ("abs(z) + 1", true),
        ("abs(neg - 2) - 1", true),
        ("min(k, 9)", true),
        ("min(k, z)", false),
        ("max(k, 0)", true),
        ("max(k, z)", true),
        ("max(z, -1)", false),
        ("k mod 3", false),
        ("k mod 4 + 1", true),
        ("k mod 5 + 1", false),
        ("u mod 4 + 1", true),
        ("u mod k + 1", true),
        ("len(li) + 1", true),
        ("len(li) + 2", false),
        ("len(li + [1]) + 1", false),
        ("len(li + [1])", false),
        ("len(li2 + [1]) + 1", true),
        ("len((k, k))", true),
        ("(count i in Three: i == red) + 1", true),
        ("(count i in Four: i == east) + 1", false),
        ("(count i, j in Three: i == j) + 1", false),
        ("len(Three) + 1", true),
        ("range(k, 3)[0]", true),
        ("range(k, 5)[0]", true),
        ("range(k, 6)[0]", false),
        ("range(one, one)[0]", false),
        ("len(range(k, 3)) + 2", true),
        ("range(two, one)[0]", false),
        ("(k if u == 0 else 4)", true),
        ("(k if u == 0 else 5)", false),
        ("(k, u)[0]", true),
        ("(k, u)[1]", false),
        ("(k, u)[k - 1]", false),
        ("(k, 3)[k - 1]", true),
        ("[k, 4][k - 1]", true),
        ("first(k..4)", true),
        ("first(k..5)", false),
        ("min(k..4)", true),
    ];
    let mut failures = String::new();
    for (index, known) in cases {
        let got = text(&format!("{model}{index}].x\n"), "numbers");
        let what = match got.contains("there is no such copy of P") {
            _ if !got.contains("Spec ==") => got.trim_end(),
            true => "tests it",
            false => "takes it as known",
        };
        let want = if known {
            "takes it as known"
        } else {
            "tests it"
        };
        if what != want {
            failures += &format!("P[{index}]: {what}\n");
        }
    }
    assert!(failures.is_empty(), "{failures}");
}

/// Values in the state after a change, where TLA+ cannot call an operator.
#[test]
fn defs_after_a_change() {
    let chain = |calls: usize, arg: &str| {
        let mut src = String::from("var x: 0..9 = 0\ndef d0(k: int) = x + k\n");
        for i in 1..=calls {
            src += &format!("def d{i}(k: int) = d{}(k)\n", i - 1);
        }
        text(
            &(src + &format!("action A:\n    x = 1\n    x = d{calls}({arg})\n")),
            "chain",
        )
    };
    assert!(
        chain(20, "2").contains("x' = 1 + 2\n"),
        "{}",
        chain(20, "2")
    );
    let why =
        "`d0` is needed in another state than the current one, and calls too many others or itself";
    assert_eq!(chain(21, "2"), format!("line 3: {why}\n"));
    // Anything longer than one word is written once.
    assert!(
        chain(0, "x + 1").contains("LET k == "),
        "{}",
        chain(0, "x + 1")
    );
    let long = |n: usize| {
        let name = "a".repeat(n);
        let src = format!("type T = {name} | b\nvar x: 0..1 = 0\nvar t: T = b\ndef hit(k: T) = 1 if t == k and x == 1 else 0\naction A:\n    x = 1\n    x = hit({name})\n    t = b\n");
        text(&src, "long").contains("LET k == ")
    };
    assert_eq!((long(27), long(28)), (false, true));
}

#[test]
fn loops_have_a_limit() {
    for (ty, most) in [("set of 1..", 32), ("list of 0..1 max ", 32)] {
        for (n, fine) in [(most, true), (most + 1, false)] {
            let empty = if ty.starts_with("set") { "{}" } else { "[]" };
            let model = format!(
                "var s: {ty}{n} = {empty}\nvar x: 0..99 = 0\naction A:\n    for i in s:\n        x = i\n"
            );
            let got = text(&model, "limit");
            assert!(!got.is_empty(), "no valid model");
            assert_eq!(got.contains("Spec =="), fine, "{ty}{n}");
        }
    }
}
