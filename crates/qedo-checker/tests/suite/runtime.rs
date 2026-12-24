//! Runtime errors: each model below hits one error in its first step, and the
//! report must name it.

/// Checks `src` and returns the error message of "no runtime errors".
fn runtime_error(src: &str) -> String {
    let reports = qedo_checker::check(src).unwrap_or_else(|d| {
        panic!(
            "model does not compile:\n{}",
            d.iter()
                .map(|d| d.render(src))
                .collect::<Vec<_>>()
                .join("\n")
        )
    });
    let out = qedo_checker::render(&reports[0]);
    let line = out
        .lines()
        .find(|l| l.contains("hit an error: "))
        .unwrap_or_else(|| panic!("no runtime error reported:\n{out}"));
    line.split("hit an error: ").nth(1).unwrap().to_string()
}

#[track_caller]
fn expect_error(src: &str, want: &str) {
    let got = runtime_error(src);
    assert_eq!(got, want, "model:\n{src}");
}

#[test]
fn arithmetic() {
    expect_error(
        "var x: 0..3 = 0\naction A:\n    x = 1 / x\n",
        "division by zero",
    );
    expect_error(
        "var x: 0..3 = 0\naction A:\n    x = 1 mod x\n",
        "`mod` by zero",
    );
    expect_error(
        "var x: 0..3 = 0\naction A:\n    x = 4\n",
        "`x` would become 4; its type is 0..3",
    );
    expect_error(
        "var x: 0..3 = 0\naction A:\n    x -= 1\n",
        "`x` would become -1; its type is 0..3",
    );
    expect_error(
        "var x: 0..3 = 0\naction A:\n    when x + true == 1\n",
        "expected a number, got true",
    );
    expect_error(
        "var x: 0..3 = 0\naction A:\n    when x and true\n",
        "expected true or false, got 0",
    );
}

#[test]
fn places_in_local_names() {
    let pre = "actor P count 2:\n    var v: 0..1 = 0\naction A:\n    let l = [P[1]]\n    ";
    expect_error(
        &format!("{pre}l[3].v = 1\n"),
        "position 3 is outside a list of length 1",
    );
    // Here only the running step shows what `k` is.
    expect_error(
        &format!("{pre}let k = first([l, l])\n    k[3].v = 1\n"),
        "position 3 is outside a list of length 1",
    );
    expect_error(
        &format!("{pre}let c = P[1]\n    c.w = 1\n"),
        "`P` has no variable `w`",
    );
    let next = pre.replace(" = 0\n", " = 0\n    var n: P or none = none\n");
    expect_error(
        &format!("{next}let z = P[1]\n    z.n.v = 1\n"),
        "none has no field `v`",
    );
}

#[test]
fn places_that_break_off_before_a_copy() {
    let pre = "type M = D(p: P or none) | E\nactor P count 2:\n    var v: 0..1 = 0\n    \
               var l: list of P max 1 = []\nvar u: M = E\nvar q: list of M max 1 = []\n\
               var w: M = D(p: P[1])\nvar t: (P, 0..1) = (P[1], 0)\n\
               const Mixed = {P[1], 0}\nvar k: Mixed = 0\nvar o: P = P[1]\n\
               const Pairs = {(0, 1), 1}\nvar c: Pairs = (0, 1)\n\
               action A:\n    ";
    let empty = "position 0 is outside a list of length 0";
    for (body, want) in [
        ("P[1].l[0].v = 1", empty),
        ("pick c from P\n    c.l[0].v = 1", empty),
        ("q[0].p.v = 1", empty),
        ("u.p.v = 1", "E has no field `p`"),
        ("u.p = P[1]", "E has no field `p`"),
        (
            "w.p = P[1]",
            "`w` has no field that can be changed on its own",
        ),
        ("k.v = 1", "0 has no field `v`"),
        ("o.w = 1", "`P` has no variable `w`"),
        ("c[5] = 1", "position 5 is outside a tuple of length 2"),
        (
            "let i = 5\n    t[i].v = 1",
            "position 5 is outside a tuple of length 2",
        ),
        ("P[1].l[0] = P[1]", empty),
    ] {
        expect_error(&format!("{pre}{body}\n"), want);
    }
}

#[test]
fn rules_read_only_the_variables_of_a_copy() {
    let src = "actor P count 2:\n    var a: 0..1 = 0\n    def mine = a > 0\n\
               var o: P or none = P[1]\n\
               expect \"held\": always (o == none or not o.mine)\n\
               expect \"each\": always (all p in P: not p.mine)\n\
               check:\n    deadlock off\n";
    let report = qedo_checker::check(src).unwrap().remove(0);
    let out = qedo_checker::render(&report);
    assert_eq!(
        out.matches("`P` has no variable `mine`").count(),
        2,
        "{out}"
    );
}

