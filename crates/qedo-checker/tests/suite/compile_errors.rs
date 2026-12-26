//! Model errors: each snippet must be rejected with the given first message.

pub(crate) fn first_error(src: &str) -> String {
    match qedo_checker::check(src) {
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
        if let Err(d) = qedo_checker::check(&src) {
            self.0.push(format!(
                "snippet:\n{snippet}\n  want: no error\n  got:  {}",
                d[0].message
            ));
        }
    }

    fn rejects_with_help(&mut self, snippet: &str, want: &str) {
        let src = format!("{PRE}{snippet}\n");
        let got = match qedo_checker::check(&src) {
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
        "def waiting = len(net)\naction A:\n    x = waiting",
        "only a rule or monitor can look into a channel; a step takes messages with `on` or `receive`",
    );
    t.rejects(
        "def waiting = len(net)\nvar z: 0..1 = waiting",
        "only a rule or monitor can look into a channel; a step takes messages with `on` or `receive`",
    );
    t.accepts("def waiting = len(net)\nexpect \"w\": always waiting < 9");
    t.accepts("expect \"w\": always (net == [] or net[0] == first(net))");
    let mix = "channel mix: 0..3 max 2 (reorder)\nchannel own per P: 0..3 max 2\nactor P count 2:\n    var q: bool = false\n";
    t.rejects(
        &format!("{mix}expect \"w\": always own == []"),
        "`own` has one queue per actor copy; say which, like `own[p]`",
    );
    for order in [
        "mix == []",
        "mix[0] == 1",
        "first(mix) == 1",
        "[m for m in mix] == []",
        "(choose m in mix: true) == 1",
        "(map m in mix: 1) == {}",
        "{0: m for m in mix} == {}",
        "(fold t from 0 for m in mix: t + m) == 1",
    ] {
        t.rejects(
            &format!("{mix}expect \"w\": always {order}"),
            "the messages in `mix` have no order, because the channel is `reorder`; use it with `in`, `len`, `all`, `some` or `count`",
        );
    }
    for set in [
        "1 in mix",
        "1 not in was mix",
        "len(mix) == 0",
        "(all m in mix: m == 1)",
        "(sum m in was mix: m) == 0",
        "{m for m in mix} == {}",
    ] {
        t.accepts(&format!("{mix}expect \"w\": always {set}"));
    }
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
        "channel other: bool max -1",
        "a channel's maximum length cannot be negative",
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
    for (one, other) in [
        ("var w: 0..1 = 0", "timer w: 0..1"),
        ("timer w: 0..1", "timer w: 0..3"),
    ] {
        t.rejects(
            &format!("actor B:\n    {one}\n    {other}"),
            "`w` is declared more than once",
        );
    }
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
        "use \"lock.qed\" as Lock",
        "cannot read the module lock.qed here",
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
    t.accepts("actor T:\n    timer t: 0..2 or none\n    action S:\n        start t for 1");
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

/// Mistakes that used to compile into properties that hold, or steps that
/// never happen, for no reason in the model.
#[test]
fn comparisons_that_are_never_true() {
    let mut t = Expect::default();
    let never = |l: &str, r: &str| {
        format!("these can never be equal: the left side is {l}, the right side is {r}")
    };
    let pre = "var c: Colour = red\nvar o: 0..1 or none = none\nvar m: Msg = Ping\nvar n: Node = Node[1]\n\
               var l: list of 0..1 max 2 = []\nvar s: set of Colour = {}\nvar tup: (bool, 0..1) = (true, 0)\n\
               var mp: map 0..1 to Colour = {0: red, 1: red}\nactor Other:\n    var w: bool = false\n\
               actor Named in {red, green}:\n    var u: bool = false\nconst Limit = none\n\
               type One = Lone(v: 0..1)\ntype Pair = Two(v: 0..1)\n\
               var nm: Named = Named[red]\nvar oth: Other = Other[1]\nvar one: One = Lone(v: 0)\nvar two: Pair = Two(v: 0)\n\
               var pairs: (0..1, 0..1) = (0, 0)\nvar triple: (bool, 0..1, bool) = (true, 0, true)\n\
               const Pings = [Ping]\nconst Keys = {0: red}\nconst Maps = [map k in {}: k]\nconst Full = [{0: red}]\n\
               const Datas = [Data(n: 1, ok: true)]\nconst Lones = [Lone(v: 1)]\nactor Twin count 2:\n    var z: bool = false\nactor Aide in Node\n";
    let expect = |e: &str| format!("{pre}expect \"e\": always not ({e})");
    let c = "{red, green}";
    for (e, l, r) in [
        ("c == 3", c, "3"),
        ("c != true", c, "true"),
        ("3 == c", "3", c),
        ("c == Ping", c, "Ping"),
        ("c == x", c, "0..3"),
        ("x == none", "0..3", "none"),
        ("x == red", "0..3", "red"),
        ("o == red", "0..1 or none", "red"),
        ("m == red", "Data(n: 0..1, ok: bool) | Ping", "red"),
        ("n == Other", "Node", "Other"),
        ("n == 1", "Node", "1"),
        ("n.v == true", "0..1", "true"),
        ("p.x == true", "0..1", "true"),
        ("l[0] == red", "0..1", "red"),
        ("mp[0] == 1", c, "1"),
        ("tup[0] == 1", "bool", "1"),
        ("tup[1] == red", "0..1", "red"),
        ("l == c", "list of 0..1 max 2", c),
        ("tup == (1, 1)", "(bool, 0..1)", "(1, 1)"),
        ("tup == (true, 1, 1)", "(bool, 0..1)", "(true, 1, 1)"),
        ("len(l) == red", "int", "red"),
        ("x + 1 == red", "int", "red"),
        ("(x == 1) == 1", "bool", "1"),
        ("was c == 1", c, "1"),
        ("c in {red, 3}", c, "3"),
        ("c not in [Ping]", c, "Ping"),
        ("x in s", "0..3", c),
        ("some v in s: v == 1", c, "1"),
        ("{v for v in s if v == 1} == {}", c, "1"),
        ("some v in Pings: v == 1", "Ping", "1"),
        ("some k in Keys: k == red", "0", "red"),
        ("some e in Full: s == e", "set of {red, green}", "{0: red}"),
        ("x == l", "0..3", "list of 0..1 max 2"),
        ("n == x", "Node", "0..3"),
        ("n == oth", "Node", "Other"),
        ("n == red", "Node", "red"),
        ("one == two", "Lone(v: 0..1)", "Two(v: 0..1)"),
        ("tup == pairs", "(bool, 0..1)", "(0..1, 0..1)"),
        (
            "some a in Datas: some b in Lones: a == b",
            "Data(n: 1, ok: true)",
            "Lone(v: 1)",
        ),
        (
            "some p in Node: some q in Twin: p == q",
            "{Node[1], Node[2]}",
            "{Twin[1], Twin[2]}",
        ),
        ("some p in Node: x == p", "0..3", "{Node[1], Node[2]}"),
        ("some p in Node: p == red", "{Node[1], Node[2]}", "red"),
        ("tup == triple", "(bool, 0..1)", "(bool, 0..1, bool)"),
    ] {
        t.rejects(&expect(e), &never(l, r));
    }
    for ok in [
        "c == red",
        "x == 9",
        "o == none",
        "o == 1",
        "m == Ping",
        "m == Data(n: 1, ok: true)",
        "n == Node[2]",
        "n in {Node[1]}",
        "n.v == 1",
        "s == {}",
        "mp == {}",
        "s - {red} == s",
        "l + [1] == l",
        "tup == (true, 1)",
        "c in s",
        "x in {}",
        "x == Limit",
        "x in {Limit}",
        "Named[red] == red",
        "red == Named[red]",
        "c == Named[red]",
        "nm == red",
        "nm == c",
        "c == nm",
        "nm == x",
        "x == nm",
        "x == Named[red]",
        "nm == nm",
        "n == n",
        "m == m",
        "one == one",
        "tup == tup",
        "some e in Maps: s == e",
        "some a in Datas: some b in Datas: a == b",
        "some p in Node: some q in Node: p == q",
        "some p in Named: some q in Named: p == q",
        "some p in Named: some q in Node: p == q",
        "some p in Node: some q in Named: p == q",
        "some a in Aide: n == a",
        "some a in Aide: a == n",
        "some a in Aide: some p in Node: p != a",
        "Aide[Node[1]] == n",
        "Aide[Node[1]] in {n}",
        "some p in Named: x == p",
        "some p in Named: p == red",
        "some p in Named: red == p",
        "(c if x == 1 else x) == 1",
        "(x if x == 1 else 2) == 2",
        "double(x) == 2",
    ] {
        t.accepts(&expect(ok));
    }
    t.accepts(
        "expect \"e\": for each v, w in Colour where v != w: v == w or v != w or (v, 1) == (w, 1)",
    );
    // A local name hides a constant of the same name.
    t.rejects(
        &expect("all Limit in {red}: Limit == 1"),
        &never("red", "1"),
    );
}

#[test]
fn patterns_that_never_match() {
    let mut t = Expect::default();
    let msg = "Data(n: 0..1, ok: bool) | Ping";
    let carries = |c: &str| format!("`{c}` never carries this message; its type is {msg}");
    t.rejects(
        "actor R:\n    on red from net:\n        x = 1",
        &carries("net"),
    );
    t.rejects(
        "actor R count 1:\n    process:\n        receive green from net",
        &carries("net"),
    );
    t.accepts("actor R:\n    on Ping from net:\n        x = 1\n    on Data(n: k) from net:\n        x = k");
    t.accepts("actor R:\n    on other from net:\n        x = 1");
    let case = |c: &str| {
        format!("var c: Colour or none = red\nvar m: Msg = Ping\naction A:\n    match {c}:\n            x = 1\n        case _:\n            x = 2")
    };
    t.rejects(
        &case("c:\n        case Ping"),
        "this case can never match: the value is always one of {red, green} or none",
    );
    t.rejects(
        &case("m:\n        case red"),
        &format!("this case can never match: the value is always one of {msg}"),
    );
    t.accepts(&case("c:\n        case green"));
    t.accepts(&case("m:\n        case Data(n: 1)"));
    // A copy of an `actor A in S` stands for its element of `S`.
    t.rejects(
        &format!(
            "actor Solo:\n    var u: bool = false\n{}",
            case("Solo:\n        case red")
        ),
        "this case can never match: the value is always one of {Solo}",
    );
    let named = "actor Named in {red, green}:\n    var u: bool = false\n";
    t.accepts(&format!(
        "{named}var nm: Named = Named[red]\n{}",
        case("nm:\n        case red")
    ));
    t.accepts(&format!("{named}action B:\n    pick q from Named\n    match q:\n        case red:\n            x = 1\n        case _:\n            x = 2"));
    t.rejects(
        "type Wrap = W(c: Colour) | Bare\nvar w: Wrap = Bare\naction A:\n    match w:\n        case W(c: Ping):\n            x = 1\n        case _:\n            x = 2",
        "this case can never match: the value is always one of W(c: {red, green}) | Bare",
    );
}

#[test]
fn steps_of_another_actor() {
    let mut t = Expect::default();
    let pre = "actor P:\n    process:\n        loop:\n            then crit\nactor Q count 2:\n    action Go:\n        x = 1\n    process:\n        then other\nvar last: Q = Q[1]\n";
    for (prop, want) in [
        ("never P is at other", "`P` has no step named `other`"),
        (
            "for each q in Q: never q is at crit",
            "`Q` has no step named `crit`",
        ),
        (
            "never (some q in Q: q is at crit)",
            "`Q` has no step named `crit`",
        ),
        (
            "never (P.Go then P.crit)",
            "`P` has no action or step named `Go`",
        ),
        (
            "never (P.other then P.crit)",
            "`P` has no action or step named `other`",
        ),
        (
            "never (Q[q].crit then Q[q].other)",
            "`Q` has no action or step named `crit`",
        ),
        (
            "never (Q.crit then Q.other)",
            "`Q` has no action or step named `crit`",
        ),
        ("never Q[1] is at Go", "no process has a step named `Go`"),
        ("never last is at crit", "`Q` has no step named `crit`"),
    ] {
        t.rejects(&format!("{pre}expect \"e\": {prop}"), want);
    }
    for prop in [
        "never P is at crit",
        "never P is at start",
        "never last is at other",
        "for each q in Q: never q is at other",
        "for each q in Q: never (Q[q].Go then Q[q].other)",
        "never (P.crit then P.start)",
    ] {
        t.accepts(&format!("{pre}expect \"e\": {prop}"));
    }
}

#[test]
fn queues_of_actor_copies_are_named() {
    let mut t = Expect::default();
    let on = |c: &str| {
        format!("actor S count 2:\n    on Ping from {c}:\n        x = 1\n    ignore Data")
    };
    let pre = "channel mine per S: Msg max 1\n";
    t.rejects(
        &format!("{pre}{}", on("mine")),
        "this channel has one queue per actor copy; say which",
    );
    t.rejects_with_help(&format!("{pre}{}", on("mine")), "write `mine[me]`");
    t.rejects(
        &format!("{pre}{}", on("mine[S[1]]")),
        "`ignore` only works with handlers that read their own queue",
    );
    t.accepts(&format!("{pre}{}", on("mine[me]")));
    t.accepts(&on("net"));
    t.accepts(&format!(
        "{pre}{}",
        on("mine[S[1]]").replace("\n    ignore Data", "")
    ));
}

#[test]
fn conditions_on_one_state() {
    let mut t = Expect::default();
    let bad = |place: &str| {
        format!("{place} is about one state, so it cannot use `was` or `last step is`")
    };
    let def = "def grew = x > was x\naction Go:\n    x = 1\n";
    for c in ["was x == 1", "grew", "last step is Go"] {
        t.rejects(
            &format!("{def}expect \"e\": always possible ({c})"),
            &bad("`always possible`"),
        );
        t.rejects(
            &format!("{def}expect \"e\": conserved ({c})"),
            &bad("`conserved`"),
        );
        t.rejects(&format!("{def}assume {c}"), &bad("`assume`"));
        t.rejects(&format!("{def}done when {c}"), &bad("`done when`"));
        t.rejects(
            &format!("{def}check:\n    explore only where {c}"),
            &bad("`explore only where`"),
        );
        t.accepts(&format!("{def}expect \"e\": possible ({c})"));
    }
}

#[test]
fn constants_do_not_call_definitions() {
    let mut t = Expect::default();
    let bad = "constants, types and sizes cannot use the definition `double`";
    t.rejects("const N = double(1)", bad);
    t.rejects("var y: 0..double(2) = 0", bad);
    // Properties and initial values come after the definitions.
    t.accepts("var y: 0..9 = double(1)");
    t.accepts("expect \"e\": for each n in 0..double(1): never x == n + 5");
}

/// The value was `none` when the body ran a second time.
#[test]
fn names_from_before_a_loop() {
    let error = |body: &str| {
        let src = format!(
            "var x: 0..3 = 0\nvar b: bool = false\nactor P:\n    process:\n        let v = 1\n{body}"
        );
        first_error(&src)
    };
    let gone = "`v` was set in an earlier step; a `let` or `pick` lasts only until the next `then`";
    let fine = "(the model compiled)";
    let ends = [
        "then",
        "if b:\n                then",
        "if b:\n                x = 1\n            else:\n                then",
        "match b:\n                case true:\n                    then\n                case _:\n                    x = 1",
        "for j in 1..2:\n                then",
        "for j in 1..2:\n                loop:\n                    then",
    ];
    for end in ends {
        let head = "        for i in 1..2:\n            x = v\n            ";
        assert_eq!(error(&format!("{head}{end}\n")), gone, "{end}");
    }
    let loops = "        loop:\n            x = v\n            then\n";
    assert_eq!(error(loops), gone);
    let once = "        for i in 1..2:\n            if b:\n                x = v\n";
    assert_eq!(error(&format!("{once}        x = v\n")), fine);
}

#[test]
fn one_mistake_gives_one_error() {
    let src = "channel mix: 0..1 max 2 reorder\nvar x: 0..1 = 0\naction T:\n    x = 1 - x\n\
               expect \"r\": always mix == []\n";
    let errors = qedo_checker::check(src).err().unwrap();
    assert_eq!(errors.len(), 1, "{errors:?}");
}

/// The copies of an actor can be the keys of another.
#[test]
fn copies_of_copies_can_be_equal() {
    let error = |rule: &str| {
        let src = format!(
            "actor P count 2:\n    var v: 0..1 = 0\nactor W in P:\n    var v: 0..1 = 0\n\
             actor Q count 2:\n    var v: 0..1 = 0\naction T:\n    assert true\n\
             expect \"r\": always (all w in W: {rule})\n"
        );
        first_error(&src)
    };
    for rule in ["w in {P[1], P[2]}", "w == P[1] or w != P[1]", "w.v == 0"] {
        assert_eq!(error(rule), "(the model compiled)", "{rule}");
    }
    let never = "(all p in P: p != Q[1])";
    assert!(
        error(never).starts_with("these can never be equal"),
        "{}",
        error(never)
    );
}

/// A `then` in one branch does not end the names of another.
#[test]
fn names_in_the_other_branches() {
    let of = |body: &str| {
        format!(
            "var x: 0..3 = 0\nactor P:\n    process:\n        pick k from 0..1\n{body}\
             expect \"in range\": always x <= 2\ncheck:\n    deadlock off\n"
        )
    };
    let branches = "        if k == 1:\n            x = 1\n            then b\n            x = 2\n\
                    \x20       elif k == 0:\n            x = k\n            then c\n\
                    \x20       else:\n            x = k\n";
    let cases =
        "        match k:\n            case 1:\n                x = 1\n                then b\n\
                 \x20               x = 2\n            case _:\n                x = k\n";
    for body in [branches, cases] {
        assert_eq!(first_error(&of(body)), "(the model compiled)", "{body}");
        let after = format!("{body}        x = k\n");
        assert!(first_error(&of(&after)).contains("in an earlier step"));
    }
}

/// A `when` comes first in its step after branches that all end theirs.
#[test]
fn conditions_after_branches() {
    let of = |body: &str| {
        let body = body.replace('\n', "\n        ");
        let src = format!(
            "type O = C(n: 0..1) | D\nchannel none_at_all: O max 0\nvar o: O = D\nvar x: 0..3 = 0\nactor P:\n\
             \x20   process:\n        x = 1\n        {body}\n        when x == 1\n        x = 2\n"
        );
        first_error(&src)
    };
    let late = "`when` must come before any change in a step";
    let then = "(the model compiled)";
    for (body, result) in [
        ("if x == 1:\n    then a\nelse:\n    then b", then),
        ("if x == 1:\n    then a", late),
        ("if x == 1:\n    x = 3\n    stop\nelse:\n    then b", then),
        (
            "if x == 1:\n    x = 3\n    fail \"no\"\nelse:\n    then b",
            then,
        ),
        ("if x == 1:\n    x = 3\n    stop", late),
        ("for i in {y for y in 0..1 if y != x}:\n    stop", late),
        ("for i in 1..0:\n    then a", late),
        ("for i in 1..1:\n    then a", then),
        ("for i in [x, 1]:\n    then a", then),
        ("for i in {x}:\n    then a", then),
        ("for i in range(0, 1):\n    then a", then),
        ("for i in range(1, 0):\n    then a", late),
        (
            "for j in 1..1:\n    for i in {y for y in 1..2 if j != 5}:\n        then a",
            late,
        ),
        ("for i in {}:\n    then a", late),
        ("for i in {y + x for y in 1..2}:\n    then a", then),
        ("for i in {y + x for y in 1..0}:\n    then a", late),
        ("for i in {y for y in 1..2 if y > 1}:\n    then a", then),
        ("for i in {y for y in 1..2 if y > 2}:\n    then a", late),
        (
            "for i in 1..(fold t from 0 for y in 1..2: t + y):\n    then a",
            then,
        ),
        (
            "for i in {y for y in 1..2 if (some z in 1..2: z > y)}:\n    then a",
            then,
        ),
        ("for j in 1..1:\n    for i in 1..j:\n        then a", late),
        (
            "for i in {x} | {y for y in 1..2 if y > x}:\n    then a",
            then,
        ),
        (
            "for i in {y for y in 1..2 if y > x} | {x}:\n    then a",
            then,
        ),
        (
            "for i in {y for y in 1..2 if y > x} | 1..0:\n    then a",
            late,
        ),
        ("for i in {1} & {x}:\n    then a", late),
        ("for i in ({1} if x == 1 else {x}):\n    then a", then),
        ("for i in ({1} if x == 1 else 1..0):\n    then a", late),
        ("for i in (1..0 if x == 1 else {1}):\n    then a", late),
        ("then b\nfor i in 1..0:\n    x = 3\n    then a", then),
        ("if x == 1:\n    then a\nelse:\n    x = 3", late),
        (
            "match o:\n    case C(n: _):\n        then a\n    case D:\n        then b",
            then,
        ),
        (
            "match o:\n    case C(n: 1):\n        then a\n    case D:\n        then b",
            late,
        ),
        (
            "match o:\n    case C(n: _):\n        x = 3\n    case D:\n        then b",
            late,
        ),
    ] {
        assert_eq!(of(body), result, "{body}");
    }
}

#[test]
fn weights() {
    let mut t = Expect::default();
    let pick = |weights: &str| {
        format!("action A:\n    let k = 1\n    pick v from 1..3 weighted {weights}\n    x = v")
    };
    t.accepts(&pick("{1: 9, 3: 2}"));
    t.accepts(&pick("{i: double(i) for i in 1..3}"));
    t.accepts(&pick("map i in 1..3: i"));
    t.rejects(
        &pick("{1: 0}"),
        "the weight of 1 is 0; a weight is a whole number from 1",
    );
    t.rejects(
        &pick("{1: 9, 2: green}"),
        "the weight of 2 is green; a weight is a whole number from 1",
    );
    t.rejects(&pick("[9, 1]"), "the weights are [9, 1], not a map");
    t.rejects(&pick("{}"), "the weights are {}, not a map");
    t.rejects_with_help(
        &pick("7"),
        "write a map from values to whole numbers, like `{a: 9, b: 1}`",
    );
    t.rejects(&pick("{1: 1 / 0}"), "division by zero");
    t.rejects(&pick("{oops: 1}"), "`oops` is not defined");
    // The name of the choice does not exist yet.
    t.rejects(&pick("{v: 1}"), "`v` is not defined");
    let varies =
        "weights are the same in every step, so they cannot use a variable or a name of the step";
    t.rejects(&pick("{1: x + 1}"), varies);
    t.rejects(&pick("{k: 2}"), varies);
    t.rejects(&format!("def now = x\n{}", pick("{1: now}")), varies);
    t.rejects(
        "actor P count 2:\n    action A:\n        pick v from 1..3 weighted {me.id: 2}\n        x = v",
        varies,
    );
}

/// A mistake in the constant is reported once.
#[test]
fn weights_with_a_wrong_constant() {
    let src = "const W = {1: 1 / 0}\nvar x: 0..3 = 0\naction A:\n    pick v from 1..3 weighted W\n    x = v\n";
    let errors = qedo_checker::check(src).err().unwrap();
    assert_eq!(errors.len(), 1, "{errors:?}");
    let src = src.replace("{1: 1 / 0}", "none");
    assert_eq!(first_error(&src), "the weights are none, not a map");
}

/// A weight for a value that is never picked is likely a mistake.
#[test]
fn weights_of_other_values() {
    let notes = |pick: &str| {
        let src = format!(
            "{PRE}actor Named in Colour:\n    var w: 0..1 = 0\nvar few: set of 1..3 = {{1}}\naction A:\n    {pick}\n    x = 1\n"
        );
        let notes = qedo_checker::check(&src).unwrap()[0].model.notes.clone();
        notes
            .into_iter()
            .filter(|n| n.contains("weighted"))
            .collect::<Vec<_>>()
    };
    for (pick, never) in [
        ("pick v from 1..3 weighted {1: 2, 3: 4}", ""),
        ("pick v from 1..3 weighted {4: 1, 1: 2, 5: 1}", "4, 5"),
        // Which numbers are in it depends on the state.
        ("pick v from few weighted {4: 1}", ""),
        ("pick v from few weighted {green: 1}", "green"),
        // A copy with a name has the weight of its name, but not of a number.
        ("pick v from Named weighted {green: 2}", ""),
        ("pick v from Named weighted {Named[green]: 2}", ""),
        ("pick v from Colour weighted {Named[green]: 2}", ""),
        ("pick v from Node weighted {Node[1]: 2}", ""),
        ("pick v from Node weighted {1: 2}", "1"),
    ] {
        let want: Vec<String> = match never {
            "" => vec![],
            _ => vec![format!("The `weighted` on line 19 has a weight for {never}, which this `pick` never takes.")],
        };
        assert_eq!(notes(pick), want, "{pick}");
    }
}
