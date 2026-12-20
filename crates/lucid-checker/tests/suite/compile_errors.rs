//! Model errors: each snippet must be rejected with the given first message.

fn first_error(src: &str) -> String {
    match lucid_checker::check(src) {
        Ok(_) => "(the model compiled)".into(),
        Err(d) => d[0].message.clone(),
    }
}

/// Collects every mismatch of a test before failing, so one run shows all.
#[derive(Default)]
struct Expect(Vec<String>);

impl Expect {
    fn accepts(&mut self, snippet: &str) {
        let src = format!("{PRE}{snippet}\n");
        if let Err(d) = lucid_checker::check(&src) {
            self.0.push(format!(
                "snippet:\n{snippet}\n  want: no error\n  got:  {}",
                d[0].message
            ));
        }
    }

    fn rejects_with_help(&mut self, snippet: &str, want: &str) {
        let src = format!("{PRE}{snippet}\n");
        let got = match lucid_checker::check(&src) {
            Ok(_) => "(the model compiled)".into(),
            Err(d) => d[0].help.clone().unwrap_or_default(),
        };
        if got != want {
            self.0.push(format!(
                "snippet:\n{snippet}\n  want help: {want}\n  got:  {got}"
            ));
        }
    }

    fn rejects(&mut self, snippet: &str, want: &str) {
        let src = format!("{PRE}{snippet}\n");
        let got = first_error(&src);
        if got != want {
            self.0.push(format!(
                "snippet:\n{snippet}\n  want: {want}\n  got:  {got}"
            ));
        }
    }
}

impl Drop for Expect {
    fn drop(&mut self) {
        if !self.0.is_empty() && !std::thread::panicking() {
            panic!("{} mismatch(es):\n{}", self.0.len(), self.0.join("\n"));
        }
    }
}

/// A shared preamble, so snippets can use these names.
const PRE: &str = "\
type Colour = red | green
type Msg = Data(n: 0..1, ok: bool) | Ping
type Point = { x: 0..1 }
channel net: Msg max 1
channel inbox per Node: Msg max 1
var x: 0..3 = 0
var p: Point = Point { x: 0 }
def double(n: 0..3) = n * 2
actor Node count 2:
    var v: 0..1 = 0
    process:
        v = 1
        then middle
        v = 0
";

#[test]
fn names_and_kinds() {
    let mut t = Expect::default();
    t.rejects(
        "action A:\n    x = \"text\"",
        "text in quotes is only used for names of models and properties",
    );
    t.rejects(
        "action A:\n    x = len(net)",
        "`net` is a channel; use it with `send … on` or `from`",
    );
    t.rejects(
        "action A:\n    x = Colour { x: 1 }",
        "`Colour` is not a record type",
    );
    t.rejects(
        "var y: 0..3 = was 1",
        "`was` needs a step, so it cannot be used here",
    );
    t.rejects("action A:\n    when always x == 0", "temporal operators (always, eventually, never, possible, next) are only allowed in `expect`, outside other expressions");
    t.rejects(
        "action A:\n    when x == 0 leads to x == 1",
        "`until` and `leads to` are only allowed in `expect`",
    );
    t.rejects(
        "action A:\n    x = me.id",
        "`me` is only meaningful inside an actor",
    );
    t.rejects(
        "action A:\n    x = len(A)",
        "`A` is an action; use it in an event pattern such as `last step is A`",
    );
    t.rejects(
        "action A:\n    x = _",
        "`_` only matches anything in a `case` pattern",
    );
    t.rejects(
        "action A:\n    x = double",
        "`double` takes 1 argument(s); call it like `double(…)`",
    );
    t.rejects(
        "action A:\n    x = double(n: 1)",
        "arguments of a definition are not named",
    );
    t.rejects(
        "action A:\n    x = min()",
        "`min` takes 1 or 2 argument(s), not 0",
    );
    t.rejects(
        "action A:\n    x = double(1, 2)",
        "`double` takes 1 argument(s), not 2",
    );
    t.rejects(
        "action A:\n    x = Data(n: 1, ok: true, z: 1)",
        "`Data` has no field `z`",
    );
    t.rejects(
        "action A:\n    x = Data(1, true, 3)",
        "`Data` has only 2 field(s)",
    );
    t.rejects(
        "action A:\n    x = Data(n: 1)",
        "missing field `ok` of `Data`",
    );
    t.rejects(
        "const K = 3\nvar y: K = 1",
        "`K` is a constant, not a set of values, so it cannot be a type",
    );
    t.rejects(
        "type Big = set of 0..30\naction A:\n    x = len(Big)",
        "the type `Big` has more than 1048576 values, so it cannot be used as a set",
    );
}

