//! The end of the output of `qedo induct`: what was checked, what is not
//! certain, and what to do next.

use qedo_core::ast;
use qedo_induct::{Found, Outcome, Searched, Verdict, NO_DEADLOCK, NO_FAILURE};
use std::time::Duration;

/// The largest number that `--max-size` takes.
pub(super) const LARGEST: i64 = 8;

/// How many rules had each kind of result. `good` ones are proved, or hold in
/// all runs that were looked at.
#[derive(Default)]
struct Counts {
    good: usize,
    broken: usize,
    unsure: usize,
    left_out: usize,
}

impl Counts {
    fn not_covered(&self) -> Option<String> {
        let them = match self.left_out {
            0 => return None,
            1 => "it",
            _ => "them",
        };
        let rules = rules(self.left_out);
        Some(format!(
            "Not covered: {rules}. This result says nothing about {them}."
        ))
    }
}

/// The command and its options, to suggest others.
pub(super) struct Asked<'a> {
    pub path: &'a str,
    /// What `check:` sweeps, as the model writes it.
    pub sizes: Vec<String>,
    /// The time for one question, in milliseconds.
    pub timeout: u32,
}

/// The sweeps of the `check:` block, such as `N in 1..3`.
pub(super) fn sizes(src: &str, model: &ast::Model) -> Vec<String> {
    let mut sizes = vec![];
    for item in &model.items {
        let ast::ItemKind::Check(items) = &item.kind else {
            continue;
        };
        for item in items {
            match item {
                ast::CheckItem::Sweep { name, domain, .. } if name.name != "int" => {
                    let text = src.get(domain.span.start as usize..domain.span.end as usize);
                    let words: Vec<_> = text.unwrap_or_default().split_whitespace().collect();
                    sizes.push(format!("{} in {}", name.name, words.join(" ")));
                }
                _ => {}
            }
        }
    }
    sizes
}

fn rules(n: usize) -> String {
    match n {
        1 => "1 rule".into(),
        n => format!("{n} rules"),
    }
}

pub(super) fn count_steps(n: usize) -> String {
    match n {
        1 => "1 step".into(),
        n => format!("{n} steps"),
    }
}

/// The path as a shell reads it.
fn quoted(path: &str) -> String {
    let plain = |c: char| c.is_alphanumeric() || "/._-+@:,%=".contains(c);
    match path.chars().all(plain) {
        true => path.into(),
        false => format!("'{}'", path.replace('\'', r"'\''")),
    }
}

impl Asked<'_> {
    /// The next command to try, with these options of `qedo induct`.
    fn induct(&self, options: &str) -> String {
        format!("`qedo induct {options}{}`", quoted(self.path))
    }

    /// What `qedo check` does with the model.
    fn check(&self) -> String {
        let command = format!("`qedo check {}` tries every state", quoted(self.path));
        match self.sizes.as_slice() {
            [] => format!("{command} of this size"),
            sizes => format!("{command} for {}", sizes.join(" and ")),
        }
    }

    fn more_sizes(&self) -> &'static str {
        match self.sizes.as_slice() {
            [] => "",
            _ => " To try more sizes, make the range under `check:` larger.",
        }
    }

    /// What to do about `UNKNOWN`, with these other options.
    fn more_time(&self, options: &str) -> String {
        let time = self.timeout.saturating_mul(4);
        let command = self.induct(&format!("{options}--timeout-ms {time} "));
        format!("If `UNKNOWN` says that there was no time or no answer, try {command}.")
    }
}

fn text(summary: &[String], next: &[String]) -> String {
    let mut out = "\nSummary\n".to_owned();
    for line in summary {
        out += &format!("  {line}\n");
    }
    if !next.is_empty() {
        out += "Next steps\n";
    }
    for line in next {
        out += &format!("  - {line}\n");
    }
    out
}

