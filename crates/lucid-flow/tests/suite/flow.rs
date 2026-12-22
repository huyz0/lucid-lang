use crate::support::{fields, json, program, prove, verdict};
use lucid_flow::{exec, plan, program::Program, spec::Kind, Meaning};
use serde_json::json;
use std::collections::BTreeMap;

const TAKE: &str = "model \"M\"
var n: 0..100 = 50
action go:
    when n >= 10
    n -= 10
check:
    deadlock off
";

fn take(code: &str) -> String {
    prove(TAKE, &[("n", "n")], code)
}

/// Prove `body`, which runs after the guard with `n` read as `a`.
fn after_guard(body: &str) -> String {
    take(&format!(
        "go(self:ref other:ref k:i32) bool
         -
         a = get i32 self n
         c = lt a 10
         branch c 1 2
         -
         return false
         -
         {body}"
    ))
}

/// Prove that the method sets `out` to `value`, given `n` in 10..1000 as `a`.
fn sets(value: &str, body: &str) -> String {
    let model = TAKE
        .replace("n -= 10", &format!("out = {value}"))
        .replace("action", "var out: -5000..5000 = 0\naction")
        .replace("0..100", "0..1000");
    prove(
        &model,
        &[("n", "n"), ("out", "out")],
        &format!(
            "go(self:ref) bool
             -
             a = get i32 self n
             c = lt a 10
             branch c 1 2
             -
             return false
             -
             {body}
             put i32 self out r
             return true"
        ),
    )
}

#[test]
fn a_matching_method_is_proved_and_each_mistake_is_found_at_its_line() {
    assert_eq!(
        after_guard("b = sub i32 a 10\n put i32 self n b\n return true"),
        "proved"
    );
    assert_eq!(
        after_guard("b = sub i32 a 9\n put i32 self n b\n return true"),
        "wrong update-2 at 10"
    );
    assert_eq!(after_guard("return true"), "wrong update-2 at 9");
    assert_eq!(
        after_guard("b = sub i32 a 10\n put i32 self n b\n return false"),
        "wrong guard-2 at 11"
    );
    let early = "go(self:ref) bool
        -
        a = get i32 self n
        put i32 self n 0
        c = lt a 10
        branch c 1 2
        -
        return false
        -
        b = sub i32 a 10
        put i32 self n b
        return true";
    assert_eq!(take(early), "wrong refusal-after-write-1 at 4");
}

#[test]
fn a_result_can_be_a_truth_value_an_error_or_neither() {
    let code = |result: &str, refuse: &str, accept: &str| {
        take(&format!(
            "go(self:ref) {result}
             -
             a = get i32 self n
             c = lt a 10
             branch c 1 2
             -
             {refuse}
             -
             b = sub i32 a 10
             put i32 self n b
             {accept}"
        ))
    };
    let object = "o = object\n return o";
    assert_eq!(code("error", object, "return null"), "proved");
    assert_eq!(code("error", "o = new\n return o", "return null"), "proved");
    assert_eq!(code("error", "return self", "return null"), "proved");
    assert_eq!(
        code("error", "return null", "return null"),
        "wrong guard-1 at 7"
    );
    assert_eq!(code("error", object, object), "wrong guard-2 at 13");
    assert_eq!(
        code("error", "o = unknown ref\n return o", "return null"),
        "unsupported: cannot tell whether the returned error is nil"
    );
    // The result says nothing, so only the state is compared.
    assert_eq!(code("other", "return", "return"), "proved");
    assert_eq!(code("bool", "return 0", "return 1"), "proved");
    assert_eq!(
        code("bool", "return null", "return true"),
        "unsupported: expected a truth value"
    );
    assert_eq!(code("bool", "fail low", "return true"), "proved");
    assert_eq!(
        code("bool", "return false", "fail late"),
        "wrong failure-2 at 11"
    );
}

#[test]
fn numbers_wrap_like_the_host_type() {
    for (value, body) in [
        ("n + 7", "r = add i32 a 7"),
        ("n - 7", "r = sub i32 a 7"),
        ("-3", "r = sub i32 4 7"),
        ("n - 5", "b = mul i32 -1 5\n r = add i32 a b"),
        ("n * -1", "r = mul i32 a -1"),
        // 250 + 10 is 4 in eight bits, and 100 + 100 is -56.
        ("4", "r = add u8 250 10"),
        ("-56", "r = add i8 100 100"),
        ("-128", "r = add i8 127 1"),
        ("127", "r = sub i8 -128 1"),
        ("255", "r = sub u8 0 1"),
        ("0", "r = add u8 255 1"),
        ("255", "r = add u8 254 1"),
        ("-56 if n == 100 else 0", "c = eq a 100\n branch c 3 4\n -\n b = add i8 a a\n r = cast i32 b\n jump 5\n -\n r = let 0\n jump 5\n -"),
        ("n - 256 if n > 127 and n < 256 else 0", "c = gt a 127\n d = lt a 256\n c = and c d\n branch c 3 4\n -\n r = cast i8 a\n jump 5\n -\n r = let 0\n jump 5\n -"),
        ("0", "r = cast u8 256"),
        ("-1", "r = cast i16 65535"),
        ("-1", "r = cast i32 4294967295"),
        ("-1", "r = cast i64 18446744073709551615"),
        ("0", "b = cast u64 -1\n r = add u64 b 1"),
        ("0", "b = cast u32 -1\n r = add u32 b 1"),
        ("0", "b = cast u16 -1\n r = add u16 b 1"),
        ("1", "b = cast u64 -1\n c = gt b 9223372036854775807\n r = let c"),
        // Too large for the prover's own numbers.
        ("0", "b = mul u64 9223372036854775807 9223372036854775807\n c = cast u64 170141183460469231731687303715884105727\n d = mul u64 c c\n e = sub u64 d d\n r = let e"),
    ] {
        assert_eq!(sets(value, body), "proved", "{value}: {body}");
    }
}

