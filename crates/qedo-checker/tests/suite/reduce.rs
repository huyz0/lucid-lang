//! `skip orders on`: skipping orders of steps that cannot matter must keep
//! every verdict, and should save states.

use qedo_checker::explore::Options;
use qedo_checker::{check_with, render, Report, Verdict};

fn check(src: &str, skip: bool, symmetry: bool, workers: usize) -> Vec<Report> {
    let opts = Options {
        workers,
        symmetry: Some(symmetry),
        skip_orders: Some(skip),
        ..Options::default()
    };
    check_with(src, &opts).unwrap_or_else(|d| {
        let text: Vec<String> = d.iter().map(|d| d.render(src)).collect();
        panic!("model does not compile:\n{}\n{src}", text.join("\n"))
    })
}

/// What a report says, apart from the traces and the number of states.
fn said(r: &Report) -> impl PartialEq + std::fmt::Debug {
    let verdicts: Vec<_> = r
        .results
        .iter()
        .map(|p| {
            let v = match &p.verdict {
                Verdict::Holds => "holds",
                Verdict::Fails(_) => "fails",
                Verdict::Witnessed(_) => "witnessed",
                Verdict::Unknown(_) => "unknown",
            };
            (p.name.clone(), v)
        })
        .collect();
    let fired: Vec<bool> = r.fired.iter().map(|f| f.1 > 0).collect();
    let steps = r.coverage.iter();
    let steps: Vec<_> = steps.map(|c| (c.place.name.clone(), c.happened)).collect();
    let l = &r.limits;
    (
        verdicts,
        (fired, steps),
        (l.constraint, l.int_bound, l.max_states),
        (r.model.notes.clone(), r.error.clone()),
    )
}

/// Checks `src` with and without skipping orders, and returns how many
/// states each looked at (without symmetry).
#[track_caller]
fn same(src: &str) -> (usize, usize) {
    let mut states = (0, 0);
    for symmetry in [true, false] {
        let all = &check(src, false, symmetry, 1)[0];
        let some = &check(src, true, symmetry, 1)[0];
        assert_eq!(said(all), said(some), "symmetry {symmetry}:\n{src}");
        assert!(some.skipped_orders && !all.skipped_orders);
        assert!(some.states <= all.states);
        // The same search, whatever the number of threads.
        let again = &check(src, true, symmetry, 3)[0];
        assert_eq!(render(some), render(again), "{src}");
        states = (all.states, some.states);
    }
    states
}

/// [`same`], with the numbers of states to expect.
#[track_caller]
fn states(src: &str, all: usize, some: usize) {
    assert_eq!(same(src), (all, some), "{src}");
}

const WORKERS: &str = "var lock: 1..3 or none = none
actor W count 3:
    var a: 0..3 = 0
    process:
        a = 1
        then
        a = a + 1
        then try
        when lock == none
        lock = me.id
        then hold
        lock = none
";

#[test]
fn steps_on_own_variables_come_first() {
    states(WORKERS, 112, 26);
    // The example in the changelog.
    let five = "var lock: 1..5 or none = none
var total: 0..5 = 0
actor W count 5:
    var a: 0..3 = 0
    var b: 0..3 = 0
    process:
        a = 1
        then
        b = a + 1
        then
        a = b
        then
        b = 3
        then ask
        when lock == none
        lock = me.id
        then hold
        total += 1
        lock = none
expect \"one\": for each p, q in W where p != q:
    never (p is at hold and q is at hold)
";
    states(five, 14_256, 132);
}

/// Two copies that each take the steps in `body`, with `more` around them.
fn two(vars: &str, body: &str, more: &str) -> String {
    let body = body.replace('\n', "\n        ");
    format!("{vars}\nactor A count 2:\n    var x: 0..3 = 0\n    var y: 0..3 = 0\n    process:\n        {body}\n{more}")
}

