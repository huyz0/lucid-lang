//! The JSON format translators print.
use lucid_flow::program::{Instr, Op, Operand, Program, Width};
use serde_json::{json, Value};

fn with(op: Value) -> Value {
    json!({"lucid_flow": 1, "entry": "f", "functions": {"f": {
        "name": "f", "file": "f.go", "line": 7,
        "params": [{"name": "self", "type": "ref"}], "result": "other",
        "blocks": [[op, {"op": "return"}]]
    }}})
}

fn parse(v: &Value) -> Result<Program, String> {
    Program::parse(&v.to_string())
}

fn first(op: Value) -> Result<Instr, String> {
    parse(&with(op)).map(|p| p.functions["f"].blocks[0][0].clone())
}

#[test]
fn a_program_keeps_its_names_and_lines() {
    let program = crate::support::program("go(self:ref k:u8) bool\n-\nassume x\nreturn k");
    assert_eq!(program.entry, "go");
    let f = &program.functions["go"];
    assert_eq!(
        (f.name.as_str(), f.file.as_str(), f.line, f.result.as_str()),
        ("go", "go.src", 1, "bool")
    );
    assert_eq!(f.atomic, None);
    assert_eq!(f.params[1].0, "k");
    assert_eq!(f.blocks[0][1].op, Op::Return(Operand::Reg("k".into())));
    assert_eq!(f.blocks[0][1].line, Some(4));
}

#[test]
fn types_have_the_ranges_of_the_host() {
    for (name, lo, hi) in [
        ("i8", -128, 127),
        ("u8", 0, 255),
        ("i16", -32768, 32767),
        ("u16", 0, 65535),
        ("i32", i128::from(i32::MIN), i128::from(i32::MAX)),
        ("u32", 0, i128::from(u32::MAX)),
        ("i64", i128::from(i64::MIN), i128::from(i64::MAX)),
        ("u64", 0, i128::from(u64::MAX)),
    ] {
        let float = false;
        assert_eq!(Width::parse(name), Some(Width { lo, hi, float }), "{name}");
    }
    let hi = 9_007_199_254_740_991;
    assert_eq!(
        Width::parse("num"),
        Some(Width {
            lo: -hi,
            hi,
            float: true
        })
    );
    for name in ["", "i", "i7", "x8", "i128", "é8"] {
        assert_eq!(Width::parse(name), None, "{name}");
    }
}

#[test]
fn operands_can_be_registers_numbers_and_constants() {
    let read = |v: Value| match first(json!({"op": "let", "to": "a", "value": v}))?.op {
        Op::Let(operand) => Ok::<_, String>(operand),
        op => panic!("{op:?}"),
    };
    assert_eq!(read(json!("b")), Ok(Operand::Reg("b".into())));
    assert_eq!(read(json!({"int": -5})), Ok(Operand::Int(-5)));
    assert_eq!(
        read(json!({"int": "18446744073709551615"})),
        Ok(Operand::Int(u64::MAX.into()))
    );
    assert_eq!(read(json!(true)), Ok(Operand::Bool(true)));
    assert_eq!(read(json!({"null": true})), Ok(Operand::Null));
    for v in [
        json!(5),
        json!(null),
        json!({"int": "x"}),
        json!({"int": 1.5}),
        json!({"int": 1, "null": true}),
        json!({"null": true, "x": 1}),
        json!({"float": 1}),
    ] {
        let why = format!("f: invalid operand {v}");
        assert_eq!(read(v), Err(why));
    }
}