#[test]
fn overflow_tests_match_the_type() {
    for (value, body) in [
        (0, "c = add-overflows i8 100 27"),
        (1, "c = add-overflows i8 100 28"),
        (0, "c = sub-overflows i8 -100 28"),
        (1, "c = sub-overflows i8 -100 29"),
        (1, "c = mul-overflows u8 -1 1"),
        (0, "c = mul-overflows u8 51 5"),
        // `a` lies between 10 and 1000.
        (0, "c = add-overflows i32 a 1"),
        (1, "c = add-overflows i32 a 2147483647"),
        (1, "c = sub-overflows u16 5 a"),
    ] {
        assert_eq!(
            sets(&value.to_string(), &format!("{body}\n r = let c")),
            "proved",
            "{body}"
        );
    }
}

#[test]
fn comparisons_and_truth_values_have_their_usual_meaning() {
    for (value, body) in [
        ("1 if n == 11 else 0", "r = eq a 11"),
        ("1 if n != 11 else 0", "r = ne a 11"),
        ("1 if n < 11 else 0", "r = lt a 11"),
        ("1 if n <= 11 else 0", "r = le a 11"),
        ("1 if n > 11 else 0", "r = gt a 11"),
        ("1 if n >= 11 else 0", "r = ge a 11"),
        ("1", "r = lt 1 2"),
        ("0", "r = lt 2 2"),
        ("1", "r = le 2 2"),
        ("0", "r = le 3 2"),
        ("1", "r = gt 3 2"),
        ("0", "r = gt 2 2"),
        ("1", "r = ge 2 2"),
        ("0", "r = ge 1 2"),
        ("1", "r = eq -2 -2"),
        ("0", "r = eq 1 2"),
        ("1", "r = ne 1 2"),
        ("0", "r = ne 2 2"),
        ("1 if n > 11 else -1 if n < 11 else 0", "r = compare a 11"),
        ("1 if n <= 11 else 0", "c = gt a 11\n r = not c"),
        ("0", "r = not true"),
        ("1", "r = not false"),
        (
            "1 if n > 11 and n < 20 else 0",
            "c = gt a 11\n d = lt a 20\n r = and c d",
        ),
        (
            "1 if n > 20 or n < 12 else 0",
            "c = gt a 20\n d = lt a 12\n r = or c d",
        ),
        // Truth values stored as numbers, as in JVM bytecode.
        ("1", "r = eq true 1"),
        ("1 if n > 11 else 0", "c = gt a 11\n r = ne c 0"),
        ("1 if n > 11 else 0", "c = gt a 11\n r = eq c true"),
        (
            "0 if n == 11 else 1",
            "b = sub i32 a 11\n c = and b true\n r = let c",
        ),
        ("1", "r = eq null null"),
        ("1", "r = eq self self"),
        ("0", "r = eq self null"),
        ("0", "r = eq null self"),
        ("1", "o = object\n r = ne o null"),
        ("1", "o = object\n r = ne null o"),
        ("0", "o = new\n p = new\n r = eq o p"),
        ("0", "o = new\n p = unknown ref\n r = eq o p"),
        ("0", "o = new\n p = unknown ref\n r = eq p o"),
        ("0", "o = new\n r = eq o self"),
        ("0", "o = at self x\n p = at self y\n r = eq o p"),
        ("0", "o = at self x\n r = eq o self"),
    ] {
        assert_eq!(sets(value, body), "proved", "{value}: {body}");
    }
    // Two references of unknown origin may be equal or not.
    for body in [
        "o = unknown ref\n r = eq o self",
        "o = unknown ref\n r = eq o null",
        "o = unknown bool\n r = let o",
    ] {
        assert_eq!(sets("0", body), "unknown update-2", "{body}");
        assert_eq!(sets("1", body), "unknown update-2", "{body}");
    }
}