#[test]
fn rules_see_what_they_look_at() {
    let body = "x = 1\nthen\nx = 2\nthen a\nx = 3";
    // Nothing looks at `x`: one order of the two copies.
    states(&two("", body, ""), 16, 7);
    // The rule must see both copies halfway.
    let both = "expect \"r\": possible (A[1].x == 2 and A[2].x == 1)\n";
    states(&two("", body, both), 16, 16);
    // Only the step into or out of the place matters.
    let at = "expect \"r\": never (A[1] is at a and A[2] is at a)\n";
    states(&two("", body, at), 16, 11);
    let done = "expect \"r\": possible (A[1] is done and not (A[2] is done))\n";
    states(&two("", body, done), 16, 8);
    // A conserved value and `explore only where` look at states too.
    let kept = "expect \"r\": conserved (A[1].y)\n";
    states(&two("", body, kept), 16, 7);
    let only = "check:\n    explore only where A[1].x < 3 or A[2].x < 2\n";
    states(&two("", body, only), 16, 16);
}

#[test]
fn shared_variables_keep_their_orders() {
    // Every step touches `g`.
    states(
        &two("var g: 0..3 = 0", "g = me.id\nthen\nx = g", ""),
        17,
        15,
    );
    // Reading is no conflict.
    states(&two("var g: 0..3 = 1", "x = g\nthen\ny = g", ""), 9, 5);
    // Different elements and fields are different variables.
    let m = "var m: map 1..2 to 0..3 = map i in 1..2: 0";
    states(&two(m, "m[me.id] = 1\nthen\nm[me.id] = 2", ""), 9, 5);
    states(&two(m, "m[3 - me.id] = 1\nthen\nx = m[me.id]", ""), 13, 12);
    states(&two(m, "m[x + 1] = 1\nthen\nm[me.id] = 2", ""), 11, 11);
    let of_copies = "var m: map A to 0..3 = map a in A: 0";
    states(
        &two(of_copies, "m[me] = 1\nthen\nx = m[A[me.id]]", ""),
        9,
        5,
    );
    let keyed = "type K = left | right
var m: map K to 0..3 = map k in K: 0
actor A in K:
    process:
        m[me] = 1
        then
        m[me.id] = 2
";
    states(keyed, 9, 5);
    let r = "type R = { p: 0..3, q: 0..3 }\nvar r: R = R { p: 0, q: 0 }";
    let split = "action P:\n    when r.p < 3\n    r.p += 1\naction Q:\n    when r.q < 3\n    r.q += 1\ncheck:\n    deadlock off\n";
    states(&format!("{r}\n{split}"), 16, 7);
    let all = "expect \"r\": possible (r == R { p: 1, q: 2 })\n";
    states(&format!("{r}\n{split}{all}"), 16, 16);
}

#[test]
fn other_copies_through_definitions_and_references() {
    let d = "def peer(a: A) = A[3 - a.id]\ndef sum() = A[1].x + A[2].x";
    states(&two(d, "x = 1\nthen\ny = peer(me).x", ""), 13, 12);
    states(&two(d, "x = 1\nthen\npeer(me).y = 1", ""), 9, 5);
    states(&two(d, "x = 1\nthen\ny = sum()", ""), 13, 12);
    states(
        &two(
            d,
            "x = 1\nthen a\nwhen peer(me) is at a or peer(me) is done\ny = 1",
            "",
        ),
        7,
        7,
    );
    states(
        &two(
            d,
            "x = 1\nthen a\nwhen all p in A: p is done or p is at a\ny = 1",
            "",
        ),
        7,
        7,
    );
    states(
        &two("", "x = 1\nthen\npick p from A\np.y = me.id", ""),
        18,
        13,
    );
}

#[test]
fn messages_down_a_line() {
    let line = |one: &str| {
        format!(
            "type Msg = M(n: 1..3)
channel one: Msg max {one}
channel two: Msg max 2
actor First:
    process:
        for i in 1..3:
            send M(n: i) on one
            then
actor Second:
    on M(n: n) from one:
        send M(n: n) on two
actor Third:
    var last: 0..3 = 0
    on M(n: n) from two:
        assert n == last + 1
        last = n
check:
    deadlock off
"
        )
    };
    states(&line("2"), 26, 11);
    states(
        &line("3 (reorder)").replace("assert n == last + 1", "last = 0"),
        95,
        81,
    );
    states(
        &line("1 (drop when full)").replace("assert n == last + 1", "last = 0"),
        48,
        32,
    );
    states(
        &line("2 (lossy)").replace("assert n == last + 1", "last = 0"),
        75,
        60,
    );
    states(
        &line("2 (duplicate)").replace("assert n == last + 1", "last = 0"),
        149,
        121,
    );
}