#[test]
fn messages_and_channels() {
    let mut t = Expect::default();
    t.rejects(
        "actor B:\n    on Colour(n: k) from net:\n        x = 1",
        "`Colour` is not a message or variant with fields",
    );
    t.rejects(
        "actor B:\n    on Data(n: k, z: 1) from net:\n        x = 1",
        "`Data` has no field `z`",
    );
    t.rejects(
        "actor B:\n    on Data(k, a, b) from net:\n        x = 1",
        "`Data` has only 2 field(s)",
    );
    t.rejects(
        "action A:\n    send Ping on 3",
        "expected a channel, like `net` or `inbox[s]`",
    );
    t.rejects(
        "action A:\n    send Ping on net[1]",
        "`net` is one channel, not one per actor copy",
    );
    t.rejects("action A:\n    send Ping on x", "`x` is not a channel");
}

#[test]
fn events_and_properties() {
    let mut t = Expect::default();
    t.rejects(
        "expect \"e\": never (Node[1].nowhere then x)",
        "`nowhere` is not an action or a process step",
    );
    t.rejects("expect \"e\": never (3 then 4)", "expected an event: an action like `Go`, a step like `A[1].Send`, a message like `A sends M`, or `[condition]`");
    t.rejects("expect \"e\": never ([x == 1, x == 0] then Node[1].Middle)", "expected an event: an action like `Go`, a step like `A[1].Send`, a message like `A sends M`, or `[condition]`");
    t.rejects(
        "expect \"e\": always (last step is Node[1].midle)",
        "`midle` is not an action or a process step",
    );
    t.rejects(
        "expect \"e\": always (Node[1] is at midle)",
        "no process has a step named `midle`",
    );
    t.rejects(
        "action A:\n    when last step is Node[1].middle",
        "`last step is` is only allowed in properties",
    );
    t.rejects("action A:\n    when Node[1].middle then Node[2].middle", "event patterns (`sends`, `receives`, `then`) are only allowed in `never (…)`, `scenario`, `last step is` and monitors");
    t.rejects(
        "expect \"e\": always (conserved x)",
        "`conserved` must be the whole property: `expect \"…\": conserved e`",
    );
    t.rejects(
        "expect \"e\": always (for each n in Node: n.v == 0)",
        "`for each` is only allowed at the start of a property",
    );
    t.rejects(
        "expect \"e\": for each n in x: n == 0",
        "`x` is a variable, so it cannot be used here",
    );
}

#[test]
fn assignments() {
    let mut t = Expect::default();
    t.rejects(
        "action A:\n    double(1) = 2",
        "this cannot be assigned; expected a variable like `x`, `m[k]` or `r.f`",
    );
    t.rejects(
        "action A:\n    let k = 1\n    k = 2",
        "`k` is a name for a value, not a variable; it cannot be assigned",
    );
    t.rejects("action A:\n    Node[1].w = 1", "`Node` has no variable `w`");
    t.rejects(
        "action A:\n    if x == 0:\n        let y = 1\n    x = y",
        "`y` is not defined",
    );
    t.rejects("action A:\n    x = Node[1].w", "`Node` has no variable `w`");
    t.rejects(
        "actor B:\n    var y: 0..1 = 0\n    def busy = y > 0\nexpect \"e\": always not B.busy",
        "`busy` is a definition inside `B`; it can only be used inside the actor",
    );
}

