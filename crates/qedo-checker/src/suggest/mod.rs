//! `qedo induct --suggest`: looks for helper rules that a proof needs.

mod conditions;
mod reads;
mod samples;
mod search;

use qedo_core::ParseResult;
use qedo_induct::{Report, Together, Verdict};
use samples::Sized;
use search::{formula, Effort, Rule, Search};
pub use search::{helped, GivenUp};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::time::Instant;

/// How much work to do. Many states are needed: with 9,000 of Raft, the search
/// takes false rules and never ends.
const EFFORT: Effort = Effort {
    states: 200_000,
    changed: 50_000,
    tries: 80,
    lists: 8,
};

/// The added rules that are proved, by their names, and the last proof.
#[derive(Debug, Default)]
pub struct Suggested {
    pub rules: Vec<(String, String)>,
    /// There is none if the search found neither a proof nor a rule that could
    /// help.
    pub report: Option<Report>,
    /// Rules of the model that the search gave up.
    pub given_up: Vec<(String, GivenUp)>,
    /// The time was over before the search was done.
    pub late: bool,
}

/// What the search is about.
pub struct Task<'a> {
    pub src: &'a str,
    pub parse: &'a dyn Fn(&str) -> ParseResult,
    pub workers: usize,
    /// Another number gives other states and rules.
    pub seed: u64,
    /// Rules of the model that the prover does not cover. Those that call
    /// themselves have to be here: in states that never occur, they can take almost
    /// forever.
    pub skip: &'a BTreeSet<String>,
    /// No search for rules after this.
    pub end: Instant,
}

/// What to ask the prover about a model with more rules.
pub struct Question<'a> {
    pub text: &'a str,
    /// Sizes to look for examples at.
    pub sizes: &'a [BTreeMap<String, i64>],
    /// See [`qedo_induct::Limits::together`].
    pub together: Option<Together>,
    /// The solver should give up early.
    pub quick: bool,
}

/// Asks the prover.
pub type Prove<'a, E> = &'a mut dyn FnMut(Question) -> Result<Report, E>;

/// Looks for rules that prove those of the model. Some of these can still have no
/// proof with them. `say` hears what happens.
pub fn suggest<E>(
    task: &Task,
    prove: Prove<E>,
    say: &mut dyn FnMut(String),
) -> Result<Suggested, E> {
    suggest_with(task, EFFORT, prove, say)
}