#[test]
fn a_step_that_could_take_from_two_queues() {
    // Taking from the second queue must stay possible, though only the
    // first has a message at the start.
    let src = "type Msg = M | N
channel box per Q: Msg max 2
actor Q count 2:
    var seen: bool = false
actor Send:
    process:
        send M on box[Q[1]]
        then
        send N on box[Q[2]]
actor Take:
    var got: 0..2 = 0
    process:
        pick q from Q
        receive m from box[q]
        got = q.id
expect \"first\": possible (Take.got == 1)
expect \"second\": possible (Take.got == 2)
";
    states(src, 6, 5);
}

#[test]
fn queues_that_fill_up() {
    // Two messages at once need room for both.
    let src = "type Msg = M(n: 0..3)
channel c: Msg max 2
var got: 0..3 = 0
actor Send:
    var x: 0..3 = 0
    process:
        send M(n: 1) on c
        then
        x = 1
        send M(n: 2) on c
        send M(n: 3) on c
        then
        x = 2
actor Take:
    process:
        loop:
            receive M(n: n) from c
            got = n
            then
check:
    deadlock off
";
    states(src, 9, 7);
    let all = "type Msg = M | N
channel box per A: Msg max 1
actor A count 2:
    process:
        broadcast M on box
        then
        receive m from box[me]
        then
        receive m from box[me]
";
    states(all, 5, 5);
}

#[test]
fn crashes_timers_and_pools() {
    let faulty = |options: &str| {
        format!("actor A count 2 ({options}):\n    var x: 0..3 = 0\n    process:\n        x = 1\n        then\n        x = 2\n        then\n        x = 3\ncheck:\n    deadlock off\n")
    };
    states(&faulty("may crash"), 64, 36);
    states(&faulty("may crash, restart resetting x"), 64, 62);
    let timer = "actor A count 2:
    timer t: 0..2
    var x: 0..3 = 0
    process:
        start t for 2
        then
        x = 1
        then
        when t expired
        x = 2
check:
    deadlock off
";
    states(timer, 64, 31);
    let pool = "actor Boss:
    process:
        spawn W(n: 1)
        then
        spawn W(n: 2)
        then
        spawn W(n: 3)
actor W pool 2:
    var n: 0..3 = 0
    process:
        n = n
        then
        n = 3 - n
";
    states(pool, 38, 30);
    let ignored = "type Msg = M | N
channel c: Msg max 2
actor S:
    process:
        send M on c
        then
        send N on c
        then
        send M on c
actor R:
    var x: 0..3 = 0
    ignore N
    on M from c:
        x = (x + 1) mod 4
check:
    deadlock off
";
    states(ignored, 9, 7);
}

#[test]
fn steps_left_out_are_not_forgotten() {
    // `Spin` alone would be enough in every state, forever.
    let src = "var x: 0..3 = 0
var y: 0..3 = 0
action Spin:
    x = (x + 1) mod 4
action Break:
    when y < 2
    y += 1
action Fail:
    when y == 2
    y = 3
    assert false
expect \"r\": never (y == 2)
";
    states(src, 12, 12);
    // Nor when the step leads back to the same state.
    let src = "var x: 0..3 = 0
var y: 0..3 = 0
action Stay:
    x = 0
action Go:
    when y < 2
    y += 1
expect \"r\": never (y == 2)
";
    states(src, 3, 3);
}

#[test]
fn passes_of_a_loop() {
    let watch = "actor B:
    process:
        when g == 1
        h = 1
expect \"r\": possible (h == 1)
";
    // `up` never changes, so the step that starts at `on_` goes on with the
    // next pass, which writes `g`.
    let on = "type Op = up | down
var op: Op = up
var g: 0..3 = 0
var h: 0..1 = 0
actor A:
    var x: 0..3 = 0
    process:
        loop:
            g = (g + 1) mod 3
            then on_
            match op:
                case down:
                    then again_
";
    states(&format!("{on}{watch}"), 7, 7);
    // The pass ends in a step of its own.
    let ends = "actor A count 2:
    var x: 0..3 = 0
    process:
        loop:
            if x < 2:
                x += 1
                then a
            x = (x + 1) mod 3
";
    states(ends, 9, 9);
}

