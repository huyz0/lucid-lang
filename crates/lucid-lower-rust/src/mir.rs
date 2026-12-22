//! Reads the text that `rustc --emit=mir` prints.
use crate::types::{closing, find, split};
use std::collections::{btree_map::Entry, BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Follow a reference.
    Deref,
    /// A field by position, with its type.
    Field(usize, String),
    /// The fields of one enum variant.
    Variant(String),
    /// An element of an array or a slice.
    Element,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub local: usize,
    pub steps: Vec<Step>,
}

impl Place {
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        let bad = || format!("cannot read the place {text}");
        if let Some(digits) = text.strip_prefix('_') {
            if let Ok(local) = digits.parse() {
                return Ok(Place {
                    local,
                    steps: vec![],
                });
            }
        }
        if text.starts_with('(') && closing(text) == Some(text.len() - 1) {
            let inner = &text[1..text.len() - 1];
            if let Some(rest) = inner.strip_prefix('*') {
                return Ok(Place::parse(rest)?.then(Step::Deref));
            }
            // The place ends where its own brackets do.
            let end = match closing(inner) {
                Some(end) if inner.starts_with('(') => end + 1,
                _ => inner.find([' ', '.', '[']).ok_or_else(bad)?,
            };
            let (mut start, mut rest) = inner.split_at(end);
            if rest.starts_with('[') {
                let end = closing(rest).ok_or_else(bad)? + 1;
                start = &inner[..start.len() + end];
                rest = &rest[end..];
            }
            let place = Place::parse(start)?;
            if let Some(variant) = rest.strip_prefix(" as ") {
                return Ok(place.then(Step::Variant(variant.into())));
            }
            let (index, ty) = rest
                .strip_prefix('.')
                .and_then(|r| r.split_once(": "))
                .ok_or_else(bad)?;
            let index = index.parse().map_err(|_| bad())?;
            return Ok(place.then(Step::Field(index, ty.into())));
        }
        if text.ends_with(']') {
            let open = text.rfind('[').ok_or_else(bad)?;
            return Ok(Place::parse(&text[..open])?.then(Step::Element));
        }
        Err(bad())
    }

    fn then(mut self, step: Step) -> Self {
        self.steps.push(step);
        self
    }
}

/// Where control goes after a call or a check, and after a panic in it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Exits {
    pub next: Option<usize>,
    pub unwind: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Assign(Place, String),
    Goto(usize),
    Switch {
        value: String,
        cases: Vec<(i128, usize)>,
        otherwise: Option<usize>,
    },
    Return,
    Resume,
    Unreachable,
    Assert {
        value: String,
        expected: bool,
        message: String,
        /// The values in the message.
        args: Vec<String>,
        exits: Exits,
    },
    Drop(Place, Exits),
    Call {
        to: Place,
        function: String,
        args: Vec<String>,
        exits: Exits,
    },
    Unknown(String),
}

#[derive(Clone, Debug)]
pub struct Statement {
    pub kind: Kind,
    /// File and line.
    pub site: Option<(String, u32)>,
}

#[derive(Clone, Debug)]
pub struct Function {
    /// `fn a::b`, `const a::B` or `static a::C`.
    pub path: String,
    pub params: usize,
    pub result: String,
    pub site: Option<(String, u32)>,
    pub locals: BTreeMap<usize, String>,
    /// Names of the parameters in the source.
    pub names: BTreeMap<usize, String>,
    pub blocks: BTreeMap<usize, Vec<Statement>>,
}

#[derive(Debug, Default)]
pub struct Program {
    pub functions: BTreeMap<String, Function>,
    /// Paths that belong to several functions.
    pub repeated: BTreeSet<String>,
    /// Names of the allocations of statics.
    pub statics: BTreeMap<String, String>,
}

/// Separate `// scope 0 at a.rs:11:42: 11:48` from a line.
fn site(line: &str) -> (&str, Option<(String, u32)>) {
    let Some(at) = line.rfind(" // ") else {
        return (line.trim(), None);
    };
    let (code, comment) = line.split_at(at);
    let place = comment
        .split_once("scope ")
        .and_then(|(_, rest)| rest.split_once(" at "));
    let Some((_, place)) = place else {
        return (line.trim(), None);
    };
    let mut parts = place.trim().rsplitn(5, ':');
    // The file can contain colons, the four numbers after it cannot.
    let line = parts.nth(3).and_then(|n| n.parse().ok());
    let site = line.zip(parts.next()).map(|(n, file)| (file.into(), n));
    (code.trim(), site)
}