fn suggest_with<E>(
    task: &Task,
    effort: Effort,
    prove: Prove<E>,
    say: &mut dyn FnMut(String),
) -> Result<Suggested, E> {
    let src = task.src;
    let mut conditions = conditions::conditions(src, &(task.parse)(src).model);
    say("visiting states of the model".into());
    let sized = Sized::all(src, &mut conditions, task.parse);
    let mut search = Search::new(&sized, &conditions, task, effort);
    let sizes: Vec<_> = search.sizes();
    let mut free = names(src);
    let mut names: Vec<String> = vec![];
    let write = |names: &[String], rules: &[Rule]| {
        let rules = names.iter().zip(rules);
        let written = rules.map(|(name, rule)| (name.clone(), formula(rule, &conditions)));
        let written: Vec<(String, String)> = written.collect();
        let mut text = src.trim_end().to_owned() + "\n";
        for (name, formula) in &written {
            text += &format!("expect \"{name}\": {formula}\n");
        }
        (written, text)
    };
    let mut ask = |names: &[String], rules: &[Rule], together, quick| {
        prove(Question {
            text: &write(names, rules).1,
            sizes: &sizes,
            together,
            quick,
        })
    };
    // Rules that are not needed only go once there is a proof: with fewer rules
    // before that, the search goes round in circles.
    let mut rules: Vec<Rule> = vec![];
    // Those that were proved in an earlier round. With other rules than then this
    // may be wrong, so a last question is about all of them.
    let mut proved: HashSet<Rule> = HashSet::new();
    // How many rules there were at first.
    let mut first = None;
    let mut done = false;
    loop {
        match first {
            None => search.choose(),
            Some(_) => search.go_on(),
        }
        let found = search.rules();
        if search.late() {
            break;
        }
        if first.is_some_and(|first| too_many(found.len(), first)) {
            say("starting again with other rules".into());
            search.start_again();
            proved.clear();
            first = None;
            continue;
        }
        if first.is_some() && found == rules {
            break;
        }
        first.get_or_insert(found.len());
        names.extend(free.by_ref().take(found.len().saturating_sub(names.len())));
        rules = found;
        if search.is_empty() {
            break;
        }
        let mut proof = false;
        let mut learned = Learned::Nothing;
        // An example is often found quickly, and a proof that fails takes all of
        // its time. So long questions are only for what is left.
        for (all, quick) in [(false, true), (false, false), (true, false)] {
            let named = names.iter().zip(&rules);
            let known = named.filter(|(_, rule)| !all && proved.contains(rule));
            let known: BTreeSet<String> = known.map(|(name, _)| name.clone()).collect();
            let sure = known.is_empty();
            let (n, of) = (rules.len() - known.len(), rules.len());
            say(format!("asking the solver about {n} of {of} rules"));
            let together = Together {
                without: search.without(),
                proved: known,
            };
            let report = ask(&names, &rules, Some(together), quick)?;
            if all {
                proved.clear();
            }
            proved.extend(shown(&report, &names, &rules));
            learned = learn(&mut search, &report, &names, &rules, quick);
            proof = sure && matches!(learned, Learned::Proof);
            let enough = match learned {
                Learned::Proof => proof,
                Learned::Something => true,
                Learned::Nothing => !quick,
            };
            if enough || search.late() {
                break;
            }
        }
        done |= proof;
        if proof && !rules.is_empty() {
            say("found a proof, looking for one with fewer rules".into());
            let fewer = search.fewer();
            let together = Together {
                without: search.without(),
                ..Together::default()
            };
            let report = ask(&names, &fewer, Some(together), false)?;
            if matches!(
                learn(&mut search, &report, &names, &fewer, false),
                Learned::Proof
            ) {
                rules = fewer;
            }
        }
        if !matches!(learned, Learned::Something) {
            break;
        }
    }
    let late = !done && search.late();
    let given_up = std::mem::take(&mut search.given_up);
    if rules.is_empty() && !done {
        return Ok(Suggested {
            given_up,
            late,
            ..Suggested::default()
        });
    }
    let report = ask(&names, &rules, None, false)?;
    let proved = |name: &String| {
        let mut rules = report.rules.iter();
        rules.any(|one| one.name == *name && one.verdict == Verdict::Proved)
    };
    Ok(Suggested {
        rules: write(&names, &rules)
            .0
            .into_iter()
            .filter(|(name, _)| proved(name))
            .collect(),
        report: Some(report),
        given_up,
        late,
    })
}

/// Some first rules lead to more and more others.
fn too_many(rules: usize, first: usize) -> bool {
    rules > 2 * first + 10
}

/// The added rules that are proved if all others hold.
fn shown<'r>(
    report: &'r Report,
    names: &'r [String],
    rules: &'r [Rule],
) -> impl Iterator<Item = Rule> + 'r {
    let shown = report.rules.iter();
    let shown = shown.filter(|one| one.verdict == Verdict::Proved);
    let at = |name: &String| names.iter().position(|other| other == name);
    shown.filter_map(move |one| rules.get(at(&one.name)?).copied())
}

enum Learned {
    /// All rules that matter are proved.
    Proof,
    Something,
    Nothing,
}

