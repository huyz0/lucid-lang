//! What each part of a model waits for in a deadlock. The sentences
//! themselves are in `tests/cases/waiting_*.out`.

use qedo_checker::explore::Options;
use std::sync::Arc;

/// The lines after the failure of a model that gets stuck.
fn waiting_with(src: &str, opts: &Options) -> Vec<String> {
    let reports = qedo_checker::check_with(src, opts).unwrap_or_else(|e| panic!("{src}\n{e:?}"));
    let stuck = reports[0].result("no deadlock").expect("is checked");
    match &stuck.verdict {
        qedo_checker::Verdict::Fails(trace) => trace.waiting.clone(),
        _ => panic!("no deadlock in\n{src}"),
    }
}

fn waiting(src: &str) -> Vec<String> {
    waiting_with(src, &Options::default())
}

#[test]
fn conditions_of_a_module_and_timers() {
    let lock =
        "const N = 1\nvar held: 0..N = 0\n\naction Take:\n    when held < N\n    held += 1\n";
    let load = move |name: &str| match name {
        "lock.qed" => Ok(lock.to_owned()),
        _ => Err("not here".to_owned()),
    };
    let src = "use \"lock.qed\" as L with N = 2\nactor Kid:\n    timer nap: 0..1\n    \
        var tired: bool = true\n    action Sleep:\n        when nap == none\n        \
        start nap for 1\n    action Wake:\n        when nap expired and not tired\n        \
        tired = false\n";
    let mut opts = Options {
        load: Some(Arc::new(load)),
        ..Options::default()
    };
    let lines = |own: [&str; 2]| {
        vec![
            "L.Take waits for `held < N` (lock.qed, line 5), but L.held = 2 since step 2 (L.Take)"
                .to_owned(),
            format!(
                "Kid.Sleep waits for `nap == none`{}, but Kid.nap = 0 since step 4 (time passes)",
                own[0]
            ),
            format!(
                "Kid.Wake waits for `not tired`{}, but Kid.tired = true since the start",
                own[1]
            ),
        ]
    };
    assert_eq!(waiting_with(src, &opts), lines([" (line 6)", " (line 9)"]));
    // Nobody has seen the text that `qedo` makes from annotations.
    opts.made = true;
    assert_eq!(waiting_with(src, &opts), lines(["", ""]));
}

/// The text of these stands in the module too, not where it is named.
#[test]
fn messages_of_a_module() {
    let post = "channel post: 0..3 max 1\nchannel box per Bo: 0..3 max 1\nactor Ana:\n    process:\n        \
        send 1 on post\n        then ask\n        send 2 on post\nactor Bo count 1:\n    process:\n        \
        receive 3 from post\naction All:\n    broadcast 0 on box\n";
    let opts = Options {
        load: Some(Arc::new(move |_: &str| Ok(post.to_owned()))),
        ..Options::default()
    };
    let lines = [
        "Mail.All waits to `broadcast 0 on box` (post.qed, line 12), but Mail.box[Mail.Bo[1]] is full",
        "Mail.Ana at ask waits to `send 2 on post` (post.qed, line 7), but Mail.post is full",
        "Mail.Bo[1] at start waits to `receive 3 from post` (post.qed, line 10), but the next one in \
         Mail.post is `1`",
    ];
    assert_eq!(waiting_with("\nuse \"post.qed\" as Mail\n", &opts), lines);
}

/// Only what is true for every choice.
#[test]
fn choices_that_stop_in_the_same_place() {
    let model = |step: &str| {
        format!(
            "channel a per B: 0..3 max 1\nactor B count 2\nvar go: bool = true\n\
             var x: 0..200 = 0\nvar r: map 0..1 to 0..9 = {{0: 5, 1: 6}}\naction Fill:\n    \
             when go\n    go = false\n    send 0 on a[B[1]]\n{step}"
        )
    };
    let line = |step: &str| waiting(&model(step)).remove(1);
    // The queues differ.
    let step =
        "action Send(n: 1..2):\n    when not go\n    if n == 2:\n        send 1 on a[B[2]]\n    \
        send 2 on a[B[n]]\n";
    assert_eq!(line(step), "Send waits to `send 2 on a[B[n]]` (line 14)");
    let same = step.replace("a[B[n]]", "a[B[1]]");
    let text = "Send waits to `send 2 on a[B[1]]` (line 14), but a[B[1]] is full";
    assert_eq!(line(&same), text);
    // The parts of the condition differ.
    let step = "action Two(n: 1..2):\n    when n == 1 and x == 1\n";
    assert_eq!(line(step), "Two waits for `n == 1 and x == 1` (line 11)");
    // The part of a variable differs.
    let step = "action Two(n: 0..1):\n    when r[n] == x\n";
    let text = "Two waits for `r[n] == x` (line 11), but x = 0 since the start";
    assert_eq!(line(step), text);
    // The value differs, because the step has changed it.
    let step = "action Two(n: 0..1):\n    x = n\n    pick v from {k for k in {5} if k == x}\n    \
        x = v\n";
    assert!(
        line(step).ends_with("if k == x}` (line 12)"),
        "{}",
        line(step)
    );
    // Not all of so many choices are looked at.
    let many = |n: usize| line(&format!("action Go(n: 1..{n}):\n    when x == 1\n"));
    let text = "Go waits for `x == 1` (line 11)";
    assert_eq!(many(100), format!("{text}, but x = 0 since the start"));
    assert_eq!(many(101), text);
}

