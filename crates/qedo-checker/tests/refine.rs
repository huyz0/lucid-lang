//! `refines`: a detailed model against a simpler one.

use qedo_checker::explore::Options;
use qedo_checker::{check_with, Report, Verdict};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn reports(simple: &str, detailed: &str) -> Result<Vec<Report>, String> {
    let simple = simple.to_owned();
    let opts = Options {
        load: Some(Arc::new(move |_| Ok(simple.clone()))),
        max_states: Some(3000),
        ..Options::default()
    };
    check_with(detailed, &opts).map_err(|errors| errors[0].message.clone())
}

/// The rules that fail for a detailed model that says itself how it refines.
fn failures(simple: &str, detailed: &str) -> Vec<String> {
    let reports = reports(simple, detailed).unwrap_or_else(|e| panic!("{e}\n{detailed}"));
    let results = reports.iter().flat_map(|r| &r.results);
    let failed = results.filter(|r| matches!(r.verdict, Verdict::Fails(_)));
    failed.map(|r| r.name.clone()).collect()
}

/// Whether the detailed model starts like the simpler one, and whether its
/// steps are steps of that model, or the first error.
fn refines(simple: &str, detailed: &str) -> Result<[bool; 2], String> {
    let detailed = format!("{detailed}\nrefines \"simple.qed\"\n");
    let reports = reports(simple, &detailed)?;
    // A model without a valid initial state has no results.
    if reports.iter().any(|r| r.results.is_empty()) {
        return Err("no initial state".into());
    }
    let holds = |name: &str| {
        let results = reports.iter().map(|r| r.result(name).expect("the rule"));
        // A search that stops early holds as far as it went.
        let mut verdicts = results.map(|r| !matches!(r.verdict, Verdict::Fails(_)));
        verdicts.all(|holds| holds)
    };
    Ok([
        holds("starts like simple.qed"),
        holds("each step is a step of simple.qed"),
    ])
}

fn models(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            models(&path, out);
        } else if path.extension().is_some_and(|e| e == "qed") {
            out.push(path);
        }
    }
}

/// A fair run of a model has the progress that the model asks for.
#[test]
fn every_model_has_its_own_progress() {
    let mut files = vec![];
    for dir in ["examples", "crates"] {
        models(&root().join(dir), &mut files);
    }
    let mut rules = 0;
    for file in files {
        // A search that ignores a variable that matters misses steps.
        let ignores = ["ignore.qed", "ignore_all.qed", "ignore_and_runs.qed"];
        if ignores.iter().any(|name| file.ends_with(name)) {
            continue;
        }
        let source = std::fs::read_to_string(&file).unwrap();
        let detailed = format!("{source}\nrefines \"simple.qed\" (progress)\n");
        let Ok(reports) = reports(&source, &detailed) else {
            continue;
        };
        for result in reports.iter().flat_map(|r| &r.results) {
            if result.name.ends_with(" happens as in simple.qed") {
                let fails = matches!(result.verdict, Verdict::Fails(_));
                assert!(!fails, "{}: {}", file.display(), result.name);
                rules += 1;
            }
        }
    }
    assert!(rules >= 250, "only {rules} rules");
}

/// The translation of each action explains at least the steps it takes.
#[test]
fn every_model_refines_itself() {
    let mut files = vec![];
    for dir in ["examples", "crates"] {
        models(&root().join(dir), &mut files);
    }
    let mut checked = 0;
    for file in files {
        // A step looks for a copy that does not exist, which is an error in
        // the rule too.
        if file.ends_with("copy_missing_when.qed") {
            continue;
        }
        let source = std::fs::read_to_string(&file).unwrap();
        match refines(&source, &source) {
            Ok(holds) => {
                assert_eq!(holds, [true, true], "{}", file.display());
                checked += 1;
            }
            // Models with channels or errors.
            Err(_) => continue,
        }
    }
    assert!(checked >= 85, "only {checked} models");
}

/// A change to a model that adds steps or initial states is found.
#[test]
fn changes_that_add_behaviour_are_found() {
    let simple = "
type Light = red | green | Dim(level: 0..2)
type P = {at: 0..2, ok: bool}
var light: Light = red
var p: P = P { at: 0, ok: false }
var x: 0..3 = 0
var m: map 0..1 to 0..2 = {0: 0, 1: 0}
action Up(n: 1..2):
    when x + n <= 3 and light != green
    x += n
action Switch:
    match light:
        case red: light = Dim(1)
        case Dim(l):
            if l == 2:
                light = green
            else:
                light = Dim(l + 1)
        case green:
            pick l from {0, 2}
            light = Dim(l)
action Part(i: 0..1):
    when m[i] == 0
    m[i] = 2
    p.at = i
action Reset:
    when p.at == 1
    x = 0
    p.ok = true
";
    assert_eq!(refines(simple, simple), Ok([true, true]));
    let cases = [
        ("light: Light = red", "light: Light = green", [false, true]),
        ("x: 0..3 = 0", "x: 0..3 = any", [false, true]),
        ("x: 0..3 = 0", "x: 0..3 = any of {0}", [true, true]),
        ("Up(n: 1..2)", "Up(n: 1..3)", [true, false]),
        ("Up(n: 1..2)", "Up(n: 2..2)", [true, true]),
        (" and light != green", "", [true, false]),
        ("x += n", "x = n", [true, false]),
        ("if l == 2", "if l == 1", [true, false]),
        ("Dim(l + 1)", "Dim(l)", [true, true]),
        ("from {0, 2}", "from {0, 1}", [true, false]),
        ("from {0, 2}", "from {0}", [true, true]),
        ("m[i] = 2", "m[i] = 1", [true, false]),
        ("m[i] = 2", "m[1 - i] = 2", [true, false]),
        ("p.at = i", "p.at = 0", [true, false]),
        ("    x = 0\n", "", [true, false]),
        ("p.at == 1", "p.at == 1 and x == 2", [true, true]),
        ("p.at == 1", "p.at != 2", [true, false]),
    ];
    for (old, new, holds) in cases {
        assert!(simple.contains(old), "{old}");
        let detailed = simple.replacen(old, new, 1);
        assert_eq!(refines(simple, &detailed), Ok(holds), "{old} -> {new}");
    }
}

/// The same, for variables and processes of actors.
#[test]
fn changes_to_an_actor_are_found() {
    let simple = "
var free: int 0..2 = 2
actor Client count 2:
    var tries: 0..2 = 0
    var has: bool = false
    def low = tries < 2
    process:
        loop:
            when low
            tries += 1
            then ask
            if free > 0:
                free -= 1
                has = true
                then using
                pick back from {true, false}
                if back:
                    has = false
                    free += 1
                else:
                    stop
            else:
                then wait
                when free > 0
actor Boss:
    var seen: bool = false
    action look:
        when some c in Client: c.has and c is at using
        seen = true
    action reset:
        when all c in Client: c is done
        pick c from Client
        c.tries = 0
        seen = false
check:
    deadlock off
"
    .replace("int 0..2", "0..2");
    assert_eq!(refines(&simple, &simple), Ok([true, true]));
    let cases = [
        ("tries: 0..2 = 0", "tries: 0..2 = 1", [false, true]),
        ("def low = tries < 2", "def low = tries < 1", [true, true]),
        ("tries += 1", "tries = 2", [true, false]),
        (
            "            when low\n",
            "            when true\n",
            [true, true],
        ),
        ("has = true", "has = false", [true, false]),
        ("if free > 0:", "if free > 1:", [true, false]),
        ("{true, false}", "{false}", [true, true]),
        ("                    free += 1\n", "", [true, false]),
        (
            "                    stop\n",
            "                    has = true\n",
            [true, false],
        ),
        ("c.has and c is at using", "c.has", [true, false]),
        ("c.has and c is at using", "c.tries == 1", [true, false]),
        (
            "all c in Client: c is done",
            "some c in Client: c is done",
            [true, false],
        ),
        ("c.tries = 0", "c.tries = 1", [true, false]),
    ];
    for (old, new, holds) in cases {
        assert!(simple.contains(old), "{old}");
        let detailed = simple.replacen(old, new, 1);
        assert_eq!(refines(&simple, &detailed), Ok(holds), "{old} -> {new}");
    }
}

/// The simpler model has one step where the detailed one has several.
#[test]
fn a_process_can_follow_a_simpler_one() {
    let simple = "
actor Client count 2:
    var paid: bool = false
    process:
        then pay
        paid = true
actor Bank:
    action close (unfair):
        when all c in Client: c is done
expect \"paid\": for each c in Client: eventually c.paid
expect \"pays\": for each c in Client: c is at pay leads to c is done
";
    let detailed = |rest: &str| {
        format!(
            "
var ledger: map 1..2 to 0..2 = map i in 1..2: 0
actor Client count 2:
    process:
        then ask
        ledger[me.id] = 1
        then post
        ledger[me.id] = 2
        then rest
        when true
refines \"simple.qed\"{rest} where:
    Client.paid means map c in Client: ledger[c.id] == 2
    Client is at start means map c in Client: c is at start
    Client is at pay means map c in Client: c is at ask or c is at post
    Client is done means map c in Client: ledger[c.id] == 2
"
        )
    };
    let step = "each step is a step of simple.qed";
    assert_eq!(failures(simple, &detailed("")), [""; 0]);
    assert_eq!(failures(simple, &detailed(" (progress)")), [""; 0]);
    let all = reports(simple, &detailed(" (progress)")).unwrap();
    let names: Vec<_> = all[0].results.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "starts like simple.qed",
            step,
            "Client happens as in simple.qed",
            "paid (simple.qed)",
            "pays (simple.qed)",
            "no runtime errors",
            "no deadlock",
        ]
    );

    let early = detailed("").replace(
        "ledger[c.id] == 2\n    Client is at start",
        "ledger[c.id] > 0\n    Client is at start",
    );
    assert_eq!(failures(simple, &early), [step]);

    // A client that may stop does what is allowed, but not all that it must.
    let lazy = |rest: &str| detailed(rest).replace("process:", "process (unfair):");
    assert_eq!(failures(simple, &lazy("")), [""; 0]);
    assert_eq!(
        failures(simple, &lazy(" (progress)")),
        [
            "Client happens as in simple.qed",
            "paid (simple.qed)",
            "pays (simple.qed)",
        ]
    );
}

