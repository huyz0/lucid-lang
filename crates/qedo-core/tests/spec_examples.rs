//! Every ```qedo code block in the spec must parse without errors, so the
//! parser and `design/qedo-spec-v0.md` cannot drift apart silently.

use qedo_core::parse;

const SPEC: &str = include_str!("../../../design/qedo-spec-v0.md");

/// Blocks that are deliberately incomplete in the spec: placeholders such as
/// `<guards and statements>` or `...`, or a header shown without its body.
fn is_fragment(block: &str) -> bool {
    block.contains("<guards and statements>")
        || block.contains("\n        ...")
        || block.trim_end().ends_with(':')
}

fn qedo_blocks() -> Vec<(usize, String)> {
    let mut blocks = Vec::new();
    let mut current: Option<(usize, String)> = None;
    for (i, line) in SPEC.lines().enumerate() {
        match &mut current {
            None if line.trim_start() == "```qedo" => current = Some((i + 2, String::new())),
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
    assert!(qedo_blocks().len() >= 15);
}

#[test]
fn every_complete_spec_example_parses() {
    let mut failures = Vec::new();
    let mut parsed = 0;
    for (line, block) in qedo_blocks() {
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
    let fragments = qedo_blocks().iter().filter(|(_, b)| is_fragment(b)).count();
    assert!(
        fragments <= 3,
        "{fragments} spec blocks are skipped as fragments"
    );
}
