//! One run of a model that the debugger walks along: a counterexample, or
//! steps that the person chooses.
use crate::expressions::Expressions;
use qedo_checker::{
    ir::{Model, SlotInit, UnitKind},
    places::{find, key, places, Place},
    report::{changes, describe_step},
    value::Value,
    walk::{self, Taken},
    PropResult, Report, Trace, Verdict,
};
use qedo_core::{
    ast::{ActorItem, ItemKind},
    lexer::{lex, Token, TokenKind as T},
    LineIndex, Span,
};
use serde_json::{json, Value as Json};
use std::ops::Range;

/// What is debugged.
pub(super) struct Program {
    pub(super) path: String,
    pub(super) source: String,
}

/// Something with parts that the editor asks for when it is opened.
#[derive(Clone)]
enum Node {
    Changed(usize),
    Variables(usize),
    Actors(usize),
    /// A copy of an actor in a state.
    Copy(usize, u32, u32),
    Channels(usize),
    Rules(usize),
    Value(Value),
}

/// Why the run stopped here.
#[derive(Debug, PartialEq)]
pub(super) enum Stop {
    Step,
    Breakpoint,
    /// A rule is broken, or a step goes wrong.
    Trouble(String),
    /// It could not move.
    Stays(String),
}

pub(super) struct Session {
    program: Program,
    /// Which combination of constants.
    index: usize,
    m: Model,
    places: Vec<Place>,
    lines: LineIndex,
    /// For steps that no line says, such as a lost message: the line of the
    /// channel or actor.
    declared: Vec<Option<usize>>,
    run: Vec<Taken>,
    at: usize,
    /// The step that the end of the run returns to.
    loop_start: Option<usize>,
    /// What goes wrong at the end of the run.
    failure: Option<String>,
    nodes: Vec<Node>,
    /// How many names the model has without those of expressions.
    names: usize,
}

impl Session {
    pub(super) fn new(
        program: Program,
        index: usize,
        m: Model,
        run: Vec<Taken>,
        trace: Option<&Trace>,
    ) -> Session {
        let lines = LineIndex::new(&program.source);
        Session {
            declared: declared(&m, &program.source, &lines),
            places: places(&m),
            lines,
            program,
            index,
            run,
            at: 0,
            loop_start: trace.and_then(|t| t.loop_start),
            names: m.syms.names().len(),
            failure: trace.and_then(|t| t.failure.clone()),
            nodes: vec![],
            m,
        }
    }

    /// The step of the model that step `i` of the run takes.
    fn place(&self, i: usize) -> Option<&Place> {
        let key = key(&self.m, &self.run[i - 1].state, self.run[i].unit?)?;
        find(&self.places, key)
    }

    /// The line where step `i` of the run is written.
    fn line(&self, i: usize) -> Option<usize> {
        let unit = self.run[i].unit?;
        match self.place(i) {
            Some(place) => Some(place.line(&self.program.source, &self.lines)),
            None => self.declared[unit as usize],
        }
    }

    fn text(&self, i: usize) -> String {
        if i == 0 {
            return "initial state".into();
        }
        let text = describe_step(&self.m, self.run[i].unit, &self.run[i].events);
        match self.loop_start {
            Some(start) if i + 1 == self.run.len() => {
                format!("{text} (back to step {start}; repeats forever)")
            }
            _ => text,
        }
    }

    /// The rules that step `i` breaks and the one before did not, or what
    /// goes wrong at the end.
    pub(super) fn trouble(&self, i: usize) -> Option<String> {
        let broken = |n: usize| walk::broken(&self.m, &self.run[..n]);
        let before = broken(i);
        let new: Vec<_> = broken(i + 1)
            .into_iter()
            .filter(|rule| !before.contains(rule))
            .collect();
        let last = i + 1 == self.run.len();
        match (new.as_slice(), &self.failure) {
            ([], Some(why)) if last => Some(why.clone()),
            ([], _) => None,
            _ => Some(format!("Broken here: {}", new.join("; "))),
        }
    }

    fn arrive(&mut self, at: usize) -> Stop {
        self.at = at;
        self.nodes.clear();
        self.trouble(at).map_or(Stop::Step, Stop::Trouble)
    }

    /// The step after this one in the known run, which may go round.
    fn following(&self) -> Option<usize> {
        match (self.at + 1 < self.run.len(), self.loop_start) {
            (true, _) => Some(self.at + 1),
            (false, Some(start)) => Some(start + 1),
            _ => None,
        }
    }