#[test]
fn memory_follows_addresses_and_new_objects() {
    for (value, body) in [
        // Writes through an address are writes to the field.
        (
            "7",
            "p = at self out\n put i32 p * 7\n r = get i32 self out",
        ),
        ("n", "p = at self n\n r = get i32 p *"),
        ("5", "o = new\n put i32 o n 5\n r = get i32 o n"),
        ("0", "o = new\n put i32 o m 5\n r = get i32 o n"),
        ("0", "o = new\n r = get bool o n"),
        ("1", "o = new\n p = get ref o n\n r = eq p null"),
        (
            "5",
            "o = new\n p = new\n put i32 o n 5\n put i32 p n 6\n r = get i32 o n",
        ),
        ("5", "o = at self x\n put i32 o y 5\n r = get i32 o y"),
        (
            "5",
            "o = at self x\n put i32 o y 5\n q = at self z\n put i32 q y 6\n r = get i32 o y",
        ),
        (
            "n",
            "o = new\n put ref o n self\n p = get ref o n\n r = get i32 p n",
        ),
        // A field the model does not describe keeps its value within a call.
        (
            "0",
            "b = get i32 self m\n d = get i32 self m\n r = sub i32 b d",
        ),
        ("1", "put bool self m 1\n r = get bool self m"),
        // A write elsewhere may change the same field of the receiver, but
        // not other fields.
        (
            "4",
            "o = unknown ref\n put i32 self m 4\n put i32 o k 5\n r = get i32 self m",
        ),
        (
            "4",
            "p = new\n o = unknown ref\n put i32 p m 4\n put i32 o m 5\n r = get i32 p m",
        ),
    ] {
        assert_eq!(sets(value, body), "proved", "{value}: {body}");
    }
    for (why, body) in [
        (
            "unknown update-2",
            "o = unknown ref\n put i32 self m 4\n put i32 o m 5\n r = get i32 self m",
        ),
        ("unknown update-2", "r = get i32 self m"),
        ("unknown update-2", "o = unknown ref\n r = get i32 o n"),
        ("wrong failure-2 at 9", "r = get i32 null n"),
        ("wrong failure-2 at 9", "r = at null n"),
        ("wrong failure-2 at 9", "put i32 null m 4\n r = let 4"),
        (
            "unsupported: a write to n through another reference may change the modeled state",
            "o = unknown ref\n put i32 o n 4\n r = let 4",
        ),
        (
            "unsupported: a write to n through another reference may change the modeled state",
            "o = object\n put i32 o n 4\n r = let 4",
        ),
        (
            "unsupported: a write to * through another reference may change the modeled state",
            "o = unknown ref\n p = at o n\n put i32 p * 4\n r = let 4",
        ),
        (
            "unsupported: a new object becomes reachable from outside the method",
            "o = new\n put ref self m o\n r = let 4",
        ),
        (
            "unsupported: a new object becomes reachable from outside the method",
            "o = new\n p = unknown ref\n put ref p m o\n r = let 4",
        ),
        (
            "unsupported: n is accessed with two types",
            "r = get i64 self n",
        ),
        (
            "unsupported: the type of n does not match the model",
            "r = get bool self n",
        ),
        ("unsupported: expected an object", "r = get i32 4 n"),
        ("unsupported: expected an object", "r = at 4 n"),
        (
            "unsupported: expected an object",
            "put i32 4 m 4\n r = let 4",
        ),
        (
            "unsupported: compares a number with an object",
            "r = eq self 4",
        ),
        (
            "unsupported: compares a number with an object",
            "r = eq 4 null",
        ),
        ("unsupported: expected a whole number", "r = add i32 null 4"),
        ("unsupported: register z has no value", "r = let z"),
    ] {
        assert_eq!(sets("4", body), why, "{body}");
    }
}

#[test]
fn nested_fields_and_truth_values_can_be_modeled() {
    let model = "model \"M\"
var n: 0..9 = 0
var lit: bool = false
action go:
    when not lit
    lit = true
    n = 3
check:
    deadlock off
";
    let names = [("n", "box.size"), ("lit", "on")];
    let code = |body: &str| {
        prove(
            model,
            &names,
            &format!(
                "go(self:ref) bool
                 -
                 c = get bool self on
                 branch c 1 2
                 -
                 return false
                 -
                 put bool self on 1
                 {body}
                 return true"
            ),
        )
    };
    assert_eq!(code("b = at self box\n put i32 b size 3"), "proved");
    assert_eq!(
        code("b = at self box\n put i32 b size 4"),
        "wrong update-2 at 10"
    );
    assert_eq!(
        code("b = at self size\n put i32 b box 3"),
        "wrong update-2 at 8"
    );
    assert_eq!(
        code("put ref self box null"),
        "unsupported: box is accessed as a whole, but the model uses box.size"
    );
    // `bo` is not a parent of `box.size`.
    assert_eq!(
        code("put ref self bo null\n b = at self box\n put i32 b size 3"),
        "proved"
    );
    assert_eq!(
        code("put i32 self on 1"),
        "unsupported: the type of on does not match the model"
    );
    assert_eq!(
        prove(model, &[("n", "x")], "go(self:ref) bool\n -\n return true"),
        "error: unmapped state lit"
    );
    assert_eq!(
        prove(
            model,
            &[("n", "x"), ("lit", "x")],
            "go(self:ref) bool\n -\n return true"
        ),
        "error: two variables use the field x"
    );
}

#[test]
fn calls_are_followed_into_their_own_registers() {
    let code = "go(self:ref) bool
        -
        a = get i32 self n
        c = call low a
        branch c 1 2
        -
        return false
        -
        call spend self 10
        return true
        low(x:i32) bool
        -
        a = let 10
        c = lt x a
        return c
        spend(b:ref by:i32) other
        -
        a = get i32 b n
        a = sub i32 a by
        put i32 b n a
        return";
    assert_eq!(take(code), "proved");
    assert_eq!(
        take(&code.replace("sub i32 a by", "sub i32 a 1")),
        "wrong update-2 at 20"
    );
    assert_eq!(
        take(&code.replace("call low a", "call low")),
        "unsupported: wrong number of arguments for low"
    );
    assert_eq!(
        take(&code.replace("call low", "call lower")),
        "unsupported: missing function lower"
    );
}