#[test]
fn a_monitor_changes_no_copy_that_it_holds() {
    let pre = "actor P count 2:\n    var v: 0..1 = 0\n    var y: P or none = none\n\
               action A:\n    P[1].v = 1\nmonitor \"m\":\n    var k: P = P[1]\n    \
               var l: list of P max 1 = [P[1]]\n    on A:\n        ";
    let want = "a monitor may read the model's variables but not change them";
    for body in ["k.v = 1", "l[0].v = 1", "let c = k\n        c.v = 1"] {
        expect_error(&format!("{pre}{body}\n"), want);
    }
    expect_error(&format!("{pre}k.w = 1\n"), "`P` has no variable `w`");
    expect_error(
        &format!("type R = {{ n: 0..1 }}\n{pre}let r = R {{ n: 0 }}\n        r.n = 1\n"),
        "only variables can be assigned",
    );
    no_runtime_error(&format!("{pre}k = P[2]\n        l[0] = P[2]\n"));
}

#[test]
fn copies_that_depend_on_a_constant() {
    // `j.y` is never read or changed while `j` is a copy of `P`.
    for (copies, sweep) in [
        ("{P[1]}", ""),
        ("P", ""),
        ("{P[1]}", "    N in 1..2\n"),
        ("P", "    N in 1..2\n"),
    ] {
        let src = format!(
            "const N = 1\nconst Q = {copies} if N == 1 else {{One}}\n\
             actor P count 2:\n    var v: 0..1 = 0\nactor One:\n    var y: 0..1 = 0\n\
             var j: Q = any\naction A:\n    when N == 2 and j.y == 0\n    j.y = 1\n\
             check:\n    deadlock off\n{sweep}"
        );
        let reports =
            qedo_checker::check(&src).unwrap_or_else(|d| panic!("{}\n{src}", d[0].render(&src)));
        let out: String = reports.iter().map(qedo_checker::render).collect();
        assert!(!out.contains("✗"), "{out}");
    }
}

#[test]
fn a_monitor_that_may_hold_a_copy_or_a_record() {
    let src = "const N = 1\ntype R = { x: 0..1 }\n\
               const Q = {P[1]} if N == 1 else {R { x: 0 }, R { x: 1 }, 0, 1}\n\
               var z: 0..1 = 0\nactor P count 2:\n    var x: 0..1 = 0\n\
               action A:\n    z = 1 - z\nmonitor \"m\":\n    var k: Q = any\n    on A:\n        \
               if N == 2 and k in {R { x: 0 }}:\n            k.x = 1\n\
               check:\n    deadlock off\n    N in 1..2\n";
    let reports = qedo_checker::check(src).unwrap_or_else(|d| panic!("{}", d[0].render(src)));
    let out: String = reports.iter().map(qedo_checker::render).collect();
    assert!(!out.contains("✗"), "{out}");
}

#[test]
fn a_field_of_a_type_that_is_optional_twice() {
    let src = "type S = { n: 0..1 or none }\ntype O = S or none\nvar j: O or none = S { n: 0 }\n\
               var l: list of (O or none) max 1 = [S { n: 0 }]\n\
               action A:\n    j.n = none\n    l[0].n = 1\n\
               expect \"g\": possible j == S { n: none } and l == [S { n: 1 }]\n\
               check:\n    deadlock off\n";
    let report = qedo_checker::check(src).unwrap().remove(0);
    let out = qedo_checker::render(&report);
    assert!(out.contains("✓ \"g\" holds"), "{out}");
    assert!(out.contains("✓ no runtime errors"), "{out}");
}

#[test]
fn a_field_of_a_constant_set_of_records_and_numbers() {
    let src = "type R = { n: 0..1 }\nconst Q = {R { n: 0 }, R { n: 1 }, 0, 1}\n\
               var q: Q = R { n: 0 }\naction A:\n    when q == R { n: 0 }\n    q.n = 1\n\
               expect \"g\": possible q == R { n: 1 }\ncheck:\n    deadlock off\n";
    let report = qedo_checker::check(src).unwrap().remove(0);
    let out = qedo_checker::render(&report);
    assert!(out.contains("✓ \"g\" holds"), "{out}");
}