#[test]
fn progress_follows_the_fairness_of_the_simpler_model() {
    let model = |fair: &str| {
        format!(
            "var lit: bool = false\nvar n: 0..1 = 0\naction Flip:\n    lit = not lit\naction Count{fair}:\n    when lit\n    n = 1\n"
        )
    };
    let wrong = "Count happens as in simple.qed";
    let cases = [
        (" (strongly fair)", " (strongly fair)", vec![]),
        (" (strongly fair)", "", vec![wrong]),
        ("", " (strongly fair)", vec![]),
        ("", "", vec![]),
        ("", " (unfair)", vec![]),
        (" (unfair)", " (unfair)", vec![]),
    ];
    for (simple, detailed, fails) in cases {
        let detailed = model(detailed) + "refines \"simple.qed\" (progress)\n";
        assert_eq!(
            failures(&model(simple), &detailed),
            fails,
            "{simple} {detailed}"
        );
    }
    // An action that can happen all the time has to.
    let detailed = model("").replace("    lit = not lit\n", "    when not lit\n    lit = true\n");
    let detailed = detailed.replace("Count:", "Count (unfair):");
    let simple = model("").replace("    lit = not lit\n", "    when not lit\n    lit = true\n");
    let detailed = detailed + "refines \"simple.qed\" (progress)\n";
    assert_eq!(failures(&simple, &detailed), [wrong]);
}

/// The clients of the simpler model are not actors in the detailed one.
#[test]
fn copies_can_be_values_or_copies_of_another_actor() {
    let simple = "
actor Client count 2:
    var paid: bool = false
    action pay:
        when not paid and me.id > 0
        paid = true
actor Bank:
    var last: 0..2 = 0
    action see(c: Client):
        when c.paid and Client[c.id].paid
        last = c.id
";
    let values = "
var ledger: map 1..2 to bool = map i in 1..2: false
var last: 0..2 = 0
action Pay(i: 1..2):
    ledger[i] = true
action See(i: 1..2):
    when ledger[i]
    last = i
refines \"simple.qed\" where Client.paid means ledger, Bank.last means last
";
    let actors = "
actor Person count 2:
    var gave: bool = false
    action pay:
        gave = true
actor Desk:
    var last: 0..2 = 0
    action see(p: Person):
        when p.gave
        last = p.id
refines \"simple.qed\" (progress) where:
    Client means Person
    Client.paid means map p in Person: p.gave
    Bank means Desk
    Bank.last means Desk.last
";
    let step = "each step is a step of simple.qed";
    for detailed in [values, actors] {
        assert_eq!(failures(simple, detailed), [""; 0]);
    }
    // An action promises some value of `i`, not each.
    let progress = values.replace(".qed\"", ".qed\" (progress)");
    assert_eq!(
        failures(simple, &progress),
        ["Client.pay happens as in simple.qed"]
    );
    let wrong = values.replace("    when ledger[i]\n", "");
    assert_eq!(failures(simple, &wrong), [step]);
    let wrong = actors.replace("last = p.id", "last = 3 - p.id");
    assert_eq!(failures(simple, &wrong), [step]);
    // One actor stands for a copy of several.
    let one = "
var paid: bool = false
actor Client count 1:
    action pay:
        paid = true
";
    let detailed = "
actor Client count 2:
    var paid: bool = false
    action pay:
        paid = true
refines \"simple.qed\" where paid means Client[1].paid
";
    assert_eq!(failures(one, detailed), [""; 0]);
}

#[test]
fn a_step_must_keep_to_the_simpler_types() {
    let simple = "var x: 0..2 = 0\naction Up:\n    x += 1\n";
    let detailed = simple.replace("0..2", "0..3") + "check:\n    deadlock off\n";
    assert_eq!(refines(simple, &detailed), Ok([true, false]));
}

#[test]
fn mistakes_name_the_simpler_file() {
    assert_eq!(
        refines("var y: 0..1 = 0\n", "var x: 0..1 = 0\n"),
        Err("`refines` does not say what the variable `y` of simple.qed means".into())
    );
    assert_eq!(
        refines(
            "var x: 0..1\naction A:\n    for i in 0..1:\n        x = i\n",
            "var x: 0..1\n"
        ),
        Err("simple.qed, line 3: `refines` does not support this statement".into())
    );
}

#[test]
fn without_the_file_a_note_says_so() {
    let src = "var x: 0..1 = 0\nrefines \"simple.qed\"\n";
    let reports = check_with(src, &Options::default()).unwrap();
    assert!(reports[0].result("starts like simple.qed").is_none());
    let text = qedo_checker::render(&reports[0]);
    let note = "`refines` is not checked here: cannot read simple.qed";
    assert!(text.contains(note), "{text}");
}

fn qedo(args: &[&str]) -> (Option<i32>, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_qedo"));
    let out = command.args(args).current_dir(root()).output().unwrap();
    let text = [out.stdout, out.stderr].concat();
    (out.status.code(), String::from_utf8(text).unwrap())
}

