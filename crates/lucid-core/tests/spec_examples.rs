//! Every ```lucid code block in the spec must parse without errors, so the
//! parser and `design/lucid-spec-v0.md` cannot drift apart silently.

use lucid_core::parse;

const SPEC: &str = include_str!("../../../design/lucid-spec-v0.md");

/// Blocks that are deliberately incomplete in the spec: placeholders such as
/// `<guards and statements>` or `...`, or a header shown without its body.
fn is_fragment(block: &str) -> bool {
    block.contains("<guards and statements>")
        || block.contains("\n        ...")
        || block.trim_end().ends_with(':')
}

fn lucid_blocks() -> Vec<(usize, String)> {
    let mut blocks = Vec::new();
    let mut current: Option<(usize, String)> = None;
    for (i, line) in SPEC.lines().enumerate() {
        match &mut current {
            None if line.trim_start() == "```lucid" => current = Some((i + 2, String::new())),
            Some(_) if line.trim_start() == "```" => blocks.push(current.take().unwrap()),
            Some((_, text)) => {
                text.push_str(line);
                text.push('\n');
            }
            None => {}
        }
    }
    blocks
}

#[test]
fn spec_has_examples() {
    assert!(lucid_blocks().len() >= 15);
}

#[test]
fn every_complete_spec_example_parses() {
    let mut failures = Vec::new();
    let mut parsed = 0;
    for (line, block) in lucid_blocks() {
        if is_fragment(&block) {
            continue;
        }
        let result = parse(&block);
        parsed += 1;
        if result.has_errors() {
            let rendered: Vec<String> = result
                .diagnostics
                .iter()
                .map(|d| d.render(&block))
                .collect();
            failures.push(format!(
                "spec block at line {line}:\n{}\n{}",
                block,
                rendered.join("\n")
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
    assert!(parsed >= 15, "only {parsed} blocks parsed");
}

#[test]
fn fragments_are_few() {
    let fragments = lucid_blocks()
        .iter()
        .filter(|(_, b)| is_fragment(b))
        .count();
    assert!(
        fragments <= 3,
        "{fragments} spec blocks are skipped as fragments"
    );
}
