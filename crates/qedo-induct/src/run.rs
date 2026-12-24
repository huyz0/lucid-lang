//! The search for a short run that breaks a rule.
//!
//! There is one question for each sequence of steps, such as "`Ask`, then
//! `Answer`". Which copy takes a step and what it chooses is up to the solver,
//! so there are far fewer sequences than runs. Only a sequence that can happen
//! is made longer.
//!
//! The formulas allow all that the model does and a little more. So a rule that
//! no question breaks holds, but a run that is found has to be confirmed.

use crate::data::{Named, Run};
use crate::example;
use crate::expr::{Env, R};
use crate::model::{Model, Stop};
use crate::query::{at_start, condition, symbols, Answer, Proof, Question};
use crate::smt;
use crate::step::Path;
use qedo_core::ast::Expr;
use qedo_core::Span;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// How far to look.
#[derive(Clone, Debug)]
pub struct Bounds {
    /// The most steps of a run.
    pub steps: usize,
    pub sizes: Vec<Setting>,
    /// No more questions after this time.
    pub time: Duration,
}

/// What `check:` says about one size.
#[derive(Clone, Debug)]
pub struct Setting {
    /// The values of the constants that it gives several.
    pub constants: BTreeMap<String, i64>,
    /// The least and the largest number of type `int`. Another one in a state is
    /// an error, except in a timer. The formulas do not have this, so a rule
    /// never holds because of it. It only helps to find a run that the checker
    /// confirms.
    pub int: (i64, i64),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    Broken {
        run: Run,
        /// The least steps of a run for which it is not known whether it breaks
        /// the rule, and why.
        doubt: Option<(usize, String)>,
    },
    /// No run within the bounds breaks the rule.
    Nothing,
    Unknown {
        /// No run with this many steps or fewer breaks the rule.
        steps: Option<usize>,
        why: String,
    },
    /// The search does not cover the rule.
    Skipped(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Searched {
    pub name: String,
    /// Where the formula of the rule is, as in [`Named`].
    pub span: Option<Span>,
    pub found: Found,
}

/// Runs a batch of scripts within a time and returns the answer to each.
pub type Ask<'a> = &'a mut dyn FnMut(&[String], Duration) -> std::io::Result<Vec<Answer>>;

/// How many questions go to the solver at once.
const BATCH: usize = 32;
/// There can still be a run, since not every number that is not in the range is
/// an error.
const NUMBERS: &str = "the runs that were found have a number outside of the range of `int`";
const LARGE: &str = "a count or sum over a large set";

struct Rule<'a> {
    name: Named<'a>,
    formula: Expr,
    /// Whether it is about the first state only.
    start: bool,
    found: Option<Found>,
    /// The length of the first runs that are not decided, and why.
    doubt: Option<(usize, String)>,
}

impl Rule<'_> {
    fn doubt(&mut self, steps: usize, why: &str) {
        self.doubt.get_or_insert_with(|| (steps, why.into()));
    }
}

/// The model at one size.
struct Size<'a> {
    proof: Proof<'a>,
    /// What holds in the first state, also with the members of sets in a list.
    starts: [String; 2],
    /// What a question can say about the numbers in each state: nothing, then
    /// the conditions of [`crate::step::System::numbers`].
    numbers: Vec<String>,
    /// What has to hold for a step from a state.
    within: String,
    paths: Vec<Path>,
    /// For each rule that is covered, when it is not true.
    breaks: BTreeMap<usize, String>,
    /// The names of counts and sums over large sets. The solver takes any number
    /// for them.
    totals: Vec<String>,
    /// The names that are different in each state and step.
    names: BTreeSet<String>,
    /// The sequences of steps that can happen.
    level: Vec<Vec<usize>>,
}

/// What to ask about a sequence.
struct Asked {
    path: Vec<usize>,
    /// What has to be true in the last state.
    last: Rc<str>,
    show: bool,
    /// Which of [`Size::numbers`] holds in each state.
    numbers: usize,
}

