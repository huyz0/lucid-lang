//! The end of the output of `qedo induct`: what was checked, what is not
//! certain, and what to do next.
//!
//! Each sentence must be true for every model. What another command will find
//! is not known here, so there are few suggestions, and each says when it helps.

use qedo_checker::suggest::{GivenUp, Suggested};
use qedo_core::ast;
use qedo_induct::{Found, Outcome, Searched, Verdict, NO_FAILURE};
use std::collections::BTreeSet;

/// The usual time for one question in milliseconds, and for a search in seconds.
pub(super) const TIMEOUT: u32 = 10_000;
pub(super) const TIME: u64 = 60;
/// The same for a search for helper rules.
pub(super) const LONG_TIMEOUT: u32 = 20_000;
pub(super) const LONG_TIME: u64 = 600;

/// What is known about helper rules.
pub(super) enum Helped {
    /// Nobody asked for them.
    NotAsked,
    /// There is no rule that they could help.
    NotNeeded,
    Searched(Suggested),
}

/// The place of the first result that comes with every proof. A rule of the model
/// before it can have the same name.
pub(super) fn first_built_in(outcomes: &[Outcome]) -> usize {
    let first = outcomes.iter().rposition(|o| o.name == NO_FAILURE);
    first.unwrap_or(outcomes.len())
}

/// The places of the rules of the model without a proof that the search for
/// helper rules saw to fail in a run.
pub(super) fn failing(own: &[Outcome], helped: &Helped) -> Vec<usize> {
    let Helped::Searched(found) = helped else {
        return vec![];
    };
    let fails = |rule: &Outcome| {
        let one = own.iter().filter(|other| other.name == rule.name).count() == 1;
        let open = matches!(rule.verdict, Verdict::NotInductive(_) | Verdict::Unknown(_));
        one && open
            && found
                .given_up
                .contains(&(rule.name.clone(), GivenUp::Broken))
    };
    (0..own.len()).filter(|&i| fails(&own[i])).collect()
}

/// The rules with one kind of result.
#[derive(Default)]
struct Group<'a> {
    /// How many are in the model.
    rules: usize,
    /// Those that come with every proof.
    built_in: Vec<&'a str>,
}

impl<'a> Group<'a> {
    fn add(&mut self, name: &'a str, built_in: bool) {
        match built_in {
            true => self.built_in.push(name),
            false => self.rules += 1,
        }
    }

    fn len(&self) -> usize {
        self.rules + self.built_in.len()
    }

    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// A line about them, unless there are none.
    fn line(&self, title: &str, more: &str) -> Option<String> {
        let rules = match self.rules {
            0 => None,
            1 => Some("1 rule".to_owned()),
            n => Some(format!("{n} rules")),
        };
        let built_in = self.built_in.iter().map(|name| format!("`{name}`"));
        let names: Vec<_> = rules.into_iter().chain(built_in).collect();
        let (last, first) = names.split_last()?;
        let names = match first {
            [] => last.clone(),
            first => format!("{} and {last}", first.join(", ")),
        };
        Some(format!("{title}: {names}{more}"))
    }
}

/// The command as it was given, to suggest others.
pub(super) struct Asked<'a> {
    pub path: &'a str,
    /// What `check:` sweeps, as the model writes it.
    pub sizes: Vec<String>,
    /// The time for one question, in milliseconds.
    pub timeout: u32,
    /// Whether `check:` has `explore only where`.
    pub within: bool,
    /// The value of `--max-size`, if there is one.
    pub max_size: Option<i64>,
    /// The time for `--suggest` in seconds, if that is asked for.
    pub suggest: Option<u64>,
    /// The rules that `--suggest` can help.
    pub helped: BTreeSet<String>,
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
                    let lines = text.unwrap_or_default().lines();
                    let code = lines.filter_map(|line| line.split('#').next());
                    let words: Vec<_> = code.flat_map(str::split_whitespace).collect();
                    sizes.push(format!("{} in {}", name.name, words.join(" ")));
                }
                _ => {}
            }
        }
    }
    sizes
}

/// Whether the `check:` block has `explore only where`.
pub(super) fn within(model: &ast::Model) -> bool {
    model.items.iter().any(|item| match &item.kind {
        ast::ItemKind::Check(items) => items.iter().any(|item| match item {
            ast::CheckItem::Setting { words, .. } => {
                words.iter().any(|word| word.name == "explore")
            }
            ast::CheckItem::Sweep { .. } => false,
        }),
        _ => false,
    })
}