#[test]
fn collections() {
    expect_error(
        "var l: list of 0..3 max 1 = []\naction A:\n    l = append(append(l, 1), 2)\n",
        "`l` would become [1, 2]; its type is list of 0..3 max 1",
    );
    expect_error(
        "var l: list of 0..3 max 2 = []\naction A:\n    l[0] = 1\n",
        "position 0 is outside a list of length 0",
    );
    expect_error(
        "var l: list of 0..3 max 2 = [1]\nvar x: 0..3 = 0\naction A:\n    x = l[3]\n",
        "position 3 is outside a list of length 1",
    );
    expect_error(
        "var x: 0..3 = 0\naction A:\n    x = last([])\n",
        "`last` of an empty list",
    );
    expect_error(
        "var x: 0..3 = 0\naction A:\n    x = first({})\n",
        "`first` of an empty set",
    );
    expect_error(
        "var x: 0..3 = 0\naction A:\n    x = min({})\n",
        "`min` of an empty collection",
    );
    expect_error(
        "var s: set of 0..3 = {}\naction A:\n    s = {1} | 2\n",
        "expected a set, got 2",
    );
    expect_error(
        "var l: list of 0..1 max 2 = [0, 1]\naction A:\n    l[0] = 1\n    l[1] = 0\n    l[2] = 1\n",
        "position 2 is outside a list of length 2",
    );
    expect_error(
        "var l: list of 0..1 max 2 = [0, 1]\naction A:\n    l[-1] = 1\n",
        "position -1 is outside a list of length 2",
    );
    expect_error(
        "var x: 0..3 = 0\naction A:\n    for a, b in [(1, 2, 3)]:\n        x = a\n",
        "expected a tuple of 2 values, got (1, 2, 3)",
    );
    expect_error(
        "const Names = {ana, ben}\nactor P in Names:\n    var v: 0..1 = 0\nconst One = {ana}\nvar h: map One to 0..1 = {ana: 0}\naction A:\n    h[P[ben]] = 1\n",
        "P[ben] is not a key of this map",
    );
    expect_error(
        "var b: bool = false\naction A:\n    b = (1, 3) in closure({(1, 2, 3)})\n",
        "a relation is a set of pairs (a, b)",
    );
    expect_error(
        "var b: bool = false\naction A:\n    b = len(range(0, 1000001)) > 1\n",
        "this range is too large",
    );
    expect_error(
        "var x: 0..3 = 0\naction A:\n    x = len(keys({1}))\n",
        "`keys` needs a map, got {1}",
    );
    expect_error(
        "var b: bool = false\naction A:\n    b = (1, 2) < (1, 2, 3)\n",
        "cannot compare (1, 2) with (1, 2, 3) by size",
    );
    expect_error(
        "type Pt = { x: 0..1 }\nvar p: Pt = Pt { x: 0 }\naction A:\n    p = Pt { x: 2 }\n",
        "field `x` would be 2; its type is 0..1",
    );
    expect_error(
        "var s: set of 0..3 = {}\nvar m: map 0..1 to 0..1 = {0: 1, 1: 0}\naction A:\n    s = s | m\n",
        "expected a set, got {0: 1, 1: 0}",
    );
    expect_error(
        "var x: 0..3 = 0\naction A:\n    x = len(keys(3))\n",
        "`keys` needs a map, got 3",
    );
    expect_error(
        "var x: 0..3 = 0\naction A:\n    x = len(values(3))\n",
        "`values` needs a map, got 3",
    );
    expect_error(
        "var x: 0..3 = 0\naction A:\n    x = len(values({3}))\n",
        "`values` needs a map, got {3}",
    );
    expect_error(
        "var x: 0..3 = 0\naction A:\n    x = len(append(3, 1))\n",
        "`append` needs a list, got 3",
    );
    expect_error(
        "var x: 0..3 = 0\naction A:\n    x = first(3)\n",
        "expected a list, got 3",
    );
    expect_error(
        "var m: map 0..1 to 0..3 = {0: 0, 1: 0}\nvar x: 0..3 = 0\naction A:\n    x = m[2]\n",
        "2 is not a key of this map",
    );
    expect_error(
        "var m: map 0..1 to 0..3 = {0: 0, 1: 0}\naction A:\n    m[2] = 1\n",
        "2 is not a key of this map",
    );
    expect_error(
        "var x: 0..3 = 0\naction A:\n    x = 3[0]\n",
        "3 cannot be indexed",
    );
    expect_error(
        "var x: bool = false\naction A:\n    x = reachable({1, 2}, 1, 2)\n",
        "a relation is a set of pairs (a, b)",
    );
    expect_error(
        "var x: 0..3 = 0\naction A:\n    x = len(powerset({i for i in range(0, 20)}))\n",
        "`powerset` of more than 16 elements is too large",
    );
}