/// The notes are full before the item that decides.
#[test]
fn one_of_many_items_decides() {
    let src = |rule: &str| {
        format!(
            "var a: map 1..900 to 0..9 = map k in 1..900: 1 if k == 700 else 0\n\
             var b: 0..9 = 3\naction A:\n    when {rule}\n"
        )
    };
    let line = |rule: &str| waiting(&src(rule)).remove(0);
    let one = "but a[700] = 1 since the start";
    assert!(line("all k in 1..900: a[k] == 0").ends_with(one));
    assert!(line("not (some k in 1..900: a[k] == 1)").ends_with(one));
    // What was read before stays, and nothing more was read.
    let two = "but b = 3 since the start and a[700] = 1 since the start";
    assert!(line("b == 3 implies (all k in 1..900: a[k] == 0)").ends_with(two));
    // None decides, and too many to note.
    let some = line("some k in 1..150: a[k] == 9");
    assert!(
        some.ends_with("a[3] = 0 since the start and more"),
        "{some}"
    );
    // So many that not all notes are kept.
    let last = line("a[1] == 0 implies (all i, j in 1..400: 0 * b + i + j < 800)");
    let last = &last[last.find(", but").unwrap()..];
    assert_eq!(
        last,
        ", but a[1] = 0 since the start and b = 3 since the start"
    );
    let fits = line("some i in 1..100: (some j in 1..1000: b + i + j < 1)");
    assert!(fits.ends_with(", but b = 3 since the start"), "{fits}");
    let long = line("all k in 1..2: k == 1 or (sum j in 1..100001: b) == 0");
    assert!(
        long.ends_with(", but b = 3 since the start and more"),
        "{long}"
    );
    let none = line("some i, j in 1..400: b + i + j < 1");
    assert!(
        none.ends_with(", but b = 3 since the start and more"),
        "{none}"
    );
}

/// So many reads that not all are noted, and calls as deep as they can go.
#[test]
fn conditions_that_read_a_lot() {
    let src = "var a: map 1..900 to 0..9 = map k in 1..900: 0\nvar b: 0..9 = 3\naction A:\n    \
        when (sum k in 1..900: a[k] + a[k]) + b == 1\n";
    let line =
        "but a[1] = 0 since the start, a[2] = 0 since the start, a[3] = 0 since the start and more";
    assert!(waiting(src)[0].ends_with(line));
    let src = "def f(n: 0..200) = 0 if n == 0 else f(n - 1)\nvar x: 0..200 = 198\naction A:\n    \
        when f(x) == 1\n";
    assert!(waiting(src)[0].ends_with("but x = 198 since the start"));
}

#[test]
fn long_lists_are_cut() {
    let model = |n: usize| {
        let more = (0..n).map(|i| format!("action A{i}:\n    when x == {i} and x > 100\n"));
        let more: String = more.collect();
        format!("var x: 0..200 = 0\n{more}")
    };
    assert_eq!(waiting(&model(10)).len(), 10);
    // One more line takes the room of the note.
    let eleven = waiting(&model(11));
    assert_eq!(eleven.len(), 11);
    assert!(eleven[10].starts_with("A10 waits for `x == 10`"));
    let twelve = waiting(&model(12));
    assert_eq!(twelve.len(), 11);
    assert_eq!(twelve[..10], eleven[..10]);
    assert_eq!(twelve[10], "and 2 more");
}