/// The first constant that a range under `check:` can replace.
pub(super) fn constant(model: &ast::Model) -> Option<&str> {
    model.items.iter().find_map(|item| match &item.kind {
        // Those of a module have a dot.
        ast::ItemKind::Const { name, value }
            if matches!(value.kind, ast::ExprKind::Int(_)) && !name.name.contains('.') =>
        {
            Some(name.name.as_str())
        }
        _ => None,
    })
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
    /// Whether a search for helper rules can help this rule of the model.
    pub(super) fn hopes(&self, rule: &Outcome) -> bool {
        let open = matches!(rule.verdict, Verdict::NotInductive(_) | Verdict::Unknown(_));
        open && self.helped.contains(&rule.name)
    }

    /// A search for runs of at most `steps` steps that takes `time` seconds.
    fn search(&self, steps: usize, time: u64, timeout: u32) -> String {
        let mut options = format!("--steps {steps} ");
        if time != TIME {
            options += &format!("--time-limit {time}s ");
        }
        self.induct(options, timeout)
    }

    /// A search for helper rules that takes `time` seconds.
    fn suggest(&self, time: u64, timeout: u32) -> String {
        let mut options = "--suggest ".to_owned();
        if time != LONG_TIME {
            options += &format!("--time-limit {time}s ");
        }
        if timeout != LONG_TIMEOUT {
            options += &format!("--timeout-ms {timeout} ");
        }
        format!("`qedo induct {options}{}`", quoted(self.path))
    }

    fn proof(&self, max_size: Option<i64>, timeout: u32) -> String {
        let options = max_size.map(|size| format!("--max-size {size} "));
        self.induct(options.unwrap_or_default(), timeout)
    }

    fn induct(&self, mut options: String, timeout: u32) -> String {
        if timeout != TIMEOUT {
            options += &format!("--timeout-ms {timeout} ");
        }
        format!("`qedo induct {options}{}`", quoted(self.path))
    }

    /// What `qedo check` does with the model.
    fn check(&self) -> String {
        let command = format!("`qedo check {}`", quoted(self.path));
        let sizes = match self.sizes.as_slice() {
            [] => "this size".to_owned(),
            sizes => sizes.join(" and "),
        };
        // Other sets, such as `{true, false}`, may have no more values.
        let more = match self.sizes.iter().any(|size| size.contains("..")) {
            true => " For more sizes, make the range under `check:` larger.",
            false => "",
        };
        format!(
            "{command} tries the model for {sizes} and shows a run that goes wrong, if it finds \
             one. It has not seen every state if it says `Incomplete`.{more}"
        )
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

const NOTHING: &str = "Nothing was checked.";
const NOT_COVERED: &str = "Not covered, so still unknown";

/// What a proof for `swept` constants says. `constant` is one that `check:`
/// could sweep.
pub(super) fn proof(
    asked: &Asked,
    outcomes: &[Outcome],
    swept: &[String],
    constant: Option<&str>,
    helped: &Helped,
) -> String {
    let [mut proved, mut broken, mut fails, mut unsure, mut left_out] =
        [(); 5].map(|_| Group::default());
    let first = first_built_in(outcomes);
    let failing = failing(&outcomes[..first], helped);
    let safe = outcomes
        .get(first)
        .is_none_or(|o| o.verdict == Verdict::Proved);
    let (mut start, mut state, mut size, mut unknown) = (false, false, false, false);
    for (i, Outcome { name, verdict }) in outcomes.iter().enumerate() {
        let group = match verdict {
            Verdict::Proved => &mut proved,
            Verdict::Broken(_) => &mut broken,
            Verdict::Skipped(_) => &mut left_out,
            _ if failing.contains(&i) => &mut fails,
            Verdict::NotInductive(example) => {
                // Without a step, this error comes before the first one.
                match example.step.is_none() && i == first {
                    true => start = true,
                    false => state = true,
                }
                size |= !example.sizes.is_empty();
                &mut unsure
            }
            Verdict::Unknown(_) => {
                unknown = true;
                &mut unsure
            }
        };
        group.add(name, i >= first);
    }
    let sizes = match swept {
        [] => "this size".to_owned(),
        swept => format!("every {}", swept.join(" and ")),
    };
    let mut summary = vec![];
    summary.push(match outcomes.len() == left_out.len() {
        true => NOTHING.to_owned(),
        false => format!(
            "The question for {sizes}: is each rule true at the start, and still true after any \
             step?"
        ),
    });
    summary.extend(proved.line("Proved", ", for runs of any length."));
    if !proved.is_empty() && !safe {
        summary.push(format!(
            "  This counts only for runs without a runtime error, because `{NO_FAILURE}` is not \
             proved."
        ));
    }
    summary.extend(broken.line("Broken", ". The checker confirms the start that is shown."));
    let why = match fails.rules {
        1 => ". The search for helper rules came to a state where it is not true.",
        _ => ". The search for helper rules came to states where they are not true.",
    };
    summary.extend(fails.line("Broken", why));
    let why = ". There is no proof, but also no run that the checker confirms.";
    summary.extend(unsure.line("Not sure", why));
    summary.extend(left_out.line(NOT_COVERED, "."));
    let hopes = (0..first).any(|i| !failing.contains(&i) && asked.hopes(&outcomes[i]));
    let mut late = false;
    match helped {
        Helped::NotAsked => {}
        Helped::NotNeeded => summary.push(
            "No search for helper rules. They can only help a rule about single states that is \
             `NOT PROVED` or `UNKNOWN`, and there is none."
                .to_owned(),
        ),
        Helped::Searched(found) => {
            if !found.rules.is_empty() {
                summary.push(format!(
                    "Helper rules: {}. Each is proved, and other proofs here may need them.",
                    found.rules.len()
                ));
            }
            late = found.late && hopes;
            if hopes {
                let what = match late {
                    true => "for helper rules ran out of time",
                    false => "found no helper rules that are enough",
                };
                summary.push(format!(
                    "The search {what}. That says nothing against the rules of the model."
                ));
            }
        }
    }

    let mut next = vec![];
    if matches!(helped, Helped::Searched(found) if !found.rules.is_empty()) {
        next.push("Add the helper rules to the model, so that later proofs have them.".to_owned());
    }
    if !broken.is_empty() || !fails.is_empty() {
        next.push("Correct the model or the rule that is broken.".to_owned());
    }
    if start {
        next.push("Look at the error before the first step, on the line that is shown.".to_owned());
    }
    if !fails.is_empty() || !unsure.is_empty() || !left_out.is_empty() {
        next.push(asked.check());
    }
    if state {
        next.push(
            "The state that is shown under `NOT PROVED` may never occur in a run. If so, add a \
             rule that excludes it, and run this command again."
                .to_owned(),
        );
    }
    if hopes && matches!(helped, Helped::NotAsked) {
        next.push(format!(
            "{} looks for rules that a proof may need.",
            asked.suggest(LONG_TIME, LONG_TIMEOUT)
        ));
    }
    if size {
        next.push(
            "If only a size that does not matter has the problem, such as 0, exclude that size \
             with an `assume` right after the constants."
                .to_owned(),
        );
    }
    match asked.suggest {
        Some(time) if late || unknown => {
            let (time, timeout) = (time.saturating_mul(4).max(TIME), asked.timeout);
            let command = asked.suggest(time, timeout.saturating_mul(2));
            next.push(match late {
                true => format!("More time may help: {command}."),
                false => format!("{NO_TIME}{command}."),
            });
        }
        None if unknown => next.extend(more_time(asked.timeout, |timeout| {
            asked.proof(asked.max_size, timeout)
        })),
        _ => {}
    }
    if let (false, [], Some(name)) = (proved.is_empty(), swept, constant) {
        next.push(format!(
            "This proof is for one size. If `{name}` is a size, give it a range under `check:` to \
             ask for a proof of every size that `assume` allows."
        ));
    }
    text(&summary, &next)
}

const NO_TIME: &str = "If `UNKNOWN` says that there was no time or no answer, more time may help: ";

/// What to do about `UNKNOWN`, with the command for a longer time.
fn more_time(timeout: u32, command: impl Fn(u32) -> String) -> Option<String> {
    let command = command(timeout.checked_mul(4)?);
    Some(format!("{NO_TIME}{command}."))
}

/// What a search through runs of at most `most` steps says, which had `time`
/// seconds.
pub(super) fn search(asked: &Asked, found: &[Searched], most: usize, time: u64) -> String {
    let [mut held, mut broken, mut unsure, mut left_out] = [(); 4].map(|_| Group::default());
    let (mut range, mut other) = (false, false);
    for rule in found {
        let group = match &rule.found {
            Found::Broken { .. } => &mut broken,
            Found::Nothing => &mut held,
            Found::Unknown { why, .. } => {
                match why.contains("range of `int`") {
                    true => range = true,
                    false => other = true,
                }
                &mut unsure
            }
            Found::Skipped(_) => &mut left_out,
        };
        group.rules += 1;
    }
    let sizes = match asked.sizes.as_slice() {
        [] => "this size".to_owned(),
        sizes => sizes.join(" and "),
    };
    let mut summary = vec![];
    summary.push(
        match held.is_empty() && broken.is_empty() && unsure.is_empty() {
            true => NOTHING.to_owned(),
            false => format!(
                "The question for {sizes}: does a run of at most {} break a rule?",
                count_steps(most)
            ),
        },
    );
    let why = ". The checker confirms each step of the run that is shown.";
    summary.extend(broken.line("Broken", why));
    let why = ". This is not a proof for runs of any length.";
    summary.extend(held.line("Holds so far", why));
    let why = ". There is no run that the checker confirms, but some runs were not decided.";
    summary.extend(unsure.line("Not sure", why));
    summary.extend(left_out.line(NOT_COVERED, "."));
    let within = match asked.within {
        true => "runs that leave `explore only where`, ",
        false => "",
    };
    summary.push(format!(
        "Not looked for: {within}deadlocks and runtime errors. A run ends at such an \
         error."
    ));

    let mut next = vec![];
    if !broken.is_empty() {
        next.push(
            "Compare the last state of the run with the rule, then correct the model or the rule."
                .to_owned(),
        );
    }
    if range {
        next.push("Give `int` a larger range under `check:`, with `int in LOW..HIGH`.".to_owned());
    }
    if other {
        next.extend(more_time(asked.timeout, |timeout| {
            asked.search(most, time.saturating_mul(4).max(TIME), timeout)
        }));
    }
    if !held.is_empty() {
        next.push(format!(
            "{} looks for a proof for runs of any length, if it covers the rule.",
            asked.proof(None, asked.timeout)
        ));
    }
    if found.len() > broken.rules || found.is_empty() {
        next.push(format!("{} It covers all kinds of rules.", asked.check()));
    }
    text(&summary, &next)
}

/// What to say when the command cannot ask about the model.
pub(super) fn nothing(asked: &Asked) -> String {
    let next = asked.check();
    format!("Nothing was checked, so this says nothing about the rules.\n{next}")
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
    use qedo_induct::NO_DEADLOCK;
    use qedo_induct::{Example, Run, Step};
    use std::collections::BTreeMap;

    fn asked(sizes: &[&str]) -> Asked<'static> {
        Asked {
            path: "my models/a.qed",
            sizes: sizes.iter().map(|s| s.to_string()).collect(),
            timeout: TIMEOUT,
            max_size: None,
            suggest: None,
            helped: ["a", "b", "c", "d"].map(str::to_owned).into(),
            within: false,
        }
    }

    fn proof_alone(
        asked: &Asked,
        outcomes: &[Outcome],
        swept: &[String],
        constant: Option<&str>,
    ) -> String {
        proof(asked, outcomes, swept, constant, &Helped::NotAsked)
    }

    fn outcome(name: &str, verdict: Verdict) -> Outcome {
        let name = name.into();
        Outcome { name, verdict }
    }

    fn unknown() -> Verdict {
        Verdict::Unknown("no answer".into())
    }

    fn skipped() -> Verdict {
        Verdict::Skipped("why".into())
    }

    fn state() -> Example {
        Example {
            sizes: BTreeMap::new(),
            before: vec![],
            step: None,
            error: None,
        }
    }

    fn step() -> Verdict {
        let step = Step {
            name: "A".into(),
            by: None,
            choices: vec![],
            after: vec![],
        };
        Verdict::NotInductive(Example {
            sizes: [("N".to_owned(), 2)].into(),
            step: Some(step),
            ..state()
        })
    }

    fn lines(text: &str) -> Vec<&str> {
        text.lines().collect()
    }

    const ONE_SIZE: &str =
        "  - `qedo check 'my models/a.qed'` tries the model for this size and shows \
        a run that goes wrong, if it finds one. It has not seen every state if it says `Incomplete`.";
    const THREE_SIZES: &str =
        "  - `qedo check 'my models/a.qed'` tries the model for N in 1..3 and \
        shows a run that goes wrong, if it finds one. It has not seen every state if it says \
        `Incomplete`. For more sizes, make the range under `check:` larger.";

    #[test]
    fn everything_is_proved() {
        let all = [
            outcome("r", Verdict::Proved),
            outcome("s", Verdict::Proved),
            outcome(NO_FAILURE, Verdict::Proved),
            outcome(NO_DEADLOCK, Verdict::Proved),
        ];
        let swept = ["N".to_owned(), "M".to_owned()];
        let want = [
            "",
            "Summary",
            "  The question for every N and M: is each rule true at the start, and still true \
             after any step?",
            "  Proved: 2 rules, `no step fails` and `a step is always possible`, for runs of any \
             length.",
        ];
        let text = proof_alone(&asked(&["N in 1..3"]), &all, &swept, Some("N"));
        assert_eq!(lines(&text), want);
        // A model with one size.
        let want = [
            "",
            "Summary",
            "  The question for this size: is each rule true at the start, and still true after \
             any step?",
            "  Proved: 1 rule, for runs of any length.",
            "Next steps",
            "  - This proof is for one size. If `Size` is a size, give it a range under `check:` \
             to ask for a proof of every size that `assume` allows.",
        ];
        let text = proof_alone(&asked(&[]), &all[..1], &[], Some("Size"));
        assert_eq!(lines(&text), want);
        let text = proof_alone(&asked(&[]), &all[..1], &[], None);
        assert_eq!(lines(&text), want[..4]);
    }

    #[test]
    fn every_result_of_a_proof() {
        let all = [
            outcome("a", Verdict::Proved),
            outcome("b", Verdict::Broken(state())),
            outcome("c", step()),
            outcome("d", unknown()),
            outcome("e", skipped()),
            outcome(NO_FAILURE, Verdict::NotInductive(state())),
        ];
        let text = proof_alone(&asked(&["N in 1..3"]), &all, &["N".to_owned()], Some("N"));
        let want = [
            "",
            "Summary",
            "  The question for every N: is each rule true at the start, and still true after any \
             step?",
            "  Proved: 1 rule, for runs of any length.",
            "    This counts only for runs without a runtime error, because `no step fails` is not \
             proved.",
            "  Broken: 1 rule. The checker confirms the start that is shown.",
            "  Not sure: 2 rules and `no step fails`. There is no proof, but also no run that the \
             checker confirms.",
            "  Not covered, so still unknown: 1 rule.",
            "Next steps",
            "  - Correct the model or the rule that is broken.",
            "  - Look at the error before the first step, on the line that is shown.",
            THREE_SIZES,
            "  - The state that is shown under `NOT PROVED` may never occur in a run. If so, add a \
             rule that excludes it, and run this command again.",
            "  - `qedo induct --suggest 'my models/a.qed'` looks for rules that a proof may need.",
            "  - If only a size that does not matter has the problem, such as 0, exclude that size \
             with an `assume` right after the constants.",
            "  - If `UNKNOWN` says that there was no time or no answer, more time may help: `qedo \
             induct --timeout-ms 40000 'my models/a.qed'`.",
        ];
        assert_eq!(lines(&text), want);
    }

    fn helped(rules: usize, given_up: &[(&str, GivenUp)], late: bool) -> Helped {
        let rules = (1..=rules).map(|i| (format!("helper {i}"), "always x".to_owned()));
        let given_up = given_up.iter().map(|(name, why)| (name.to_string(), *why));
        Helped::Searched(Suggested {
            rules: rules.collect(),
            report: None,
            given_up: given_up.collect(),
            late,
        })
    }

    #[test]
    fn a_search_for_helper_rules() {
        let asked = |time, timeout| Asked {
            suggest: Some(time),
            timeout,
            ..asked(&["N in 1..3"])
        };
        let swept = ["N".to_owned()];
        let text = |all: &[Outcome], helped: &Helped| {
            let text = proof(&asked(LONG_TIME, LONG_TIMEOUT), all, &swept, None, helped);
            lines(&text)[3..].join("\n")
        };
        let all = |one: Verdict, dead: Verdict| {
            [
                outcome("a", one),
                outcome("a b", Verdict::Proved),
                outcome(NO_FAILURE, Verdict::Proved),
                outcome(NO_DEADLOCK, dead),
            ]
        };
        const SURE: &str = "  Proved: 2 rules, `no step fails` and `a step is always possible`, \
                            for runs of any length.";
        const TWO: &str = "  Helper rules: 2. Each is proved, and other proofs here may need them.";
        const ADD: &str = "Next steps\n  - Add the helper rules to the model, so that later \
                           proofs have them.";
        const UNSURE: &str = "  Proved: 1 rule, `no step fails` and `a step is always possible`, \
                              for runs of any length.\n  Not sure: 1 rule. There is no proof, but \
                              also no run that the checker confirms.";
        const EXCLUDE: &str = "  - The state that is shown under `NOT PROVED` may never occur in a \
                               run. If so, add a rule that excludes it, and run this command again.";
        let proved = all(Verdict::Proved, Verdict::Proved);
        assert_eq!(
            text(&proved, &helped(2, &[], false)),
            [SURE, TWO, ADD].join("\n")
        );
        let none = "  No search for helper rules. They can only help a rule about single states \
                    that is `NOT PROVED` or `UNKNOWN`, and there is none.";
        assert_eq!(text(&proved, &Helped::NotNeeded), [SURE, none].join("\n"));
        // No time left.
        let open = all(Verdict::NotInductive(state()), Verdict::Proved);
        let late = "  The search for helper rules ran out of time. That says nothing against the \
                    rules of the model.";
        let more =
            "  - More time may help: `qedo induct --suggest --time-limit 2400s --timeout-ms \
                    40000 'my models/a.qed'`.";
        let want = [UNSURE, TWO, late, ADD, THREE_SIZES, EXCLUDE, more].join("\n");
        assert_eq!(text(&open, &helped(2, &[], true)), want);
        // Nothing that helps.
        let enough = "  The search found no helper rules that are enough. That says nothing \
                      against the rules of the model.";
        let want = [UNSURE, enough, "Next steps", THREE_SIZES, EXCLUDE].join("\n");
        let hopeless = helped(0, &[("a", GivenUp::Hopeless)], false);
        assert_eq!(text(&open, &hopeless), want);
        // Not true in a run.
        let want = [
            "  Proved: 1 rule, `no step fails` and `a step is always possible`, for runs of any \
             length.",
            "  Broken: 1 rule. The search for helper rules came to a state where it is not true.",
            "Next steps",
            "  - Correct the model or the rule that is broken.",
            THREE_SIZES,
        ];
        let broken = helped(0, &[("a", GivenUp::Broken)], true);
        for open in [open, all(unknown(), Verdict::Proved)] {
            let [first, ..] = &open;
            let unknown = matches!(first.verdict, Verdict::Unknown(_));
            assert_eq!(failing(&open, &broken), [0]);
            assert_eq!(text(&open, &broken), want.join("\n"), "{unknown}");
        }
        // Only the rules of the model count for the time.
        let dead = all(Verdict::Proved, Verdict::NotInductive(state()));
        assert!(!text(&dead, &helped(2, &[], true)).contains("time"));
        let dead = all(Verdict::Proved, unknown());
        assert!(text(&dead, &helped(2, &[], false)).contains("If `UNKNOWN` says that there"));
        // The search was not for this rule.
        let mut steps = all(Verdict::Proved, Verdict::Proved);
        steps[1].verdict = Verdict::NotInductive(state());
        let steps = text(&steps, &helped(0, &[], true));
        assert!(
            !steps.contains("The search") && !steps.contains("time"),
            "{steps}"
        );
        // A little time, and the usual one.
        let text = |time, timeout| {
            let asked = asked(time, timeout);
            let text = proof(&asked, &dead, &swept, None, &Helped::NotNeeded);
            let command = text
                .split_once("may help: `qedo induct --suggest ")
                .unwrap()
                .1;
            command.split_once("'my").unwrap().0.to_owned()
        };
        assert_eq!(text(5, 500), "--time-limit 60s --timeout-ms 1000 ");
        assert_eq!(text(150, 10_000), "");
    }

    #[test]
    fn more_than_one_rule_that_fails() {
        let all = [outcome("a", unknown()), outcome("b", unknown())];
        let broken = helped(0, &["a", "b"].map(|name| (name, GivenUp::Broken)), false);
        let text = proof(&asked(&[]), &all, &[], None, &broken);
        let want = "Broken: 2 rules. The search for helper rules came to states where they are";
        assert!(text.contains(want) && !text.contains("found no"), "{text}");
    }

    /// Which of two rules with the same name fails is not known.
    #[test]
    fn rules_that_the_search_saw_to_fail() {
        let all = [
            outcome("a", unknown()),
            outcome("a", Verdict::Proved),
            outcome("b", Verdict::Proved),
            outcome("c", unknown()),
            outcome("d", unknown()),
        ];
        let broken = ["a", "b", "c"].map(|name| (name, GivenUp::Broken));
        let given_up = [&broken[..], &[("d", GivenUp::Hopeless)]].concat();
        assert_eq!(failing(&all, &helped(0, &given_up, false)), [3]);
        assert!(failing(&all, &Helped::NotAsked).is_empty());
    }

    /// The first words of each next step for these results.
    fn steps_for(outcomes: &[Outcome], constant: Option<&str>) -> Vec<String> {
        let text = proof_alone(&asked(&[]), outcomes, &[], constant);
        let next = text.lines().filter_map(|line| line.strip_prefix("  - "));
        next.map(|line| line.split(' ').take(4).collect::<Vec<_>>().join(" "))
            .collect()
    }

    #[test]
    fn each_step_has_a_reason() {
        let check = "`qedo check 'my models/a.qed'`";
        let (occur, size) = ("The state that is", "If only a size");
        let one = |name: &str, verdict| steps_for(&[outcome(name, verdict)], Some("N"));
        let help = "`qedo induct --suggest 'my";
        assert_eq!(one("a", step()), [check, occur, help, size]);
        assert_eq!(one("steps", step()), [check, occur, size]);
        let time = "If `UNKNOWN` says that";
        assert_eq!(one("a", unknown()), [check, help, time]);
        assert_eq!(one("steps", unknown()), [check, time]);
        assert_eq!(one("a", skipped()), [check]);
        let correct = "Correct the model or";
        assert_eq!(one("a", Verdict::Broken(state())), [correct]);
        assert_eq!(one(NO_FAILURE, step()), [check, occur, size]);
        let start = Verdict::NotInductive(state());
        assert_eq!(one(NO_FAILURE, start.clone()), ["Look at the error", check]);
        assert_eq!(one(NO_DEADLOCK, start), [check, occur]);
        assert_eq!(one("a", Verdict::Proved), ["This proof is for"]);
    }

    #[test]
    fn a_rule_with_the_name_of_another_result() {
        let mut all = vec![
            outcome(NO_FAILURE, unknown()),
            outcome(NO_DEADLOCK, Verdict::Proved),
            outcome(NO_FAILURE, Verdict::Proved),
            outcome(NO_DEADLOCK, unknown()),
        ];
        let text = proof_alone(&asked(&[]), &all, &[], None);
        let proved = "  Proved: 1 rule and `no step fails`, for runs of any length.";
        assert_eq!(lines(&text)[3], proved);
        let unsure = "  Not sure: 1 rule and `a step is always possible`. ";
        assert!(lines(&text)[4].starts_with(unsure), "{text}");
        all.swap(0, 2);
        let text = proof_alone(&asked(&[]), &all, &[], None);
        assert!(text.contains("without a runtime error"), "{text}");
        // Only a rule of the model gets helper rules.
        let all =
            [NO_FAILURE, NO_DEADLOCK].map(|name| outcome(name, Verdict::NotInductive(state())));
        let text = proof_alone(&asked(&[]), &all, &[], None);
        assert!(
            text.contains("may never occur") && !text.contains("--suggest"),
            "{text}"
        );
    }

    #[test]
    fn a_proof_that_covers_nothing() {
        let all = [outcome("a", skipped()), outcome(NO_FAILURE, skipped())];
        let text = proof_alone(&asked(&["N in 1..3"]), &all, &["N".to_owned()], None);
        let want = [
            "",
            "Summary",
            "  Nothing was checked.",
            "  Not covered, so still unknown: 1 rule and `no step fails`.",
            "Next steps",
            THREE_SIZES,
        ];
        assert_eq!(lines(&text), want);
        assert_eq!(lines(&proof_alone(&asked(&[]), &[], &[], None)), want[..3]);
        // The one that is not covered is not about errors.
        let all = [outcome("a", skipped()), outcome("b", Verdict::Proved)];
        let text = proof_alone(&asked(&[]), &all, &[], None);
        assert!(!text.contains("runtime"), "{text}");
    }

    #[test]
    fn options_that_were_given() {
        let all = [outcome("a", unknown())];
        let help = |timeout, max_size| {
            let asked = Asked {
                path: "a.qed",
                timeout,
                max_size,
                ..asked(&[])
            };
            let text = proof_alone(&asked, &all, &[], None);
            let help = text.split_once("may help: ");
            help.map(|(_, command)| command.trim_end().to_owned())
        };
        let want = "`qedo induct --max-size 5 --timeout-ms 80 a.qed`.";
        assert_eq!(help(20, Some(5)).unwrap(), want);
        assert_eq!(help(2_500, None).unwrap(), "`qedo induct a.qed`.");
        // No longer time.
        assert_eq!(help(u32::MAX, None), None);
    }

    fn found(found: Found) -> Searched {
        let (name, span) = ("r".into(), None);
        Searched { name, span, found }
    }

    fn undecided(why: &str) -> Searched {
        let (steps, why) = (None, why.into());
        found(Found::Unknown { steps, why })
    }

    #[test]
    fn a_search_for_runs() {
        let run = Run {
            sizes: BTreeMap::new(),
            start: vec![],
            steps: vec![],
        };
        let all = [
            found(Found::Broken { run, doubt: None }),
            found(Found::Nothing),
            undecided("a number outside of the range of `int`"),
            undecided("no time"),
            found(Found::Skipped("why".into())),
        ];
        let text = search(&asked(&["N in 1..3"]), &all, 8, 90);
        let check = format!("{THREE_SIZES} It covers all kinds of rules.");
        let want = [
            "",
            "Summary",
            "  The question for N in 1..3: does a run of at most 8 steps break a rule?",
            "  Broken: 1 rule. The checker confirms each step of the run that is shown.",
            "  Holds so far: 1 rule. This is not a proof for runs of any length.",
            "  Not sure: 2 rules. There is no run that the checker confirms, but some runs were \
             not decided.",
            "  Not covered, so still unknown: 1 rule.",
            "  Not looked for: deadlocks and runtime errors. A run ends at such an error.",
            "Next steps",
            "  - Compare the last state of the run with the rule, then correct the model or the rule.",
            "  - Give `int` a larger range under `check:`, with `int in LOW..HIGH`.",
            "  - If `UNKNOWN` says that there was no time or no answer, more time may help: `qedo \
             induct --steps 8 --time-limit 360s --timeout-ms 40000 'my models/a.qed'`.",
            "  - `qedo induct 'my models/a.qed'` looks for a proof for runs of any length, if it covers the rule.",
            &check,
        ];
        assert_eq!(lines(&text), want);
        let asked_within = Asked {
            within: true,
            ..asked(&[])
        };
        let text = search(&asked_within, &all, 8, 90);
        let not = "  Not looked for: runs that leave `explore only where`, deadlocks and runtime errors. \
 A run ends at such an error.";
        assert_eq!(lines(&text)[7], not);
        // Only a broken rule: the mistake is the next thing to look at.
        let text = search(&asked(&[]), &all[..1], 1, TIME);
        let question = "  The question for this size: does a run of at most 1 step break a rule?";
        let short = ["", "Summary", question, want[3], want[7], want[8], want[9]];
        assert_eq!(lines(&text), short);
        // Nothing is covered, or there is no rule.
        let check = format!("{ONE_SIZE} It covers all kinds of rules.");
        let nothing = [
            "",
            "Summary",
            "  Nothing was checked.",
            want[6],
            want[7],
            want[8],
            &check,
        ];
        assert_eq!(lines(&search(&asked(&[]), &all[4..], 1, TIME)), nothing);
        let text = search(&asked(&[]), &[], 1, TIME);
        assert_eq!(lines(&text), [&nothing[..3], &nothing[4..]].concat());
        // One reason alone has only its own advice.
        let text = search(&asked(&[]), &all[2..3], 0, 0);
        assert!(
            text.contains("larger range") && !text.contains("UNKNOWN"),
            "{text}"
        );
        assert!(
            !text.contains("Nothing") && !text.contains("proof"),
            "{text}"
        );
        let text = search(&asked(&[]), &all[3..4], 0, 0);
        assert!(!text.contains("larger range"), "{text}");
        assert!(text.contains("--steps 0 --timeout-ms 40000 "), "{text}");
        let text = search(&asked(&[]), &all[1..2], 0, TIME);
        assert!(!text.contains("--steps"), "{text}");
        assert!(text.contains("The question"), "{text}");
    }

    #[test]
    fn no_result() {
        let start = "Nothing was checked, so this says nothing about the rules.\n";
        let want = format!("{start}{}", &ONE_SIZE[4..]);
        assert_eq!(nothing(&asked(&[])), want);
        // This set can have no other values.
        let text = nothing(&asked(&["B in {true, false}"]));
        assert!(text.contains("for B in {true, false} and shows"), "{text}");
        assert!(!text.contains("larger"), "{text}");
        let text = |why: &str| failed(&std::io::Error::other(why));
        let want = "The command stopped early, so nothing is known about the rules.";
        assert_eq!(text("no file"), format!("ERROR no file\n{want}"));
        let solver = " `qedo induct` needs the solver Z3. Check it with `z3 --version`.";
        assert_eq!(text("z3: gone"), format!("ERROR z3: gone\n{want}{solver}"));
    }

    #[test]
    fn paths_for_a_shell() {
        assert_eq!(quoted("a/b-c_1.qed"), "a/b-c_1.qed");
        assert_eq!(quoted("é.qed"), "é.qed");
        assert_eq!(quoted("a$b.qed"), "'a$b.qed'");
        assert_eq!(quoted("it's.qed"), r"'it'\''s.qed'");
    }

    #[test]
    fn what_the_model_sweeps() {
        let src = "const S = {1, 2}\nconst N = 2\nconst M = 1\nvar x: 0..N = 0\ncheck:\n    \
                   N in {1, # one\n        3}\n    M in 1..2\n    int in 0..9\n";
        let mut model = qedo_core::parse(src).model;
        assert_eq!(sizes(src, &model), ["N in {1, 3}", "M in 1..2"]);
        assert_eq!(constant(&model), Some("N"));
        assert!(!within(&model));
        let depth = "check:\n    max depth 3\n";
        assert!(!within(&qedo_core::parse(depth).model));
        let limited = "check:\n    max depth 3\n    explore only where true\n";
        assert!(within(&qedo_core::parse(limited).model));
        // A constant of a module cannot be swept.
        for item in &mut model.items {
            match &mut item.kind {
                ast::ItemKind::Const { name, .. } if name.name == "N" => name.name = "A.N".into(),
                _ => {}
            }
        }
        assert_eq!(constant(&model), Some("M"));
        model.items.clear();
        assert_eq!((sizes(src, &model).len(), constant(&model)), (0, None));
    }
}