#[test]
fn declarations() {
    let mut t = Expect::default();
    t.rejects("type Bad = A(n: Nope) | B", "there is no type named `Nope`");
    t.rejects("type Bad = { a: Nope }", "there is no type named `Nope`");
    t.rejects("var y: x = 0", "`x` is not a type");
    t.rejects(
        "var y: list of bool max -1 = []",
        "a list's maximum length cannot be negative",
    );
    t.rejects(
        "var y: list of bool max true = []",
        "expected a whole number here, found true",
    );
    t.rejects(
        "actor B in {}:\n    var w: 0..1 = 0",
        "`actor A in S` needs a non-empty set",
    );
    t.rejects(
        "actor B:\n    var w: 0..1 = 0\n    var w: 0..1 = 0",
        "`w` is declared more than once",
    );
    t.rejects("var y: 0..1", "`y` has no initial value");
    t.rejects(
        "channel c per x: Msg max 1",
        "`per` needs an actor name, and `x` is not one",
    );
    t.rejects(
        "channel c: Msg max 1 (sync)",
        "`sync` channels are not supported by the checker yet",
    );
    t.rejects(
        "channel c: Msg max 1 (sideways)",
        "unknown channel option `sideways`",
    );
    t.rejects(
        "action B(n: int):\n    x = 0",
        "a parameter needs a type with a small, fixed set of values, but this type is unbounded",
    );
    t.rejects(
        "action B (sleepy):\n    x = 0",
        "unknown option `sleepy`; expected unfair, strongly fair or progress",
    );
    t.rejects(
        "x = 1",
        "expected a declaration such as `var`, `action`, `actor` or `expect`, found 'x'",
    );
    t.rejects(
        "use \"lock.lucid\" as Lock",
        "modules (`use`) are not supported by the checker yet",
    );
    t.rejects(
        "done when x == 0\ndone when x == 1",
        "only one `done when` is allowed",
    );
}

#[test]
fn statements() {
    let mut t = Expect::default();
    t.rejects(
        "action B:\n    x = 1\n    then",
        "`then` is only allowed in a process",
    );
    t.rejects(
        "action B:\n    loop:\n        x = 1",
        "`loop` is only allowed in a process; an action is one step and must end",
    );
    t.rejects(
        "actor B:\n    process:\n        x = 1\n        then next (urgent)\n        x = 2",
        "unknown step option `urgent`; expected progress",
    );
    t.rejects(
        "action B:\n    spawn 3",
        "expected `spawn Actor(var: value, …)`",
    );
    t.rejects(
        "action B:\n    spawn Node(v: 1)",
        "`Node` is not declared with `pool`, so it cannot be spawned",
    );
    t.rejects(
        "actor W pool 1:\n    var j: 0..1 = 0\naction B:\n    spawn W(1)",
        "name the variable to set, like `spawn W(var: value)`",
    );
    t.rejects(
        "actor W pool 1:\n    var j: 0..1 = 0\naction B:\n    spawn W(k: 1)",
        "`W` has no variable `k`",
    );
    t.rejects(
        "action B:\n    broadcast Ping on inbox[Node[1]]",
        "`broadcast` needs a channel with one queue per actor copy, without `[…]`",
    );
    t.rejects(
        "monitor \"m\":\n    var c: 0..1 = 0\n    on Data(n: k) from net:\n        c = 1",
        "a monitor watches events (`on A receives M:`), not channels",
    );
}