/// What a proof for `swept` constants says. `size` is the largest size that
/// the search for examples tried, and `constant` one that could be swept.
pub(super) fn proof(
    asked: &Asked,
    outcomes: &[Outcome],
    swept: &[String],
    size: i64,
    constant: Option<&str>,
) -> String {
    let mut counts = Counts::default();
    let (mut example, mut no_answer, mut own) = (false, false, false);
    for Outcome { name, verdict } in outcomes {
        match verdict {
            Verdict::Proved => counts.good += 1,
            Verdict::Broken(_) => counts.broken += 1,
            Verdict::Skipped(_) => counts.left_out += 1,
            Verdict::NotInductive(_) | Verdict::Unknown(_) => {
                counts.unsure += 1;
                own |= name != NO_FAILURE && name != NO_DEADLOCK;
                example |= matches!(verdict, Verdict::NotInductive(_));
                no_answer |= matches!(verdict, Verdict::Unknown(_));
            }
        }
    }
    let sizes = match swept {
        [] => "this size".to_owned(),
        swept => format!("every {}", swept.join(" and ")),
    };
    let mut summary = vec![match counts.good + counts.broken + counts.unsure {
        0 => "Nothing was checked.".to_owned(),
        _ => format!(
            "Checked for {sizes}: is each rule true at the start, and still true after any step?"
        ),
    }];
    if counts.good > 0 {
        summary.push(format!(
            "Proved: {}, for runs of any length.",
            rules(counts.good)
        ));
    }
    let safe = |o: &Outcome| o.name != NO_FAILURE || o.verdict == Verdict::Proved;
    let failures = !outcomes.iter().all(safe);
    if counts.good > 0 && failures {
        summary.push(format!(
            "  `{NO_FAILURE}` is not proved, so this counts only for runs without a runtime error."
        ));
    }
    if counts.broken > 0 {
        summary.push(format!(
            "Broken: {}. The checker confirms the start that is shown.",
            rules(counts.broken)
        ));
    }
    if counts.unsure > 0 {
        summary.push(format!(
            "Not sure: {}. There is no proof, but no real run that goes wrong was found either.",
            rules(counts.unsure)
        ));
    }
    summary.extend(counts.not_covered());
    let mut next = vec![];
    if counts.broken > 0 {
        next.push("Correct the model or the rule that is broken.".to_owned());
    }
    if counts.unsure > 0 {
        next.push(format!(
            "{}. If something can go wrong there, it shows the run.{}",
            asked.check(),
            asked.more_sizes()
        ));
        if own {
            next.push(format!(
                "{} looks at short runs only. Try it if the check takes too long.",
                asked.induct("--steps 8 ")
            ));
        }
    }
    if example {
        next.push(
            "If no mistake turns up, the state that is shown may never occur. Add a rule that \
             excludes it, and run this command again."
                .to_owned(),
        );
    }
    if no_answer {
        let mut line = asked.more_time("");
        if size < LARGEST {
            let larger = format!("--max-size {} ", (size + 2).min(LARGEST));
            line += &format!(
                " If it says that no example was found, try {}.",
                asked.induct(&larger)
            );
        }
        next.push(line);
    }
    if counts.unsure == 0 && counts.left_out > 0 {
        next.push(format!(
            "{}, and covers more kinds of rules.{}",
            asked.check(),
            asked.more_sizes()
        ));
    }
    if let (true, [], Some(name)) = (counts.good > 0, swept, constant) {
        next.push(format!(
            "To prove more than this size, sweep a constant under `check:`, such as \
             `{name} in 1..3`. The proof is then for every `{name}`."
        ));
    }
    text(&summary, &next)
}

/// What a search through runs of at most `most` steps says. It stops after
/// `time`.
pub(super) fn search(asked: &Asked, found: &[Searched], most: usize, time: Duration) -> String {
    let mut counts = Counts::default();
    for rule in found {
        *match &rule.found {
            Found::Broken { .. } => &mut counts.broken,
            Found::Nothing => &mut counts.good,
            Found::Unknown { .. } => &mut counts.unsure,
            Found::Skipped(_) => &mut counts.left_out,
        } += 1;
    }
    let sizes = match asked.sizes.as_slice() {
        [] => "this size".to_owned(),
        sizes => sizes.join(" and "),
    };
    let mut summary = vec![match counts.good + counts.broken + counts.unsure {
        0 => "Nothing was checked.".to_owned(),
        _ => format!(
            "Checked for {sizes}: does a run of at most {} break a rule?",
            count_steps(most)
        ),
    }];
    if counts.broken > 0 {
        summary.push(format!(
            "Broken: {}. The checker confirms each step of the run that is shown.",
            rules(counts.broken)
        ));
    }
    if counts.good > 0 {
        summary.push(format!(
            "Holds so far: {}. This is not a proof, because a longer run may still break it.",
            rules(counts.good)
        ));
    }
    if counts.unsure > 0 {
        summary.push(format!(
            "Not sure: {}. No real run that goes wrong was found, but some runs were not decided.",
            rules(counts.unsure)
        ));
    }
    summary.extend(counts.not_covered());
    let mut next = vec![];
    if counts.broken > 0 {
        next.push(
            "Look at the last step of the run, then correct the model or the rule.".to_owned(),
        );
    }
    if counts.unsure > 0 {
        let more = time.as_secs().saturating_mul(4).max(60);
        next.push(asked.more_time(&format!("--steps {most} --time-limit {more}s ")));
    }
    if counts.good > 0 {
        let longer = format!("--steps {} ", most.saturating_mul(2).max(1));
        next.push(format!(
            "{} looks for a proof for runs of any length, and {} looks at longer runs.",
            asked.induct(""),
            asked.induct(&longer)
        ));
    }
    if counts.good + counts.unsure + counts.left_out > 0 {
        next.push(format!(
            "{}, however long the run, and covers more kinds of rules.{}",
            asked.check(),
            asked.more_sizes()
        ));
    }
    text(&summary, &next)
}