    /// The next step of the run, or a possible one where it ends.
    pub(super) fn next(&mut self) -> Stop {
        if let Some(at) = self.following() {
            return self.arrive(at);
        }
        let choices = walk::choices(&self.m, &self.run[self.at].state);
        match choices.iter().position(|c| c.result.is_ok()) {
            Some(n) => self.take(n),
            None if choices.is_empty() => Stop::Stays("No step is possible here.".into()),
            None => self.take(0),
        }
    }

    pub(super) fn back(&mut self) -> Stop {
        match self.at {
            0 => Stop::Stays("This is where the run starts.".into()),
            at => self.arrive(at - 1),
        }
    }

    /// Goes to step `at` of the run.
    pub(super) fn jump(&mut self, at: usize) -> Stop {
        self.arrive(at)
    }

    /// Whether the step that led here has one of these lines.
    fn breaks(&self, breakpoints: &[usize]) -> bool {
        let place = match self.at {
            0 => None,
            at => self.place(at),
        };
        let lines = place.map(|p| p.lines(&self.program.source, &self.lines));
        let mut lines = lines.unwrap_or_default().into_iter();
        lines.any(|(first, last)| breakpoints.iter().any(|b| (first..=last).contains(b)))
    }

    /// Moves to a breakpoint, to trouble or to the end of the run.
    /// Runs from the start to the first of these.
    pub(super) fn begin(&mut self, breakpoints: &[usize]) -> Stop {
        match self.arrive(0) {
            Stop::Step => self.go(true, breakpoints),
            trouble => trouble,
        }
    }

    pub(super) fn go(&mut self, forward: bool, breakpoints: &[usize]) -> Stop {
        let last = self.run.len() - 1;
        let left = match self.loop_start {
            _ if !forward => self.at,
            Some(start) if self.at == last => last - start,
            _ => last - self.at,
        };
        if left == 0 {
            return Stop::Stays(match forward {
                true => "The run ends here. Step to go on from this state.".into(),
                false => "This is where the run starts.".into(),
            });
        }
        for _ in 0..left {
            let stop = match forward {
                true => self.next(),
                false => self.back(),
            };
            if stop != Stop::Step {
                return stop;
            }
            if self.breaks(breakpoints) {
                return Stop::Breakpoint;
            }
        }
        Stop::Step
    }

    /// The steps that are possible in the state of a frame.
    pub(super) fn steps(&self, at: usize) -> Vec<Json> {
        let state = &self.run[at].state;
        let choices = walk::choices(&self.m, state);
        let step = |(n, choice): (usize, &walk::Choice)| {
            let (changes, error) = match &choice.result {
                Ok(taken) => (changes(&self.m, Some(state), &taken.state), None),
                Err(why) => (vec![], Some(why)),
            };
            json!({"id": n, "text": choice.text, "changes": changes, "error": error})
        };
        choices.iter().enumerate().map(step).collect()
    }

    /// Takes one of the possible steps. The run goes on from there.
    pub(super) fn take(&mut self, n: usize) -> Stop {
        let choices = walk::choices(&self.m, &self.run[self.at].state);
        let Some(choice) = choices.into_iter().nth(n) else {
            return Stop::Stays(format!("There is no step {n} here."));
        };
        let taken = match choice.result {
            Ok(taken) => taken,
            Err(why) => return Stop::Trouble(format!("{} goes wrong: {why}", choice.text)),
        };
        let same = |known: &Taken| {
            (known.unit, &known.events, &known.state) == (taken.unit, &taken.events, &taken.state)
        };
        if !self.run.get(self.at + 1).is_some_and(same) {
            self.run.truncate(self.at + 1);
            self.run.push(taken);
            self.loop_start = None;
            self.failure = None;
        }
        self.arrive(self.at + 1)
    }

    /// The run so far, the last step on top.
    pub(super) fn frames(&self) -> Vec<Json> {
        let frame = |i: usize| {
            let line = self.line(i);
            let mut frame = json!({
                "id": i + 1,
                "name": format!("{i}. {}", self.text(i)),
                "line": line.unwrap_or(0),
                "column": usize::from(line.is_some()),
            });
            match line {
                Some(_) => frame["source"] = self.source(),
                None => frame["presentationHint"] = json!("label"),
            }
            frame
        };
        (0..=self.at).rev().map(frame).collect()
    }

    pub(super) fn source(&self) -> Json {
        let path = std::path::Path::new(&self.program.path);
        let name = path.file_name().map(|n| n.to_string_lossy());
        json!({"name": name, "path": self.program.path})
    }