#[test]
fn few_places_are_named() {
    let model = |n: usize| {
        let places = (1..=n).map(|i| format!("    if v == {i}:\n        when x == {i}\n"));
        let places: String = places.collect();
        format!("var x: 0..9 = 0\naction A(v: 1..{n}):\n{places}    x = 0\n")
    };
    let line = |n| waiting(&model(n)).join("\n");
    assert_eq!(
        line(1),
        "A waits for `x == 1` (line 4), but x = 0 since the start"
    );
    assert_eq!(
        line(2),
        "A waits for `x == 1` (line 4) or for `x == 2` (line 6)"
    );
    let three = "A waits for `x == 1` (line 4), for `x == 2` (line 6)";
    assert_eq!(line(3), format!("{three} or for `x == 3` (line 8)"));
    let four = format!("{three}, for `x == 3` (line 8) or something else");
    assert_eq!(line(4), four);
    // `v` differs between the choices, `x` does not.
    let one = "var x: 0..9 = 0\naction A(v: 1..3):\n    when x == v\n    x = 0\n";
    assert_eq!(
        waiting(one),
        ["A waits for `x == v` (line 3), but x = 0 since the start"]
    );
    // Without their lines, two conditions can be the same text.
    let twice = "var x: 0..9 = 0\naction A(v: 1..3):\n    if v == 1:\n        when x == 1\n    \
        if v == 2:\n        when x == 2\n    if v == 3:\n        when x == 1\n    x = 0\n";
    let made = Options {
        made: true,
        ..Options::default()
    };
    let line = waiting_with(twice, &made);
    assert_eq!(line, ["A waits for `x == 1` or for `x == 2`"]);
}

#[test]
fn few_values_are_shown() {
    let model = |n: usize| {
        let vars: String = (1..=n).map(|i| format!("var x{i}: 0..9 = 0\n")).collect();
        let sum: Vec<String> = (1..=n).map(|i| format!("x{i}")).collect();
        format!("{vars}action A:\n    when {} == 1\n", sum.join(" + "))
    };
    let start = |i: usize| format!("x{i} = 0 since the start");
    let three = format!("but {}, {} and {}", start(1), start(2), start(3));
    assert!(waiting(&model(3))[0].ends_with(&three));
    let four = format!("but {}, {}, {} and more", start(1), start(2), start(3));
    assert!(waiting(&model(4))[0].ends_with(&four));
}

/// At most 80 characters of a condition or a value.
#[test]
fn long_text_is_cut_or_left_out() {
    // `x == 1` with spaces does not count, `x + 0` does.
    let condition = |n: usize| {
        let long = format!("x{} == {}", " + 0".repeat(17), "1".repeat(n - 73));
        assert_eq!(long.len(), n);
        let src = format!("var x: 0..9 = 0\naction A:\n    when  {long} # so\n    x = 0\n");
        (long, waiting(&src).remove(0))
    };
    let (long, line) = condition(80);
    assert!(
        line.starts_with(&format!("A waits for `{long}` (")),
        "{line}"
    );
    let (long, line) = condition(81);
    let cut = &long[..80];
    assert!(
        line.starts_with(&format!("A waits for `{cut}…` (")),
        "{line}"
    );

    // Also over several lines, with comments between them.
    let src = "var x: 0..9 = 0\naction A:\n    when (x == 1 # one\n        or\n          x == 2)\n";
    let line = "A waits for `(x == 1 or x == 2)` (line 3), but x = 0 since the start";
    assert_eq!(waiting(src), [line]);
    let src = "var x: 0..9 = 0\naction A:\n    when (\n        # one\n        x == 1\n        \
        # or two\n        or x == 2\n    )\n";
    assert_eq!(waiting(src), [line]);

    // A value, a local and a message: `v = `, `w = ` and nothing before it.
    let value = |n: usize| {
        let long = "a".repeat(n - 4);
        let src = format!("type T = {long} | b\nvar v: T = {long}\naction A:\n    when v == b\n");
        (long, waiting(&src).remove(0))
    };
    let (long, line) = value(80);
    assert!(line.ends_with(&format!(", but v = {long} since the start")));
    assert!(value(81)
        .1
        .ends_with("`v == b` (line 4), but v has been the same since the start"));
    let local = |n: usize| {
        let long = "a".repeat(n - 4);
        let step = "    let w = v\n    when w == b\n";
        let src = format!("type T = {long} | b\nvar v: T = {long}\naction A:\n{step}");
        (long, waiting(&src).remove(0))
    };
    let (long, line) = local(80);
    assert!(line.ends_with(&format!(", but w = {long}")), "{line}");
    assert!(local(81).1.ends_with("`w == b` (line 5)"));
    let message = |n: usize| {
        let long = "a".repeat(n);
        let src = format!(
            "type T = {long} | b\nchannel c: T max 1\naction A:\n    send {long} on c\n\
             actor R:\n    process:\n        receive b from c\n"
        );
        (long, waiting(&src).remove(1))
    };
    let (long, line) = message(80);
    assert!(line.ends_with(&format!(", but the next one in c is `{long}`")));
    assert!(message(81)
        .1
        .ends_with(", but the next one in c does not fit"));
}