#[test]
fn malformed_operations_are_named() {
    for (op, why) in [
        (json!({}), "expected a string in \"op\""),
        (json!({"op": "jmp"}), "unknown operation \"jmp\""),
        (
            json!({"op": "div-overflows"}),
            "unknown operation \"div-overflows\"",
        ),
        (json!({"op": "new"}), "\"new\" needs a register in \"to\""),
        (json!({"op": "new", "to": 1}), "invalid register in \"to\""),
        (json!({"op": "new", "to": "a", "line": "x"}), "invalid line"),
        (
            json!({"op": "new", "to": "a", "line": 4294967296_u64}),
            "invalid line",
        ),
        (
            json!({"op": "eq", "to": "a"}),
            "expected a list in \"args\"",
        ),
        (
            json!({"op": "eq", "to": "a", "args": ["a"]}),
            "expected two arguments",
        ),
        (
            json!({"op": "add", "to": "a", "args": ["a", "b"], "type": "ref"}),
            "unknown type \"ref\"",
        ),
        (
            json!({"op": "get", "to": "a", "of": "a", "field": "n", "type": "str"}),
            "unknown type \"str\"",
        ),
        (
            json!({"op": "get", "to": "a", "of": "a", "field": 1, "type": "i8"}),
            "expected a string in \"field\"",
        ),
        (
            json!({"op": "jump", "to-block": 0}),
            "block 0 must have one end",
        ),
        (
            json!({"op": "jump", "to-block": 1}),
            "invalid block in \"to-block\"",
        ),
        (
            json!({"op": "jump", "to-block": -1}),
            "invalid block in \"to-block\"",
        ),
        (
            json!({"op": "assume", "why": "x", "catch": 1}),
            "invalid block in \"catch\"",
        ),
        (
            json!({"op": "fail", "why": 1}),
            "expected a string in \"why\"",
        ),
        (json!({"op": "return"}), "block 0 must have one end"),
        (
            json!({"op": "fail", "why": "x"}),
            "block 0 must have one end",
        ),
        (
            json!({"op": "unsupported", "why": "x"}),
            "block 0 must have one end",
        ),
        (json!({"op": "unreachable"}), "block 0 must have one end"),
        (
            json!({"op": "branch", "if": true, "then": 0, "else": 0}),
            "block 0 must have one end",
        ),
    ] {
        assert_eq!(first(op.clone()).unwrap_err(), format!("f: {why}"), "{op}");
    }
    // A call may ignore the result, and a line may be missing.
    let call = first(json!({"op": "call", "function": "g", "args": []})).unwrap();
    assert_eq!((call.to, call.line), (None, None));
    assert_eq!(call.op, Op::Call("g".into(), vec![]));
}

#[test]
fn malformed_programs_are_rejected() {
    let good = with(json!({"op": "assume", "why": "x"}));
    assert!(parse(&good).is_ok());
    let changed = |path: &str, value: Value| {
        let mut v = good.clone();
        *v.pointer_mut(path).unwrap() = value;
        parse(&v).unwrap_err()
    };
    assert!(Program::parse("{").unwrap_err().starts_with("EOF"));
    assert_eq!(
        changed("/lucid_flow", json!(2)),
        "expected \"lucid_flow\": 1"
    );
    assert_eq!(changed("/functions", json!([])), "missing functions");
    assert_eq!(
        changed("/entry", json!("g")),
        "missing entry function \"g\""
    );
    assert_eq!(
        changed("/entry", json!(1)),
        "expected a string in \"entry\""
    );
    let mut listed = good.clone();
    listed["fields"] = json!([1]);
    assert_eq!(parse(&listed).unwrap_err(), "expected names in \"fields\"");
    listed["fields"] = json!("n");
    assert_eq!(parse(&listed).unwrap_err(), "expected a list in \"fields\"");
    let f = |key: &str, value| changed(&format!("/functions/f/{key}"), value);
    let receiver = "the entry method needs a receiver";
    assert_eq!(f("params", json!([])), receiver);
    assert_eq!(f("params/0/type", json!("i8")), receiver);
    assert_eq!(f("params/0/type", json!("x")), "f: unknown type \"x\"");
    assert_eq!(
        f("params/0/name", json!(1)),
        "f: expected a string in \"name\""
    );
    assert_eq!(f("line", json!(null)), "f: a function needs a line");
    assert_eq!(f("blocks", json!([])), "f: a function needs a block");
    assert_eq!(f("blocks/0", json!([])), "f: block 0 must have one end");
    assert_eq!(f("blocks/0", json!(1)), "f: expected a list of operations");
    assert_eq!(
        f("blocks/0", json!([{"op": "return"}, {"op": "return"}])),
        "f: block 0 must have one end"
    );
    assert_eq!(
        f("blocks/0", json!([{"op": "assume", "why": "x"}])),
        "f: block 0 must have one end"
    );
}