#[test]
fn changes_through_a_name_that_holds_a_copy() {
    let watch = "actor B:
    process:
        when P[1].x == 0
        h = 1
expect \"r\": possible (h == 1)
";
    // Nothing says what `z` and `q` are, so the change may be to any copy.
    let next = "var l: list of P max 1 = [P[2]]
var h: 0..1 = 0
actor P count 2:
    var x: 0..1 = 0
    var next: P = P[1]
actor A:
    process:
        let z = first(l)
        z.next.x = 1
";
    states(&format!("{next}{watch}"), 4, 4);
    let field = "type R = { p: P, n: 0..1 }
var l: list of R max 1 = [R { p: P[1], n: 0 }]
var h: 0..1 = 0
actor P count 2:
    var x: 0..1 = 0
actor A:
    process:
        let q = first(l)
        q.p.x = 1
";
    states(&format!("{field}{watch}"), 4, 4);
}

#[test]
fn long_processes() {
    // More places than fit in one word of a set.
    let wait = "        then\n        x = 1\n".repeat(70);
    let long =
        format!("actor Long:\n    var x: 0..3 = 0\n    process:\n        when g == 3\n{wait}");
    let src = format!(
        "var g: 0..3 = 0\n{long}{}",
        two("", "g = me.id\nthen\nx = 1\nthen\nx = g", "")
    );
    states(&src, 31, 21);
}

#[test]
fn deadlocks_and_errors_are_found() {
    let forks = "var fork: map 1..3 to 1..3 or none = map i in 1..3: none
actor P count 3:
    var n: 0..3 = 0
    process:
        n = 1
        then
        when fork[me.id] == none
        fork[me.id] = me.id
        then
        n = 2
        then
        when fork[me.id mod 3 + 1] == none
        fork[me.id mod 3 + 1] = me.id
        then
        fork[me.id] = none
        fork[me.id mod 3 + 1] = none
";
    states(forks, 170, 70);
    states(&two("var g: 0..1 = 0", "x = 1\nthen\ng += 1", ""), 8, 5);
    // An `int` that leaves its range cuts the search the same way.
    states(&two("var g: int = 7", "x = 1\nthen\ng += 1", ""), 8, 5);
}

#[test]
fn it_says_when_every_order_is_followed() {
    let note = |rest: &str, why: &str| {
        let src = format!("{WORKERS}{rest}");
        let r = &check(&src, true, true, 1)[0];
        assert!(!r.skipped_orders, "{src}");
        let want = format!("no orders of steps were skipped, because {why}.");
        assert!(r.model.notes.contains(&want), "{:?}", r.model.notes);
        assert_eq!(r.states, check(&src, false, true, 1)[0].states);
    };
    let follows = "a rule follows the steps between states";
    note("expect \"r\": eventually lock != none\n", follows);
    note("expect \"r\": always possible lock == none\n", follows);
    note("var s: 0..1 = any\nexpect \"r\": conserved s\n", follows);
    note(
        "expect \"r\": always (lock == none or was lock == none or lock == was lock)\n",
        "a rule compares a state with the one before",
    );
    note(
        "def free = enabled W[1].try\nexpect \"r\": always (free implies lock == none)\n",
        "`enabled` may depend on every variable",
    );
    note(
        "monitor \"m\":\n    var n: 0..1 = 0\n    on W[w].hold:\n        n = 1\n",
        "a monitor watches every step",
    );
    note(
        "check:\n    max depth 5\n",
        "`max depth` counts the steps of every order",
    );
    note(
        "var log: 0..3 = 0\ncheck:\n    ignore log\n",
        "`ignore` leaves variables out of the states",
    );
    note(
        "check:\n    engine simulate\n",
        "a simulation follows one order at a time",
    );
}