/// Looks for a run that breaks a rule. `confirm` says whether a run is one of the model
/// and breaks the rule.
pub fn find(
    src: &str,
    ast: &qedo_core::ast::Model,
    bounds: &Bounds,
    ask: Ask,
    confirm: &mut dyn FnMut(Named, &Run) -> bool,
) -> std::io::Result<Result<Vec<Searched>, (String, usize)>> {
    let model = match Model::new(src, ast) {
        Ok(m) => m,
        Err(Stop { why, line }) => return Ok(Err((why, line))),
    };
    let mut search = Search {
        bounds,
        ask,
        confirm,
        error: None,
        begun: Instant::now(),
    };
    let result = search.run(&model);
    if let Some(e) = search.error {
        return Err(e);
    }
    Ok(result.map_err(|Stop { why, line }| (why, line)))
}

struct Search<'s> {
    bounds: &'s Bounds,
    ask: Ask<'s>,
    confirm: &'s mut dyn FnMut(Named, &Run) -> bool,
    error: Option<std::io::Error>,
    begun: Instant,
}

fn stop(why: &str) -> Stop {
    Stop {
        why: why.into(),
        line: 1,
    }
}

impl Search<'_> {
    fn run<'a>(&mut self, m: &'a Model<'a>) -> R<Vec<Searched>> {
        let rules = m.rules.iter().map(|(name, source)| {
            let (formula, found) = match condition(source) {
                Ok(formula) => (formula, None),
                Err(what) => {
                    let why = format!("the search does not cover {what}");
                    ((*source).clone(), Some(Found::Skipped(why)))
                }
            };
            let span = Some(source.span);
            Rule {
                name: Named { name, span },
                formula,
                start: at_start(source),
                found,
                doubt: None,
            }
        });
        let mut rules: Vec<_> = rules.collect();
        let mut sizes = vec![];
        let mut starts = false;
        // Whether the time is up.
        let mut done = false;
        for at in &self.bounds.sizes {
            done = self.left().is_none();
            if done {
                break;
            }
            match self.size(m, at, &mut rules) {
                Ok(size) => sizes.push(size),
                Err(_) if self.left().is_none() => {
                    done = true;
                    break;
                }
                Err(e) => return Err(e),
            }
        }
        for steps in 0..=self.bounds.steps {
            for size in &mut sizes {
                done = done || self.step(size, steps, &mut rules).is_none();
                starts |= !size.level.is_empty();
            }
            if done {
                let why = "there was no time for longer runs";
                rules.iter_mut().for_each(|rule| rule.doubt(steps, why));
                break;
            }
            if !starts {
                return Err(stop("the model has no initial state"));
            }
            for rule in rules.iter_mut().filter(|rule| rule.start) {
                rule.close();
            }
            let over = sizes.iter().all(|size| size.level.is_empty());
            if over || rules.iter().all(|rule| rule.found.is_some()) {
                break;
            }
        }
        let monitors = m.monitors.iter().map(|name| Searched {
            name: (*name).into(),
            span: None,
            found: Found::Skipped("the search does not cover monitors".into()),
        });
        rules.iter_mut().for_each(Rule::close);
        let rules = rules.into_iter().filter_map(|rule| {
            let Named { name, span } = rule.name;
            let name = name.into();
            rule.found.map(|found| Searched { name, span, found })
        });
        Ok(rules.chain(monitors).collect())
    }

    fn size<'a>(&self, m: &'a Model<'a>, at: &Setting, rules: &mut [Rule]) -> R<Size<'a>> {
        let until = self.begun.checked_add(self.bounds.time);
        Size::new(m, at, until, rules)
    }

    /// Looks at the runs with this many steps. Nothing if the time is up.
    fn step(&mut self, size: &mut Size, steps: usize, rules: &mut [Rule]) -> Option<()> {
        let mut asked: Vec<Asked> = vec![];
        if steps == 0 {
            asked.push(Asked::about(vec![]));
        } else {
            for path in std::mem::take(&mut size.level) {
                asked.extend((0..size.paths.len()).map(|next| {
                    let mut path = path.clone();
                    path.push(next);
                    Asked::about(path)
                }));
            }
        }
        // The last runs need not be made longer.
        if steps == 0 || steps < self.bounds.steps {
            let answers = self.answers(size, &asked)?;
            let mut answers = answers.into_iter();
            asked.retain(|_| answers.next() != Some(Answer::Unsat));
        }
        size.level = asked.into_iter().map(|asked| asked.path).collect();
        // Most runs break no rule at all, which takes one question.
        let open = |rules: &[Rule], size: &Size, path: &[usize]| -> Vec<usize> {
            let breaks = size.breaks.keys().copied();
            let open = breaks.filter(|i| rules[*i].found.is_none() && size.changes(path, *i));
            open.collect()
        };
        let mut asked = vec![];
        // The same text for many sequences.
        let mut texts: BTreeMap<Vec<usize>, Rc<str>> = BTreeMap::new();
        for path in &size.level {
            let open = open(rules, size, path);
            if !open.is_empty() {
                let any = |open: &Vec<usize>| smt::or(open.iter().map(|i| &size.breaks[i])).into();
                asked.push(Asked {
                    path: path.clone(),
                    last: texts.entry(open).or_insert_with_key(any).clone(),
                    show: false,
                    numbers: 0,
                });
            }
        }
        let answers = self.answers(size, &asked)?;
        for (first, answer) in asked.into_iter().zip(answers) {
            if answer == Answer::Unsat {
                continue;
            }
            for i in open(rules, size, &first.path) {
                let rule = &mut rules[i];
                for numbers in 0..size.numbers.len() {
                    let one = [Asked {
                        path: first.path.clone(),
                        last: size.breaks[&i].as_str().into(),
                        show: true,
                        numbers,
                    }];
                    match self.answers(size, &one)?.pop() {
                        Some(Answer::Sat(values)) => {
                            let run = size.read(&first.path, &values);
                            if (self.confirm)(rule.name, &run) {
                                let doubt = rule.doubt.take();
                                rule.found = Some(Found::Broken { run, doubt });
                            } else if numbers + 1 < size.numbers.len() {
                                continue;
                            } else {
                                rule.doubt(steps, size.why_not());
                            }
                        }
                        // There are runs, but none of them is confirmed.
                        Some(Answer::Unsat) if numbers > 0 => rule.doubt(steps, NUMBERS),
                        Some(Answer::Unknown(why)) => rule.doubt(steps, &why),
                        _ => {}
                    }
                    break;
                }
            }
        }
        Some(())
    }

    /// The answers of the solver, or nothing if the time is up.
    fn answers(&mut self, size: &Size, asked: &[Asked]) -> Option<Vec<Answer>> {
        let mut out = vec![];
        for asked in asked.chunks(BATCH) {
            let scripts: Vec<_> = asked
                .iter()
                .map(|asked| size.script(asked, false))
                .collect();
            let mut answers = self.batch(&scripts)?;
            // Another way to ask the same sometimes gets an answer.
            let unknown = |answer: &&mut Answer| matches!(answer, Answer::Unknown(_));
            let pairs = asked.iter().zip(&mut answers);
            let again: Vec<_> = pairs.filter(|(_, answer)| unknown(answer)).collect();
            let scripts: Vec<_> = again
                .iter()
                .map(|(asked, _)| size.script(asked, true))
                .collect();
            if !scripts.is_empty() {
                let new = self.batch(&scripts)?;
                for ((_, answer), new) in again.into_iter().zip(new) {
                    *answer = new;
                }
            }
            out.extend(answers);
        }
        Some(out)
    }

    /// Nothing if the time is up.
    fn left(&self) -> Option<Duration> {
        self.bounds.time.checked_sub(self.begun.elapsed())
    }

    fn batch(&mut self, scripts: &[String]) -> Option<Vec<Answer>> {
        let left = self.left()?;
        if self.error.is_some() {
            return None;
        }
        match (self.ask)(scripts, left) {
            Ok(answers) => Some(answers),
            Err(e) => {
                self.error = Some(e);
                None
            }
        }
    }
}