/// Calls nested `depth` deep below the entry method.
fn nested(depth: usize) -> String {
    let mut code = "go(self:ref) bool\n-\nr = call f1 self\nreturn r\n".to_owned();
    for i in 1..=depth {
        let last = i == depth;
        let body = if last {
            "a = get i32 s n\nc = lt a 10\nbranch c 1 2\n-\nreturn false\n-\nb = sub i32 a 10\nput i32 s n b\nreturn true".to_owned()
        } else {
            format!("r = call f{} s\nreturn r", i + 1)
        };
        code.push_str(&format!("f{i}(s:ref) bool\n-\n{body}\n"));
    }
    code
}

#[test]
fn long_methods_are_followed_up_to_fixed_limits() {
    assert_eq!(take(&nested(32)), "proved");
    assert_eq!(take(&nested(33)), "unsupported: calls nest too deeply");

    let looping = |times: u32| {
        sets(
            "n * 0",
            &format!(
                "i = let 0\n jump 3\n -\n c = lt i {times}\n branch c 4 5\n -\n i = add i32 i 1\n jump 3\n -\n r = let 0"
            ),
        )
    };
    // The test of the loop runs once more than its body.
    assert_eq!(looping(31), "proved");
    let unbounded = "unsupported: a loop that can run more than 32 times";
    assert_eq!(looping(32), unbounded);
    // Whether the loop goes on depends on an argument.
    assert_eq!(
        after_guard("i = let 0\n jump 3\n -\n c = lt i k\n branch c 4 5\n -\n i = add i32 i 1\n jump 3\n -\n b = sub i32 a 10\n put i32 self n b\n return true"),
        unbounded
    );
    // Going back is the `else` side of the branch.
    assert_eq!(
        after_guard("i = let 0\n jump 3\n -\n i = add i32 i 1\n c = ge i k\n branch c 4 3\n -\n b = sub i32 a 10\n put i32 self n b\n return true"),
        unbounded
    );

    let branches = |count: usize| {
        let mut code = "go(self:ref k:i32) bool\n".to_owned();
        for i in 0..count {
            let next = i + 1;
            code.push_str(&format!("-\nc = eq k {i}\nbranch c {next} {next}\n"));
        }
        code.push_str("-\nreturn true");
        exec::run(&program(&code), &BTreeMap::new()).map(|run| run.paths.len())
    };
    assert_eq!(branches(8), Ok(256));
    assert_eq!(branches(9), Ok(512));
    assert_eq!(branches(10), Err("the method has too many paths".into()));

    let long = "x = let 1\n".repeat(1000);
    let steps = |calls: usize| {
        let code = format!(
            "go(self:ref) bool\n-\n{}return true\nf() other\n-\n{long}return",
            "call f\n".repeat(calls)
        );
        exec::run(&program(&code), &BTreeMap::new()).map(|run| run.paths.len())
    };
    assert_eq!(steps(199), Ok(1));
    assert_eq!(steps(200), Err("the method is too long".into()));
}

#[test]
fn a_failure_continues_at_the_innermost_handler() {
    let code = |attempt: &str, handler: &str| {
        take(&format!(
            "go(self:ref) bool
             -
             {attempt}
             -
             {handler}
             attempt(s:ref) bool
             -
             a = get i32 s n
             c = lt a 10
             branch c 1 2
             -
             fail low
             -
             b = sub i32 a 10
             put i32 s n b
             return true"
        ))
    };
    let call = "call attempt self ! 1\n return true";
    assert_eq!(code(call, "return false"), "proved");
    assert_eq!(code(call, "return true"), "wrong guard-1 at 6");
    assert_eq!(
        code("call attempt self\n return true", "return false"),
        "proved",
        "a refused call may fail"
    );
    // Raised again, the failure keeps its first place.
    assert_eq!(code(call, "fail"), "proved");
    let late = "call attempt self ! 1\n fail late ! 1";
    assert_eq!(code(late, "return false"), "wrong guard-2 at 6");
    assert_eq!(code(late, "fail"), "wrong failure-2 at 4");
    assert_eq!(code(late, "fail other"), "wrong failure-2 at 6");
    assert_eq!(code("fail", "return false"), "wrong failure-1 at 3");
    // A null reference fails as well.
    let null = "a = get i32 null n ! 1\n return true";
    assert_eq!(code(null, "return false"), "wrong guard-1 at 6");
    // A handler that fails into itself never ends.
    assert_eq!(
        code("fail low ! 1", "fail ! 1"),
        "unsupported: a loop that can run more than 32 times"
    );
    // The handler sees the registers of its own call.
    let own = "a = let 7\n call attempt self ! 1\n return true";
    assert_eq!(code(own, "c = ne a 7\n return c"), "proved");
}

#[test]
fn tests_with_known_values_do_not_split_the_path() {
    // Loops with fixed bounds depend on this.
    for body in [
        "c = let true",
        "c = let false",
        "c = let 1",
        "c = let 0",
        "c = lt 1 2",
        "c = not true",
        "c = eq true 1",
        "c = eq false 1",
        "a = add i8 1 1\n c = gt a 2",
        "a = sub i8 -1 1\n c = eq a -2",
        "a = mul i8 3 2\n c = eq a 6",
        "a = add i8 127 1\n c = eq a -128",
        "a = cast u8 -1\n c = eq a 255",
        "c = add-overflows i8 127 1",
        "c = eq self null",
    ] {
        let code =
            format!("go(self:ref) bool\n-\n{body}\nbranch c 1 2\n-\nreturn true\n-\nreturn false");
        assert_eq!(run(&code).paths.len(), 1, "{body}");
    }
    let code = "go(self:ref k:i32) bool\n-\nc = eq k 1\nbranch c 1 2\n-\nreturn true\n-\nreturn 0";
    assert_eq!(run(code).paths.len(), 2);
}

