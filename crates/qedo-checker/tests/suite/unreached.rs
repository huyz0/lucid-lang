//! Why a goal, a step or a scenario is never reached. The sentences
//! themselves are in `tests/cases/unreached.out`.

use qedo_checker::explore::Options;

fn report(src: &str, opts: &Options) -> String {
    let reports = qedo_checker::check_with(src, opts).unwrap_or_else(|e| panic!("{src}\n{e:?}"));
    reports.iter().map(qedo_checker::render).collect()
}

const COUNT: &str = "var n: 0..3 = 0\nvar lit: bool = false\naction Up:\n    when n < 3\n    \
    n += 1\naction Never:\n    when lit\n    n = 0\n\
    expect \"goal\": possible lit and n == 1\nscenario \"story\": Up then Never\n\
    check:\n    deadlock off\n";

const REASONS: [&str; 3] = [
    "no reachable state satisfies it: `lit` (line 9) is never true",
    "no run contains this sequence of events: a run can get to `Up`, but `Never` never follows",
    "  Never always waits for `lit` (line 7)\n",
];

#[test]
fn only_a_complete_search_gives_reasons() {
    let all = report(COUNT, &Options::default());
    for reason in REASONS {
        assert!(all.contains(reason), "{reason}\n{all}");
    }
    let fails = "  ✗ \"goal\" fails: no reachable state satisfies it\n";
    let silent = |src: &str, opts: &Options, fails: &str| {
        let out = report(src, opts);
        assert!(out.contains(fails), "{fails}\n{out}");
        for words in ["satisfies it:", "events:", "always waits"] {
            assert!(!out.contains(words), "{words}\n{out}");
        }
    };
    let few = Options {
        max_states: Some(2),
        ..Options::default()
    };
    silent(COUNT, &few, "? \"goal\"");
    let ignored = COUNT.replace("var lit", "var seen: 0..9 = 0\nvar lit");
    silent(&format!("{ignored}    ignore seen\n"), &few, "? \"goal\"");
    silent(
        &format!("{ignored}    ignore seen\n"),
        &Options::default(),
        fails,
    );
    let orders = Options {
        skip_orders: Some(true),
        ..Options::default()
    };
    let apart =
        "var a: 0..2 = 0\nvar b: 0..2 = 0\nvar lit: bool = false\naction A:\n    when a < 2\n    \
        a += 1\naction B:\n    when b < 2\n    b += 1\naction Never:\n    when lit\n    a = 0\n\
        expect \"goal\": possible lit and a == 1\ncheck:\n    deadlock off\n";
    silent(
        apart,
        &orders,
        "✗ \"goal\" fails: no reachable state satisfies it\n",
    );
    let error = COUNT.replace("n < 3", "n < 4");
    silent(&error, &Options::default(), "✗ no runtime errors");
}

/// How many of the parts of a goal are true together.
#[test]
fn parts_of_a_goal() {
    let goal = |parts: &str| {
        let src = format!(
            "var x: 0..1 = 0\naction Flip:\n    x = 1 - x\nexpect \"goal\": possible {parts}\n"
        );
        let out = report(&src, &Options::default());
        let line = out.lines().find(|l| l.contains("satisfies it"));
        line.unwrap()
            .split("satisfies it")
            .last()
            .unwrap()
            .to_owned()
    };
    let some = |before: &str, never: &str| {
        format!(": some state satisfies {before}, but none of those satisfies `{never}` (line 4)")
    };
    let part = |e: &str| format!("`{e}` (line 4)");
    let before = part("x != 0");
    assert_eq!(goal("x != 0 and 6 / x == 5"), some(&before, "6 / x == 5"));
    let first = goal("x > 1 and 6 / (x - 1) == 5");
    assert_eq!(first, ": `x > 1` (line 4) is never true");
    // Others are not looked at alone, as that can take long.
    let long = "(some a in 0..1: a > x + 1)";
    assert_eq!(
        goal(&format!("x == 1 and {long}")),
        some(&part("x == 1"), long)
    );
    assert_eq!(
        goal(&format!("{long} and x == 1")),
        format!(": `{long}` (line 4) is never true")
    );
    // Never true together, and never true at all.
    assert_eq!(goal("x == 1 and x == 0"), some(&part("x == 1"), "x == 0"));
    assert_eq!(
        goal("x == 1 and x == 2"),
        ": `x == 2` (line 4) is never true"
    );
    let three = format!(
        "{}, {} and {}",
        part("x < 5"),
        part("x < 6"),
        part("x == 1")
    );
    assert_eq!(
        goal("x < 5 and x < 6 and x == 1 and x == 0"),
        some(&three, "x == 0")
    );
    let four = goal("x < 5 and x < 6 and x < 7 and x == 1 and x == 0");
    assert_eq!(four, some("the parts before it", "x == 0"));
}

