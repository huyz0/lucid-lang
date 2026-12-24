//! Examples as data: values, states and steps, and how to show them the way
//! Qedo writes them.

use crate::value::SHORT;
use qedo_core::Span;
use std::collections::BTreeMap;
use std::fmt::{self, Display, Formatter};

/// A value in an example.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Bool(bool),
    Int(i128),
    None,
    /// One of the names of a type.
    Name(String),
    /// A copy of an actor with its key, or the only one.
    Actor(String, Option<Box<Value>>),
    Tuple(Vec<Value>),
    /// A record, or a variant if it has a name.
    Fields(Option<String>, Vec<(String, Value)>),
    Set(Vec<Value>),
    /// The values at some keys, and the one at all others if there are more.
    Map(Vec<(Value, Value)>, Option<Box<Value>>),
    /// The first items and the length.
    List(Vec<Value>, usize),
    /// What the solver gives in the place of a value, or nothing.
    Formula(String),
}

/// What a state has a value for.
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    /// A variable of the model, or of an actor.
    Variable(String),
    /// The messages that wait in a channel.
    Messages(String),
    /// The label of the step that a process is at, or `none` at its end.
    Position,
    Crashed,
}

/// A part of a state.
#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    pub part: Part,
    /// The copy of the actor that has it. The key is a formula if the copies
    /// are too many to list.
    pub copy: Option<Value>,
    pub value: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub name: String,
    /// The copy of an actor that takes it.
    pub by: Option<Value>,
    pub choices: Vec<Choice>,
    pub after: Vec<Held>,
}

/// A value that a step chooses.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub name: String,
    pub value: Value,
    /// Whether the model has a `pick` or a parameter for it. It has none for the
    /// message that arrives next, for example.
    pub written: bool,
}

/// A rule by its name and place, because two rules can have the same name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Named<'a> {
    pub name: &'a str,
    /// Where its formula is, if that is known.
    pub span: Option<Span>,
}

impl<'a> From<&'a str> for Named<'a> {
    fn from(name: &'a str) -> Self {
        Named { name, span: None }
    }
}

/// A state that breaks a rule, or a step to one.
#[derive(Clone, Debug, PartialEq)]
pub struct Example {
    /// The values of the constants that stand for any number.
    pub sizes: BTreeMap<String, i64>,
    pub before: Vec<Held>,
    pub step: Option<Step>,
    /// The runtime error, if that is what is wrong.
    pub error: Option<String>,
}

/// A run of the model that breaks a rule in its last state.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    /// The values of the constants that `check:` gives several.
    pub sizes: BTreeMap<String, i64>,
    pub start: Vec<Held>,
    pub steps: Vec<Step>,
}

/// A text and the value in it, of which the text can leave something out.
type Line<'a> = (String, &'a Value);

/// In the place of a value that is a formula.
const NOT_SHOWN: &str = "(not shown)";

impl Value {
    /// Whether a part of it is a formula.
    pub fn has_formula(&self) -> bool {
        match self {
            Value::Bool(_) | Value::Int(_) | Value::None | Value::Name(_) => false,
            Value::Actor(_, key) => key.iter().any(|key| key.has_formula()),
            Value::Tuple(items) | Value::Set(items) | Value::List(items, _) => {
                items.iter().any(Value::has_formula)
            }
            Value::Fields(_, fields) => fields.iter().any(|(_, value)| value.has_formula()),
            Value::Map(entries, others) => {
                let mut parts = entries.iter().flat_map(|(key, value)| [key, value]);
                parts.any(Value::has_formula) || others.iter().any(|v| v.has_formula())
            }
            Value::Formula(_) => true,
        }
    }

    /// The text for the value of `name`, for each key of a map by itself.
    fn lines(&self, name: &str) -> Vec<Line<'_>> {
        match self {
            Value::Map(entries, None) => {
                let entries = entries.iter();
                let lines = entries.flat_map(|(key, value)| value.lines(&format!("{name}[{key}]")));
                lines.collect()
            }
            value => vec![(format!("{name} = {value}"), value)],
        }
    }
}

fn join<T: Display>(items: impl IntoIterator<Item = T>) -> String {
    let items: Vec<_> = items.into_iter().map(|item| item.to_string()).collect();
    items.join(", ")
}

/// The text for a value. A long list is shortened.
impl Display for Value {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        match self {
            Value::Bool(held) => write!(f, "{held}"),
            Value::Int(n) => write!(f, "{n}"),
            Value::None => f.write_str("none"),
            Value::Name(name) | Value::Actor(name, None) => f.write_str(name),
            Value::Actor(name, Some(key)) => match key.as_ref() {
                Value::Formula(_) => write!(f, "{name}[…]"),
                key => write!(f, "{name}[{key}]"),
            },
            Value::Tuple(items) => write!(f, "({})", join(items)),
            Value::Fields(name, fields) => {
                let fields = join(
                    fields
                        .iter()
                        .map(|(name, value)| format!("{name}: {value}")),
                );
                match name {
                    Some(name) if fields.is_empty() => f.write_str(name),
                    Some(name) => write!(f, "{name}({fields})"),
                    None => write!(f, "{{ {fields} }}"),
                }
            }
            Value::Set(items) => write!(f, "{{{}}}", join(items)),
            Value::Map(entries, others) => {
                let entries = entries.iter().map(|(key, value)| format!("{key}: {value}"));
                let others = others.iter().map(|value| format!("others: {value}"));
                write!(f, "{{{}}}", join(entries.chain(others)))
            }
            Value::List(items, len) => {
                let short = SHORT as usize;
                let first = join(&items[..short.min(items.len())]);
                // The last item, because messages arrive there.
                match items.get(short..).and_then(|_| items.get(len - 1)) {
                    _ if *len <= short => write!(f, "[{first}]"),
                    Some(last) if *len > short + 1 => {
                        write!(f, "[{first}, …, {last}] with {len} items")
                    }
                    Some(last) => write!(f, "[{first}, {last}]"),
                    None => write!(f, "[{first}, …] with {len} items"),
                }
            }
            Value::Formula(_) => f.write_str(NOT_SHOWN),
        }
    }
}