fn run(code: &str) -> exec::Run {
    let bound = BTreeMap::from([("n".to_owned(), ("n".to_owned(), Kind::Int))]);
    exec::run(&program(code), &bound).unwrap()
}

#[test]
fn locks_show_whether_calls_can_interleave() {
    let atomic =
        |body: &str| run(&format!("go(self:ref k:i32) bool\n-\n{body}\nreturn true")).atomic;
    let held = |lock: &str| Some(format!("every access holds {lock}"));
    let read = "a = get i32 self n";
    let mu = "m = at self mu\n";
    assert_eq!(
        atomic(&format!("{mu}lock m\n{read}\nunlock m")),
        held("the lock mu")
    );
    assert_eq!(
        atomic(&format!("lock self\n{read}\nput i32 self n 4\nunlock self")),
        held("the lock of the receiver")
    );
    assert_eq!(atomic(read), None);
    assert_eq!(atomic("lock self"), None);
    assert_eq!(atomic(&format!("{read}\nlock self\n{read}")), None);
    assert_eq!(
        atomic(&format!("lock self\n{read}\nunlock self\n{read}")),
        None
    );
    // Released in between, so another call may run there.
    assert_eq!(
        atomic(&format!(
            "lock self\n{read}\nunlock self\nlock self\n{read}\nunlock self"
        )),
        None
    );
    // Taken twice, as JVM monitors allow, and never fully released.
    assert_eq!(
        atomic(&format!(
            "lock self\nlock self\n{read}\nunlock self\n{read}\nunlock self"
        )),
        held("the lock of the receiver")
    );
    // The outer lock is released first.
    assert_eq!(
        atomic(&format!(
            "{mu}lock m\nlock self\nunlock m\n{read}\nunlock self"
        )),
        held("the lock of the receiver")
    );
    // One path uses another lock, or none.
    let split = |then: &str, other: &str| {
        run(&format!(
            "go(self:ref k:i32) bool\n-\n{mu}c = eq k 0\nbranch c 1 2\n-\n{then}\nreturn true\n-\n{other}\nreturn true"
        ))
        .atomic
    };
    let (own, field) = (format!("lock self\n{read}"), format!("lock m\n{read}"));
    assert_eq!(split(&own, &own), held("the lock of the receiver"));
    assert_eq!(split(&own, &field), None);
    assert_eq!(split(&own, read), None);
    // An earlier section that does not touch the state changes nothing.
    assert_eq!(
        atomic(&format!("lock self\nunlock self\n{own}")),
        held("the lock of the receiver")
    );

    let unsupported = |body: &str| {
        run(&format!(
            "go(self:ref other:ref) bool\n-\n{body}\nreturn true"
        ))
        .paths
        .remove(0)
        .outcome
    };
    let because = |why: &str| exec::Outcome::Unsupported(why.into());
    assert_eq!(
        unsupported("unlock self"),
        because("releases a lock it does not hold")
    );
    assert_eq!(
        unsupported(&format!("{mu}lock self\nunlock m")),
        because("releases a lock it does not hold")
    );
    for op in ["lock", "unlock"] {
        for of in ["other", "o"] {
            assert_eq!(
                unsupported(&format!("o = new\n{op} {of}")),
                because("cannot tell which lock is used")
            );
        }
    }
}

#[test]
fn a_translator_can_say_why_calls_cannot_interleave() {
    let mut code = json("go(self:ref) bool\n-\na = get i32 self n\nreturn true");
    code["functions"]["go"]["atomic"] = json!("it does not wait");
    let bound = BTreeMap::from([("n".to_owned(), ("n".to_owned(), Kind::Int))]);
    let run = exec::run(&Program::parse(&code.to_string()).unwrap(), &bound).unwrap();
    assert_eq!(run.atomic.as_deref(), Some("it does not wait"));
}

fn assumptions(model: &str, code: &str) -> Vec<String> {
    let plan = plan(model, "go", &fields(&[("n", "n")]), &program(code)).unwrap();
    plan.assumptions.into_iter().collect()
}