/// What stops this step only after its own changes is not what it waits for.
#[test]
fn a_step_in_its_own_way() {
    let why = |steps: &str| {
        let src = format!(
            "channel first: 0..1 max 1\nchannel box per Kid: 0..1 max 1\n\
             channel last: 0..1 max 1\nvar jar: 0..2 = 2\nactor Kid count 2\n\
             actor Bee pool 1:\n    process:\n        jar = jar\n\
             action Tick:\n    jar = jar\n{steps}"
        );
        let out = report(&src, &Options::default());
        let lines = out.split("Never happened:").nth(1).unwrap();
        let line = lines.lines().find(|l| l.contains("Go")).unwrap_or_default();
        let why = lines
            .lines()
            .find(|l| l.trim_start().starts_with("Go always"));
        assert!(line.contains("Go"), "{out}");
        why.map(|w| w.trim().to_owned())
    };
    let go = |body: &str| why(&format!("action Go:\n{body}"));
    for own in [
        "    for i in {1, 2}:\n        when jar == 2\n        jar = 1\n",
        "    send 1 on first\n    send 1 on first\n",
        "    send 1 on last\n    send 1 on last\n",
        "    send 1 on box[Kid[2]]\n    send 1 on box[Kid[2]]\n",
        "    spawn Bee()\n    spawn Bee()\n",
        "    for i in {1, 2}:\n        pick k from {q for q in 2..2 if q == jar}\n        jar = 1\n",
    ] {
        assert_eq!(go(own), None, "{own}");
    }
    // A local can hold what the step has changed.
    for own in ["let k = jar", "pick k from {jar}"] {
        let body = format!(
            "    for i in {{1, 2}}:\n        {own}\n        when k == 2\n        jar = 1\n"
        );
        assert_eq!(go(&body), None, "{own}");
    }
    let other = "    for i in {1, 2}:\n        let k = jar + i\n        when k == 3\n        \
        send 1 on first\n";
    let want = "Go always waits for `k == 3` (line 14)";
    assert_eq!(go(other).unwrap(), want);
}

/// A step can take a message and be stopped by one that it has sent.
#[test]
fn a_step_stopped_by_its_own_message() {
    let why = |actor: &str| {
        let src = format!(
            "channel c: 0..1 max 1\nchannel d: 0..1 max 1\nvar x: 0..1 = 0\naction Tick:\n    \
             x = 1 - x\naction Fill:\n    send 1 on c\nactor E:\n{actor}"
        );
        let out = report(&src, &Options::default());
        let (_, never) = out.split_once("Never happened:").expect(&out);
        let mut lines = never.lines().skip(1).map(str::trim);
        lines.find(|l| l.starts_with("E.")).map(str::to_owned)
    };
    let own = [
        "    on n from c:\n        send n on c\n        send n on c\n",
        "    process:\n        receive n from c\n        send n on c\n        send n on c\n",
        "    process:\n        for i in 1..2:\n            receive n from c\n            \
         when n == 1\n            send 0 on c\n",
        "    process:\n        receive n from c\n        send 1 on c\n        receive 0 from c\n",
    ];
    for actor in own {
        assert_eq!(why(actor), None, "{actor}");
    }
    // Here the messages have nothing to do with it.
    let once = "    process:\n        for i in 1..2:\n            receive n from c\n            \
        when n == 0\n            send 0 on d\n";
    let want = "E.start always waits to `receive n from c` (line 11) or for `n == 0` (line 12)";
    assert_eq!(why(once).unwrap(), want);
    let earlier = "    process:\n        send 0 on d\n        then next\n        \
        receive n from c\n        when n == 0\n        send n on c\n";
    let want = "E.next always waits to `receive n from c` (line 12) or for `n == 0` (line 13)";
    assert_eq!(why(earlier).unwrap(), want);
}