    /// The step that a frame shows.
    pub(super) fn step(&self, frame: Option<u64>) -> Result<usize, String> {
        let Some(id) = frame else {
            return Ok(self.at);
        };
        let step = (id as usize).checked_sub(1).filter(|i| *i <= self.at);
        step.ok_or_else(|| format!("there is no frame {id}"))
    }

    fn node(&mut self, node: Node) -> usize {
        self.nodes.push(node);
        self.nodes.len()
    }

    pub(super) fn scopes(&mut self, i: usize) -> Json {
        let mut scopes = Vec::new();
        if i > 0 {
            scopes.push(("Changed by this step", Node::Changed(i)));
        }
        scopes.push(("Variables", Node::Variables(i)));
        if !self.m.actors.is_empty() {
            scopes.push(("Actors", Node::Actors(i)));
        }
        if !self.m.channels.is_empty() {
            scopes.push(("Channels", Node::Channels(i)));
        }
        if !self.m.properties.is_empty() {
            scopes.push(("Rules", Node::Rules(i)));
        }
        let scopes = scopes.into_iter().map(|(name, node)| {
            json!({"name": name, "expensive": false, "variablesReference": self.node(node)})
        });
        scopes.collect()
    }

    /// The parts of what `reference` stands for.
    pub(super) fn variables(&mut self, reference: usize) -> Result<Vec<Json>, String> {
        let node = reference.checked_sub(1).and_then(|n| self.nodes.get(n));
        let node = node.ok_or("these values are from an earlier step")?.clone();
        let text = |name: String, value: String| json!({"name": name, "value": value, "variablesReference": 0});
        Ok(match node {
            Node::Changed(i) => {
                let all = changes(&self.m, Some(&self.run[i - 1].state), &self.run[i].state);
                let part =
                    |line: String| match line.split_once(" = ").or_else(|| line.split_once(" is "))
                    {
                        Some((name, value)) => text(name.into(), value.into()),
                        None => text(line, String::new()),
                    };
                all.into_iter().map(part).collect()
            }
            Node::Variables(i) => {
                let state = self.run[i].state.clone();
                let slots = self.m.slots.iter().zip(state.iter());
                let own = slots.filter(|(slot, _)| matches!(slot.init, SlotInit::Var(_, None)));
                let own: Vec<_> = own.map(|(s, v)| (s.name.clone(), v.clone())).collect();
                self.values(own)
            }
            Node::Actors(i) => {
                let mut out = Vec::new();
                for a in 0..self.m.actors.len() as u32 {
                    for c in 0..self.m.actors[a as usize].copies {
                        let position = self.position(i, a, c);
                        let node = self.node(Node::Copy(i, a, c));
                        out.push(json!({
                            "name": self.m.actor_copy_name(a, c),
                            "value": position,
                            "variablesReference": node,
                        }));
                    }
                }
                out
            }
            Node::Copy(i, a, c) => {
                let actor = &self.m.actors[a as usize];
                let vars = actor.vars.iter().enumerate().map(|(n, var)| {
                    let value = &self.run[i].state[actor.slot(c, n as u32)];
                    (self.m.syms.name(var.name).to_string(), value.clone())
                });
                let vars = vars.collect();
                self.values(vars)
            }
            Node::Channels(i) => {
                let channels = self.m.channels.iter();
                let slots = channels.flat_map(|c| c.base..c.base + c.instances);
                let queues = slots.map(|slot| {
                    let slot = slot as usize;
                    (
                        self.m.slots[slot].name.clone(),
                        self.run[i].state[slot].clone(),
                    )
                });
                let queues = queues.collect();
                self.values(queues)
            }
            Node::Rules(i) => {
                let broken = walk::broken(&self.m, &self.run[..=i]);
                let unjudged = walk::unjudged(&self.m);
                let rule = |name: &str| {
                    let quoted = format!("\"{name}\"");
                    let state = if broken.iter().any(|b| b.starts_with(&quoted)) {
                        "broken here"
                    } else if unjudged.contains(&name) {
                        "only a check can tell"
                    } else {
                        "holds here"
                    };
                    text(name.into(), state.into())
                };
                self.m.properties.iter().map(|p| rule(&p.name)).collect()
            }
            Node::Value(v) => {
                let parts = self.parts(&v);
                self.values(parts)
            }
        })
    }