#[test]
fn the_setting_and_the_report() {
    let on = &check_with(
        &format!("{WORKERS}check:\n    skip orders on\n"),
        &Options::default(),
    )
    .unwrap()[0];
    assert!(on.skipped_orders && on.graph.is_none());
    let text = render(on);
    assert!(
        text.ends_with(
            "All 2 properties hold in all reachable states.
Looked at 26 states and 30 steps, and skipped orders of steps that cannot matter.
"
        ),
        "{text}"
    );
    let off = &check_with(
        &format!("{WORKERS}check:\n    skip orders on\n    skip orders off\n"),
        &Options::default(),
    )
    .unwrap()[0];
    assert!(!off.skipped_orders);
    // Studio shows the whole graph, so it needs every order.
    let src = format!("{WORKERS}check:\n    skip orders on\n");
    let parsed = qedo_core::parse(&src);
    let model = qedo_checker::compile::compile(&src, &parsed.model)
        .unwrap()
        .remove(0);
    let (shown, _) = qedo_checker::report::run_interactive(model, &mut 0);
    assert!(!shown.skipped_orders);
    let why = "because every step is kept to show the whole graph.";
    assert!(render(&shown).contains(why), "{}", render(&shown));
    let json = |r: &Report| qedo_checker::json::document(&src, std::slice::from_ref(r));
    assert!(json(on).contains(r#""skipped_orders":true"#));
    assert!(!json(off).contains("skipped_orders"));
    let src = format!("{WORKERS}expect \"r\": never (lock == 2)\n");
    let fails = render(&check(&src, true, false, 1)[0]);
    assert!(!fails.contains("hold in all"), "{fails}");
    assert!(fails.contains("Looked at "), "{fails}");
}

/// Random models made of the kinds of steps that choosing has to understand.
struct Gen(qedo_checker::explore::Rng);

impl Gen {
    fn below(&mut self, n: usize) -> usize {
        self.0.below(n)
    }

    fn one<'a>(&mut self, from: &[&'a str]) -> &'a str {
        from[self.below(from.len())]
    }

    /// A number (0 to 2) that an actor's step can read.
    fn number(&mut self) -> String {
        let n = self.one(&[
            "0",
            "1",
            "2",
            "g",
            "h",
            "x",
            "x",
            "x",
            "y",
            "m[me.id]",
            "m[1]",
            "m[g]",
            "r.p",
            "r.q",
            "other(me).x",
            "m[peer(me)]",
            "A[1].x",
            "twice(x)",
            "low()",
        ]);
        n.to_string()
    }

    fn condition(&mut self) -> String {
        let (a, b) = (self.number(), self.number());
        let op = self.one(&["==", "!=", "<", "<=", ">"]);
        format!("{a} {op} {b}")
    }

    fn change(&mut self) -> String {
        let to = self.one(&[
            "g",
            "h",
            "x",
            "x",
            "x",
            "y",
            "y",
            "m[me.id]",
            "m[2]",
            "m[peer(me)]",
            "r.p",
            "r.q",
            "m[h]",
            "other(me).y",
        ]);
        match self.below(5) {
            0 => format!("{to} = {}", self.number()),
            1 => format!("{to} = ({} + 1) mod 3", self.number()),
            2 => format!("{to} = 2 - {}", self.number()),
            3 => format!("{to} = {}", self.below(3)),
            _ => format!("{to} += 1"),
        }
    }

    /// Statements of one step, indented by `pad`.
    fn body(&mut self, pad: &str, depth: usize, process: bool) -> String {
        let mut out = String::new();
        for i in 0..1 + self.below(2) {
            let line = match self.below(if process { 13 } else { 11 }) {
                0 if depth > 0 => {
                    let (c, body) = (
                        self.condition(),
                        self.body(&format!("{pad}    "), 0, process),
                    );
                    let other = self.body(&format!("{pad}    "), 0, process);
                    format!("if {c}:\n{body}{pad}else:\n{other}")
                }
                1 if i == 0 && depth > 0 => format!("when {}\n", self.condition()),
                2 => format!("send M(v: {}) on net\n", self.number()),
                3 => format!(
                    "send M(v: {}) on box[{}]\n",
                    self.number(),
                    self.one(&["me", "peer(me)", "A[1]"])
                ),
                4 if depth > 0 => {
                    let v = self.one(&["x", "g", "y"]);
                    format!("pick c{depth} from 0..1\n{pad}{v} = c{depth}\n")
                }
                5 if depth > 0 => format!("assert {} or x < 2\n", self.condition()),
                11 => format!(
                    "receive M(v: got) from {}\n{pad}x = got\n",
                    self.one(&["net", "box[me]"])
                ),
                12 if depth > 0 => {
                    let label = self.one(&["", " a", " b", " c"]);
                    format!("{}\n{pad}then{label}\n", self.change())
                }
                _ => format!("{}\n", self.change()),
            };
            out += pad;
            out += &line;
        }
        out
    }

    /// A condition on a state, for a rule.
    fn rule(&mut self) -> String {
        let n = |g: &mut Gen| {
            g.one(&[
                "g", "h", "A[1].x", "A[2].y", "m[1]", "m[2]", "r.p", "low()", "1", "2",
            ])
            .to_string()
        };
        let (a, b) = (n(self), n(self));
        let compared = format!("{a} {} {b}", self.one(&["==", "<", ">"]));
        let place = self.one(&[
            "A[1] is at a",
            "A[2] is at b",
            "A[1] is done",
            "some p in A: p is at c",
        ]);
        match self.below(4) {
            0 => place.to_string(),
            1 => format!("({place}) and {compared}"),
            _ => compared,
        }
    }

    fn model(&mut self) -> String {
        let order = self.one(&[
            "",
            " (reorder)",
            " (lossy)",
            " (duplicate)",
            " (reorder, lossy)",
        ]);
        let order2 = self.one(&["", "", " (reorder)", " (drop when full)"]);
        let faults = self.one(&[
            "",
            "",
            "",
            " (may crash)",
            " (may crash, restart resetting x)",
        ]);
        let mut out = format!(
            "type Msg = M(v: 0..2)
type R = {{ p: 0..2, q: 0..2 }}
channel net: Msg max 2{order}
channel box per A: Msg max {}{order2}
var g: 0..2 = 0
var h: 0..2 = 1
var m: map 1..2 to 0..2 = map i in 1..2: 0
var r: R = R {{ p: 0, q: 1 }}
def peer(a: A) = A[3 - a.id]
def other(a: A) = peer(a)
def twice(n: 0..2) = (n + n) mod 3
def low() = min(g, 1)
actor A count 2{faults}:
    var x: 0..2 = {}
    var y: 0..2 = 0
",
            1 + self.below(2),
            self.one(&["0", "any", "1"]),
        );
        let process = self.below(4) > 0;
        if process {
            out += "    process:\n";
            for label in ["a", "b", "c"] {
                out += &self.body("        ", 1, true);
                out += &format!("        then {label}\n");
            }
            out += &self.body("        ", 1, true);
        }
        let end = out.len();
        for name in ["Do", "Go"].iter().take(self.below(3)) {
            out += &format!("    action {name}:\n        when {}\n", self.condition());
            out += &self.body("        ", 1, false);
        }
        if self.below(2) == 0 {
            out += &format!(
                "    on M(v: v) from {}:\n        y = v\n",
                self.one(&["net", "box[me]"])
            );
            out += &self.body("        ", 1, false);
        }
        if self.below(3) == 0 {
            out += &format!(
                "action Top:\n    when g < 2\n    {} += 1\n",
                self.one(&["g", "h", "A[1].x"])
            );
        }
        if self.below(5) == 0 {
            out += &format!(
                "check:\n    explore only where {}\n",
                self.rule().replace("is done", "is at a")
            );
        }
        if !process {
            // Rules about places need a process.
            out += "actor Q:\n    process:\n        g = 0\n";
        }
        for i in 0..1 + self.below(3) {
            let (how, rule) = (self.one(&["never", "never", "possible"]), self.rule());
            if process || !rule.contains(" is ") {
                out += &format!("expect \"{i}\": {how} ({rule})\n");
            }
        }
        if process && self.below(3) == 0 {
            let start = out.find("process:\n").expect("a process") + "process:\n".len();
            let body = out[start..end].replace("        ", "            ");
            // Where the condition is false, the next pass may go on in the
            // same step.
            let maybe = format!(
                "            then b\n            if {}:\n                then c\n",
                self.condition()
            );
            let maybe = self.one(&["", &maybe]).to_string();
            out.replace_range(start..end, &format!("        loop:\n{body}{maybe}"));
        }
        out
    }
}