/// Locals that hold what the step has made, in every way to write that.
#[test]
fn a_step_stopped_through_a_local() {
    let why = |body: &str| {
        let src = format!(
            "type M = N(n: 0..3) | P(a: 0..3, b: 0..3)\nchannel c: M max 1\nvar x: 0..3 = 0\n\
             var y: 0..1 = 0\nvar fit: map 0..3 to bool = {{0: true, 1: false, 2: true, 3: true}}\n\
             var open: map 0..1 to bool = {{0: false, 1: true}}\naction Tick:\n    y = 1 - y\naction Fill:\n    send N(n: 0) on c\nactor E:\n{body}"
        );
        let out = report(&src, &Options::default());
        // A step of a process is only named with a reason.
        let (_, never) = out.split_once("Never happened:")?;
        let mut lines = never.lines().skip(1).map(str::trim);
        lines.find(|l| l.starts_with("E.")).map(str::to_owned)
    };
    let rounds = [
        "let g = x\n            when fit[g]",
        "let g = x\n            when g == 0",
        "let (g, h) = (x, 1)\n            when g == 0",
        "match x:\n                case g:\n                    when g == 0",
    ];
    for bind in rounds {
        let deep = if bind.starts_with("match") {
            "        "
        } else {
            ""
        };
        let body = format!(
            "    action Go:\n        for i in 1..2:\n            {bind}\n            {deep}x = 1\n"
        );
        assert_eq!(why(&body), None, "{body}");
    }
    // The step begins inside the loop, and comes back to its start.
    for bind in ["let k = x", "pick k from {x}"] {
        let inside = format!(
            "    process:\n        for i in 0..1:\n            if not open[i]:\n                \
             open[i] = true\n                then fill\n            {bind}\n            \
             when k == 0\n            x = 1\n"
        );
        assert_eq!(why(&inside), None, "{bind}");
    }
    // What it counts or reads comes from its own spawn or timer.
    for (own, value) in [
        (
            "let k = count b in B: b is done\n            when k == 2",
            "spawn B()",
        ),
        ("let k = t\n            when k == none", "start t for 1"),
    ] {
        let src = format!(
            "var x: 0..1 = 0\nactor B pool 2:\n    process:\n        when x == 0\n        x = x\n\
             action Tick:\n    x = x\nactor A:\n    timer t: 0..2\n    action Go:\n        \
             for i in 1..2:\n            {own}\n            {value}\n"
        );
        let out = report(&src, &Options::default());
        assert!(
            out.contains("Never happened") && out.contains("A.Go"),
            "{out}"
        );
        assert!(!out.contains("A.Go always"), "{out}");
    }
    // Changed and set back.
    let back = "    action Go:\n        x = 1\n        let k = x\n        x = 0\n        \
        pick j from {q for q in 0..1 if k == 0}\n        y = j\n";
    assert_eq!(why(back), None);
    // Where a loop goes can come from the step too.
    let over = "    action Go:\n        x = 1\n        for i in {x}:\n            \
        pick j from {q for q in 0..1 if i == 0}\n            y = j\n";
    assert_eq!(why(over), None);
    // What it wants to receive.
    let other = "    var want: 0..3 = 0\n    process:\n        want = 1\n        \
        receive N(n: me.want) from c\n        want = 0\n";
    assert_eq!(why(other), None);
    // These were known before the first change.
    let known = "    process:\n        receive N(n: k) from c\n        x = 1\n        \
        pick j from {q for q in 0..1 if k == 1}\n        y = j\n";
    let want = "E.start always waits to `receive N(n: k) from c` (line 13) or for a value in \
        `{q for q in 0..1 if k == 1}` (line 15)";
    assert_eq!(why(known).unwrap(), want);
    // And this one has no change before it in the step, only in the loop.
    let clean =
        "    process:\n        for i in 0..1:\n            if not open[i]:\n                \
        open[i] = true\n                then fill\n            let k = x\n            \
        when k == 1\n            x = 0\n";
    let want = "E.fill always waits for `k == 1` (line 18)";
    assert_eq!(why(clean).unwrap(), want);
}