#[test]
fn a_proof_lists_what_it_assumes() {
    let matching = "go(self:ref other:ref) bool
        -
        a = get i32 self n
        c = lt a 10
        branch c 1 2
        -
        return false
        -
        b = sub i32 a 10
        put i32 self n b
        return true";
    assert_eq!(assumptions(TAKE, matching), [""; 0]);
    let other = matching
        .replace(
            "b = sub",
            "assume logging changes nothing\n z = get i32 other k\n b = sub",
        )
        .replace("return false", "fail low")
        .replace(") bool", ") other");
    assert_eq!(
        assumptions(TAKE, &other),
        [
            "a call the model refuses may fail (low)",
            "logging changes nothing",
            "references the method follows are not null",
            "the result is not compared with the model",
        ]
    );
    let write = matching.replace("b = sub", "put i32 other k 4\n b = sub");
    assert_eq!(
        assumptions(TAKE, &write),
        ["references the method follows are not null"]
    );
    let known = matching.replace("b = sub", "o = object\n put i32 o k 4\n b = sub");
    assert_eq!(assumptions(TAKE, &known), [""; 0]);

    let model = TAKE.replace("action go:", "action go(k: 0..5):").replace(
        "check:",
        "expect \"reach\": possible n == 40\nexpect \"later\": n == 50 leads to n < 10\ncheck:",
    );
    let num = matching.replace("other:ref", "k:num").replace("i32", "num");
    assert_eq!(
        assumptions(&model, &num),
        [
            "callers pass a k the model allows",
            "k is a whole number within 2^53",
            "n starts as a whole number within 2^53",
            "property \"later\" is not used in this proof",
        ]
    );
}

#[test]
fn a_model_must_name_fields_that_exist() {
    let mut code = json("go(self:ref) other\n-\nreturn");
    let same = TAKE.replace("n -= 10", "n = n");
    let ask = |code: &serde_json::Value, field: &str| {
        let program = Program::parse(&code.to_string()).unwrap();
        plan(&same, "go", &fields(&[("n", field)]), &program).map(|p| verdict(&p))
    };
    assert_eq!(ask(&code, "m"), Ok("proved".into()));
    code["fields"] = json!(["k", "n"]);
    assert_eq!(ask(&code, "n"), Ok("proved".into()));
    assert_eq!(ask(&code, "n.len"), Ok("proved".into()));
    assert_eq!(ask(&code, "m"), Err("the type has no field m".into()));
}

#[test]
fn a_list_of_fields_can_name_the_parts_of_a_struct() {
    let mut code = json("go(self:ref) other\n-\nreturn");
    let same = TAKE.replace("n -= 10", "n = n");
    code["fields"] = json!(["state.n"]);
    let program = Program::parse(&code.to_string()).unwrap();
    let ask = |field| plan(&same, "go", &fields(&[("n", field)]), &program).map(|p| verdict(&p));
    assert_eq!(ask("state.n"), Ok("proved".into()));
    let missing = |field| Err(format!("the type has no field {field}"));
    assert_eq!(ask("state.m"), missing("state.m"));
    assert_eq!(ask("state"), missing("state"));
    assert_eq!(ask("state.nn"), missing("state.nn"));
}

#[test]
fn copies_of_a_struct_are_independent() {
    // Fields move with the struct, also the ones nobody read before.
    let nested = |body: &str| {
        let code = format!(
            "go(self:ref other:ref) bool
             -
             s = at self state
             {body}"
        );
        prove(TAKE, &[("n", "state.n")], &code)
    };
    let take = "a = get i32 t in.n
             c = lt a 10
             branch c 1 2
             -
             return false
             -
             b = sub i32 a 10
             put i32 t in.n b
             put i32 t in.k 7";
    let there = "t = new\n i = at t in\n copy s i";
    assert_eq!(
        nested(&format!("{there}\n {take}\n copy i s\n return true")),
        "proved"
    );
    assert_eq!(
        nested(&format!("{there}\n {take}\n return true")),
        "wrong update-2 at 16"
    );
    // A read before the copy gives the same value.
    let read = "x = get i32 s n\n";
    assert_eq!(
        nested(&format!("{read} {there}\n {take}\n copy i s\n return true")),
        "proved"
    );
    // The old contents of the target are gone.
    let sets = |body: &str| {
        after_guard(&format!(
            "t = new\n put i32 t n 90\n put i32 t k 1\n put i32 t in.n 80\n {body}
             put i32 self n r\n return true"
        ))
    };
    let copied = "u = new\n copy u t\n x = get i32 t n\n y = get i32 t in.n
             z = add i32 x y\n q = sub i32 a 10\n r = add i32 z q";
    assert_eq!(sets(copied), "proved");
    let outside = "u = new\n i = at t in\n copy u i\n x = get i32 t n\n q = sub i32 a 100
             r = add i32 x q";
    assert_eq!(sets(outside), "proved");
    let similar = "u = new\n i = at t i\n copy u i\n x = get i32 t in.n\n q = sub i32 a 90
             r = add i32 x q";
    assert_eq!(sets(similar), "proved");
}

#[test]
fn a_copy_of_the_whole_object_reaches_the_model() {
    let code = |body: &str| {
        take(&format!(
            "go(self:ref other:ref) bool
             -
             t = new
             copy self t
             a = get i32 t n
             c = lt a 10
             branch c 1 2
             -
             return false
             -
             b = sub i32 a 10
             {body}
             return true"
        ))
    };
    assert_eq!(code("put i32 t n b\n copy t self"), "proved");
    assert_eq!(code("copy t self"), "wrong update-2 at 12");
    // A new object has zero in its fields.
    assert_eq!(code("t = new\n copy t self"), "wrong update-2 at 13");
    assert_eq!(
        code("copy other t\n copy t self"),
        "unsupported: n is overwritten with an unknown value"
    );
    assert_eq!(
        code("copy other self"),
        "unsupported: n is overwritten with an unknown value"
    );
    assert_eq!(
        code("copy t other"),
        "unsupported: a struct is copied through another reference"
    );
    assert_eq!(
        code("u = new\n put ref t child u\n copy t self"),
        "unsupported: a new object becomes reachable from outside the method"
    );
    assert_eq!(code("copy null t"), "wrong failure-2 at 12");
    assert_eq!(code("copy t null"), "wrong failure-2 at 12");
    assert_eq!(code("copy b t"), "unsupported: expected an object");
    assert_eq!(code("copy t b"), "unsupported: expected an object");
}