#[test]
fn the_command_reads_the_file_next_to_the_model() {
    let (code, out) = qedo(&["check", "examples/two_step.qed"]);
    assert_eq!(code, Some(0), "{out}");
    assert!(
        out.contains("✓ \"each step is a step of bank.qed\" holds"),
        "{out}"
    );

    let dir = std::env::temp_dir().join(format!("qedo-refine-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let source = std::fs::read_to_string(root().join("examples/two_step.qed")).unwrap();
    let file = dir.join("two_step.qed");
    let path = file.to_str().unwrap();
    std::fs::write(&file, &source).unwrap();
    let (code, out) = qedo(&["check", path]);
    assert_eq!(code, Some(2), "{out}");
    assert!(out.contains("cannot read this file"), "{out}");

    std::fs::copy(root().join("examples/bank.qed"), dir.join("bank.qed")).unwrap();
    assert_eq!(qedo(&["check", path]).0, Some(0));
    let twice = source.replace("on_the_way += 10", "on_the_way += 20");
    std::fs::write(&file, twice).unwrap();
    let (code, out) = qedo(&["check", path]);
    assert_eq!(code, Some(1), "{out}");
    assert!(
        out.contains("✗ \"each step is a step of bank.qed\" fails after 1 step:"),
        "{out}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Rules that must not hold only because of how they are written.
#[test]
fn a_false_step_is_not_explained_away() {
    let step = "each step is a step of simple.qed";
    // A name of a block ends with it, whether or not a case fits.
    let simple = "
type M = a | b
var m: M = b
var y: 0..9 = 0
var z: 0..9 = 1
actor P:
    process:
        if m == b:
            let y = 7
            match m:
                case a:
                    z = 2
        z = y
";
    assert_eq!(refines(simple, simple), Ok([true, true]));
    let detailed = simple.replace("        z = y\n", "        z = 7\n");
    assert_eq!(refines(simple, &detailed), Ok([true, false]));

    // A name in a pattern binds, although a variable has it too.
    let simple = "
type T = Dot(n: 0..2) | No
var m: T = Dot(1)
var x: 0..2 = 0
var y: 0..2 = 0
action A:
    match m:
        case Dot(x): y = x
        case _: y = 2
check:
    deadlock off
";
    assert_eq!(refines(simple, simple), Ok([true, true]));
    let detailed = simple.replace("y = x", "y = 2");
    assert_eq!(refines(simple, &detailed), Ok([true, false]));

    // The one copy of the simpler model has the id 1.
    let simple = "var x: 0..3 = 0\nactor C:\n    action A:\n        x = C.id\n";
    let detailed = "
var x: 0..3 = 0
actor S count 3:
    action A:
        when me.id == 2
        x = 1
refines \"simple.qed\" where C means S[2]
";
    assert_eq!(failures(simple, detailed), [""; 0]);
    let detailed = detailed.replace("x = 1", "x = 2");
    assert_eq!(failures(simple, &detailed), [step]);

    // Types may differ in size.
    let simple =
        "type Small = 0..3\nvar x: 0..9 = 0\naction A(n: 0..9):\n    when n in Small\n    x = n\n";
    assert_eq!(refines(simple, simple), Ok([true, true]));
    let detailed = simple.replace("0..3", "0..7");
    assert_eq!(refines(simple, &detailed), Ok([true, false]));
}

/// A step between two others may change nothing in the simpler model.
#[test]
fn rules_about_steps_allow_others_between() {
    let simple = "
var x: 0..1 = 0
var went: bool = false
action A:
    x = 1 - x
    went = true
expect \"moves\": always (went implies x != was x)
expect \"never rests\": never (went and x == was x)
expect \"goes on\": always eventually x != was x
";
    let detailed = "
var x: 0..1 = 0
var went: bool = false
var y: 0..1 = 0
action A:
    x = 1 - x
    went = true
action B:
    y = 1 - y
refines \"simple.qed\" (progress)
";
    let results = reports(simple, detailed).unwrap();
    let names: Vec<_> = results[0].results.iter().map(|r| r.name.as_str()).collect();
    assert!(names.contains(&"moves (simple.qed)"), "{names:?}");
    assert!(!names.contains(&"goes on (simple.qed)"), "{names:?}");
    assert_eq!(failures(simple, detailed), [""; 0]);
    let wrong = detailed.replace("    x = 1 - x\n", "    y = 0\n");
    assert_eq!(
        failures(simple, &wrong),
        [
            "each step is a step of simple.qed",
            "A happens as in simple.qed",
            "moves (simple.qed)",
            "never rests (simple.qed)",
        ]
    );
}

/// A loop where no case may fit ends a step all the same.
#[test]
fn a_loop_without_a_step_in_it() {
    let simple = "
type T = red | green
var m: T = red
actor P:
    process:
        loop:
            match m:
                case green:
                    m = red
                    then b
action Go:
    m = green
";
    assert_eq!(refines(simple, simple), Ok([true, true]));
}

#[test]
fn copies_are_shown_without_numbers() {
    let simple = "
var n: map 1..2 to 0..1 = {1: 0, 2: 0}
actor C count 2:
    action A:
        when n[me.id] == 0
        n[me.id] = 1
";
    let detailed =
        simple.replace("action A:", "action A (unfair):") + "refines \"simple.qed\" (progress)\n";
    let reports = reports(simple, &detailed).unwrap();
    let text = qedo_checker::render(&reports[0]);
    assert!(text.contains("(for me = C[1])"), "{text}");
}

#[test]
fn copies_keep_their_ids() {
    let simple = "actor Client count 2:
    var n: 0..1 = 0
    action go:
        when me.id != 1
        n = 1
expect \"never\": for each c in Client where c.id == 1: always c.n == 0
";
    let detailed = |means: &str, guard: &str| {
        format!(
            "actor Server count 3:
    var n: 0..1 = 0
    action go:
        when {guard}
        n = 1
def Both = {{Server[1], Server[2]}}
refines \"simple.qed\" where Client means {means}
check:
    deadlock off
"
        )
    };
    let step = "each step is a step of simple.qed";
    for means in ["Server", "Both", "{Server[2], Server[1]}"] {
        let bad = failures(simple, &detailed(means, "true"));
        assert_eq!(bad, [step, "never (simple.qed)"], "{means}");
        let good = failures(simple, &detailed(means, "me.id == 2"));
        assert_eq!(good, [""; 0], "{means}");
    }
}

#[test]
fn values_that_the_simpler_model_does_not_have_are_found() {
    let start = ["starts like simple.qed"];
    let simple = "actor Client count 2
var owner: Client or none = any
";
    let owner = |ty: &str, more: &str| {
        let detailed = format!("var owner: {ty} = any\n{more}\ncheck:\n    deadlock off\n");
        failures(simple, &detailed)
    };
    let refines = "refines \"simple.qed\"";
    assert_eq!(owner("0..2", refines), start);
    assert_eq!(owner("1..3 or none", refines), start);
    assert_eq!(owner("1..2", refines), [""; 0]);
    assert_eq!(owner("1..2 or none", refines), [""; 0]);
    let server = "actor Server count 3\nrefines \"simple.qed\" where Client means";
    let some = format!("{server} {{Server[1], Server[2]}}");
    assert_eq!(owner("Server", &some), start);
    let all = format!("{server} Server");
    assert_eq!(owner("Server", &all), [""; 0]);
}

#[test]
fn a_pass_without_a_step_before_another_statement() {
    let simple = "type T = red | green
var m: T = red
actor P:
    process:
        loop:
            match m:
                case green:
                    m = red
                    then a
            if m == green:
                then b
check:
    deadlock off
";
    let same = format!("{simple}refines \"simple.qed\"\n");
    assert_eq!(failures(simple, &same), [""; 0]);
}

#[test]
fn a_variable_of_a_copy_has_its_meaning_everywhere() {
    let simple = "actor Node count 2:
    var level: 0..2 = 0
actor Tank count 2:
    var level: 0..2 = 0
action Jump:
    pick a from {Node[1], Node[2]}
    when a.level == 1
    Node[a.id].level = 2
";
    let detailed = "actor Node count 2:
    var level: 0..2 = 0
actor Tank count 2:
    var level: 0..2 = 0
action Bad:
    pick a from Node
    when a.level == 0
    a.level = 2
";
    assert_eq!(refines(simple, detailed), Ok([true, false]));
    assert_eq!(refines(simple, simple), Ok([true, true]));
}

#[test]
fn a_guard_can_look_at_the_state_before_its_step() {
    let simple = "var x: 0..1 = 0
var h: 0..1 = 0
action T:
    x = 1 - x
action A:
    when was x == x and h == 0
    h = 1
";
    let detailed = "var x: 0..1 = 0
var h: 0..1 = 0
action T:
    x = 1 - x
refines \"simple.qed\" (progress)
";
    assert_eq!(failures(simple, detailed), ["A happens as in simple.qed"]);
}

/// A constant may be of another kind in the detailed model, unless a comparison
/// can then never be true.
#[test]
fn constants_of_another_kind() {
    // Whether the detailed model refines a simpler one with this constant and
    // this condition, in which the constant has this meaning.
    let first = |constant: &str, when: &str, detailed: &str, meaning: &str| {
        let simple = format!(
            "const Names = {{slow, quick, unlimited}}
{constant}
var x: 0..3 = 0
actor Client count 2:
    var owner: 0..3 or none = none
    action Go:
        when {when}
        x = 1
"
        );
        let detailed = format!(
            "const Names = {{slow, quick, unlimited}}
{detailed}
var x: 0..3 = 0
actor Client count 2:
    var owner: 0..3 or none = none
    action Go:
        x = 1
refines \"simple.qed\"{meaning}
"
        );
        match reports(&simple, &detailed) {
            Ok(_) => failures(&simple, &detailed).join(", "),
            Err(e) => e,
        }
    };
    let boss = "const Boss = 1";
    let set = "const Set = {1}";
    let differ = [
        (boss, "me.id != Boss", "", " where Boss means Client[1]"),
        (boss, "Boss != me.id", "", " where Boss means Client[1]"),
        (boss, "me.id != Boss", "const Boss = Client[1]", ""),
        (boss, "me.id != Boss", "def Boss = Client[1]", ""),
        (boss, "me.id != Boss", "const Boss = quick", ""),
        (boss, "[me.id] != [Boss]", "const Boss = quick", ""),
        (boss, "not (Boss in {me.id, 7})", "const Boss = quick", ""),
        (boss, "not (Boss in [me.id, 7])", "const Boss = quick", ""),
        (set, "me.id not in Set", "const Set = {Client[1]}", ""),
        (set, "me.id not in Set", "", " where Set means {Client[1]}"),
        (set, "me.id not in Set", "", " where Set means Client"),
        (
            set,
            "me.id not in Set",
            "",
            " where Set means {Client[1]: 0}",
        ),
        (set, "{me.id} != Set", "", " where Set means Client"),
        (
            set,
            "not (Set subset of {me.id})",
            "",
            " where Set means Client",
        ),
        (set, "{me.id} & Set == {}", "", " where Set means Client"),
        (set, "len(Set - {me.id}) > 0", "", " where Set means Client"),
        (set, "len(Set | {me.id}) > 1", "", " where Set means Client"),
        (
            set,
            "me.id not in without(Set, me.id)",
            "",
            " where Set means Client",
        ),
        (
            set,
            "len(with(Set, me.id)) > 1",
            "",
            " where Set means Client",
        ),
        (
            boss,
            "len({me.id, Boss}) > 1",
            "",
            " where Boss means Client[1]",
        ),
        (
            boss,
            "not reachable({(me.id, 3)}, Boss, 3)",
            "",
            " where Boss means Client[1]",
        ),
        (
            boss,
            "not reachable({(me.id, 3)}, 3, Boss)",
            "",
            " where Boss means Client[1]",
        ),
    ];
    for (constant, when, detailed, meaning) in differ {
        let found = first(constant, when, detailed, meaning);
        let step = "each step is a step of simple.qed";
        assert_eq!(found, step, "{constant}, {when}, {detailed}{meaning}");
    }
    let limit = "const Limit = unlimited";
    let fine = [
        // `none` and other names may well be chosen.
        (boss, "me.owner == Boss", "const Boss = none", ""),
        (
            "const Mode = slow",
            "Mode != unlimited",
            "const Mode = quick",
            "",
        ),
        (
            "const Mode = slow",
            "Mode != unlimited",
            "def Mode = quick",
            "",
        ),
        // The simpler model itself may compare what is never equal.
        ("const Limit = 3", "Limit != unlimited", "", ""),
        ("const Limit = 3", "Limit not in {unlimited}", "", ""),
        (limit, "x != Limit", "", ""),
        (limit, "me.id != Limit", "", ""),
        (limit, "me.owner != Limit", "", ""),
        (limit, "Limit not in 1..me.id", "", ""),
        // The kind does not matter without a comparison.
        (
            "const All = {1, 2}",
            "(count a in All: true) == 2",
            "",
            " where All means Client",
        ),
    ];
    for (constant, when, detailed, meaning) in fine {
        let found = first(constant, when, detailed, meaning);
        assert_eq!(found, "", "{constant}, {when}, {detailed}{meaning}");
    }
}

/// A model may compare values of several kinds itself, and then it refines
/// itself.
#[test]
fn a_model_that_mixes_kinds() {
    let actors = "actor Client count 2:
    action Give:
        when token == me
        token = Server[1]
actor Server count 1:
    action Hand:
        when token == me
        pick c from Client
        token = c
";
    let home = "actor Client count 2:
    action Leave:
        when token == home
        token = me
    action Return:
        when token == me
        token = home
expect \"in or out\": always token in Client | {home}
";
    let queue = "action Put:
    when len(q) != Limit and len(q) < 2
    q = append(q, 1)
action Get:
    when q != [] and seen != Limit
    q = rest(q)
    seen = len(q)
";
    for (head, code) in [
        ("const Nodes = Client | Server\nvar token: Nodes = Server[1]\n", actors),
        ("type Place = home | away\nconst Places = Client | {home}\nvar token: Places = home\n", home),
        (
            "type Lim = unlimited | tight\nconst Limit = unlimited\nvar q: list of 1..2 max 2 = []\nvar seen: 0..2 = 0\n",
            queue,
        ),
    ] {
        let model = format!("{head}{code}");
        // With a constant of another kind too.
        let simple = format!("const Other = 1\n{model}");
        for means in ["", " where Other means Client"] {
            let actor = match model.contains("actor Client") {
                true => "",
                false => "actor Client count 2\n",
            };
            let detailed = format!("{model}{actor}refines \"simple.qed\" (progress){means}\n");
            assert_eq!(failures(&simple, &detailed), [""; 0], "{detailed}");
        }
    }
}

/// Several kinds of values together, next to a constant of another kind.
#[test]
fn records_and_sets_of_several_kinds() {
    let head = "const Nodes = Client | Server
type Msg = { src: Nodes, n: 0..1 }
type Last = Ask(from: Nodes) | Ok
actor Server count 1
";
    for code in [
        "var busy: set of Nodes = {}
actor Client count 2:
    action Go:
        pick s from Server
        busy = busy | {me, s}
",
        "var net: set of Msg = {}
actor Client count 1:
    action Ask:
        when Msg { src: me, n: 0 } not in net
        net = net | {Msg { src: me, n: 0 }}
    action Reply:
        pick m from net
        when m.src == me
        pick s from Server
        net = without(with(net, Msg { src: s, n: 1 }), m)
",
        "var last: Last = Ok
actor Client count 2:
    action Go:
        when last != Ask(me)
        last = Ask(me)
action Take:
    pick s from Server
    when last != Ok
    last = Ask(s)
",
        "var votes: map Nodes to set of Nodes = {n: {} for n in Nodes}
actor Client count 1
action Vote:
    pick n from Nodes
    pick m from Nodes
    when votes[n] == {}
    votes[n] = votes[n] | {m, n}
",
    ] {
        let simple = format!("const Other = 1\n{head}{code}");
        for other in ["Zed", "len(Zed)"] {
            let detailed = format!(
                "{head}{code}actor Zed count 1\nrefines \"simple.qed\" where Other means {other}\ncheck:\n    deadlock off\n"
            );
            assert_eq!(failures(&simple, &detailed), [""; 0], "{detailed}");
        }
    }
}

/// `actor A in S` where the copies do not equal their members of `S`.
#[test]
fn copies_of_another_kind() {
    let simple = |when: &str| {
        format!(
            "const Boss = 1
const Ids = 1..2
var turn: 1..2 = 1
var last: 0..1 = 0
actor Client in Ids:
    action Go:
        when {when}
        last = 1 - last
        turn = 3 - turn
"
        )
    };
    let detailed = |actor: &str, when: &str, more: &str| {
        format!(
            "const Names = {{ana, ben}}
const Ids = 1..2
var turn: 1..2 = 1
var last: 0..1 = 0
actor {actor}:
    action Go:
        when {when}
        last = 1 - last
        turn = 3 - turn
refines \"simple.qed\" (progress){more}
"
        )
    };
    let step = "each step is a step of simple.qed";
    for when in [
        "me == Boss",
        "me != Boss",
        "me == turn",
        "turn != me",
        "me in {1}",
    ] {
        let simple = simple(when);
        let id = when.replace("me", "me.id").replace("Boss", "1");
        for (actor, more) in [
            ("Client count 2", ""),
            ("Worker count 2", " where Client means Worker"),
            ("Client in Names", ""),
        ] {
            for when in [&id, "true"] {
                let detailed = detailed(actor, when, more);
                if actor == "Client in Names" && when != "true" {
                    continue;
                }
                assert_eq!(failures(&simple, &detailed), [step], "{when}: {detailed}");
            }
        }
        // They are the same here.
        for actor in ["Client in Ids", "Worker in Ids"] {
            let more = match actor.starts_with("Worker") {
                true => " where Client means Worker",
                false => "",
            };
            let same = failures(&simple, &detailed(actor, &id, more));
            assert_eq!(same, [""; 0], "{actor}: {when}");
        }
    }
}

/// Collections of copies where the simpler model has their members of `S`. They
/// are not looked through for the copy of a member, so a rule fails.
#[test]
fn collections_of_copies_for_members() {
    let model = |var: &str, when: &str, change: &str, end: &str| {
        format!(
            "const Ids = 1..2
var n: 0..3 = 0
{var}
actor Node in Ids:
    var votes: set of {of} = {{}}
    action Vote:
        when n < 3{when}
        n += 1
        {change}
{end}
check:
    deadlock off
",
            of = if var.contains("Node") || end.contains("Node") {
                "Node"
            } else {
                "Ids"
            },
        )
    };
    let refines = "refines \"simple.qed\"";
    let given = "def having(b: bool) = {c for c in Node if (c.votes != {}) == b}
refines \"simple.qed\" where busy means having(true)";
    for (var, when, change, copies, end) in [
        (
            "var busy: set of Ids = {}",
            " and me.id not in busy",
            "busy = busy | {me.id}",
            "busy = busy | {me}",
            refines,
        ),
        (
            "var busy: list of Ids max 3 = []",
            " and me.id not in busy",
            "busy = append(busy, me.id)",
            "busy = append(busy, me)",
            refines,
        ),
        (
            "var busy: map 1..1 to set of Ids = {1: {}}",
            " and me.id not in busy[1]",
            "busy[1] = busy[1] | {me.id}",
            "busy[1] = busy[1] | {me}",
            refines,
        ),
        (
            "",
            " and me.id not in votes",
            "votes = votes | {me.id}",
            "votes = votes | {me}",
            "refines \"simple.qed\"\ndef about = Node",
        ),
    ] {
        let simple = model(var, when, change, "");
        let copy = var.replace(" Ids", " Node");
        // The same node votes again.
        let again = model(&copy, "", copies, end);
        let failed = failures(&simple, &again);
        assert_eq!(failed, ["each step is a step of simple.qed"], "{again}");
    }
    let simple = model(
        "var busy: set of Ids = {}",
        " and me.id not in busy",
        "busy = busy | {me.id}",
        "",
    );
    let again = model("", "", "votes = {me}", given);
    let failed = failures(&simple, &again);
    assert_eq!(failed, ["each step is a step of simple.qed"], "{again}");
}

/// The copies of the detailed model stand for the members of the simpler one,
/// also inside each kind of value.
#[test]
fn values_with_copies_for_members() {
    let model = |var: &str, change: &str| {
        format!(
            "const Ids = 1..2
var n: 0..2 = 0
var x: {var}
actor Node in Ids:
    action Go:
        when n < 2 and me.id == 1
        n += 1
        x = {change}
check:
    deadlock off
"
        )
    };
    for (var, change) in [
        ("K or none = none", "k"),
        ("list of K max 2 = []", "append(x, k)"),
        ("list of K max 2 = []", "[k, k]"),
        ("set of K = {}", "{k}"),
        ("(K, 0..1) or none = none", "(k, 1)"),
        (
            "map 1..2 to K or none = {1: none, 2: none}",
            "{1: k, 2: none}",
        ),
        ("list of (list of K max 1) max 2 = []", "append(x, [k])"),
    ] {
        let with = |of: &str, one: &str| {
            let change = change.replace('k', one);
            model(&var.replace('K', of), &change)
        };
        let simple = with("Ids", "me.id");
        let refines = "refines \"simple.qed\"\n";
        let detailed = with("Node", "me") + refines;
        assert_eq!(failures(&simple, &detailed), [""; 0], "{detailed}");
        // Another member.
        let simple = with("Ids", "(3 - me.id)");
        let failed = failures(&simple, &detailed);
        let step = ["each step is a step of simple.qed"];
        assert_eq!(failed, step, "{simple}{detailed}");
    }
}

/// A rule with one part only fails like any other, and is no mistake in the
/// model.
#[test]
fn a_first_value_of_another_kind() {
    let model = |owner: &str, first: &str| {
        format!("var owner: {owner} or none = {first}\naction Take(o: {owner}):\n    owner = o\n")
    };
    let simple = format!("const Owners = 1..2\n{}", model("Owners", "1"));
    let detailed = format!(
        "actor Worker count 2\n{}refines \"simple.qed\" where Owners means Worker\n",
        model("Worker", "Worker[1]")
    );
    assert_eq!(failures(&simple, &detailed), ["starts like simple.qed"]);
}

/// An action that sets a part of a map at a key of another kind cannot happen.
#[test]
fn a_key_of_another_kind() {
    let simple = "const Owners = 1..2
var ready: map Owners to bool = {o: false for o in Owners}
action Open:
    ready[1] = true
";
    let detailed = "actor Worker count 2
var ready: map Worker to bool = {w: false for w in Worker}
refines \"simple.qed\" (progress) where Owners means Worker
check:
    deadlock off
";
    let reports = reports(simple, detailed).unwrap();
    let open = reports[0].result("Open happens as in simple.qed").unwrap();
    assert!(
        matches!(&open.verdict, Verdict::Unknown(why) if why.contains("different kinds of values")),
        "{open:?}"
    );
}

/// A set with one value more or less is another set, also if one of the others
/// is a copy where the simpler model has its member of `S`.
#[test]
fn copies_in_other_sets() {
    let model = |change: &str| {
        format!(
            "const Ids = 1..3
var x: set of Ids = {{}}
actor Client in Ids:
    action Go:
        when x == {{}} and me.id == 1
        x = {change}
check:
    deadlock off
"
        )
    };
    for (simple, detailed, same) in [
        ("{me}", "{1}", true),
        ("{me, 2}", "{1, 2}", true),
        ("{me}", "{1, 2}", false),
        ("{me, 2}", "{1}", false),
    ] {
        let detailed = model(detailed) + "refines \"simple.qed\"\n";
        let failed = failures(&model(simple), &detailed);
        assert_eq!(failed.is_empty(), same, "{simple}: {detailed}");
    }
}

/// A variable takes the member of `S` for a copy of `actor A in S`, also in a
/// collection.
#[test]
fn copies_in_collections() {
    for (vars, change) in [
        ("var x: list of Ids max 2 = []", "x = append(x, me)"),
        ("var x: set of Ids = {}", "x = x | {me}"),
        ("var x: set of Ids = {}", "x = with(x, me)"),
        (
            "var x: map 1..2 to Ids or none = {l: none for l in 1..2}",
            "x[1] = me",
        ),
        ("var x: (Ids, 0..1) = (1, 0)", "x = (me, 1 - x[1])"),
        (
            "type R = { a: Ids, n: 0..1 }\nvar x: R = R { a: 1, n: 0 }",
            "x = R { a: me, n: 1 }",
        ),
        ("type V = To(a: Ids) | W\nvar x: V = W", "x = To(me)"),
        ("var x: set of set of Ids = {}", "x = x | {{me}}"),
    ] {
        let model = |change: &str| {
            format!(
                "const Ids = 1..2
{vars}
var n: 0..2 = 0
actor Client in Ids:
    action Go:
        when n < 2 and me.id == 1
        n += 1
        {change}
check:
    deadlock off
"
            )
        };
        let simple = model(change);
        let refines = "refines \"simple.qed\" (progress)\n";
        let detailed = simple.clone() + refines;
        assert_eq!(failures(&simple, &detailed), [""; 0], "{detailed}");
        // Another copy.
        let other = change.replace("me.id", "ME").replace("me", "(3 - me.id)");
        let detailed = model(&other.replace("ME", "me.id")) + refines;
        let failed = failures(&simple, &detailed);
        let step = "each step is a step of simple.qed".to_owned();
        assert!(failed.contains(&step), "{detailed}");
    }
}

/// A copy equals its member of `S` in `actor A in S`, but a set of such copies
/// is not looked through for one.
#[test]
fn constants_that_mean_copies_with_a_key() {
    let simple = |when: &str| {
        format!(
            "const Names = {{ana, ben}}
const Boss = ana
const Set = {{ana}}
var last: Names = ben
actor Client in Names:
    action Go:
        when {when}
        last = me.id
"
        )
    };
    let holds = "each step is a step of simple.qed";
    let cases = [
        ("me == Boss", "me.id == ana", ""),
        ("me == Boss", "true", holds),
        ("me in [Boss]", "me.id == ana", ""),
        ("me not in Set", "me.id == ben", ""),
        ("me not in Set", "true", holds),
        ("me.id == Boss", "me.id == ana", ""),
        ("me.id == Boss", "true", holds),
        ("Boss in {me.id}", "me.id == ana", ""),
        ("Boss in [me.id]", "me.id == ana", ""),
        ("me.id in [Boss]", "me.id == ana", ""),
        ("me.id not in Set", "true", holds),
        ("me.id not in Set", "me.id == ana", holds),
        ("{me.id} != Set", "me.id == ana", holds),
    ];
    for (when, really, expected) in cases {
        let simple = simple(when);
        let detailed = "const Names = {ana, ben}
var last: Names = ben
actor Client in Names:
    action Go:
        when REALLY
        last = me.id
refines \"simple.qed\" where Boss means Client[ana], Set means {Client[ana]}
"
        .replace("REALLY", really);
        assert_eq!(
            failures(&simple, &detailed).join(", "),
            expected,
            "{when}, {really}"
        );
    }
    // They are no copies of another actor.
    for when in ["me != Boss", "me not in Set", "me not in {Boss}"] {
        let detailed = "const Names = {ana, ben}
var last: Names = ben
actor Server count 1
actor Client in Names:
    action Go:
        last = me.id
refines \"simple.qed\" where Boss means Server[1], Set means {Server[1]}
";
        assert_eq!(failures(&simple(when), detailed), [holds], "{when}");
    }
}

/// A copy equals the copy it is for, whichever is written first.
#[test]
fn copies_for_copies() {
    let simple = |when: &str| {
        format!(
            "var author: Person or none = none
var approved: Person or none = none
actor Person count 2:
    action Write:
        when author == none
        author = me
    action Approve:
        when author != none and approved == none
        when {when}
        approved = me
"
        )
    };
    let detailed = |when: &str| {
        format!(
            "var author: Editor or none = none
var approved: Editor or none = none
actor Person count 2
actor Editor in Person:
    action Write:
        when author == none
        author = me
    action Approve:
        when author != none and approved == none
        when {when}
        approved = me
check:
    deadlock off
refines \"simple.qed\"
"
        )
    };
    for when in ["me != author", "author != me", "not (author == me)"] {
        let simple = simple(when);
        assert_eq!(failures(&simple, &detailed("me != author")), [""; 0]);
        let step = "each step is a step of simple.qed";
        assert_eq!(failures(&simple, &detailed("true")), [step], "{when}");
    }
}

/// The key of a copy is found in a map, as in a set.
#[test]
fn copies_as_keys() {
    let simple = |rule: &str| {
        format!(
            "const Names = {{ana, ben}}
const Boss = ana
var money: map Names to 0..3 = map n in Names: 3
expect \"r\": always {rule}
"
        )
    };
    for (rule, boss, expected) in [
        ("Boss in money", "Client[ana]", ""),
        ("Boss in {ben: 1}", "Client[ana]", "r (simple.qed)"),
        ("Boss not in {ben: 1}", "Client[ana]", ""),
        ("money[Boss] == 3", "Client[ana]", ""),
        ("reachable({(ana, ben)}, ana, ben)", "Client[ana]", ""),
        // Not the key of its key, nor a copy with that key.
        ("Boss not in money", "Helper[Client[ana]]", "r (simple.qed)"),
        ("ana not in {Boss: 1}", "Client[ana]", "r (simple.qed)"),
    ] {
        let detailed = format!(
            "const Names = {{ana, ben}}
actor Client in Names
actor Helper in Client
var money: map Names to 0..3 = map n in Names: 3
expect \"apart\": always not ((Client[ana], 1) == (ana, 1))
check:
    deadlock off
refines \"simple.qed\" where Boss means {boss}
"
        );
        let found = failures(&simple(rule), &detailed).join(", ");
        assert_eq!(found, expected, "{rule}, {boss}");
    }
}

/// `without` looks for a value of another kind.
#[test]
fn a_set_without_another_kind() {
    let simple = "const Boss = 1\nexpect \"r\": always without({1, 2}, Boss) == {2}\n";
    let detailed = "actor Client count 2\nrefines \"simple.qed\" where Boss means Client[1]\n";
    let reports = format!("{:?}", reports(simple, detailed));
    let message = "the simpler model compares Client[1] with {1, 2} here";
    assert!(reports.contains(message), "{reports}");
}

/// `reachable` names two values of different kinds.
#[test]
fn a_path_from_another_kind() {
    let simple = "const Boss = 1\nexpect \"r\": always not reachable({(1, 2)}, Boss, 2)\n";
    let detailed = "actor Client count 2\nrefines \"simple.qed\" where Boss means Client[1]\n";
    let reports = format!("{:?}", reports(simple, detailed));
    let message = "the simpler model compares Client[1] with 1 here";
    assert!(reports.contains(message), "{reports}");
}

/// Outside of its actor, `.id` is not a variable of that name.
#[test]
fn a_variable_named_id() {
    let simple = "actor P count 2:\n    var id: 0..3 = 3\n    var other: 0..1 = 0\n";
    assert_eq!(
        refines(simple, simple),
        Err(
            "simple.qed, line 2: `refines` does not support a variable of an actor named `id`"
                .into()
        )
    );
}

/// Whether a loop ends each pass with a step of its own is the same for the
/// checker and for `refines`. Otherwise a model does not refine itself.
#[test]
fn a_match_at_the_end_of_a_loop() {
    let model = |scrutinee: &str, cases: &[&str], extra: &str| {
        let cases: String = cases
            .iter()
            .enumerate()
            .map(|(i, c)| format!("                case {c}:\n                    then s{i}\n"))
            .collect();
        format!(
            "type T = Up | Down(n: 0..1) | Off\nconst Some = {{Up, Off}}\nconst One = Up\n\
             var t: T = Up\nvar k: Some = Up\nvar n: 0..1 = 0\nvar o: T or none = Up\n{extra}\
             actor P:\n    process:\n        loop:\n            n = 1 - n\n            match {scrutinee}:\n{cases}"
        )
    };
    let holds = |scrutinee: &str, cases: &[&str], extra: &str| {
        let model = model(scrutinee, cases, extra);
        assert_eq!(refines(&model, &model), Ok([true, true]), "{model}");
    };
    let all = ["Up", "Down(_)", "Off"];
    holds("t", &all, "");
    holds("t", &["Up", "Down", "Off"], "");
    holds("t", &["Up", "_"], "");
    holds("t", &["Up", "rest"], "");
    holds("t", &["Up", "Off"], "");
    holds("t", &["Up", "Down(0)", "Off"], "");
    holds("t", &["One", "Down(_)", "Off"], "");
    holds("n", &["0", "1"], "");
    holds("o", &["Up", "Down(_)", "Off"], "");
    holds("k", &["Up", "_"], "");
    // The type of the value is not plain to see.
    let same = "def same = t\n";
    for (scrutinee, cases) in [
        ("k", &["Up", "Off"][..]),
        ("same", &all),
        ("(t if n == 0 else Off)", &all),
    ] {
        let model = model(scrutinee, cases, same);
        let error = refines(&model, &model).unwrap_err();
        assert!(error.contains("only the type of a value says"), "{error}");
    }
    // A name inside of the process hides the variable.
    let hidden = [
        ("            let t = n\n", "let"),
        ("            pick t from 0..1\n", "pick"),
        (
            "            match n:\n                case t:\n                    n = t\n",
            "case",
        ),
    ];
    for (hides, what) in hidden {
        let own = model("t", &["Up", "Off"], "").replace("            n = 1 - n\n", hides);
        let error = refines(&own, &own).unwrap_err();
        assert!(
            error.contains("only the type of a value says"),
            "{what}: {error}"
        );
    }
    // Its own variable does too, and has a type.
    let own =
        model("t", &["0", "1"], "").replace("    process:", "    var t: 0..1 = 0\n    process:");
    assert_eq!(refines(&own, &own), Ok([true, true]));
    let own = model("t", &all, "").replace("    process:", "    def t = Off\n    process:");
    assert!(refines(&own, &own).is_err());
}

const COPIES: &str = "const Ids = {ana, ben}\nactor Client in Ids:\n    def d = 1\n";

/// `case ana` takes `Client[ana]` of `actor Client in {ana, ben}`, which equals
/// `ana`.
#[test]
fn names_in_patterns_take_copies() {
    let model = |body: &str| {
        format!(
            "{COPIES}type Msg = To(who: Client) | Say(who: Ids) | No\nconst Ana = ana\n\
             var v: Client = Client[ana]\nvar o: Client or none = Client[ana]\n\
             var i: Ids = ana\nvar m: Msg = To(Client[ana])\nvar n: Msg = Say(ana)\n\
             var hit: bool = false\naction Go:\n{body}        hit = true\n"
        )
    };
    let case = |value: &str, pattern: &str| {
        model(&format!(
            "    match {value}:\n        case {pattern}:\n    "
        ))
    };
    let hit = model("    if true:\n");
    for (value, pattern, takes) in [
        ("v", "ana", true),
        ("v", "ben", false),
        ("o", "ana", true),
        ("m", "To(ana)", true),
        ("m", "To(ben)", false),
        ("(v if hit else i)", "ana", true),
        ("(i if hit else v)", "ana", true),
        ("(i if hit else v)", "ben", false),
        ("v", "Ana", true),
        ("i", "ana", true),
        ("n", "Say(ana)", true),
        ("m", "To(Ana)", true),
        ("m", "To", true),
    ] {
        let simple = case(value, pattern);
        assert_eq!(refines(&simple, &simple), Ok([true, true]), "{simple}");
        assert_eq!(refines(&simple, &hit), Ok([true, takes]), "{simple}");
    }
}

/// A variable takes the names for copies, also as the keys of a map and at the
/// start.
#[test]
fn copies_that_become_names() {
    let holds = |rest: &str| {
        let model = format!("{COPIES}{rest}");
        assert_eq!(refines(&model, &model), Ok([true, true]), "{model}");
    };
    let maps = "var m: map Ids to 0..2 = {ana: 0, ben: 0}\naction Go:\n    m = ";
    holds(&format!("{maps}{{c: 1 for c in Client}}\n"));
    holds(&format!("{maps}{{ana: 1, Client[ana]: 2, ben: 0}}\n"));
    holds(&format!("{maps}{{Client[ana]: 2, ana: 1, ben: 0}}\n"));
    holds("var v: Ids = any of {Client[ana]}\naction Go:\n    v = ben\n");
    holds("var v: set of Ids = any of {{Client[ana]}, {}}\naction Go:\n    v = {}\n");
    holds("var v: Ids or none = any of {Client[ana], none}\naction Go:\n    v = ben\n");
    let numbers = "actor Worker in (0..1)\nvar v: Worker = any of {Worker[1]}\n";
    let detailed = "actor Worker in (0..1)\nvar w: 0..1 = 1\n";
    let refined = |detailed: &str| {
        let detailed = format!("{detailed}refines \"simple.qed\" where v means w\n");
        let reports = reports(numbers, &detailed).unwrap();
        let result = reports[0].result("starts like simple.qed").unwrap();
        matches!(result.verdict, Verdict::Holds)
    };
    assert!(refined(detailed));
    assert!(!refined(&detailed.replace("= 1", "= 0")));
}

/// Other keys, or other values for them, are another map.
#[test]
fn maps_with_other_keys_differ() {
    let model = |map: &str| {
        format!("{COPIES}var m: map Ids to 0..2 = {{ana: 0, ben: 0}}\naction Go:\n    m = {map}\n")
    };
    let simple = model("{c: 1 for c in Client}");
    assert_eq!(
        refines(&simple, &model("{ana: 1, ben: 1}")),
        Ok([true, true])
    );
    assert_eq!(
        refines(&simple, &model("{ana: 1, ben: 2}")),
        Ok([true, false])
    );
    assert_eq!(
        refines(&simple, &model("{ana: 0, ben: 1}")),
        Ok([true, false])
    );
}

/// Variables of the detailed model may have the names for copies in the
/// simpler one, also from the start and as the keys of a map.
#[test]
fn names_for_copies() {
    let simple = "actor Worker in (0..1):
    var n: 0..3 = 0
var v: Worker = any
var u: Worker = Worker[0]
var s: set of Worker = any
var p: (Worker, bool) = any
var o: Worker or none = any
var m: map Worker to 0..3 = any
action A:
    v = u
action B:
    m[u] = 3
    u.n = 3
action C:
    s = {v}
action D:
    p = (u, true)
    o = u
";
    let detailed = "actor Worker in (0..1):
    var n: 0..3 = 0
var w: 0..1 = 1
var x: 0..1 = 0
var t: set of 0..1 = {1}
var q: (0..1, bool) = (1, false)
var r: 0..1 or none = 1
var k: map 0..1 to 0..3 = {0: 0, 1: 0}
action A:
    w = x
action B:
    k[0] = 3
    Worker[0].n = 3
action C:
    t = {w}
action D:
    q = (0, true)
    r = 0
refines \"simple.qed\" where v means w, u means x, s means t, p means q, o means r, m means k
";
    let failed = |detailed: &str| failures(simple, detailed);
    assert_eq!(failed(detailed), [""; 0]);
    for (text, other) in [
        ("w = x", "w = 1 - w"),
        ("k[0] = 3", "k[1] = 3"),
        ("[0].n = 3", "[1].n = 3"),
        ("t = {w}", "t = {1 - w}"),
        ("(0, true)", "(1, true)"),
        ("r = 0", "r = 1 - x if t == {} else 1"),
    ] {
        let wrong = detailed.replace(text, other);
        assert_eq!(
            failed(&wrong),
            ["each step is a step of simple.qed"],
            "{other}"
        );
    }
}

/// A later line of a step sees the names that a variable took for the copies
/// that it was given.
#[test]
fn copies_that_a_step_reads_again() {
    let model = |set: &str, test: &str| {
        format!(
            "const Names = {{ana, ben}}\n\
             var one: Names = ben\nvar maybe: Names or none = none\n\
             var s: set of Names = {{}}\nvar p: (Names, 0..1) = (ben, 0)\n\
             var l: list of (Names, 0..1) max 2 = []\n\
             var m: map Names to 0..1 = {{ana: 0, ben: 0}}\n\
             var g: map 0..1 to set of Names = {{0: {{}}, 1: {{}}}}\n\
             var q: (0..1, set of Names) = (0, {{}})\nvar hit: bool = false\n\
             def id(x: Names) = x\ndef pair(x: Names) = {{x}}\n\
             actor Client in Names:\n    var own: set of Names = {{}}\n    \
             action Visit:\n        {}\n        hit = {test}\n",
            set.replace("; ", "\n        ")
        )
    };
    for (set, test) in [
        ("one = me", "{one} == {ana}"),
        ("maybe = me", "[maybe] == [ana]"),
        ("maybe = none if hit else me", "{maybe} == {ana}"),
        ("s = {me}", "s == {ana}"),
        ("s = with(s, me)", "ana in s"),
        ("s = with({ana}, me)", "len(s) == 1"),
        ("s = s | {me, ben}", "s == {ben}"),
        ("s = Names; s = s - {me}", "ben in s"),
        ("s = without(Names, me)", "ben in s"),
        ("s = pair(me)", "s == {ana}"),
        ("s = {id(me)}", "s == {ana}"),
        ("s = {x for x in Client}", "s == Names"),
        (
            "s = (fold t from {} for c in Client: with(t, c))",
            "s == Names",
        ),
        ("let t = with(s, me); s = t", "s == {ana}"),
        ("p = (me, 1)", "p == (ana, 1)"),
        ("p[0] = me", "p == (ana, 0)"),
        ("l = [(me, 1), (ben, 0)]", "l[0] == (ana, 1)"),
        (
            "l = append(l, (me, 1)) if l == [] else l",
            "l == [(ana, 1)]",
        ),
        ("m = {c: 1 for c in Client}", "m[me.id] == 1"),
        ("m = {c: 1 for c in Client}", "keys(m) == Names"),
        ("g[0] = {me}", "g[0] == {ana}"),
        ("g = {0: {me}, 1: {ben}}", "g[0] == g[1]"),
        ("q = (0, {me})", "q == (0, {ana})"),
        ("own = {me}", "own == {ana}"),
    ] {
        let simple = model(set, test);
        assert_eq!(refines(&simple, &simple), Ok([true, true]), "{simple}");
        // The detailed model has the other answer.
        let other = model(set, &format!("not ({test})"));
        assert_eq!(refines(&simple, &other), Ok([true, false]), "{simple}");
    }
    // The ids are of another kind in the detailed model, so what the variable
    // holds is not clear.
    let model = |copies: &str, test: &str| {
        format!(
            "actor Client {copies}\nvar s: set of 1..2 = {{}}\nvar hit: bool = false\n\
             action Go:\n    s = {{1}}\n    hit = {test}\n"
        )
    };
    let simple = model("in (1..2)", "1 in s").replace("{1}", "{c for c in Client}");
    let error = refines(&simple, &model("in {ana, ben}", "true")).unwrap_err();
    assert!(
        error.contains("this step gave a copy of an actor before"),
        "{error}"
    );
}

/// The names of a union in patterns, next to the copies that names stand for.
#[test]
fn names_in_patterns_of_several_kinds() {
    let model = |next: &str| {
        format!(
            "const Names = {{ana, ben}}\ntype Reply = Yes(n: 0..1) | No\n\
             actor Client in Names:\n    def d = 1\nvar b: bool = false\nvar hits: 0..2 = 0\n\
             def next = No if b else Yes(n: 1)\naction Flip:\n    b = not b\naction Answer:\n    \
             {next}\n    match m:\n        case No:\n            hits = 1\n        \
             case Yes(n: x):\n            hits = 1 + x\n"
        )
    };
    for next in [
        "let m = No if b else Yes(n: 1)",
        "let m = Yes(n: 1) if b else No",
        "let m = next",
        "pick m from {No, Yes(n: 1)}",
        "pick m from [Yes(n: 0), No]",
    ] {
        let model = model(next);
        assert_eq!(refines(&model, &model), Ok([true, true]), "{model}");
    }
    // These may be copies of two actors.
    let mixed = "const Names = {ana, ben}\nactor Client in Names:\n    def d = 1\n\
                 actor Helper in Client:\n    action Do:\n        \
                 pick z from {Helper[Client[ben]], Client[ana]}\n        match z.id:\n            \
                 case ana:\n                hits = 1\nvar hits: 0..1 = 0\n";
    assert_eq!(refines(mixed, mixed), Ok([true, true]));
}

/// The rules use `len`, which the detailed model may not declare.
#[test]
fn a_function_with_the_name_of_one_of_the_language() {
    let detailed = "def len(x: 0..3) = 0\nvar l: list of 0..1 max 3 = [1, 1, 1]\n";
    let simple = "var l: list of 0..1 max 2 = any\n";
    let error = refines(simple, detailed).unwrap_err();
    assert!(error.contains("declares its own `len`"), "{error}");
    let simple = "var l: list of 0..1 max 2 = []\naction Go:\n    when len(l) == 0\n    l = []\n";
    let error = refines(simple, detailed).unwrap_err();
    assert!(error.contains("`len` where the detailed"), "{error}");
}

/// Values that are one in the simpler model may be a copy and its member of
/// `S` in the detailed one. A set, or the keys of a map, would have two.
#[test]
fn a_copy_and_its_member_in_one_collection() {
    let head = "const Ids = {ana, ben, cat}\nvar n: 0..2 = 0\n";
    let actor = "actor W in Ids:\n    var up: bool = me.id == ana\n";
    for (vars, value, means) in [
        ("one: Ids = ana", "len({one, ana})", "one means W[ana]"),
        (
            "one: Ids = ana",
            "len({one: 1, ana: 2})",
            "one means W[ana]",
        ),
        (
            "own: map 1..2 to Ids = {1: ana, 2: ana}",
            "len({own[i] for i in 1..2})",
            "own means {1: W[ana], 2: ana}",
        ),
        (
            "own: map 1..2 to Ids = {1: ana, 2: ana}",
            "len({own[i]: i for i in 1..2})",
            "own means {1: W[ana], 2: ana}",
        ),
        (
            "waits: set of (Ids, Ids) = {(ana, ben), (ben, ana)}",
            "2 if len(closure(waits)) == 2 else 1",
            "waits means {(ana, W[ben]), (ben, W[ana])}",
        ),
        (
            "busy: set of Ids = {ana}",
            "len(busy)",
            "busy means {c for c in W if c.up} | {ana}",
        ),
        (
            "busy: list of (set of Ids, 0..1) max 1 = [({ana}, 1)]",
            "len(busy[0][0])",
            "busy means [({c for c in W if c.up} | {ana}, 1)]",
        ),
        (
            "busy: map 1..1 to set of Ids = {1: {ana}}",
            "len(busy[1])",
            "busy means {1: {c for c in W if c.up} | {ana}}",
        ),
    ] {
        let simple = format!("{head}var {vars}\naction Go:\n    n = {value}\n");
        assert_eq!(refines(&simple, &simple), Ok([true, true]), "{simple}");
        for n in 1..=2 {
            let detailed = format!(
                "{head}{actor}action Go:\n    n = {n}\nrefines \"simple.qed\" where {means}\n"
            );
            let all = reports(&simple, &detailed).unwrap();
            let failed = all[0]
                .results
                .iter()
                .find(|r| matches!(r.verdict, Verdict::Fails(_)));
            let failed = failed.unwrap_or_else(|| panic!("{simple}{detailed}"));
            let why = format!("{failed:?}");
            assert!(
                why.contains("compares ana with W[") && why.contains("different kinds"),
                "{why}"
            );
        }
    }
}

/// A name in a pattern takes a copy also where nothing says that it is one.
#[test]
fn a_match_on_a_value_that_may_be_a_copy() {
    let model = |value: &str| {
        format!(
            "const Names = {{ana, ben}}\nvar n: 0..2 = 0\ndef same(x: Names) = x\n\
             actor Client in Names:\n    action Go:\n        match {value}:\n            \
             case ana:\n                n = 1\n            case _:\n                n = 2\n"
        )
    };
    for value in [
        "(me if n == 0 else me.id)",
        "((me if n == 0 else me.id), 1)[0]",
        "(choose c in {me, me.id}: true)",
        "(fold t from me for x in Names: x)",
        "(fold t from me.id for x in Client: x)",
        "me",
        "same(me)",
        "(same(me), 1)[0]",
        "(choose c in {same(me)}: true)",
        "same(me.id)",
        "(fold t from ana for x in Names: x)",
    ] {
        let simple = model(value);
        assert_eq!(refines(&simple, &simple), Ok([true, true]), "{simple}");
    }
}

/// A variable with ids may mean one with copies. No rule can tell then what a
/// value that may be either is in the simpler model.
#[test]
fn a_value_that_may_be_a_copy_or_its_id() {
    let refined = |value: &str| {
        let head = "const Names = {ana, ben}\nvar n: 0..1 = 0\nvar m: map Names to Names = \
             (map k in Names: ana)\ndef same(x: Names) = x\nactor Client in Names:\n    \
             action Go:\n        ";
        let simple = format!("{head}n = 1 if {value} else 0\n");
        assert_eq!(refines(&simple, &simple), Ok([true, true]), "{simple}");
        let detailed = simple.clone()
            + "refines \"simple.qed\" where m means (map k in Names: Client[m[k]])\n";
        reports(&simple, &detailed)
    };
    for value in [
        "m == (map k in Names: same(me))",
        "m == (map k in Names: me)",
        "m == (map k in Names: (me if n == 0 else me.id))",
        "m == {ana: (me if n == 0 else me.id), ben: m[ben]}",
        "len({m[ana], (me if n == 0 else me.id)}) == 1",
        "len({m[ana], me}) == 1",
        "len(with({m[ana]}, same(me))) == 1",
    ] {
        let error = refined(value).unwrap_err();
        assert!(error.contains("copies of an actor"), "{value}: {error}");
    }
    let all = refined("(me if n == 1 else me.id) in {m[ana]}").unwrap();
    let failed = format!("{:?}", all[0].results);
    assert!(failed.contains("which are different kinds"), "{failed}");
}

/// A copy of `count 2` equals no number, and one of `actor Client in Ids` not
/// its id inside a set. Plain values in place of the copies would.
#[test]
fn copies_that_become_plain_values() {
    let numbers = |when: &str| {
        format!(
            "var holder: 0..2 = 0\nactor Client count 2:\n    action Take:\n        \
             when holder == 0\n        holder = me.id\n    action Release:\n        \
             when {when}\n        holder = 0\n"
        )
    };
    let detailed = "var holder: 0..2 = 0\naction Take(i: 1..2):\n    when holder == 0\n    \
                    holder = i\naction Release:\n    when holder != 0\n    holder = 0\n";
    let keyed = "var holder: 0..2 = 0\nactor Client in {1, 2}:\n    action Take:\n        \
                 when holder == 0\n        holder = me.id\n    action Release:\n        \
                 when holder == me\n        holder = 0\n";
    for detailed in [detailed, keyed] {
        assert_eq!(
            refines(&numbers("holder == me.id"), detailed),
            Ok([true, true])
        );
        let error = refines(&numbers("holder == me"), detailed).unwrap_err();
        assert!(error.contains("ids that they do not equal"), "{error}");
    }
    let names = |when: &str| {
        format!(
            "const Ids = {{ana, ben}}\nvar s: set of Ids = {{}}\nactor Client in Ids:\n    \
             action Take:\n        s = s | {{me.id}}\n    action Release:\n        \
             when {when}\n        s = {{}}\n"
        )
    };
    let detailed = "const Ids = {ana, ben}\nvar s: set of Ids = {}\naction Take(i: Ids):\n    \
                    s = s | {i}\naction Release:\n    when s != {}\n    s = {}\n";
    for when in [
        "me in s",
        "{me.id} subset of s",
        "me.id in s and me == me.id",
    ] {
        assert_eq!(refines(&names(when), detailed), Ok([true, true]), "{when}");
    }
    for when in ["{me} subset of s", "s == {me}"] {
        let error = refines(&names(when), detailed).unwrap_err();
        assert!(error.contains("ids that they do not equal"), "{error}");
    }
}

/// A copy of `actor B in Ids` equals its id, but one of `count 2` does not. A
/// rule fails or is refused then, as the other copies here equal no id.
#[test]
fn copies_that_lose_their_ids() {
    let model = |kind: &str, value: &str| {
        format!(
            "const Ids = 1..2\nvar n: 0..1 = 0\nvar i: Ids = 1\nactor A count 2\n\
             actor B {kind}:\n    action Go:\n        when {value} != me\n        n = 1\n"
        )
    };
    for value in ["i", "(A[1] if n == 1 else i)"] {
        let simple = model("in Ids", value);
        assert_eq!(refines(&simple, &simple), Ok([true, true]), "{simple}");
    }
    let detailed = |value| model("count 2", value) + "refines \"simple.qed\"\n";
    let all = reports(&model("in Ids", "i"), &detailed("i")).unwrap();
    let failed = format!("{:?}", all[0].results);
    assert!(failed.contains("which are different kinds"), "{failed}");
    let either = "(A[1] if n == 1 else i)";
    let error = reports(&model("in Ids", either), &detailed(either)).unwrap_err();
    assert!(error.contains("among values of several kinds"), "{error}");
}

/// A variable takes the elements for copies also inside a value of a constant.
#[test]
fn copies_in_values_of_a_constant() {
    let head = "const Ids = {ana, ben}\nactor Client in Ids\nvar hit: bool = false\n";
    for (set, ty, start, new, wrong) in [
        (
            "{(ana, 1), (ben, 1)}",
            "U",
            "(ana, 1)",
            "(Client[ben], 1)",
            "(ana, 1)",
        ),
        (
            "{(ana, 1), (ben, 1)}",
            "set of U",
            "{}",
            "{(Client[ben], 1)}",
            "{(ana, 1)}",
        ),
        (
            "{(ana, 1), (ben, 1)}",
            "U or none",
            "none",
            "(Client[ben], 1)",
            "none",
        ),
        (
            "{(ana, 1), (ben, 1)}",
            "(U, 0..1)",
            "((ana, 1), 0)",
            "((Client[ben], 1), 1)",
            "((ana, 1), 1)",
        ),
        (
            "{{ana: 1}, {ben: 1}}",
            "U",
            "{ana: 1}",
            "{Client[ben]: 1}",
            "{ana: 1}",
        ),
        ("{{ana}, {ben}, {}}", "U", "{ana}", "{Client[ben]}", "{}"),
        (
            "{(ana, 1), (ben, 1), 3}",
            "U",
            "3",
            "(Client[ben], 1)",
            "(ana, 1)",
        ),
    ] {
        let model = |new: &str| {
            let then = new.replace("Client[ben]", "ben");
            format!(
                "{head}const U = {set}\nvar u: {ty} = {start}\naction B:\n    u = {new}\n    \
                 hit = u == {then}\n"
            )
        };
        let simple = model(new);
        assert_eq!(refines(&simple, &simple), Ok([true, true]), "{simple}");
        assert_eq!(
            refines(&simple, &model(wrong)),
            Ok([true, false]),
            "{simple}"
        );
    }
}

/// The same where the ids are tuples themselves.
#[test]
fn copies_that_become_tuples() {
    let model = |new: &str| {
        format!(
            "const Ids = {{(1, 2), (2, 1)}}\nvar u: Ids = (1, 2)\nvar hit: bool = false\n\
             actor Client in Ids:\n    action B:\n        u = {new}\n        \
             hit = {{u}} == {{me.id}}\n"
        )
    };
    for new in [
        "me",
        "(me if hit else me.id)",
        "(fold s from me for i in 1..0: {s})",
    ] {
        let simple = model(new);
        assert_eq!(refines(&simple, &simple), Ok([true, true]), "{simple}");
        assert_eq!(
            refines(&simple, &model("(1, 2)")),
            Ok([true, false]),
            "{simple}"
        );
    }
}

/// A definition of an actor says what it gives by its own expression.
#[test]
fn definitions_of_an_actor_with_other_ids() {
    let model = |ids: &str, def: &str, when: &str| {
        format!(
            "const Ids = {ids}\nvar n: 0..2 = 0\nactor Client in Ids:\n    var a: 0..1 = 0\n    \
             def {def}\n    action Go:\n        when {when}\n        a = 1\n        n = n + 1\n"
        )
    };
    for (def, when) in [
        ("ready = a == 0", "ready and n < 2"),
        ("next = a + 1", "next == 1"),
        ("next = a + 1", "next <= 1"),
        ("near(x: 0..1) = a == x", "near(0) == true"),
    ] {
        let simple = model("{ana, ben}", def, when);
        let detailed = model("1..2", "other = 0", "a == 0");
        assert_eq!(refines(&simple, &detailed), Ok([true, true]), "{simple}");
    }
}

/// A rule could not tell why two values of a variable like that differ.
#[test]
fn a_variable_with_copies_among_other_values() {
    let model = |ty: &str| {
        format!(
            "const Ids = {{ana, ben}}\nconst U = {{ana, ben, 3}}\nactor Client in Ids\n\
             var u: {ty} = ana\nvar hit: bool = false\naction Go:\n    when {{u}} == {{ana}}\n    \
             hit = true\n"
        )
    };
    let refined = |means: &str| {
        let detailed = model("U") + "refines \"simple.qed\" where u means " + means + "\n";
        reports(&model("U"), &detailed).map(|_| ())
    };
    assert_eq!(refined("(3 if u == 3 else u)"), Ok(()));
    let error = refined("(3 if u == 3 else Client[u])").unwrap_err();
    assert!(error.contains("for some of its values"), "{error}");
}

/// What the simpler model itself puts in one set stays as it is.
#[test]
fn a_set_of_several_kinds_with_none() {
    let head =
        "actor Client count 2\nconst Names = {ana, ben}\nactor Named in Names\nvar x: 0..1 = 0\n";
    for set in [
        "{1, none, Client[1]}",
        "{1: 1, none: 1, Client[1]: 1}",
        "{q for q in {1, none, Client[1]}}",
        "{1, none, true}",
        "with({1, none}, Client[1])",
        "(map q in [1, none, Client[1]]: 1)",
    ] {
        let simple =
            format!("{head}const Boss = ana\naction Go:\n    when len({set}) == 3\n    x = 1\n");
        let detailed = format!(
            "{head}action Go:\n    x = 1\nrefines \"simple.qed\" where Boss means Named[ana]\n"
        );
        assert_eq!(failures(&simple, &detailed), [""; 0], "{simple}");
    }
}

/// `check` can try values of other kinds than the one that is declared.
#[test]
fn values_to_check_of_any_kind() {
    let simple = "var x: 0..3 = 0\naction Go(n: 0..3):\n    x = n\n";
    let detailed = |value: &str, check: &str| {
        format!(
            "const Bad = {value}\nvar x: 0..3 = 0\naction Go(n: 0..3):\n    when n != Bad\n    \
             x = n\nrefines \"simple.qed\"\ncheck:\n    Bad in {check}\n"
        )
    };
    for (value, check) in [
        ("none", "{none, 1}"),
        ("{}", "{{}, {1}}"),
        ("1", "{1, true}"),
    ] {
        let src = detailed(value, check);
        assert_eq!(failures(simple, &src), [""; 0], "{src}");
    }
    let unknown = reports(simple, &detailed("1", "{1, Tpyo}")).map(|_| ());
    assert_eq!(unknown, Err("`Tpyo` is not defined".into()));

    // Values that the rules compare: another kind is an error there.
    let simple =
        "const Top = 1\nvar x: 0..3 = 0\naction Go:\n    when x < 3 and x != Top\n    x += 1\n";
    let detailed = |check: &str| {
        format!("{simple}refines \"simple.qed\"\ndone when true\ncheck:\n    Top in {check}\n")
    };
    assert_eq!(failures(simple, &detailed("{1, 2}")), [""; 0]);
    let step = "each step is a step of simple.qed";
    assert_eq!(failures(simple, &detailed("{1, true}")), [step]);
}

/// Every way to use a name for a type, where the detailed model does not have
/// that name or has another type under it.
#[test]
fn names_for_types_in_every_place() {
    let base = "const N = 2\nconst Col = {red, blue}\nactor Cl count 2\n\
                type R = {f: 0..N, g: Col}\ntype U = no | yes(q: 0..2)\n";
    // What `A` stands for, two of its values, and more names.
    let names = [
        ("0..N", "0", "1", ""),
        ("Col", "red", "blue", ""),
        ("Cl", "Cl[1]", "Cl[2]", ""),
        ("R", "A {f: 0, g: red}", "R {f: 1, g: red}", ""),
        ("B", "A {f: 0, g: red}", "B {f: 1, g: red}", "type B = R\n"),
        ("U", "no", "yes(1)", ""),
    ];
    // The variable, what an action does, and the same for a wrong step.
    let places = [
        ("A = V", "x = W", "x = V\n    y = 1"),
        ("A = any", "x = W", "x = V\n    y = 1"),
        ("set of A = {}", "x = {j for j in A}", "x = {V}"),
        ("A or none = none", "x = W", "x = V"),
        ("(A, bool) = (V, false)", "x[0] = W", "x[1] = true"),
        ("list of A max 2 = []", "x = [W]", "x = [V]"),
        (
            "map 1..2 to A = {i: V for i in 1..2}",
            "x[1] = W",
            "x[2] = W",
        ),
        (
            "map A to bool = {i: false for i in A}",
            "x[W] = true",
            "x[V] = true",
        ),
        ("0..9 = 0", "x = len(A)", "x = 9"),
        ("bool = false", "x = (some i in A: i == W)", "y = 1"),
    ];
    for (of, v, w, more) in names {
        for (var, step, wrong) in places {
            let fill = |text: &str, of: &str| {
                let words = text.split_inclusive(|c: char| !c.is_alphanumeric());
                let word = |word: &str| {
                    let name = word.trim_end_matches(|c: char| !c.is_alphanumeric());
                    let new = match name {
                        "A" => of,
                        "V" => v,
                        "W" => w,
                        _ => name,
                    };
                    format!("{new}{}", &word[name.len()..])
                };
                words.map(word).collect::<String>()
            };
            let model = |of: &str, step: &str| {
                let (var, step) = (fill(var, of), fill(step, of));
                format!("var x: {var}\nvar y: 0..1 = 0\naction Go:\n    {step}\n")
            };
            let simple = format!("{base}{more}type A = {of}\n{}", model("A", step));
            let of = if more.is_empty() { of } else { "R" };
            for other in ["", "type A = 5..7\n", "const A = {7}\n"] {
                for (step, failed) in [
                    (step, &[][..]),
                    (wrong, &["each step is a step of simple.qed"]),
                ] {
                    let text = model(of, step).replace("A {", "R {").replace("B {", "R {");
                    let src =
                        format!("{base}{other}{text}refines \"simple.qed\"\ndone when true\n");
                    assert_eq!(failures(&simple, &src), failed, "{simple}\n{src}");
                }
            }
        }
    }
}

/// A variable that starts with any value of its type, and what stands for it.
#[test]
fn starts_with_a_value_of_its_type() {
    let cases = [
        (
            "bool",
            vec!["true", "b"],
            vec!["0", "n", "none", "red", "{true}"],
        ),
        ("0..2", vec!["0", "2"], vec!["true", "b", "3", "n", "none"]),
        ("bool or none", vec!["none", "b"], vec!["0", "n", "red"]),
        (
            "set of bool",
            vec!["{}", "{b}"],
            vec![
                "{0}", "{n}", "{none}", "[b]", "{b: 1}", "(b, b)", "none", "b",
            ],
        ),
        (
            "(bool, 0..7)",
            vec!["(b, n)"],
            vec!["(n, n)", "(b, b)", "(b, n, n)", "(b, n) if b else none"],
        ),
        (
            "(bool, bool)",
            vec!["(b, b)"],
            vec!["(b, b, b)", "[b, b]", "{0: b, 1: b}", "{b}"],
        ),
        (
            "set of (bool, bool)",
            vec!["{(b, b)}"],
            vec!["{(b, b, b)}", "{[b, b]}", "{(b, b), (b, b, b)}"],
        ),
        (
            "map 1..2 to bool",
            vec!["{1: b, 2: true}"],
            vec![
                "{1: b, 2: 1}",
                "{1: b}",
                "{1: b, 2: b, 3: b}",
                "[b, b, b]",
                "{1, 2}",
            ],
        ),
        (
            "list of bool max 2",
            vec!["[]", "[b]"],
            vec![
                "[0]",
                "[b, n]",
                "[b, b, b]",
                "{}",
                "{b}",
                "{true: 1}",
                "(b, b)",
            ],
        ),
    ];
    let start = ["starts like simple.qed"];
    for (ty, good, bad) in cases {
        let simple = format!("const Col = {{red, blue}}\nvar v: {ty} = any\n");
        let good = good.into_iter().map(|means| (means, &[][..]));
        let bad = bad.into_iter().map(|means| (means, &start[..]));
        for (means, failed) in good.chain(bad) {
            let src = format!(
                "const Col = {{red, blue}}\nvar b: bool = false\nvar n: int = 7\n\
                 refines \"simple.qed\" where v means {means}\ndone when true\n"
            );
            assert_eq!(failures(&simple, &src), failed, "{ty}: {means}");
        }
    }
    // The checker refuses such a model too.
    let refused = reports(
        "var v: int = any\n",
        "var v: int = 0\nrefines \"simple.qed\"\n",
    );
    let what = "simple.qed, line 1: `refines` does not support a choice from this type";
    assert_eq!(refused.map(|_| ()), Err(what.into()));
}

/// The same where the meaning is a variable, whose type says more.
#[test]
fn starts_with_a_value_of_another_type() {
    let types = [
        "set of bool",
        "list of bool max 2",
        "map 0..1 to bool",
        "map 0..2 to bool",
        "(bool, bool)",
        "(bool, bool, bool)",
        "(set of bool) or none",
        "set of (bool or none)",
        "map 0..1 to (list of bool max 1)",
        "map 0..1 to (set of bool)",
    ];
    // What is also a value of another of these types.
    let fits = |ty: &str, of: &str| {
        ty == of
            || ty == "set of bool"
                && ["(set of bool) or none", "set of (bool or none)"].contains(&of)
    };
    for of in types {
        for ty in types {
            let global = |ty: &str| format!("var v: {ty} = any\n");
            let own = |ty: &str| format!("actor C count 1:\n    var v: {ty} = any\n");
            let several = |ty: &str| format!("actor C count 2:\n    var v: {ty} = any\n");
            let small = [of, ty].iter().all(|t| t.starts_with('('));
            for (i, model) in [&global as &dyn Fn(&str) -> String, &own, &several]
                .iter()
                .enumerate()
            {
                if i == 2 && !small {
                    continue;
                }
                let src = format!("{}refines \"simple.qed\"\ndone when true\n", model(ty));
                let failed = match fits(ty, of) {
                    true => vec![],
                    false => vec!["starts like simple.qed"],
                };
                assert_eq!(failures(&model(of), &src), failed, "{of} <- {src}");
            }
        }
    }
}
