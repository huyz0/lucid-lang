//! The agent skill in `skills/qedo` teaches Qedo to AI agents, so its
//! models must stay true to the checker:
//!
//! - every ```qedo block in its Markdown files is a complete model whose
//!   properties all hold (fragments use plain ``` blocks);
//! - every `examples/*.qed` file holds, except `*_bug.qed` files, which
//!   must fail on purpose;
//! - every relative link in its Markdown files points at a file that exists.

use std::fs;
use std::path::{Path, PathBuf};

fn skill_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills/qedo")
}

fn files(dir: &Path, ext: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in fs::read_dir(&d).expect("readable skill directory") {
            let path = entry.expect("directory entry").path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == ext) {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

/// The ```qedo blocks of a Markdown file, with the line each starts on.
fn qedo_blocks(md: &str) -> Vec<(usize, String)> {
    let mut blocks = Vec::new();
    let mut current: Option<(usize, String)> = None;
    for (i, line) in md.lines().enumerate() {
        match &mut current {
            None if line.trim() == "```qedo" => current = Some((i + 2, String::new())),
            Some(_) if line.trim() == "```" => blocks.push(current.take().unwrap()),
            Some((_, text)) => {
                text.push_str(line);
                text.push('\n');
            }
            None => {}
        }
    }
    blocks
}

/// `None` when every property of every sweep combination holds, else why not.
fn failure(src: &str) -> Option<String> {
    match qedo_checker::check(src) {
        Err(diags) => Some(
            diags
                .iter()
                .map(|d| d.render(src))
                .collect::<Vec<_>>()
                .join("\n"),
        ),
        Ok(reports) => reports
            .iter()
            .find(|r| !r.all_hold())
            .map(qedo_checker::render),
    }
}

#[test]
fn every_qedo_block_in_the_skill_holds() {
    let mut checked = 0;
    let mut problems = Vec::new();
    for path in files(&skill_dir(), "md") {
        let md = fs::read_to_string(&path).unwrap();
        for (line, block) in qedo_blocks(&md) {
            checked += 1;
            if let Some(why) = failure(&block) {
                problems.push(format!("{}:{line}:\n{why}", path.display()));
            }
        }
    }
    assert!(checked >= 5, "expected the skill to show complete models");
    assert!(problems.is_empty(), "{}", problems.join("\n\n"));
}

#[test]
fn skill_examples_hold_or_fail_as_named() {
    let examples = files(&skill_dir().join("examples"), "qed");
    assert!(examples.len() >= 5);
    for path in examples {
        let src = fs::read_to_string(&path).unwrap();
        let name = path.file_name().unwrap().to_string_lossy();
        if name.ends_with("_bug.qed") {
            let reports =
                qedo_checker::check(&src).unwrap_or_else(|_| panic!("{name} must compile"));
            assert!(
                reports.iter().any(|r| !r.all_hold()),
                "{name} should fail on purpose"
            );
        } else if let Some(why) = failure(&src) {
            panic!("{name} should hold:\n{why}");
        }
    }
}

#[test]
fn skill_links_point_at_files() {
    let dir = skill_dir();
    for path in files(&dir, "md") {
        let md = fs::read_to_string(&path).unwrap();
        let base = path.parent().unwrap();
        for target in md.split("](").skip(1).filter_map(|s| s.split(')').next()) {
            if target.contains("://") || target.starts_with('#') {
                continue;
            }
            // The site's build checks the part after `#`.
            let file = target.split('#').next().unwrap_or(target);
            assert!(
                base.join(file).exists(),
                "{} links to missing {target}",
                path.display()
            );
        }
    }
}