#[test]
fn records_and_messages() {
    expect_error(
        "type P = { a: 0..1 }\nvar p: P = P { a: 0 }\naction A:\n    p.a = 2\n",
        "`p.a` would become 2; its type is 0..1",
    );
    expect_error(
        "type M = D(n: 0..1)\nchannel c: M max 1\naction A:\n    send D(n: 2) on c\n",
        "field `n` of `D` would be 2; its type is 0..1",
    );
    expect_error(
        "type M = D(n: 0..1)\nchannel c: M max 1\naction A:\n    send 5 on c\n",
        "5 is not a message of `c`, whose type is D(n: 0..1)",
    );
    expect_error(
        "actor W pool 1:\n    var j: 0..1 = 0\n    process:\n        j = 0\naction A:\n    spawn W(j: 5)\n",
        "`j` of a new `W` would be 5; its type is 0..1",
    );
    expect_error(
        "def f(n: 0..3) = f(n)\nvar x: 0..3 = 0\naction A:\n    x = f(1)\n",
        "`f` calls itself too deeply",
    );
}

#[test]
fn type_names_in_messages() {
    let cases = [
        ("set of 0..1 = {}", "{5}", "set of 0..1"),
        ("list of bool max 2 = []", "[1]", "list of bool max 2"),
        (
            "map 0..1 to bool = {0: true, 1: true}",
            "{0: 1, 1: true}",
            "map 0..1 to bool",
        ),
        ("(bool, 0..1) = (true, 0)", "(true, 2)", "(bool, 0..1)"),
        ("0..1 or none = none", "2", "0..1 or none"),
        ("Shape = Empty", "3", "Dot(n: 0..1) | Empty"),
        ("Point = Point { x: 0 }", "3", "{ x: 0..1 }"),
        ("W = W[1]", "1", "W"),
        ("Colour = red", "1", "{red, green}"),
        ("Names = ana", "red", "{ana, ben}"),
    ];
    for (decl, value, ty) in cases {
        let src = format!(
            "type Shape = Dot(n: 0..1) | Empty\ntype Point = {{ x: 0..1 }}\ntype Colour = red | green\n\
             const Names = {{ana, ben}}\nactor W count 1:\n    var z: bool = false\n\
             var v: {decl}\naction A:\n    v = {value}\n"
        );
        let got = runtime_error(&src);
        assert!(
            got.ends_with(&format!("its type is {ty}")),
            "{decl}: got {got}"
        );
    }
}