/// A definition that calls itself is read only so far.
#[test]
fn definitions_that_call_themselves() {
    let src = "def f(n: 0..90) = x + (0 if n == 0 else f(n - 1) + 0 * f(n - 1))\n\
        var x: 0..9 = 0\nvar y: 0..90 = 9\naction A:\n    when f(y) == 1\n";
    let text =
        "A waits for `f(y) == 1` (line 5), but y = 9 since the start and x = 0 since the start";
    assert_eq!(waiting(src), [text]);
}

/// The guard keeps the search from the part that takes for ever.
#[test]
fn what_the_step_does_not_look_at_is_not_worked_out() {
    let fib = "def fib(k: 0..99) = k if k < 2 else fib(k - 1) + fib(k - 2)\nvar n: 0..99 = 90\n";
    let line = "A waits for `n < 9` (line 4), but n = 90 since the start";
    let own = format!("{fib}action A:\n    when n < 9 and fib(n) > 9\n");
    assert_eq!(waiting(&own), [line]);
    let line = "A waits for `(n < 9 and fib(n) > 9) or fib(9) < n` (line 4), but";
    let inner = format!("{fib}action A:\n    when (n < 9 and fib(n) > 9) or fib(9) < n - 90\n");
    let line = line.replace("< n`", "< n - 90`");
    assert!(waiting(&inner)[0].starts_with(&line));
}

/// The value is too long to show, and set before the step stops.
#[test]
fn long_values_that_the_step_changed() {
    let long = "a".repeat(80);
    let src = format!(
        "type T = {long} | b\nvar s: set of T = {{}}\nvar go: bool = true\naction A:\n    \
         s = {{{long}}}\n    pick v from {{w for w in s if w == b}}\n    go = false\n"
    );
    let line = &waiting(&src)[0];
    assert!(
        line.ends_with(", but s changed by then, in the same step"),
        "{line}"
    );
}

#[test]
fn the_document_has_the_lines_only_for_a_deadlock() {
    let src = "var x: 0..1 = 0\naction Up:\n    when x == 0\n    x = 1\n\
        expect \"low\": always x == 0\n";
    let reports = qedo_checker::check(src).unwrap();
    let text = qedo_checker::json::document(src, &reports);
    let line = "\"failure\":\"no step is possible here, and this is not a finished state\",\
        \"waiting\":[\"Up waits for `x == 0` (line 3), but x = 1 since step 1 (Up)\"],";
    assert!(text.contains(line), "{text}");
    assert_eq!(text.matches("\"waiting\"").count(), 1);
}

/// Symmetry and `ignore` find a stuck state that stands for others. The run
/// that is shown must agree with the lines after it.
#[test]
fn lines_fit_the_run_that_is_shown() {
    let src = "model \"m\"\nvar first: Kid or none = none\nvar count: 0..9 = 0\nactor Kid count 3:\n    \
        process:\n        when first == none\n        first = me\n        count += 1\n        then\n        \
        when first != me\ncheck:\n    ignore count\n";
    let reports = qedo_checker::check(src).unwrap();
    let text = qedo_checker::render(&reports[0]);
    assert!(text.contains("symmetry"), "{text}");
    let lines = waiting(src);
    assert_eq!(lines.len(), 3, "{lines:?}");
    let who = lines.iter().find(|l| !l.contains("start waits"));
    let who = who.unwrap().split(' ').next().unwrap();
    assert!(text.contains(&format!("1. {who} ran")), "{text}");
    for line in &lines {
        let since = format!("but first = {who} since step 1 ({who})");
        assert!(line.contains(&since), "{line}\n{text}");
    }
}

/// Two handlers for the same message differ in what they want of it.
#[test]
fn a_handler_says_which_message_it_takes() {
    let src = r"type M = Data(n: 0..3) | Ping
channel net: M max 1
actor S:
    var got: bool = false
    on Data(n: 2) from net:
        got = true
    on Ping from net:
        got = true
actor A:
    process:
        send Data(n: 1) on net
        then again
        send Ping on net
";
    let next = "but the next one in net is `Data(n: 1)`";
    let lines = waiting(src);
    assert_eq!(
        lines[..2],
        [
            format!("S.on Data waits for `Data(n: 2)` (line 5), {next}"),
            format!("S.on Ping waits for `Ping` (line 7), {next}"),
        ]
    );
}

/// What a copy keeps after it is back in its pool did not change then.
#[test]
fn a_copy_back_in_its_pool() {
    let src = r"var x: 0..2 = 0
actor H pool 1:
    var g: 0..3 = 1
    process:
        stop
action Go:
    when x == 0
    x = 1
    spawn H
action See:
    when x == 1 and H[1].g == 2
actor A:
    process:
        when x == 2
";
    let lines = waiting(src);
    assert_eq!(
        lines[..2],
        [
            "Go waits for `x == 0` (line 7), but x = 1 since step 1 (Go)",
            "See waits for `H[1].g == 2` (line 11), but H[1].g = 1 since the start",
        ]
    );
}