#[test]
fn copied_booleans_and_addresses_keep_their_type() {
    let model = "model \"M\"
var lit: bool = false
action go:
    lit = true
check:
    deadlock off
";
    let ask = |body: &str| {
        let code = format!("go(self:ref) other\n-\nt = new\ncopy self t\n{body}\nreturn");
        prove(model, &[("lit", "on")], &code)
    };
    assert_eq!(ask("put bool t on true\ncopy t self"), "proved");
    assert_eq!(ask("copy t self"), "wrong update-1 at 5");
    assert_eq!(ask("u = new\ncopy u self"), "wrong update-1 at 6");
    // A copy of an address points to the same field.
    let address = "p = at self on\nput ref t p p\nu = new\ncopy t u\nq = get ref u p
put bool q * true";
    assert_eq!(ask(address), "proved");
}

#[test]
fn unknown_parts_stay_unknown_when_copied() {
    let ask = |body: &str| {
        after_guard(&format!(
            "t = new\n copy other t\n u = new\n v = at u in\n {body}
             b = sub i32 a 10\n b = add i32 b x\n put i32 self n b\n return true"
        ))
    };
    assert_eq!(ask("x = get i32 t k"), "unknown update-2");
    assert_eq!(ask("copy t v\n x = get i32 u in.k"), "unknown update-2");
    assert_eq!(ask("copy t v\n x = get i32 u k"), "proved");
    assert_eq!(
        ask("w = at t deep\n copy w v\n x = get i32 v k"),
        "unknown update-2"
    );
    // Two reads of one field agree, and a known part stays known.
    assert_eq!(
        ask("y = get i32 t k\n z = get i32 t k\n x = sub i32 y z"),
        "proved"
    );
    assert_eq!(ask("put i32 t k 0\n copy t v\n x = get i32 v k"), "proved");
    // A new struct hides nothing.
    assert_eq!(ask("copy u t\n x = get i32 t k"), "proved");
}

#[test]
fn a_unique_reference_never_reaches_the_receiver() {
    let write = |to: &str| {
        after_guard(&format!(
            "u = unique {to}\n put i32 u n 3\n x = get i32 u k\n b = sub i32 a 10
             put i32 self n b\n return true"
        ))
    };
    assert_eq!(write("other"), "proved");
    // A known address stays the same.
    assert_eq!(write("self"), "proved");
    let last = "b = sub i32 a 10\n put i32 self n b\n u = unique self\n put i32 u n 3
             return true";
    assert_eq!(after_guard(last), "wrong update-2 at 12");
    let read = "u = unique other\n x = get i32 u n\n put i32 self n x\n return true";
    assert_eq!(after_guard(read), "unknown update-2");
    let two = "u = unique other\n v = unique other\n put i32 u k 1\n x = get i32 v k
             b = sub i32 a 9\n b = sub i32 b x\n put i32 self n b\n return true";
    assert_eq!(after_guard(two), "unknown update-2");
}

#[test]
fn escaped_objects_can_change_at_any_time() {
    let ask = |body: &str| {
        after_guard(&format!(
            "t = new\n u = new\n put i32 u k 0\n put ref t in u\n {body}
             b = sub i32 a 10\n b = add i32 b x\n put i32 self n b\n return true"
        ))
    };
    assert_eq!(ask("x = get i32 u k"), "proved");
    let unknown = "unknown update-2";
    assert_eq!(ask("r = escape u\n x = get i32 u k"), unknown);
    // Everything the object refers to escapes too, even by a cycle.
    assert_eq!(ask("r = escape t\n x = get i32 u k"), unknown);
    assert_eq!(
        ask("put ref u out t\n r = escape t\n x = get i32 u k"),
        unknown
    );
    assert_eq!(ask("r = escape u\n x = get i32 t k"), "proved");
    // So does what is stored in it later, and a write to it is not kept.
    assert_eq!(
        ask("w = new\n r = escape w\n put ref w in u\n x = get i32 u k"),
        unknown
    );
    assert_eq!(
        ask("r = escape u\n put i32 u k 0\n x = get i32 u k"),
        unknown
    );
    // The result is an object, and other values stay the same.
    assert_eq!(ask("r = escape u\n x = get i32 r k"), unknown);
    assert_eq!(ask("x = escape 0"), "proved");
    let copied = "unsupported: copies a struct that other code can change";
    assert_eq!(ask("r = escape u\n copy u t\n x = let 0"), copied);
    assert_eq!(ask("r = escape u\n copy t u\n x = let 0"), copied);
}

#[test]
fn the_receiver_cannot_escape() {
    let refused = "unsupported: other code gets a reference to the object";
    let ask = |body: &str| after_guard(&format!("{body}\n return true"));
    assert_eq!(ask("r = escape self"), refused);
    assert_eq!(ask("t = new\n put ref t in self\n r = escape t"), refused);
    assert_eq!(ask("t = new\n r = escape t\n put ref t in self"), refused);
}