/// Other changes of the step do not matter.
#[test]
fn a_step_stopped_after_a_change() {
    let start =
        "channel up: 0..1 max 1\nchannel full: 0..1 max 1\nchannel box per Kid: 0..1 max 1\n\
        var lit: 0..1 = 0\nvar seen: 0..1 = 0\nvar empty: set of 0..1 = {}\nactor Kid count 2\n\
        actor Bee pool 1:\n    process:\n        when false\n        lit = 1\n\
        action Fill:\n    when lit == 0\n    send 1 on full\n    send 1 on up\n    \
        send 1 on box[Kid[2]]\n    spawn Bee()\n    lit = 1\naction Tick:\n    lit = lit\n";
    let line = start.lines().count();
    let why = |step: &str, name: &str| {
        let out = report(&format!("{start}{step}"), &Options::default());
        let of = out.lines().find(|l| l.trim_start().starts_with(name));
        let why = of.unwrap_or_else(|| panic!("{step}\n{out}")).trim();
        let why = why.strip_prefix(name).unwrap().to_owned();
        why.replace(&format!("(line {})", line + 4), "(fourth)")
            .replace(&format!("(line {})", line + 3), "(third)")
            .replace(&format!("(line {})", line + 5), "(fifth)")
    };
    let go = |body: &str| {
        let step = format!("action Go:\n    when lit == 1\n    seen = 1\n{body}");
        let why = why(&step, "Go always waits for `lit == 1` ");
        why.split_once(" or ").expect("two reasons").1.to_owned()
    };
    assert_eq!(go("    send 0 on full\n"), "to `send 0 on full` (fourth)");
    assert_eq!(
        go("    broadcast 0 on box\n"),
        "to `broadcast 0 on box` (fourth)"
    );
    assert_eq!(go("    spawn Bee()\n"), "for a free copy of Bee");
    assert_eq!(
        go("    pick k from empty\n"),
        "for a value in `empty` (fourth)"
    );
    let echo = "actor Echo:\n    on 1 from up:\n        pick k from empty\n        seen = k\n";
    let name = "Echo.on message always waits for `1` ";
    assert!(why(echo, name).ends_with(" or for a value in `empty` (third)"));
    // Whom to answer was known before.
    let answer =
        "actor Echo:\n    on n from up:\n        seen = 1\n        send 0 on box[Kid[n + 1]]\n";
    let name = "Echo.on n always waits for `n` ";
    assert!(why(answer, name).ends_with(" or to `send 0 on box[Kid[n + 1]]` (fourth)"));
    let own = "actor Echo:\n    on n from up:\n        when n == 0\n        seen = 1\n";
    let name = "Echo.on n always waits for `n` ";
    assert!(why(own, name).ends_with(" or for `n == 0` (third)"));
    let process = "actor Echo:\n    process:\n        when lit == 1\n        seen = 1\n        \
        receive 0 from up\n";
    let name = "Echo.start always waits for `lit == 1` ";
    assert!(why(process, name).ends_with(" or to `receive 0 from up` (fifth)"));
}

/// The message that a handler takes is no change of that kind.
#[test]
fn a_handler_that_cannot_send() {
    let src = "channel first: 0..1 max 1\nchannel last: 0..1 max 1\nvar n: 0..1 = 0\n\
        action Fill:\n    when n == 0\n    n = 1\n    send 1 on last\n    send 1 on first\n\
        action Tick:\n    n = n\nactor Echo:\n    on 1 from first:\n        send 1 on last\n";
    let out = report(src, &Options::default());
    let want = "Echo.on message always waits for `1` (line 12) or to `send 1 on last` (line 13)";
    assert!(out.contains(want), "{out}");
}

/// The lines about a step that waits for `n` different things.
fn waits(n: usize) -> String {
    let parts: Vec<String> = (0..n).map(|k| format!("x != {k}")).collect();
    report(
        &format!(
            "var x: 0..3 = 0\naction Turn:\n    x = (x + 1) mod 4\naction Stop:\n    when {}{}\n    x = 0\n",
            parts.join(" and "),
            if n < 4 { " and x == 0" } else { "" },
        ),
        &Options::default(),
    )
}

#[test]
fn many_reasons_say_nothing() {
    let three = waits(2);
    let want = "  Stop always waits for `x != 0` (line 5), for `x != 1` (line 5) or for `x == 0` (line 5)\n";
    assert!(three.contains(want), "{three}");
    let four = waits(4);
    assert!(four.contains("Never happened: Stop.\n"), "{four}");
    assert!(!four.contains("always waits"), "{four}");
}