    /// Where a copy of an actor is.
    fn position(&self, i: usize, a: u32, c: u32) -> String {
        let actor = &self.m.actors[a as usize];
        let state = &self.run[i].state;
        let holds =
            |offset: Option<u32>| offset.map(|o| state[actor.slot(c, o)] == Value::Bool(true));
        if holds(actor.alive) == Some(false) {
            return "not there".into();
        }
        if holds(actor.crashed) == Some(true) {
            return "crashed".into();
        }
        let process = actor.pc.zip(actor.process.as_ref());
        let at = process.map(|(pc, process)| match &state[actor.slot(c, pc)] {
            Value::Int(at) => {
                let label = usize::try_from(*at).ok();
                let label = label.and_then(|at| process.label_at.get(&at));
                label.map_or("done".into(), |l| format!("at {}", self.m.syms.name(*l)))
            }
            _ => String::new(),
        });
        at.unwrap_or_default()
    }

    fn values(&mut self, all: Vec<(String, Value)>) -> Vec<Json> {
        let value = |(name, v): (String, Value)| {
            let mut out = self.value(&v);
            out["name"] = json!(name);
            out
        };
        all.into_iter().map(value).collect()
    }

    fn value(&mut self, v: &Value) -> Json {
        let node = match self.parts(v).is_empty() {
            true => 0,
            false => self.node(Node::Value(v.clone())),
        };
        json!({"value": self.m.show(v), "variablesReference": node})
    }

    /// What a value consists of.
    fn parts(&self, v: &Value) -> Vec<(String, Value)> {
        let numbered = |items: &[Value]| {
            let items = items.iter().enumerate();
            items.map(|(n, v)| (format!("[{n}]"), v.clone())).collect()
        };
        match v {
            Value::Tuple(items) | Value::List(items) => numbered(items),
            Value::Set(items) => numbered(&items.iter().cloned().collect::<Vec<_>>()),
            Value::Map(entries) => {
                let entries = entries.iter();
                entries
                    .map(|(k, v)| (format!("[{}]", self.m.show(k)), v.clone()))
                    .collect()
            }
            Value::Record(fields) => {
                let fields = fields.iter();
                fields
                    .map(|(name, v)| (self.m.syms.name(*name).to_string(), v.clone()))
                    .collect()
            }
            Value::Variant(name, fields) => {
                let names = self.m.variant_fields.get(name).into_iter().flatten();
                names
                    .zip(fields.iter())
                    .map(|(name, v)| (self.m.syms.name(*name).to_string(), v.clone()))
                    .collect()
            }
            _ => vec![],
        }
    }

    /// Writes `x` as `Worker[1].x`, and `me` as `Worker[1]`, for the actor
    /// that took step `i`.
    fn qualify(&self, expression: &str, i: usize) -> String {
        let unit = self.run[i].unit.map(|unit| &self.m.units[unit as usize]);
        let Some((a, c)) = unit.and_then(|unit| unit.owner) else {
            return expression.into();
        };
        let copy = self.m.actor_copy_name(a, c);
        let vars = &self.m.actors[a as usize].vars;
        let text = |t: &Token| &expression[t.span.range()];
        let tokens = lex(expression).0;
        let bound = bound(&tokens, expression);
        let mut out = String::new();
        let mut done = 0;
        for (n, token) in tokens.iter().enumerate() {
            let name = text(token);
            let before = n.checked_sub(1).map(|n| &tokens[n]);
            // The name of a field or of a step.
            let part =
                before.is_some_and(|t| t.kind == T::Dot || text(t) == "at") || labels(&tokens, n);
            let hidden = bound.iter().any(|(b, at)| *b == name && at.contains(&n));
            if token.kind != T::Ident || part || hidden {
                continue;
            }
            let own = vars.iter().any(|v| self.m.syms.name(v.name) == name);
            if own || name == "me" {
                out.push_str(&expression[done..token.span.start as usize]);
                out.push_str(&copy);
                if own {
                    out.push('.');
                    out.push_str(name);
                }
                done = token.span.end as usize;
            }
        }
        out + &expression[done..]
    }

    /// The value of an expression in the state of a frame. An actor's own
    /// variables need no prefix in the frames of its steps.
    pub(super) fn evaluate(&mut self, expression: &str, i: usize) -> Result<Json, String> {
        let list = [self.qualify(expression.trim(), i)];
        let (added, models) = Expressions::add(&self.program.path, &self.program.source, &list)?;
        let m = &models[self.index];
        // The states name things by number. The expression comes last, so it
        // only adds names.
        if !m
            .syms
            .names()
            .starts_with(&self.m.syms.names()[..self.names])
        {
            return Err("this expression cannot be worked out here".into());
        }
        let prev = &self.run[i.saturating_sub(1)].state;
        let value = added.value(m, 0, prev, &self.run[i].state)?;
        self.m.syms = m.syms.clone();
        let mut out = self.value(&value);
        out["result"] = out["value"].take();
        Ok(out)
    }