#[test]
fn both_kinds_of_build_must_be_right() {
    let either = |then: &str| {
        after_guard(&format!(
            "b = sub i32 a 10\n put i32 self n b\n d = either\n branch d 3 4
             -
             {then}
             -
             return true"
        ))
    };
    assert_eq!(either("return true"), "proved");
    assert_eq!(either("fail overflow"), "wrong failure-2 at 14");
}

#[test]
fn unreachable_code_is_left_out() {
    let code = |last: &str| {
        take(&format!(
            "go(self:ref k:i32) bool
             -
             a = get i32 self n
             c = lt a 10
             branch c 1 2
             -
             return false
             -
             d = lt a 0
             branch d 3 4
             -
             {last}
             -
             b = sub i32 a 10
             put i32 self n b
             return true"
        ))
    };
    assert_eq!(code("unreachable"), "proved");
}

#[test]
fn a_mark_names_the_line_that_chose_the_result() {
    let code = |body: &str| after_guard(&format!("{body}\n jump 3\n -\n return r"));
    assert_eq!(code("r = let true"), "wrong update-2 at 12");
    assert_eq!(code("mark\n r = let true"), "wrong update-2 at 9");
    // A failure has a line of its own.
    let fails = "mark\n assume x\n fail x";
    assert_eq!(after_guard(fails), "wrong failure-2 at 11");
}

#[test]
fn javascript_numbers_must_stay_exact() {
    let code = |body: &str| {
        prove(
            &TAKE.replace("n -= 10", "n = 0"),
            &[("n", "n")],
            &format!(
                "go(self:ref) bool
                 -
                 a = get num self n
                 c = lt a 10
                 branch c 1 2
                 -
                 return false
                 -
                 {body}
                 put num self n 0
                 return true"
            ),
        )
    };
    assert_eq!(code("b = add num a 1"), "proved");
    assert_eq!(code("b = add num 9007199254740990 1"), "proved");
    assert_eq!(
        code("b = add num 9007199254740991 1"),
        "wrong precision-2 at 11"
    );
    assert_eq!(code("b = sub num -9007199254740990 1"), "proved");
    assert_eq!(
        code("b = sub num -9007199254740991 1"),
        "wrong precision-2 at 11"
    );
    // An unknown number may be rounded, so nothing is known about the sum.
    assert_eq!(code("x = unknown num\n b = add num x 1"), "proved");
    let same = "x = unknown num\n b = add num x 1\n b = sub num b x
                 d = eq b 1\n branch d 4 3\n -\n return true\n -";
    assert_eq!(code(same), "unknown update-3");
}

const ADD: &str = "model \"M\"
const N = 3
var n: 0..N = 0
action go(k: 0..N, fast: bool):
    when n + k <= N and not fast
    n += k
expect \"fits\": always n <= N
assume N >= 0
check:
    N in 1..3
    deadlock off
";

#[test]
fn parameters_match_by_name_and_a_swept_constant_stands_for_any_size() {
    let code = "go(self:ref k:u8 fast:bool rest:i32) bool
        -
        branch fast 1 2
        -
        return false
        -
        lim = get i32 self limit
        a = get u8 self n
        b = add u8 a k
        c = gt b 200
        branch c 1 3
        -
        put u8 self n b
        return true";
    let names = [("n", "n")];
    // The code uses 200 where the model allows any size.
    assert_eq!(prove(ADD, &names, code), "wrong guard-2 at 5");
    let fixed = ADD.replace("N >= 0", "N == 200");
    // 200 + 100 wraps around in eight bits.
    assert_eq!(prove(&fixed, &names, code), "wrong guard-3 at 14");
    let wide = |text: &str| text.replace("u8", "u16");
    assert_eq!(prove(&fixed, &names, &wide(code)), "proved");

    let program = program(&wide(code));
    let plan = plan(&fixed, "go", &fields(&names), &program).unwrap();
    let last = plan.queries.last().unwrap();
    assert_eq!(
        last.symbols,
        [
            "const_N",
            "pre_n",
            "arg_fast",
            "arg_k",
            "arg_rest",
            "expected_n",
            "actual_n"
        ]
    );
    assert_eq!(plan.queries[0].label, "initial-domain");
    assert_eq!(plan.queries[1].meaning, Meaning::Witness);
    assert_eq!(verdict(&plan), "proved");

    assert_eq!(
        prove(&fixed, &names, &wide(code).replace("k:u16", "j:u16")),
        "error: go has no parameter named k"
    );
    assert_eq!(
        prove(&fixed, &names, &wide(code).replace("k:u16", "k:ref")),
        "error: parameter k has a different type"
    );
    assert_eq!(
        prove(&fixed, &names, &wide(code).replace("fast:bool", "fast:i32")),
        "error: parameter fast has a different type"
    );
    assert_eq!(
        prove(&fixed, &names, &wide(code).replace("k:u16", "k:bool")),
        "error: parameter k has a different type"
    );
}

#[test]
fn boolean_state_appears_as_such_in_a_counterexample() {
    let model = "model \"M\"
var lit: bool = false
action go:
    lit = true
check:
    deadlock off
";
    let names = [("lit", "on")];
    let code = "go(self:ref) other\n-\nput bool self on false\nreturn";
    assert_eq!(prove(model, &names, code), "wrong update-1 at 3");
    let right = code.replace("on false", "on true");
    assert_eq!(prove(model, &names, &right), "proved");
}