#[test]
fn long_lists_are_cut() {
    let lines = |n: usize| {
        let mut src = "var lit: bool = false\naction Turn:\n    lit = false\n".to_owned();
        for k in 0..n {
            src += &format!("action S{k}:\n    when lit\n    lit = true\n");
        }
        let out = report(&src, &Options::default());
        let waits = out.matches("always waits").count();
        (waits, out.lines().last().unwrap().to_owned())
    };
    assert_eq!(lines(11).0, 11);
    assert_eq!(lines(12), (10, "  and 2 more".into()));
}

/// The lines of a deadlock say what each one waits for.
#[test]
fn a_deadlock_has_its_own_lines() {
    let src = "var n: 0..1 = 0\naction Up:\n    when n == 0\n    n = 1\naction Two:\n    \
        when n == 2\n    n = 0\n";
    let out = report(src, &Options::default());
    assert!(out.contains("✗ no deadlock"), "{out}");
    assert!(out.contains("Never happened: Two.\n"), "{out}");
    assert!(!out.contains("always waits"), "{out}");
    let reports = qedo_checker::check(src).unwrap();
    assert!(!qedo_checker::json::document(src, &reports).contains("always waits"));
}

/// Copies of an actor share a line; one that takes the step is enough.
#[test]
fn one_copy_that_happens_is_enough() {
    let actor = |ids: &str| {
        let src = format!(
            "var x: 0..1 = 0\nactor K count 3:\n    action Go:\n        when {ids}\n        x = 1 - x\n\
             check:\n    deadlock off\n"
        );
        report(&src, &Options::default())
    };
    assert!(!actor("me.id == 2").contains("always waits"));
    let none = actor("me.id == 4 or x == 1");
    let line = "  K.Go always waits for `me.id == 4 or x == 1` (line 4)\n";
    assert_eq!(none.matches(line).count(), 1, "{none}");
}

#[test]
fn the_document_has_the_reason() {
    let reports = qedo_checker::check_with(COUNT, &Options::default()).unwrap();
    let why = |name: &str| {
        let coverage = reports[0].coverage.iter();
        let mut of = coverage.filter(|c| c.place.name == name);
        of.next().expect("is a step").why.clone()
    };
    assert_eq!(why("Up"), None);
    assert_eq!(why("Never").unwrap(), "always waits for `lit` (line 7)");
    let document = qedo_checker::json::document(COUNT, &reports);
    let same = document.split_whitespace().collect::<String>();
    let want = "\"happened\":false,\"why\":\"alwayswaitsfor`lit`(line7)\"";
    assert!(same.contains(want), "{document}");
}

/// What happened before the last event that a run gets to does not follow it.
#[test]
fn an_event_that_came_before() {
    let src = "var n: 0..2 = 0\naction First:\n    when n == 0\n    n = 1\naction Second:\n    \
        when n == 1\n    n = 2\nscenario \"story\": Second then immediately First\n\
        check:\n    deadlock off\n";
    let out = report(src, &Options::default());
    let want = "a run can get to `Second`, but `First` never follows\n";
    assert!(out.contains(want), "{out}");
}

/// A looser search may hit an error that the scenario does not.
#[test]
fn an_error_after_the_scenario() {
    let src =
        "var x: 0..9 = 1\naction A:\n    when x == 1\n    x = 2\naction B:\n    when x == 2\n    \
        x = 5\naction C:\n    when x == 5\n    x = 0\naction D:\n    when x == 0\n    x = 4\n\
        scenario \"story\": A then immediately [8 / x == 2]\ncheck:\n    deadlock off\n";
    let out = report(src, &Options::default());
    let want = "a run can get to `A`, but `[8 / x == 2]` is never true after the very next step\n";
    assert!(out.contains(want), "{out}");
}

#[test]
fn no_states_give_no_reasons() {
    let src = format!("const N = 1\nassume N == 1\n{COUNT}    N in {{1, 2}}\n");
    let out = report(&src, &Options::default());
    assert!(out.contains("Never happened: Up, Never.\nNote: "), "{out}");
    assert_eq!(out.matches("satisfies it\n").count(), 1, "{out}");
}

