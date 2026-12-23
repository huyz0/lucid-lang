//! Operator precedence and expression forms (spec §3.2, §4).

use qedo_core::ast::sexpr;
use qedo_core::parse_expr;

#[track_caller]
fn check(src: &str, expected: &str) {
    let (e, diags) = parse_expr(src);
    assert!(diags.is_empty(), "{src}: {diags:?}");
    assert_eq!(sexpr(&e.unwrap()), expected, "parsing {src}");
}

#[track_caller]
fn rejects(src: &str, message_part: &str) {
    let (_, diags) = parse_expr(src);
    assert!(
        diags.iter().any(|d| d.message.contains(message_part)),
        "{src}: expected an error containing {message_part:?}, got {diags:?}"
    );
}

#[test]
fn arithmetic() {
    check("1 + 2 * 3", "(+ 1 (* 2 3))");
    check("(1 + 2) * 3", "(* (+ 1 2) 3)");
    check("a - b - c", "(- (- a b) c)");
    check("p.id mod N + 1", "(+ (mod (. p id) N) 1)");
    check("-x * 2", "(* (neg x) 2)");
    check("-5", "-5");
    check("a / b", "(/ a b)");
}

#[test]
fn boolean_levels() {
    check("not a and b", "(and (not a) b)");
    check("a or b and c", "(or a (and b c))");
    check("a and b implies c or d", "(implies (and a b) (or c d))");
    check("a implies b implies c", "(implies a (implies b c))");
    check("not x in S", "(not (in x S))");
    check("x not in S", "(not-in x S)");
    check("a + 1 == b", "(== (+ a 1) b)");
}

#[test]
fn comparisons_do_not_chain() {
    rejects("a < b < c", "do not chain");
    rejects("a == b == c", "do not chain");
}

#[test]
fn ranges_and_sets() {
    check("x in 1..N", "(in x (.. 1 N))");
    check("-8..8", "(.. -8 8)");
    check("0..N + 1", "(.. 0 (+ N 1))");
    check("a | b & c", "(| a (& b c))");
    check("a - {c}", "(- a (set c))");
    check("a subset of b", "(subset a b)");
    check("{}", "{}");
    check("{1, 2,}", "(set 1 2)");
    check("[]", "(list)");
    check("{a: 0, b: 3}", "(map a: 0 b: 3)");
    check("(ana, 3)", "(tuple ana 3)");
}

#[test]
fn conditional() {
    check("a if c else b", "(if c a b)");
    check("a if c else b if d else e", "(if c a (if d b e))");
    check("x + 1 if x < 3 else 0", "(if (< x 3) (+ x 1) 0)");
}

#[test]
fn postfix_and_calls() {
    check("Transfer[1].write", "(. ([] Transfer 1) write)");
    check("holder[left(me)]", "([] holder (call left me))");
    check("Data(n: 2)", "(call Data n: 2)");
    check(
        "Request(from: c, amount: a)",
        "(call Request from: c amount: a)",
    );
    check("with(got, k)", "(call with got k)");
    check(
        "Account { owner: ana, money: 5 }",
        "(record Account owner: ana money: 5)",
    );
}

#[test]
fn step_forms() {
    check("was light == green", "(== (was light) green)");
    check("balance <= was balance", "(<= balance (was balance))");
    check(
        "enabled ATM[1].Withdraw",
        "(enabled (. ([] ATM 1) Withdraw))",
    );
    check("p is at eat", "(is-at p eat)");
    check("t is done", "(is-done t)");
    check("election expired", "(expired election)");
    check(
        "last step is Server.Commit",
        "(last-step (. Server Commit))",
    );
}

#[test]
fn quantifiers() {
    check(
        "all t in Transfer: t is done",
        "(all [t in Transfer] (is-done t))",
    );
    check(
        "some x in S: x > 1 and x < 3",
        "(some [x in S] (and (> x 1) (< x 3)))",
    );
    check("map i in 1..N: 0", "(map-of [i in (.. 1 N)] 0)");
    check(
        "(count p in Phil: p is at eat) + 1",
        "(+ (count [p in Phil] (is-at p eat)) 1)",
    );
    check(
        "sum a in Accounts: a.money",
        "(sum [a in Accounts] (. a money))",
    );
    check("f(all x in S: P)", "(call f (all [x in S] P))");
    // `fold` can also be a name.
    check("fold + 1", "(+ fold 1)");
}

#[test]
fn quantifier_inside_larger_expression_needs_parentheses() {
    rejects("1 + fold t from 0 for x in S: t", "needs parentheses");
    rejects("fold t from 0 for x in S where t", "before the body");
    rejects("fold t from 0 x in S: t", "before the bound name");
    rejects("choose x, y in S: x == y", "");
    rejects("1 + count p in Phil: p is at eat", "needs parentheses");
    rejects("a and all x in S: P", "needs parentheses");
}

#[test]
fn comprehensions() {
    check(
        "{p.id for p in Phil if p is at eat}",
        "(set-for (. p id) [p in Phil] if (is-at p eat))",
    );
    check("[x * 2 for x in l]", "(list-for (* x 2) [x in l])");
    check("{k: 0 for k in Names}", "(map-for k: 0 [k in Names])");
    check(
        "[a if c else b for x in S]",
        "(list-for (if c a b) [x in S])",
    );
}

#[test]
fn temporal() {
    check("always x >= 0", "(always (>= x 0))");
    check(
        "always eventually light == green",
        "(always (eventually (== light green)))",
    );
    check("eventually always P", "(eventually (always P))");
    check("P leads to Q", "(leads-to P Q)");
    check("a and b until c", "(until (and a b) c)");
    check("P until Q until R", "(until P (until Q R))");
    check(
        "always possible (all t in T: t is done)",
        "(always (possible (all [t in T] (is-done t))))",
    );
    check("next x == 1", "(next (== x 1))");
    check("never (a and b)", "(never (and a b))");
    check(
        "for each p, q in Phil where p != q: never (p is at eat and q is at eat)",
        "(for-each [p q in Phil] where (!= p q) (never (and (is-at p eat) (is-at q eat))))",
    );
    check("conserved a + b", "(conserved (+ a b))");
    check("p and eventually q", "(and p (eventually q))");
}

#[test]
fn next_is_also_a_name() {
    check("next == 3", "(== next 3)");
    check("k <= Sender.next", "(<= k (. Sender next))");
    check("Data(n: next)", "(call Data n: next)");
    check("next - 1", "(- next 1)");
}

#[test]
fn event_patterns() {
    check(
        "a.Withdraw then a.Withdraw",
        "(then (. a Withdraw) (. a Withdraw))",
    );
    check(
        "t.start then u.write then t.write",
        "(then (then (. t start) (. u write)) (. t write))",
    );
    check("A then immediately B", "(then-immediately A B)");
    check("A then, without C, B", "(then-without C A B)");
    check("Client[1] sends Request", "(sends ([] Client 1) Request)");
    check(
        "Server receives Request(from: c)",
        "(receives Server (call Request from: c))",
    );
    check("never (A then B)", "(never (then A B))");
    check("[alice < 10] then B", "(then (list (< alice 10)) B)");
}

#[test]
fn errors_in_expressions() {
    rejects("any", "starting value");
    rejects("a +", "expected an expression");
    rejects("(a", "')'");
    rejects("p is eat", "after 'is'");
}