/// Every verdict, note and error is the same in random models, and which
/// steps never happen. `QEDO_RANDOM_MODELS=5000` tries more of them.
#[test]
fn random_models_keep_their_verdicts() {
    let n = std::env::var("QEDO_RANDOM_MODELS").map_or(150, |n| n.parse().unwrap());
    let first = std::env::var("QEDO_RANDOM_FIRST").map_or(0, |n| n.parse().unwrap());
    let (mut checked, mut saved) = (0u64, 0u64);
    for seed in first..first + n {
        let src = Gen(qedo_checker::explore::Rng::new(seed)).model();
        let opts = Options {
            workers: 1,
            max_states: Some(20_000),
            ..Options::default()
        };
        match check_with(&src, &opts) {
            Ok(r) if r[0].cut_short() => continue,
            Ok(_) => {}
            // A few of them make no sense.
            Err(d) => {
                eprintln!("{}", d[0].render(&src));
                continue;
            }
        }
        let (all, some) = same(&src);
        checked += 1;
        saved += u64::from(some < all);
    }
    eprintln!("{checked} of {n} checked, fewer states in {saved}");
    assert!(checked > n / 2 && saved > n / 10);
}

#[test]
fn rules_see_the_channels_they_look_into() {
    let src = |rules: &str| {
        format!(
            "type M = Ping | Pong
channel a: M max 1
channel b per X: M max 1
def busy(q: X) = len(b[q]) == 1
actor X count 2:
    process:
        send Pong on b[me]
        then mid
        receive Pong from b[me]
actor Y:
    process:
        send Ping on a
        then mid
        receive Ping from a
{rules}"
        )
    };
    for (rules, holds) in [
        (
            "expect \"never\": never (len(a) == 1 and len(b[X[1]]) == 1)\n",
            false,
        ),
        (
            "expect \"never\": never (a != [] and (some q in X: busy(q)))\n",
            false,
        ),
        (
            "expect \"both\": possible (a != [] and (all q in X: busy(q)))\n",
            true,
        ),
        (
            "expect \"never\": never (Ping in a and Y is at start)\n",
            true,
        ),
        ("done when a != []\n", true),
    ] {
        let src = src(rules);
        same(&src);
        let failed = check(&src, true, false, 1)[0]
            .results
            .iter()
            .any(|p| matches!(p.verdict, Verdict::Fails(_)));
        assert_eq!(failed, !holds, "{src}");
    }
}