fn block(text: &str) -> Option<usize> {
    let digits = text.trim().strip_prefix("bb")?;
    let end = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    digits[..end].parse().ok()
}

/// `[return: bb1, unwind: bb2]`, `[success: bb1, unwind continue]`, `bb1` or
/// `unwind continue`.
fn exits(text: &str) -> Exits {
    let mut exits = Exits::default();
    for part in split(text.trim().trim_start_matches('[').trim_end_matches(']')) {
        match part.split_once(": ") {
            Some(("return" | "success", to)) => exits.next = block(to),
            Some(("unwind", to)) => exits.unwind = block(to),
            _ => {}
        }
    }
    exits
}

fn statement(text: &str) -> Option<Kind> {
    let text = text.strip_suffix(';').unwrap_or(text);
    let word = text.split([' ', '(']).next().unwrap_or("");
    let ignored = [
        "StorageLive",
        "StorageDead",
        "nop",
        "FakeRead",
        "PlaceMention",
        "AscribeUserType",
        "Coverage::",
        "ConstEvalCounter",
        "Retag",
        "BackwardIncompatibleDropHint",
        "assume",
    ];
    if ignored.iter().any(|name| word.starts_with(name)) {
        return None;
    }
    Some(parse(text, word).unwrap_or_else(|| Kind::Unknown(text.into())))
}

fn parse(text: &str, word: &str) -> Option<Kind> {
    match text {
        "return" => return Some(Kind::Return),
        "resume" => return Some(Kind::Resume),
        "unreachable" => return Some(Kind::Unreachable),
        _ if text.starts_with("terminate(") => return Some(Kind::Resume),
        _ => {}
    }
    let inside = |text: &str| {
        let open = text.find('(')?;
        let end = open + closing(&text[open..])?;
        Some((text[open + 1..end].to_owned(), text[end + 1..].to_owned()))
    };
    if word == "goto" {
        return block(text.split_once("-> ")?.1).map(Kind::Goto);
    }
    if word == "switchInt" {
        let (value, rest) = inside(text)?;
        let list = rest.trim().strip_prefix("-> [")?.strip_suffix(']')?;
        let (mut cases, mut otherwise) = (vec![], None);
        for part in split(list) {
            let (key, to) = part.split_once(": ")?;
            match key {
                "otherwise" => otherwise = block(to),
                _ => cases.push((key.parse().ok()?, block(to)?)),
            }
        }
        return Some(Kind::Switch {
            value,
            cases,
            otherwise,
        });
    }
    if word == "assert" {
        let (inner, rest) = inside(text)?;
        let parts = split(&inner);
        let value = parts.first()?;
        return Some(Kind::Assert {
            value: value.trim_start_matches('!').into(),
            expected: !value.starts_with('!'),
            message: parts.get(1)?.trim_matches('"').into(),
            args: parts[2..].iter().map(|p| (*p).to_owned()).collect(),
            exits: exits(rest.trim().strip_prefix("-> ")?),
        });
    }
    if word == "drop" {
        let (place, rest) = inside(text)?;
        let exits = exits(rest.trim().strip_prefix("-> ")?);
        return Some(Kind::Drop(Place::parse(&place).ok()?, exits));
    }
    let (to, value) = text.split_once(" = ")?;
    let to = Place::parse(to).ok()?;
    if let Some((call, after)) = value.rsplit_once(" -> ") {
        if after.starts_with(['[', 'b', 'u']) && call.ends_with(')') {
            // The arguments are the last pair of brackets.
            let open = call
                .match_indices('(')
                .map(|(i, _)| i)
                .find(|i| closing(&call[*i..]) == Some(call.len() - i - 1))?;
            let args = split(&call[open + 1..call.len() - 1]);
            return Some(Kind::Call {
                to,
                function: call[..open].into(),
                args: args.into_iter().map(str::to_owned).collect(),
                exits: exits(after),
            });
        }
    }
    Some(Kind::Assign(to, value.into()))
}