#[test]
fn temporal_formulas() {
    let mut t = Expect::default();
    t.rejects(
        "expect \"e\": always possible (eventually x == 1)",
        "`always possible` takes a condition on one state",
    );
    t.rejects(
        "expect \"e\": eventually (possible x == 1)",
        "`possible` must be the whole property (it is about some run, not every run)",
    );
    t.rejects(
        "expect \"e\": (eventually x == 1) == true",
        "this operator cannot be applied to a temporal formula",
    );
    t.rejects(
        "expect \"e\": not (eventually x == 1) or (x + (always x == 1))",
        "this operator cannot be applied to a temporal formula",
    );
    t.rejects(
        "expect \"e\": eventually (Node[1].middle then Node[2].middle)",
        "an event pattern must be used as `never (pattern)` or in a `scenario`",
    );
    t.rejects(
        "expect \"e\": for each n in 3: always x == n",
        "`for each` needs a fixed collection, not 3",
    );
    t.rejects(
        "expect \"e\": for each n in {1, 2} where n: always x == n",
        "a `where` condition must be true or false",
    );
}

#[test]
fn boundaries() {
    let mut t = Expect::default();
    t.accepts("var y: 1..1 = 1");
    t.accepts("var y: list of bool max 0 = []");
    t.rejects(
        "const S = {x, zed}",
        "`x` is a variable, so it cannot be used here",
    );
    t.rejects(
        "var colour: 0..1 = 0\nvar colours: 0..1 = 0\naction B:\n    colou = 1",
        "`colou` is not defined",
    );
    t.rejects_with_help(
        "var colour: 0..1 = 0\nvar colours: 0..1 = 0\naction B:\n    colou = 1",
        "did you mean `colour`?",
    );
    t.rejects_with_help(
        "var colours: 0..1 = 0\nvar colour: 0..1 = 0\naction B:\n    colou = 1",
        "did you mean `colour`?",
    );
    t.rejects_with_help("action B:\n    q = 1", "declare it with `var`");
    // A change in any branch counts for a later `when`.
    let late = "`when` must come before any change in a step";
    t.rejects(
        "action B:\n    if x == 0:\n        x = 1\n    when x > 0",
        late,
    );
    t.rejects(
        "action B:\n    if x == 0:\n        let k = 1\n    else:\n        x = 1\n    when x > 0",
        late,
    );
    t.rejects(
        "action B:\n    match x:\n        case 0:\n            x = 1\n    when x > 0",
        late,
    );
    t.accepts("action B:\n    if x == 0:\n        let k = 1\n    when x > 0\n    x = 1");
    // Step names get suggestions only when they are close.
    t.rejects_with_help(
        "expect \"e\": possible Node[1] is at midle",
        "did you mean `middle`?",
    );
    t.rejects_with_help(
        "expect \"e\": possible Node[1] is at elsewhere",
        "name a step with `then name` in a process",
    );
    t.accepts("actor W pool 1:\n    var w: 0..1 = 0\naction S:\n    spawn W");
    t.accepts("expect \"e\": never (eventually x == 3)");
    // A tie goes to the first name in alphabetical order.
    t.rejects_with_help(
        "var car: 0..1 = 0\nvar bat: 0..1 = 0\naction B:\n    cat = 1",
        "did you mean `bat`?",
    );
    // Two edits away, but as long as the name itself: no suggestion.
    t.rejects_with_help("action B:\n    zz = 1", "declare it with `var`");
    t.rejects(
        "actor D count 1:\n    defer Ping\n    var w: 0..1 = 0",
        "`defer` is not supported by the checker yet",
    );
    t.rejects(
        "check:\n    int in 5..1",
        "`int in` needs a range, like `int in -8..8`",
    );
    let long = vec!["Node[1].middle"; 64].join(" then ");
    t.rejects(
        &format!("expect \"e\": never ({long})"),
        "a pattern can have at most 63 events",
    );
    let ok = vec!["Node[1].middle"; 63].join(" then ");
    t.accepts(&format!("expect \"e\": never ({ok})"));
}