    /// The run as the document that diagrams are drawn from.
    pub(super) fn view(&self) -> String {
        let trace = Trace {
            steps: self.run.iter().map(|t| t.step.clone()).collect(),
            loop_start: self.loop_start,
            failure: self.failure.clone(),
        };
        let report = Report {
            model: self.m.clone(),
            results: vec![PropResult {
                name: "this run".into(),
                binding: String::new(),
                verdict: Verdict::Witnessed(trace),
            }],
            states: self.run.len(),
            steps: self.run.len() - 1,
            depth: 0,
            limits: Default::default(),
            fired: vec![],
            coverage: vec![],
            error: None,
            graph: None,
        };
        qedo_checker::json::document(&self.program.source, &[report])
    }

    pub(super) fn at(&self) -> usize {
        self.at
    }
}

/// The names that an expression gives to other things, as `all x in S` does,
/// and the tokens where they mean that.
fn bound<'e>(tokens: &[Token], expression: &'e str) -> Vec<(&'e str, Range<usize>)> {
    let mut out = Vec::new();
    for (n, _) in tokens.iter().enumerate().filter(|(_, t)| t.kind == T::In) {
        let names = tokens[..n].iter().rev();
        let names = names.take_while(|t| matches!(t.kind, T::Ident | T::Comma));
        let names: Vec<_> = names.map(|t| &expression[t.span.range()]).collect();
        let first = n - names.len();
        let before = first.checked_sub(1).map(|n| tokens[n].kind);
        let word = names.iter().any(|n| ["each", "count", "sum"].contains(n));
        if !word && !matches!(before, Some(T::All | T::KwSome | T::For)) {
            continue;
        }
        // In brackets, as far as they go. `{x: 1 for x in S}` names it late.
        let start = match before {
            Some(T::For) => first - outside(tokens[..first].iter().rev(), true),
            _ => first,
        };
        let end = n + outside(tokens[n..].iter(), false);
        out.extend(names.into_iter().map(|name| (name, start..end)));
    }
    out
}

/// How many tokens there are up to a bracket around them, or to the end.
fn outside<'t>(tokens: impl Iterator<Item = &'t Token>, back: bool) -> usize {
    let mut depth = 0;
    let inside = tokens.take_while(|t| {
        depth += match t.kind {
            T::LBrace | T::LParen | T::LBracket => 1,
            T::RBrace | T::RParen | T::RBracket => -1,
            _ => 0,
        };
        depth != if back { 1 } else { -1 }
    });
    inside.count()
}

/// Whether token `n` names a field, as in `Point { x: 1 }` or `Data(n: 1)`.
fn labels(tokens: &[Token], n: usize) -> bool {
    if tokens.get(n + 1).is_none_or(|t| t.kind != T::Colon) {
        return false;
    }
    let inside = outside(tokens[..n].iter().rev(), true);
    let through = tokens[n - inside..n].iter().any(|t| t.kind == T::In);
    // After a name, and not a map or what a quantifier goes through.
    let bracket = n.checked_sub(inside + 1);
    let name = bracket.and_then(|at| at.checked_sub(1));
    name.is_some_and(|at| tokens[at].kind == T::Ident) && !through
}

/// The line that brings each step that the checker adds: of the channel that
/// loses messages, or of the actor that crashes.
fn declared(m: &Model, source: &str, lines: &LineIndex) -> Vec<Option<usize>> {
    let ast = qedo_core::parse(source).model;
    let line = |span: Span| lines.line_col(source, span.start).0;
    let find = |wanted: &dyn Fn(&ItemKind) -> Option<Span>| {
        ast.items
            .iter()
            .find_map(|item| wanted(&item.kind))
            .map(line)
    };
    let channel = |chan: u32| {
        let name = &m.channels[chan as usize].name;
        find(&|item| match item {
            ItemKind::Channel(c) if c.name.name == *name => Some(c.span),
            _ => None,
        })
    };
    let units = m.units.iter().map(|unit| match &unit.kind {
        UnitKind::Lose { chan, .. } | UnitKind::Duplicate { chan, .. } => channel(*chan),
        UnitKind::Tick => find(&|item| match item {
            ItemKind::Actor(a) => a.items.iter().find_map(|item| match item {
                ActorItem::Timer { span, .. } => Some(*span),
                _ => None,
            }),
            _ => None,
        }),
        _ => {
            let (a, _) = unit.owner?;
            let name = &m.actors[a as usize].name;
            find(&|item| match item {
                ItemKind::Actor(a) if a.name.name == *name => Some(a.span),
                _ => None,
            })
        }
    });
    units.collect()
}