impl Program {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut program = Program::default();
        let mut current: Option<Function> = None;
        let mut at = 0;
        for line in text.lines() {
            let outside = !line.starts_with([' ', '}']);
            if outside && line.ends_with('{') {
                if let Some((name, rest)) = line.split_once(" (static: ") {
                    let path = rest.split(',').next().unwrap_or("");
                    program.statics.insert(name.into(), path.into());
                }
                current = Function::header(line);
                continue;
            }
            // `const N: i32 = const 5_i32;`
            if let (true, Some(at)) = (outside, line.find(" = ")) {
                let value = line[at + 3..].trim_end_matches(';').to_owned();
                if let Some(mut f) = Function::header(&format!("{} = {{", &line[..at])) {
                    let kinds = [Kind::Assign(Place::parse("_0")?, value), Kind::Return];
                    let body = kinds.map(|kind| Statement { kind, site: None });
                    f.locals.insert(0, f.result.clone());
                    f.blocks.insert(0, body.into());
                    program.add(f);
                }
                continue;
            }
            let Some(f) = &mut current else { continue };
            if line == "}" {
                if let Some(f) = current.take() {
                    program.add(f);
                }
                continue;
            }
            let (code, site) = site(line);
            if let Some(label) = code.strip_suffix(": {").and_then(block) {
                at = label;
                f.blocks.insert(at, vec![]);
            } else if let Some(rest) = code.strip_prefix("debug ") {
                if let Some((name, place)) = rest.trim_end_matches(';').split_once(" => ") {
                    if let Ok(Place { local, steps }) = Place::parse(place) {
                        if steps.is_empty() {
                            f.names.entry(local).or_insert(name.into());
                        }
                    }
                }
            } else if let Some(rest) = code.strip_prefix("let ") {
                let rest = rest.trim_start_matches("mut ").trim_end_matches(';');
                if let Some((name, ty)) = rest.split_once(": ") {
                    let local = Place::parse(name)?.local;
                    if local == 0 {
                        f.site = site;
                    }
                    f.locals.insert(local, ty.into());
                }
            } else if let Some(block) = f.blocks.get_mut(&at) {
                if code.ends_with(';') {
                    block.extend(statement(code).map(|kind| Statement { kind, site }));
                }
            }
        }
        Ok(program)
    }

    fn add(&mut self, f: Function) {
        match self.functions.entry(f.path.clone()) {
            Entry::Vacant(place) => {
                place.insert(f);
            }
            // The compiler prints functions it can also run at compile time
            // twice. It prints functions in two modules with one path.
            Entry::Occupied(old) => {
                let same = |a: &Statement, b: &Statement| a.kind == b.kind;
                let (a, b) = (&old.get().blocks[&0], &f.blocks[&0]);
                if old.get().site != f.site || !a.iter().zip(b).all(|(a, b)| same(a, b)) {
                    self.repeated.insert(f.path);
                }
            }
        }
    }
}

impl Function {
    /// The path without the word in front.
    pub fn name(&self) -> &str {
        self.path.split_once(' ').map_or("", |(_, name)| name)
    }

    /// `fn a::b(_1: T) -> U {`, `const N: T = {` or `static N: T = {`
    fn header(line: &str) -> Option<Self> {
        let mut locals = BTreeMap::new();
        let line = line.strip_suffix(" {")?;
        let (path, params, result) = if let Some(rest) = line.strip_prefix("fn ") {
            let open = rest
                .match_indices("(_1: ")
                .map(|(i, _)| i)
                .next()
                .or_else(|| rest.find("() -> "))?;
            let end = open + closing(&rest[open..])?;
            let params = split(&rest[open + 1..end]);
            for param in &params {
                let (name, ty) = param.split_once(": ")?;
                locals.insert(name.strip_prefix('_')?.parse().ok()?, ty.to_owned());
            }
            let result = rest[end + 1..].trim().strip_prefix("-> ")?;
            (format!("fn {}", &rest[..open]), params.len(), result)
        } else {
            let (word, rest) = line.strip_suffix(" =")?.split_once(' ')?;
            let rest = rest.strip_prefix("mut ").unwrap_or(rest);
            let at = find(rest, ": ").filter(|_| ["const", "static"].contains(&word))?;
            (format!("{word} {}", &rest[..at]), 0, &rest[at + 2..])
        };
        Some(Function {
            path,
            params,
            result: result.into(),
            site: None,
            locals,
            names: BTreeMap::new(),
            blocks: BTreeMap::new(),
        })
    }
}