/// Tells the search what the prover found. The rules have these names.
fn learn(
    search: &mut Search,
    report: &Report,
    names: &[String],
    rules: &[Rule],
    quick: bool,
) -> Learned {
    let mut found = Learned::Proof;
    for outcome in &report.rules {
        let at = names.iter().position(|name| *name == outcome.name);
        let added = at.and_then(|at| rules.get(at).copied());
        if added.is_none() && !search.wants(&outcome.name) {
            continue;
        }
        let new = match (&outcome.verdict, added) {
            (Verdict::Proved, _) => continue,
            (Verdict::NotInductive(example), _) if search.give(example) => true,
            // Without a state to go on from, only another rule can help.
            // One that the prover skips has too much in it.
            (Verdict::NotInductive(_) | Verdict::Broken(_) | Verdict::Skipped(_), Some(rule)) => {
                search.drop(rule);
                true
            }
            (Verdict::Unknown(_), Some(rule)) if !quick => {
                search.doubt(rule);
                true
            }
            _ => false,
        };
        match new {
            true => found = Learned::Something,
            false if matches!(found, Learned::Proof) => found = Learned::Nothing,
            false => {}
        }
    }
    found
}

/// Names for rules that the model does not have.
fn names(src: &str) -> impl Iterator<Item = String> + '_ {
    let names = (1..).map(|i| format!("helper {i}"));
    names.filter(|name| !src.contains(&format!("\"{name}\"")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use qedo_induct::{Example, Held, Outcome, Part, Value};
    use std::time::Duration;

    const LOCK: &str = include_str!("models/lock.qed");
    const VOTES: &str = include_str!("models/votes.qed");

    const LITTLE: Effort = Effort {
        states: 2_000,
        changed: 2_000,
        tries: 12,
        lists: 2,
    };

    /// A question as a line: the rules that it is about, those that are known
    /// and left out, and how long the solver may take.
    fn line(q: &Question) -> String {
        let n = q.text.matches("expect \"helper ").count();
        match &q.together {
            None => format!("{n}, each for itself"),
            Some(Together { without, proved }) => {
                let quick = if q.quick { ", quick" } else { "" };
                format!("{n}, {} known, without {without:?}{quick}", proved.len())
            }
        }
    }

    type Verdicts<'a> = &'a mut dyn FnMut(usize, &str) -> Verdict;

    /// Searches with a prover that says this about the rule with this name in
    /// the question with this number. Returns the questions too.
    fn run(src: &str, time: u64, verdict: Verdicts) -> (Vec<String>, Suggested) {
        let (asked, _, found) = heard(src, time, verdict);
        (asked, found)
    }

    /// The same with what the search says.
    fn heard(src: &str, time: u64, verdict: Verdicts) -> (Vec<String>, Vec<String>, Suggested) {
        let mut said = vec![];
        let mut asked = vec![];
        let skip = BTreeSet::new();
        let task = Task {
            src,
            parse: &qedo_core::parse,
            workers: 2,
            seed: 1,
            skip: &skip,
            end: Instant::now() + Duration::from_secs(time),
        };
        let mut prove = |q: Question| {
            let names = q.text.lines().filter_map(|l| l.strip_prefix("expect \""));
            let names = names.filter_map(|l| l.split('"').next());
            let rules = names.map(|name| Outcome {
                name: name.into(),
                verdict: verdict(asked.len(), name),
            });
            let rules = rules.collect();
            assert!(!q.sizes.is_empty());
            asked.push(line(&q));
            Ok::<_, ()>(Report {
                rules,
                swept: vec![],
            })
        };
        let found = suggest_with(&task, LITTLE, &mut prove, &mut |text| said.push(text)).unwrap();
        (asked, said, found)
    }

    fn names(found: &Suggested) -> Vec<&str> {
        found.rules.iter().map(|(name, _)| name.as_str()).collect()
    }

    fn unknown() -> Verdict {
        Verdict::Unknown("no answer".into())
    }

    #[test]
    fn a_proof() {
        let (asked, found) = run(LOCK, 300, &mut |_, _| Verdict::Proved);
        let want = [
            "1, 0 known, without {}, quick",
            "1, 0 known, without {}",
            "1, each for itself",
        ];
        assert_eq!(asked, want);
        let rule = "always (all a in Worker: not (holder == none and a is at critical))";
        assert_eq!(found.rules, [("helper 1".to_owned(), rule.to_owned())]);
        assert!(found.report.unwrap().proved() && !found.late);
        assert!(found.given_up.is_empty());
        // The model has a rule with this name.
        let src = LOCK.replace("one at a time", "helper 1");
        let (_, found) = run(&src, 300, &mut |_, _| Verdict::Proved);
        assert_eq!(names(&found), ["helper 2"]);
    }

    #[test]
    fn fewer_rules_that_are_enough_or_not() {
        let count = |text: &str| text.split(',').next().unwrap().parse::<usize>().unwrap();
        let (asked, found) = run(VOTES, 300, &mut |_, _| Verdict::Proved);
        let [all, few, last] = &asked[..] else {
            panic!("{asked:?}");
        };
        assert!(
            count(all) > count(few) && count(few) == count(last),
            "{asked:?}"
        );
        assert_eq!(found.rules.len(), count(few));
        // With fewer, there is no proof any more.
        let no = |n, name: &str| match (n, name) {
            (1, "one wins") => unknown(),
            _ => Verdict::Proved,
        };
        let (asked, found) = run(VOTES, 300, &mut { no });
        assert_eq!(asked.len(), 3);
        assert_eq!(count(&asked[2]), count(&asked[0]));
        assert_eq!(found.rules.len(), count(&asked[0]));
    }

    #[test]
    fn a_solver_without_an_answer() {
        // A quick question is asked again. Then the rule goes, but no other one
        // comes in its place.
        let says = |_, name: &str| match name {
            "one at a time" => Verdict::Proved,
            _ => unknown(),
        };
        let (asked, found) = run(LOCK, 300, &mut { says });
        let want = [
            "1, 0 known, without {}, quick",
            "1, 0 known, without {}",
            "1, each for itself",
        ];
        assert_eq!(asked, want);
        assert!(names(&found).is_empty() && !found.late, "{found:?}");
        // Nothing helps if the rule of the model has no answer.
        let says = |_, name: &str| match name {
            "one at a time" => unknown(),
            _ => Verdict::Proved,
        };
        let (asked, said, found) = heard(LOCK, 300, &mut { says });
        let want = [
            "1, 0 known, without {}, quick",
            "1, 1 known, without {}",
            "1, each for itself",
        ];
        assert_eq!(asked, want);
        assert_eq!(
            said,
            [
                "visiting states of the model",
                "asking the solver about 1 of 1 rules",
                "asking the solver about 0 of 1 rules"
            ]
        );
        // The rule is true all the same.
        assert_eq!(names(&found), ["helper 1"]);
        assert!(!found.report.unwrap().proved());
    }

    /// Another list of rules comes when the solver has no answer for one.
    #[test]
    fn other_rules_without_an_answer() {
        let says = |n, name: &str| match (n, name) {
            (0 | 1, "helper 1") => unknown(),
            _ => Verdict::Proved,
        };
        let (asked, found) = run(VOTES, 300, &mut { says });
        assert!(asked.len() > 3, "{asked:?}");
        assert!(found.report.unwrap().proved());
    }

    /// The search does not find the one bad state among very many, but the
    /// solver does.
    #[test]
    fn a_state_that_only_the_solver_finds() {
        let src = "var code: 0..999999 = 0\nvar bad: bool = false\nvar odd: bool = false\n\
                   action Up:\n    when code < 9\n    code += 1\n\
                   action Open:\n    when code == 123456\n    bad = true\n\
                   expect \"good\": always not bad\nexpect \"even\": always not odd\n";
        let code = |n| Example {
            sizes: BTreeMap::new(),
            before: vec![Held {
                part: Part::Variable("code".into()),
                copy: None,
                value: Value::Int(n),
            }],
            step: None,
            error: None,
        };
        let says = |n, name: &str| match (n, name) {
            (0, "good") => Verdict::NotInductive(code(123_456)),
            (0, "even") => unknown(),
            _ => Verdict::Proved,
        };
        let (asked, found) = run(src, 300, &mut { says });
        let want = [
            "0, 0 known, without {}, quick",
            "1, 0 known, without {}, quick",
            "1, 0 known, without {}",
            "1, each for itself",
        ];
        assert_eq!(asked, want);
        let rule = "always (not (code == 123456))";
        assert_eq!(found.rules, [("helper 1".to_owned(), rule.to_owned())]);
        // The solver needs no rules, only more time.
        let says = |n, _: &str| match n {
            0 => unknown(),
            _ => Verdict::Proved,
        };
        let (asked, found) = run(src, 300, &mut { says });
        let want = [
            "0, 0 known, without {}, quick",
            "0, 0 known, without {}",
            "0, each for itself",
        ];
        assert_eq!(asked, want);
        assert!(found.rules.is_empty() && found.report.unwrap().proved() && !found.late);
        // Not a gap here, so it teaches nothing.
        let says = |_, name: &str| match name {
            "good" => Verdict::NotInductive(code(7)),
            _ => Verdict::Proved,
        };
        let (asked, found) = run(src, 300, &mut { says });
        assert_eq!(asked.len(), 2, "{asked:?}");
        assert!(found.report.is_none() && !found.late);
    }

    #[test]
    fn too_many_rules() {
        assert!(!too_many(10, 0) && too_many(11, 0));
        assert!(!too_many(20, 5) && too_many(21, 5));
    }

    #[test]
    fn rules_that_the_prover_refuses() {
        let example = || Example {
            sizes: BTreeMap::new(),
            before: vec![],
            step: None,
            error: None,
        };
        for bad in [
            Verdict::Broken(example()),
            Verdict::Skipped("too long".into()),
        ] {
            let says = |n, name: &str| match (n, name) {
                (0, "helper 1") => bad.clone(),
                _ => Verdict::Proved,
            };
            let (asked, found) = run(LOCK, 300, &mut { says });
            // Another rule comes instead of it, or none does.
            assert_eq!(asked, ["1, 0 known, without {}, quick"]);
            let none = [("one at a time".to_owned(), GivenUp::Hopeless)];
            assert_eq!(found.given_up, none);
            assert!(found.rules.is_empty() && found.report.is_none());
        }
    }

    #[test]
    fn a_search_that_ends_early() {
        let (asked, found) = run(LOCK, 0, &mut |_, _| Verdict::Proved);
        assert!(
            asked.is_empty() && found.late && found.report.is_none(),
            "{asked:?}"
        );
        assert!(found.rules.is_empty());
        // Not true, so there is nothing to look for.
        let src = "var x: 0..9 = 0\naction Up:\n    when x < 9\n    x += 1\n\
                   expect \"small\": always x < 5\n";
        let (asked, found) = run(src, 300, &mut |_, _| Verdict::Proved);
        assert!(asked.is_empty() && !found.late && found.report.is_none());
        assert_eq!(found.given_up, [("small".to_owned(), GivenUp::Broken)]);
        // The others go on without it.
        let src = LOCK.to_owned() + "expect \"free\": always holder == none\n";
        let (asked, found) = run(&src, 300, &mut |_, _| Verdict::Proved);
        assert_eq!(asked[0], "1, 0 known, without {\"free\"}, quick");
        assert_eq!(asked[1], "1, 0 known, without {\"free\"}");
        assert_eq!(asked[2], "1, each for itself");
        assert_eq!(found.given_up, [("free".to_owned(), GivenUp::Broken)]);
        assert_eq!(names(&found), ["helper 1"]);
    }

    #[test]
    fn a_prover_that_fails() {
        let skip = BTreeSet::new();
        let task = Task {
            src: LOCK,
            parse: &qedo_core::parse,
            workers: 1,
            seed: 1,
            skip: &skip,
            end: Instant::now() + Duration::from_secs(300),
        };
        let mut said = vec![];
        let mut prove = |_: Question| Err::<Report, _>("no solver");
        let failed = suggest_with(&task, LITTLE, &mut prove, &mut |text| said.push(text));
        assert_eq!(failed.unwrap_err(), "no solver");
        assert_eq!(said[1..], ["asking the solver about 1 of 1 rules"]);
    }
}