/// The reasons are the same with several rules to decide at a time.
#[test]
fn many_goals() {
    let goals: String = (0..9)
        .map(|k| format!("expect \"goal {k}\": possible lit and n < {k}\n"))
        .collect();
    let out = report(&format!("{COUNT}{goals}"), &Options::default());
    let parts = |k: usize| format!("satisfies it: `lit` (line {}) is never true\n", 13 + k);
    for k in 1..9 {
        assert!(out.contains(&parts(k)), "{k}\n{out}");
    }
}

/// The step before a loop and the one at the end of its body are one step
/// here: it happened if one of them did.
#[test]
fn a_step_that_only_starts_a_loop() {
    let src = "var x: 0..1 = 0\nactor E:\n    process:\n        x = 1\n        then again\n        \
        for i in 1..2:\n            when i == 1\n            then again\ncheck:\n    deadlock off\n";
    let out = report(src, &Options::default());
    assert!(!out.contains("again"), "{out}");
}

/// What stands before is cut to its last event if it gets too long.
#[test]
fn long_scenarios() {
    let far = |first: usize, events: &str| {
        let first = "F".repeat(first);
        let src = format!(
            "var n: 0..2 = 0\naction {first}:\n    when n == 0\n    n = 1\naction B:\n    \
             when n == 1\n    n = 2\naction C:\n    when false\n    n = 0\n\
             scenario \"s\": {first} then {events}\ncheck:\n    deadlock off\n"
        );
        let out = report(&src, &Options::default());
        let (_, got) = out.split_once("a run can get to ").expect(&out);
        got.split_once(", but `C` never follows")
            .expect(&out)
            .0
            .to_owned()
    };
    let most = 80 - " then B".len();
    assert_eq!(
        far(most, "B then C"),
        format!("`{} then B`", "F".repeat(most))
    );
    assert_eq!(far(most + 1, "B then C"), "event 2, `B`");
    assert_eq!(far(90, "C"), format!("`{}…`", "F".repeat(80)));
}

/// A message counts from the step after the last event on.
#[test]
fn a_message_that_never_follows() {
    let src = "channel c: 0..1 max 1\nvar n: 0..1 = 0\nactor P:\n    action Go:\n        \
        when n == 0\n        n = 1\n        send 1 on c\nscenario \"s\": P.Go then P sends 1\n\
        check:\n    deadlock off\n";
    let out = report(src, &Options::default());
    let want = "a run can get to `P.Go`, but `P sends 1` never follows in a later step\n";
    assert!(out.contains(want), "{out}");
}

/// A broadcast was stopped before only if a queue was full that the step has
/// not filled itself.
#[test]
fn a_broadcast_after_a_change() {
    let why = |fill: &str, go: &str| {
        let src = format!(
            "channel first: 0..1 max 1\nchannel other: 0..1 max 1\nchannel box per Kid: 0..1 max 1\n\
             channel last: 0..1 max 1\nvar ready: bool = false\nvar lit: 0..1 = 0\n\
             actor Kid count 2\naction Fill:\n    when not ready\n    ready = true\n    \
             send 1 on last\n{fill}action Go:\n    when ready\n    {go}\n    broadcast 1 on box\n\
             check:\n    deadlock off\n"
        );
        let out = report(&src, &Options::default());
        let mut lines = out.lines().map(str::trim);
        lines
            .find(|l| l.starts_with("Go always"))
            .map(str::to_owned)
    };
    assert_eq!(why("", "send 1 on box[Kid[2]]"), None);
    let full = why("    send 1 on box[Kid[1]]\n", "lit = 1");
    let want = "Go always waits for `ready` (line 14) or to `broadcast 1 on box` (line 16)";
    assert_eq!(full.unwrap(), want);
}

/// What the step looks at after a change can be about its own copy.
#[test]
fn a_step_that_asks_who_it_is() {
    let src = "var x: 0..1 = 0\nvar y: 0..1 = 0\nactor P count 2:\n    action Go:\n        x = 1\n        \
        pick j from {q for q in 0..1 if me.id == 3}\n        y = j\ncheck:\n    deadlock off\n";
    let out = report(src, &Options::default());
    let want = "P.Go always waits for a value in `{q for q in 0..1 if me.id == 3}` (line 6)\n";
    assert!(out.contains(want), "{out}");
}