impl Held {
    fn lines(&self) -> Vec<Line<'_>> {
        let copy = self.copy.as_ref().map(Value::to_string);
        let value = &self.value;
        let name = match (&self.part, copy) {
            (Part::Variable(name) | Part::Messages(name), None) => name.clone(),
            (Part::Variable(name), Some(copy)) => format!("{copy}.{name}"),
            (Part::Messages(name), Some(copy)) => format!("{name}[{copy}]"),
            (Part::Crashed, copy) => format!("{} crashed", copy.unwrap_or_default()),
            (Part::Position, copy) => {
                let copy = copy.unwrap_or_default();
                let text = match value {
                    Value::None => format!("{copy} is done"),
                    at => format!("{copy} is at {at}"),
                };
                return vec![(text, value)];
            }
        };
        value.lines(&name)
    }
}

fn lines(state: &[Held]) -> Vec<Line<'_>> {
    state.iter().flat_map(Held::lines).collect()
}

fn texts(lines: &[Line]) -> String {
    join(lines.iter().map(|(text, _)| text))
}

/// The state before the step, the step, and what it changes.
impl Display for Example {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        if !self.sizes.is_empty() {
            let sizes = self.sizes.iter().map(|(name, n)| format!("{name} = {n}"));
            writeln!(f, "with {}", join(sizes))?;
        }
        let before = lines(&self.before);
        let shown = texts(&before);
        let Some(step) = &self.step else {
            return match &self.error {
                Some(error) => f.write_str(error),
                None => write!(f, "state: {shown}"),
            };
        };
        let by = step.by.iter().map(|copy| format!("{copy}."));
        let by: String = by.collect();
        write!(f, "before: {shown}\nstep:   {by}{}", step.name)?;
        let choices = step.choices.iter();
        let choices: Vec<_> = choices.flat_map(|c| c.value.lines(&c.name)).collect();
        if !choices.is_empty() {
            write!(f, " with {}", texts(&choices))?;
        }
        if let Some(error) = &self.error {
            return write!(f, "\nfails:  {error}");
        }
        let mut changes = lines(&step.after);
        changes.retain(|line| !before.contains(line));
        let changes = match changes.as_slice() {
            [] if shown.contains('…') || shown.contains(NOT_SHOWN) => {
                "nothing that is shown here changes".into()
            }
            [] => "nothing changes".into(),
            changes => texts(changes),
        };
        write!(f, "\nafter:  {changes}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_lists_are_shortened() {
        let list = |known: i128, len| Value::List((0..known).map(Value::Int).collect(), len);
        let first = "0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15";
        for (list, text) in [
            (list(0, 0), "[]".into()),
            (list(3, 3), "[0, 1, 2]".into()),
            (list(16, 16), format!("[{first}]")),
            (list(17, 17), format!("[{first}, 16]")),
            (list(20, 20), format!("[{first}, …, 19] with 20 items")),
            (list(20, 30), format!("[{first}, …] with 30 items")),
            (list(16, 17), format!("[{first}, …] with 17 items")),
        ] {
            assert_eq!(list.to_string(), text);
        }
    }

    #[test]
    fn formulas_inside_of_values() {
        let one = || Value::Int(1);
        let formula = || Value::Formula("f".into());
        let fields = |value| Value::Fields(None, vec![("a".into(), value)]);
        for (value, found) in [
            (Value::Actor("P".into(), Some(Box::new(formula()))), true),
            (Value::Actor("P".into(), None), false),
            (Value::Tuple(vec![one(), formula()]), true),
            (Value::Set(vec![one()]), false),
            (fields(formula()), true),
            (fields(one()), false),
            (Value::Map(vec![(formula(), one())], None), true),
            (Value::Map(vec![(one(), formula())], None), true),
            (Value::Map(vec![], Some(Box::new(formula()))), true),
            (
                Value::Map(vec![(one(), one())], Some(Box::new(one()))),
                false,
            ),
        ] {
            assert_eq!(value.has_formula(), found, "{value}");
        }
    }

    #[test]
    fn a_change_that_the_text_leaves_out() {
        let state = |len: i128, last: i128| {
            let mut items: Vec<_> = (0..len).map(Value::Int).collect();
            items[1] = Value::Int(last);
            items.reverse();
            let part = Part::Variable("l".into());
            let value = Value::List(items, len as usize);
            vec![Held {
                part,
                copy: None,
                value,
            }]
        };
        let after = |len, last| {
            let example = Example {
                sizes: BTreeMap::new(),
                before: state(len, 0),
                step: Some(Step {
                    name: "S".into(),
                    by: None,
                    choices: vec![],
                    after: state(len, last),
                }),
                error: None,
            };
            let text = example.to_string();
            text.lines().last().unwrap().to_owned()
        };
        assert_eq!(after(20, 0), "after:  nothing that is shown here changes");
        assert!(after(20, 1).starts_with("after:  l = [19, 18, "));
        assert_eq!(after(3, 0), "after:  nothing changes");
        assert_eq!(after(3, 1), "after:  l = [2, 1, 0]");
    }
}
