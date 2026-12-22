//! A short notation for flow programs, and a runner that asks z3.
use lucid_flow::{program::Program, Meaning, Plan};
use serde_json::{json, Map, Value};
use std::{
    collections::BTreeMap,
    io::Write,
    process::{Command, Stdio},
};

fn operand(token: &str) -> Value {
    match token {
        "true" => json!(true),
        "false" => json!(false),
        "null" => json!({"null": true}),
        _ if token.parse::<i128>().is_ok() => json!({"int": token}),
        _ => json!(token),
    }
}

/// `reg = op operand...`, with a type or a field where the operation needs one.
/// `! 3` at the end names the block that handles a failure.
fn instr(line: usize, text: &str) -> Value {
    let (text, catch) = match text.split_once(" ! ") {
        Some((text, block)) => (text, Some(block.parse::<u32>().unwrap())),
        None => (text, None),
    };
    let words: Vec<_> = text.split_whitespace().collect();
    let (to, words) = match words.as_slice() {
        [to, "=", rest @ ..] => (Some(*to), rest),
        all => (None, all),
    };
    let args = |from: usize| words[from..].iter().map(|w| operand(w)).collect::<Vec<_>>();
    let op = words[0];
    let mut out = json!({"op": op, "line": line + 1});
    if let Some(to) = to {
        out["to"] = json!(to);
    }
    if let Some(block) = catch {
        out["catch"] = json!(block);
    }
    let rest = match op {
        "let" | "not" | "unique" | "escape" => json!({"value": operand(words[1])}),
        "return" if words.len() == 1 => json!({}),
        "return" => json!({"value": operand(words[1])}),
        "cast" => json!({"type": words[1], "value": operand(words[2])}),
        "get" => json!({"type": words[1], "of": operand(words[2]), "field": words[3]}),
        "put" => json!({
            "type": words[1], "of": operand(words[2]), "field": words[3], "value": operand(words[4])
        }),
        "at" => json!({"of": operand(words[1]), "field": words[2]}),
        "copy" => json!({"from": operand(words[1]), "of": operand(words[2])}),
        "new" | "object" | "either" | "mark" | "unreachable" => json!({}),
        "unknown" => json!({"type": words[1]}),
        "call" => json!({"function": words[1], "args": args(2)}),
        "lock" | "unlock" => json!({"of": operand(words[1])}),
        "fail" if words.len() == 1 => json!({}),
        "assume" | "fail" | "unsupported" => json!({"why": words[1..].join(" ")}),
        "jump" => json!({"to-block": words[1].parse::<u32>().unwrap()}),
        "branch" => json!({
            "if": operand(words[1]),
            "then": words[2].parse::<u32>().unwrap(),
            "else": words[3].parse::<u32>().unwrap()
        }),
        _ if op.contains("add") || op.contains("sub") || op.contains("mul") => {
            json!({"type": words[1], "args": args(2)})
        }
        _ => json!({"args": args(1)}),
    };
    let rest: Map<_, _> = rest.as_object().unwrap().clone();
    out.as_object_mut().unwrap().extend(rest);
    out
}

/// Functions start with `name(param:type ...) result`, blocks with `-`.
/// The first function is the entry method.
pub fn json(text: &str) -> Value {
    let mut functions = Map::new();
    let mut entry = None;
    let mut name = String::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some((head, result)) = line.split_once(") ") {
            let (id, params) = head.split_once('(').unwrap();
            let params: Vec<_> = params
                .split_whitespace()
                .map(|p| p.split_once(':').unwrap())
                .map(|(name, ty)| json!({"name": name, "type": ty}))
                .collect();
            name = id.into();
            entry.get_or_insert(name.clone());
            functions.insert(
                name.clone(),
                json!({"name": id, "file": format!("{id}.src"), "line": i + 1,
                       "params": params, "result": result, "blocks": []}),
            );
            continue;
        }
        let blocks = functions[&name]["blocks"].as_array_mut().unwrap();
        if line == "-" {
            blocks.push(json!([]));
        } else {
            let block = blocks.last_mut().unwrap().as_array_mut().unwrap();
            block.push(instr(i, line));
        }
    }
    json!({"lucid_flow": 1, "entry": entry, "functions": functions})
}

pub fn program(text: &str) -> Program {
    Program::parse(&json(text).to_string()).unwrap()
}

pub fn z3(smt: &str) -> String {
    let mut z3 = Command::new("z3");
    // The mutation job keeps the solver off PATH for the slower proof tests.
    if let Some(dir) = std::env::var_os("LUCID_TEST_SOLVER") {
        z3 = Command::new(std::path::Path::new(&dir).join("z3"));
    }
    let mut child = z3
        .args(["-in", "-T:20"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("these tests need z3 on PATH");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(smt.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    String::from_utf8(out.stdout).unwrap().trim().into()
}

pub fn fields(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

/// The first query that does not hold, or `proved`.
pub fn verdict(plan: &Plan) -> String {
    let smt: String = plan
        .queries
        .iter()
        .map(|q| format!("{}(reset)\n", q.smt))
        .collect();
    let answers = z3(&smt);
    assert_eq!(
        answers.lines().count(),
        plan.queries.len(),
        "{answers}\n{smt}"
    );
    for (q, answer) in plan.queries.iter().zip(answers.lines()) {
        let line = q.site.as_ref().map_or(0, |(_, line)| *line);
        match (answer, &q.meaning) {
            ("unsat", Meaning::Violation | Meaning::Unsupported(_)) => {}
            ("sat", Meaning::Witness) => {}
            ("unsat", Meaning::Witness) => return "never enabled".into(),
            ("sat", Meaning::Unsupported(why)) => return format!("unsupported: {why}"),
            ("sat", Meaning::Violation) if q.inexact => return format!("unknown {}", q.label),
            ("sat", Meaning::Violation) => return format!("wrong {} at {line}", q.label),
            _ => panic!("{}: {answer}\n{}", q.label, q.smt),
        }
    }
    "proved".into()
}

/// Prove the first function against the model's action `go`.
pub fn prove(model: &str, pairs: &[(&str, &str)], code: &str) -> String {
    match lucid_flow::plan(model, "go", &fields(pairs), &program(code)) {
        Ok(plan) => verdict(&plan),
        Err(e) => format!("error: {e}"),
    }
}