#[test]
fn values_of_the_wrong_kind() {
    let pre = "type Msg = Data(n: 0..1) | Ping\ntype Point = { x: 0..1 }\nconst Names = {ana, ben}\n\
               actor Node count 2:\n    var v: 0..1 = 0\nactor Named in Names:\n    var w: 0..1 = 0\n\
               actor Idle:\n    var u: 0..1 = 0\n\
               var x: int = 0\nvar p: Point = Point { x: 0 }\nvar b: bool = false\n";
    let cases = [
        ("x = len(3)", "`len` needs a collection, got 3"),
        ("b = 1 in 3", "`in` needs a set, list or map, got 3"),
        ("x = p.y", "{ x: 0 } has no field `y`"),
        (
            "let d = Data(n: 1)\n    x = d.z",
            "Data(n: 1) has no field `z`",
        ),
        ("x = Ping.n", "Ping has no field `n`"),
        ("x = Node[3].v", "`Node` has copies 1 to 2, not 3"),
        ("x = Named[3].w", "`Named` has no copy 3"),
        ("x = Node[Idle].v", "`Node` has copies 1 to 2, not Idle"),
        ("b = 1 < true", "cannot compare 1 with true by size"),
        (
            "b = (1, true) < (2, false)",
            "tuples are compared by their numbers; (1, true) and (2, false) hold other values",
        ),
        ("x = len(range(0, 2000000))", "this range is too large"),
        ("x = len(0..2000000)", "this range is too large"),
        ("x = 4611686018427387904 * 4", "the number is too large"),
        ("x = 9223372036854775807 + 1", "the number is too large"),
        (
            "x = -(x - 9223372036854775807 - 1)",
            "the number is too large",
        ),
        ("b = Idle is at start", "`Idle` has no process"),
        ("b = 3 is at start", "expected an actor copy, got 3"),
        (
            "x = abs(-9223372036854775807 - 1)",
            "the number is too large",
        ),
        ("x = p.x.y", "0 has no field `y`"),
    ];
    let mut wrong = Vec::new();
    for (body, want) in cases {
        let src = format!("{pre}action A:\n    {body}\n");
        let got = std::panic::catch_unwind(|| runtime_error(&src))
            .unwrap_or_else(|_| "(panicked)".into());
        if got != want {
            wrong.push(format!("{body}\n  want: {want}\n  got:  {got}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn statements() {
    let pre = "type Point = { x: 0..1 }\nconst Names = {ana, ben}\n\
               actor Node count 2:\n    var v: 0..1 = 0\nactor Named in Names:\n    var w: 0..1 = 0\n\
               var x: 0..3 = 0\nvar l: list of 0..1 max 2 = [0]\nvar t: (0..1, bool) = (0, true)\n\
               var o: Point or none = Point { x: 0 }\nvar m: map Names to 0..1 = {ana: 0, ben: 0}\n";
    let cases = [
        ("let (a, b) = 3", "expected a tuple of 2 values, got 3"),
        (
            "let (a, b) = (1, 2, 3)",
            "expected a tuple of 2 values, got (1, 2, 3)",
        ),
        ("t[2] = 1", "position 2 is outside a tuple of length 2"),
        ("t[-1] = 1", "position -1 is outside a tuple of length 2"),
        ("l[-1] = 1", "position -1 is outside a list of length 1"),
        (
            "for a, b in {1}:\n        x = a",
            "expected a tuple of 2 values, got 1",
        ),
        ("let n = 3\n    n.v = 1", "3 has no field `v`"),
        ("let n = Node[1]\n    n.w = 1", "`Node` has no variable `w`"),
        ("l[true] = 1", "a list position must be a number, not true"),
        ("l[0] = 2", "`l[0]` would become 2; its type is 0..1"),
        ("t[1] = 3", "`t[1]` would become 3; its type is bool"),
        ("o.x = 2", "`o.x` would become 2; its type is 0..1"),
        ("o.y = 1", "`o` has no field `y`"),
        ("x.y = 1", "0 has no field `y`"),
        (
            "m[Named[ana]] = 1\n    m[Node[1]] = 1",
            "Node[1] is not a key of this map",
        ),
        (
            "Node[1].v = 2",
            "`Node[1].v` would become 2; its type is 0..1",
        ),
    ];
    let mut wrong = Vec::new();
    for (body, want) in cases {
        let src = format!("{pre}action A:\n    {body}\n");
        let got = std::panic::catch_unwind(|| runtime_error(&src))
            .unwrap_or_else(|_| "(panicked)".into());
        if got != want {
            wrong.push(format!("{body}\n  want: {want}\n  got:  {got}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn fail_and_loops_over_pairs() {
    assert_eq!(
        runtime_error("var x: 0..3 = 0\naction A:\n    fail \"boom\"\n"),
        "boom"
    );
    let src = "var x: 0..3 = 0\naction A:\n    for a, b in {(1, true), (2, false)}:\n        if b:\n            x = a\n    x = x + 3\n";
    assert_eq!(runtime_error(src), "`x` would become 4; its type is 0..3");
    let src = "var x: 0..3 = any of {1, 2}\naction A:\n    x = x * 2\n";
    assert_eq!(runtime_error(src), "`x` would become 4; its type is 0..3");
}

/// Checks `src` and asserts that it hits no runtime error.
fn no_runtime_error(src: &str) {
    let reports =
        qedo_checker::check(src).unwrap_or_else(|_| panic!("model does not compile:\n{src}"));
    let out = qedo_checker::render(&reports[0]);
    assert!(out.contains("✓ no runtime errors"), "{out}");
}

#[test]
fn limits_are_inclusive() {
    let def = "def f(n: 0..300) = 0 if n == 0 else f(n - 1)\nvar x: 0..300 = 0\n";
    no_runtime_error(&format!(
        "{def}action A:\n    when x == 0\n    x = 1 + f(200)\n"
    ));
    assert_eq!(
        runtime_error(&format!("{def}action A:\n    x = f(201)\n")),
        "`f` calls itself too deeply"
    );
    no_runtime_error(
        "var b: bool = false\naction A:\n    when not b\n    b = len(0..1000000) > 5\n",
    );
    no_runtime_error(
        "type In = { v: 0..1 }\ntype Out = { i: In }\nvar o: Out = Out { i: In { v: 0 } }\naction A:\n    when o.i.v == 0\n    o.i.v = 1\n",
    );
    no_runtime_error(
        "var b: bool = false\naction A:\n    when not b\n    b = len(range(0, 1000000)) > 5 and len(powerset(0..15)) > 5\n",
    );
    no_runtime_error(
        "var b: bool = false\naction A:\n    when not b\n    b = len(powerset({1, 2, 3})) == 8 and {1, 3} in powerset({1, 2, 3}) and {} in powerset({1})\n    assert b, \"powerset\"\n",
    );
}