impl Rule<'_> {
    /// Ends the search for a rule.
    fn close(&mut self) {
        let doubt = self.doubt.take();
        self.found.get_or_insert_with(|| match doubt {
            None => Found::Nothing,
            Some((steps, why)) => Found::Unknown {
                steps: steps.checked_sub(1),
                why,
            },
        });
    }
}

impl Asked {
    /// Whether the steps can happen.
    fn about(path: Vec<usize>) -> Asked {
        Asked {
            path,
            last: "true".into(),
            show: false,
            numbers: 0,
        }
    }
}

impl<'a> Size<'a> {
    fn new(
        m: &'a Model<'a>,
        at: &Setting,
        until: Option<Instant>,
        rules: &mut [Rule],
    ) -> R<Size<'a>> {
        let fixed = &at.constants;
        if let Some(name) = m.swept.iter().find(|name| !fixed.contains_key(**name)) {
            return Err(stop(&format!("`{name}` has no value to look at")));
        }
        let mut proof = Proof::new(m, fixed.clone())?;
        let now = proof.now.clone();
        let mut start = |lists: bool| {
            proof.cx.duties.clear();
            proof.cx.lists = lists;
            let start = proof.sys.initial(&mut proof.cx, &now);
            proof.cx.lists = false;
            let duties = proof.cx.duties.drain(..).map(|duty| duty.sure);
            Ok(smt::and(duties.chain([start?])))
        };
        let starts = [start(false)?, start(true)?];
        proof.cx.lists = true;
        let mut numbers = vec!["true".to_owned()];
        numbers.extend(proof.sys.numbers(&mut proof.cx, &now, at.int)?);
        numbers.dedup();
        proof.cx.lists = false;
        proof.cx.duties.clear();
        proof.cx.until = until;
        let within = match m.within {
            None => "true".into(),
            Some(e) => {
                let term = proof.cx.truth(&Env::new(&now), e)?;
                let duties = proof.cx.duties.drain(..).map(|duty| duty.sure);
                smt::and(duties.chain([term]))
            }
        };
        let (mut paths, _) = proof.sys.steps(&mut proof.cx, &now)?;
        proof.cx.duties.clear();
        // Another sequence has the same runs without a step that changes nothing.
        paths.retain(|path| path.state != now && !path.cond.iter().any(|c| c == "false"));
        let mut names: BTreeSet<_> = now.values().cloned().collect();
        for path in &paths {
            names.extend(symbols(&proof.cx, path).into_iter().map(|(name, _)| name));
        }
        let mut breaks = BTreeMap::new();
        for (i, rule) in rules.iter_mut().enumerate() {
            if rule.found.is_some() {
                continue;
            }
            proof.cx.was = false;
            // The checker has an error for a rule that makes a value with a number
            // outside of the range.
            proof.cx.int = Some(at.int);
            let holds = proof.rule(&rule.formula, &now, None);
            proof.cx.int = None;
            match holds {
                _ if proof.cx.was => {
                    let why = "the search does not cover rules about a step";
                    rule.found = Some(Found::Skipped(why.into()));
                }
                Err(Stop { why, line }) => {
                    rule.found = Some(Found::Skipped(format!("{why} (line {line})")));
                }
                Ok(holds) => {
                    breaks.insert(i, smt::not(&holds));
                }
            }
        }
        let totals = proof.cx.totals.iter().map(|total| total.name.clone());
        let totals: Vec<_> = totals.collect();
        names.extend(totals.iter().cloned());
        Ok(Size {
            totals,
            proof,
            starts,
            numbers,
            within,
            paths,
            breaks,
            names,
            level: vec![],
        })
    }

    /// Whether the last step can make a difference for a rule.
    fn changes(&self, path: &[usize], rule: usize) -> bool {
        let Some(last) = path.last() else {
            return true;
        };
        let breaks = &self.breaks[&rule];
        // The name of a count does not say what it reads.
        if self.proof.has_total(breaks) {
            return true;
        }
        let mut slots = self.proof.now.iter();
        slots
            .any(|(key, symbol)| self.paths[*last].state[key] != *symbol && breaks.contains(symbol))
    }

    /// A term about a state or a step, for the one at a position of the run.
    fn at(&self, term: &str, i: usize) -> String {
        let mut out = String::with_capacity(term.len() + 16);
        for part in term.split_inclusive(['(', ')', ' ', '\n']) {
            let word = part.trim_end_matches(['(', ')', ' ', '\n']);
            out.push_str(word);
            if self.names.contains(word) {
                out.push_str(&format!("@{i}"));
            }
            out.push_str(&part[word.len()..]);
        }
        out
    }

    /// The question about each step, for the terms that show it.
    fn questions(&self, path: &[usize]) -> Vec<Question> {
        let about = |next: Option<&usize>| {
            let mut question = Question::about(vec![]);
            question.path = next.map(|next| self.paths[*next].clone());
            question
        };
        match path {
            [] => vec![about(None)],
            path => path.iter().map(|next| about(Some(next))).collect(),
        }
    }

    fn script(&self, asked: &Asked, again: bool) -> String {
        let (cx, slots) = (&self.proof.cx, &self.proof.sys.slots);
        let mut out = self.proof.head(again);
        for slot in slots {
            let (name, sort) = (&self.proof.now[&slot.key], slot.sort(cx));
            out.push_str(&format!("(declare-const {name}@0 {sort})\n"));
        }
        self.proof.built(&mut out);
        let mut add = |line: String| {
            out.push_str(&line);
            out.push('\n');
        };
        for (i, total) in
            (0..=asked.path.len()).flat_map(|i| self.totals.iter().map(move |t| (i, t)))
        {
            add(format!("(declare-const {total}@{i} Int)"));
        }
        for fact in &self.proof.facts {
            add(format!("(assert {})", self.at(fact, 0)));
        }
        let start = &self.starts[usize::from(again)];
        add(format!("(assert {})", self.at(start, 0)));
        let numbers = &self.numbers[asked.numbers];
        add(format!("(assert {})", self.at(numbers, 0)));
        for (i, next) in asked.path.iter().enumerate() {
            let path = &self.paths[*next];
            for (name, sort) in symbols(cx, path) {
                add(format!("(declare-const {name}@{i} {sort})"));
            }
            for cond in [&self.within].into_iter().chain(&path.cond) {
                add(format!("(assert {})", self.at(cond, i)));
            }
            for slot in slots {
                let (name, sort) = (&self.proof.now[&slot.key], slot.sort(cx));
                let value = self.at(&path.state[&slot.key], i);
                add(format!("(define-fun {name}@{} () {sort} {value})", i + 1));
            }
            add(format!("(assert {})", self.at(numbers, i + 1)));
        }
        add(format!(
            "(assert {})",
            self.at(&asked.last, asked.path.len())
        ));
        let mut terms = vec![];
        if asked.show {
            for (i, q) in self.questions(&asked.path).iter().enumerate() {
                let step = example::terms(&self.proof, q).into_iter();
                terms.extend(step.map(|(term, sort)| (self.at(&term, i), sort)));
            }
        }
        self.proof.ask(&mut out, terms);
        out
    }

    /// Why a run that the solver found is not one of the model.
    fn why_not(&self) -> &'static str {
        match self.totals.is_empty() {
            true => "the checker does not confirm the run that was found",
            false => LARGE,
        }
    }

    /// The run that the values from the solver make up.
    fn read(&self, path: &[usize], values: &str) -> Run {
        let mut pairs = smt::parts(values).into_iter();
        let questions = self.questions(path).into_iter().map(|q| {
            let count = example::terms(&self.proof, &q).len();
            let values: Vec<_> = pairs.by_ref().take(count).collect();
            example::read_example(&self.proof, &q, &format!("({})", values.join(" ")))
        });
        let mut examples: Vec<_> = questions.collect();
        let start = std::mem::take(&mut examples[0].before);
        Run {
            sizes: self.proof.cx.fixed.clone(),
            start,
            steps: examples.into_iter().filter_map(|e| e.step).collect(),
        }
    }
}