/// What to say when the command cannot read the model.
pub(super) fn nothing(asked: &Asked) -> String {
    format!(
        "Nothing was checked, so this says nothing about the rules.\n{}, and covers more kinds \
         of models.",
        asked.check()
    )
}

/// What to say when the solver or a file does not work.
pub(super) fn failed(error: &std::io::Error) -> String {
    let error = error.to_string();
    let solver = match error.starts_with("z3: ") {
        true => " `qedo induct` needs the solver Z3. Check it with `z3 --version`.",
        false => "",
    };
    format!(
        "ERROR {error}\nThe command stopped early, so nothing is known about the rules.{solver}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use qedo_induct::{Example, Run};
    use std::collections::BTreeMap;

    fn asked(sizes: &[&str]) -> Asked<'static> {
        Asked {
            path: "my models/a.qed",
            sizes: sizes.iter().map(|s| s.to_string()).collect(),
            timeout: 10_000,
        }
    }

    fn outcome(name: &str, verdict: Verdict) -> Outcome {
        let name = name.into();
        Outcome { name, verdict }
    }

    fn unknown() -> Verdict {
        Verdict::Unknown("no answer".into())
    }

    fn example() -> Example {
        Example {
            sizes: BTreeMap::new(),
            before: vec![],
            step: None,
            error: None,
        }
    }

    fn lines(text: &str) -> Vec<&str> {
        text.lines().collect()
    }

    const CHECKED: &str =
        "  Checked for every N: is each rule true at the start, and still true after any step?";

    #[test]
    fn everything_is_proved() {
        let one = [outcome("r", Verdict::Proved)];
        let swept = ["N".to_owned()];
        let text = proof(&asked(&["N in 1..3"]), &one, &swept, 3, Some("N"));
        let want = [
            "",
            "Summary",
            CHECKED,
            "  Proved: 1 rule, for runs of any length.",
        ];
        assert_eq!(lines(&text), want);
        // A model with one size.
        let two = [&one[..], &one].concat();
        let text = proof(&asked(&[]), &two, &[], 3, Some("Size"));
        let want = [
            "",
            "Summary",
            "  Checked for this size: is each rule true at the start, and still true after any step?",
            "  Proved: 2 rules, for runs of any length.",
            "Next steps",
            "  - To prove more than this size, sweep a constant under `check:`, such as \
             `Size in 1..3`. The proof is then for every `Size`.",
        ];
        assert_eq!(lines(&text), want);
        assert_eq!(lines(&proof(&asked(&[]), &two, &[], 3, None)), want[..4]);
    }

    #[test]
    fn every_result_at_once() {
        let mut all = vec![
            outcome("a", Verdict::Proved),
            outcome("b", Verdict::Broken(example())),
            outcome("c", Verdict::NotInductive(example())),
            outcome("d", unknown()),
            outcome("e", Verdict::Skipped("why".into())),
            outcome(NO_FAILURE, unknown()),
        ];
        let swept = ["N".to_owned(), "M".to_owned()];
        let asked = asked(&["N in 1..3", "M in {2, 5}"]);
        let text = proof(&asked, &all, &swept, 3, Some("N"));
        let want = [
            "",
            "Summary",
            "  Checked for every N and M: is each rule true at the start, and still true after \
             any step?",
            "  Proved: 1 rule, for runs of any length.",
            "    `no step fails` is not proved, so this counts only for runs without a runtime \
             error.",
            "  Broken: 1 rule. The checker confirms the start that is shown.",
            "  Not sure: 3 rules. There is no proof, but no real run that goes wrong was found \
             either.",
            "  Not covered: 1 rule. This result says nothing about it.",
            "Next steps",
            "  - Correct the model or the rule that is broken.",
            "  - `qedo check 'my models/a.qed'` tries every state for N in 1..3 and M in {2, 5}. \
             If something can go wrong there, it shows the run. To try more sizes, make the range \
             under `check:` larger.",
            "  - `qedo induct --steps 8 'my models/a.qed'` looks at short runs only. Try it if the \
             check takes too long.",
            "  - If no mistake turns up, the state that is shown may never occur. Add a rule that \
             excludes it, and run this command again.",
            "  - If `UNKNOWN` says that there was no time or no answer, try `qedo induct \
             --timeout-ms 40000 'my models/a.qed'`. If it says that no example was found, try \
             `qedo induct --max-size 5 'my models/a.qed'`.",
        ];
        assert_eq!(lines(&text), want);
        // The search for short runs does not cover these two, and shows no help
        // that nothing asks for.
        for (name, verdict) in [
            (NO_FAILURE, unknown()),
            (NO_DEADLOCK, Verdict::NotInductive(example())),
        ] {
            let example = name == NO_DEADLOCK;
            let text = proof(&asked, &[outcome(name, verdict)], &swept, 3, None);
            assert!(
                !text.contains("--steps") && !text.contains("counts only"),
                "{text}"
            );
            assert_eq!(text.contains("may never occur"), example, "{text}");
            assert_eq!(text.contains("UNKNOWN"), !example, "{text}");
        }
        // No size above the largest one.
        all.retain(|o| o.name == "d");
        for (size, larger) in [
            (5, Some("--max-size 7 ")),
            (7, Some("--max-size 8 ")),
            (8, None),
        ] {
            let text = proof(&asked, &all, &swept, size, None);
            assert_eq!(text.contains("--max-size"), larger.is_some(), "{text}");
            assert!(text.contains(larger.unwrap_or_default()), "{text}");
        }
    }

    #[test]
    fn rules_that_are_not_covered() {
        let skipped = || Verdict::Skipped("why".into());
        let mut all = vec![outcome("a", skipped()), outcome(NO_FAILURE, skipped())];
        let text = proof(&asked(&["N in 1..3"]), &all, &["N".to_owned()], 3, None);
        let want = [
            "",
            "Summary",
            "  Nothing was checked.",
            "  Not covered: 2 rules. This result says nothing about them.",
            "Next steps",
            "  - `qedo check 'my models/a.qed'` tries every state for N in 1..3, and covers more \
             kinds of rules. To try more sizes, make the range under `check:` larger.",
        ];
        assert_eq!(lines(&text), want);
        all.push(outcome("b", Verdict::Proved));
        let text = proof(&asked(&[]), &all, &[], 3, None);
        assert!(text.contains("runs without a runtime error"), "{text}");
        assert_eq!(lines(&proof(&asked(&[]), &[], &[], 3, None)).len(), 3);
    }

    #[test]
    fn a_result_that_is_not_sure() {
        // The proof that no step fails says that the other one always counts.
        let all = [
            outcome("a", Verdict::NotInductive(example())),
            outcome(NO_FAILURE, Verdict::Proved),
        ];
        let want = [
            "",
            "Summary",
            "  Checked for this size: is each rule true at the start, and still true after any step?",
            "  Proved: 1 rule, for runs of any length.",
            "  Not sure: 1 rule. There is no proof, but no real run that goes wrong was found \
             either.",
            "Next steps",
            "  - `qedo check 'my models/a.qed'` tries every state of this size. If something can \
             go wrong there, it shows the run.",
            "  - `qedo induct --steps 8 'my models/a.qed'` looks at short runs only. Try it if the \
             check takes too long.",
            "  - If no mistake turns up, the state that is shown may never occur. Add a rule that \
             excludes it, and run this command again.",
        ];
        assert_eq!(lines(&proof(&asked(&[]), &all, &[], 3, None)), want);
        // Nothing is proved, so there is no larger proof to suggest.
        let text = proof(&asked(&[]), &all[..1], &[], 3, Some("Size"));
        assert!(
            !text.contains("Proved") && !text.contains("sweep"),
            "{text}"
        );
    }

    fn found(found: Found) -> Searched {
        let (name, span) = ("r".into(), None);
        Searched { name, span, found }
    }

    #[test]
    fn a_search_for_runs() {
        let unknown = Found::Unknown {
            steps: None,
            why: "why".into(),
        };
        let run = Run {
            sizes: BTreeMap::new(),
            start: vec![],
            steps: vec![],
        };
        let broken = Found::Broken { run, doubt: None };
        let all = [
            found(broken.clone()),
            found(Found::Nothing),
            found(unknown.clone()),
            found(Found::Skipped("why".into())),
        ];
        let minute = Duration::from_secs(60);
        let text = search(&asked(&["N in 1..3"]), &all, 8, minute);
        let want = [
            "",
            "Summary",
            "  Checked for N in 1..3: does a run of at most 8 steps break a rule?",
            "  Broken: 1 rule. The checker confirms each step of the run that is shown.",
            "  Holds so far: 1 rule. This is not a proof, because a longer run may still break it.",
            "  Not sure: 1 rule. No real run that goes wrong was found, but some runs were not \
             decided.",
            "  Not covered: 1 rule. This result says nothing about it.",
            "Next steps",
            "  - Look at the last step of the run, then correct the model or the rule.",
            "  - If `UNKNOWN` says that there was no time or no answer, try `qedo induct --steps 8 \
             --time-limit 240s --timeout-ms 40000 'my models/a.qed'`.",
            "  - `qedo induct 'my models/a.qed'` looks for a proof for runs of any length, and \
             `qedo induct --steps 16 'my models/a.qed'` looks at longer runs.",
            "  - `qedo check 'my models/a.qed'` tries every state for N in 1..3, however long the \
             run, and covers more kinds of rules. To try more sizes, make the range under `check:` \
             larger.",
        ];
        assert_eq!(lines(&text), want);
        // Only a broken rule: the mistake is the next thing to look at.
        let text = search(&asked(&[]), &[found(broken)], 1, minute);
        let want = [
            "",
            "Summary",
            "  Checked for this size: does a run of at most 1 step break a rule?",
            want[3],
            "Next steps",
            want[8],
        ];
        assert_eq!(lines(&text), want);
        let text = search(&asked(&[]), &all[3..], 1, minute);
        assert_eq!(lines(&text)[2], "  Nothing was checked.");
        assert!(text.contains("qedo check"), "{text}");
        // There is always more time and a longer run.
        let text = search(&asked(&[]), &[found(unknown)], 0, Duration::ZERO);
        assert!(text.contains("--steps 0 --time-limit 60s "), "{text}");
        assert!(
            !text.contains("Broken") && !text.contains("correct"),
            "{text}"
        );
        assert!(text.contains("qedo check"), "{text}");
        let text = search(&asked(&[]), &[found(Found::Nothing)], 0, minute);
        assert!(text.contains("`qedo induct --steps 1 "), "{text}");
    }

    #[test]
    fn no_result() {
        let want = "Nothing was checked, so this says nothing about the rules.\n\
                    `qedo check 'my models/a.qed'` tries every state of this size, and covers \
                    more kinds of models.";
        assert_eq!(nothing(&asked(&[])), want);
        let text = |why: &str| failed(&std::io::Error::other(why));
        assert!(text("z3: gone").ends_with(
            "nothing is known about the rules. `qedo induct` needs \
             the solver Z3. Check it with `z3 --version`."
        ));
        assert!(text("no file").starts_with("ERROR no file\n"));
        assert!(text("no file").ends_with("nothing is known about the rules."));
    }

    #[test]
    fn paths_for_a_shell() {
        assert_eq!(quoted("a/b-c_1.qed"), "a/b-c_1.qed");
        assert_eq!(quoted("é.qed"), "é.qed");
        assert_eq!(quoted("a$b.qed"), "'a$b.qed'");
        assert_eq!(quoted("it's.qed"), r"'it'\''s.qed'");
    }

    #[test]
    fn sweeps_as_written() {
        let src =
            "const N = 2\nconst M = 1\nvar x: 0..N = 0\ncheck:\n    N in {1,\n        3}\n    \
                   M in 1..2\n    int in 0..9\n";
        let model = qedo_core::parse(src).model;
        assert_eq!(sizes(src, &model), ["N in {1, 3}", "M in 1..2"]);
        assert!(sizes("", &model).iter().all(|s| s.ends_with(" in ")));
    }
}