#[test]
fn parts_of_a_value_from_a_constant_set_depend_on_each_other() {
    // Only `(1, 1)` is not in the set, and only one order of steps reaches it.
    let steps = |place: &str| {
        format!(
            "actor P:\n    process:\n        {place}[0] = 1\n        then b\n        {place}[0] = 2\n\
             actor Q:\n    var a: 0..1 = 0\n    process:\n        a = 1\n        then c\n        \
             {place}[1] = 1\ncheck:\n    deadlock off\n"
        )
    };
    let set = "const M = {(0, 0), (1, 0), (2, 0), (0, 1), (2, 1)}\n";
    for ty in ["M", "M or none"] {
        same(&format!("{set}var m: {ty} = (0, 0)\n{}", steps("m")));
        same(&format!(
            "{set}actor H:\n    var m: {ty} = (0, 0)\n{}",
            steps("H.m")
        ));
    }
    // Places whose parts have types of their own stay apart.
    let (all, some) = same(&format!("var m: (0..2, 0..1) = (0, 0)\n{}", steps("m")));
    assert!(some < all, "{some} of {all} states");
    let own = "actor P count 2:\n    var m: M = (0, 0)\n    process:\n        m[0] = 1\n        \
               then b\n        m[1] = 1\ncheck:\n    deadlock off\n";
    same(&format!("{set}{own}"));
}
