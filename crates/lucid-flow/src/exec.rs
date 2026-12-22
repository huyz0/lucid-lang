//! Symbolic execution of a [`Program`]. Every path from the entry method to
//! a return, a failure or an unsupported operation becomes one [`Path`].
//!
//! Object 0 is the receiver. Every other numbered object was allocated during
//! the call and nothing outside can refer to it. References of unknown origin
//! are [`Val::Unknown`] and may point anywhere, including to the receiver.
use crate::program::{number, Function, Instr, Math, Op, Operand, Program, Test, Type, Width};
use crate::spec::Kind;
use std::collections::{BTreeMap, BTreeSet};

const MAX_PATHS: usize = 512;
const MAX_STEPS: usize = 200_000;
const MAX_CALLS: usize = 32;
/// A loop may run this many times before the path counts as unbounded.
const MAX_VISITS: u32 = 32;

#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Int(String),
    Bool(String),
    Null,
    /// Some object that is not null.
    Object,
    /// An address: an object and a dotted path of stored structs inside it.
    Ref(usize, String),
    /// A reference that may be null.
    Unknown,
}

impl Val {
    pub fn boolean(&self) -> Result<String, String> {
        match self {
            Val::Bool(s) => Ok(s.clone()),
            Val::Int(s) => Ok(match s.as_str() {
                "0" => "false".into(),
                "1" => "true".into(),
                _ => format!("(distinct {s} 0)"),
            }),
            _ => Err("expected a truth value".into()),
        }
    }

    fn integer(&self) -> Result<String, String> {
        match self {
            Val::Int(s) => Ok(s.clone()),
            Val::Bool(s) => Ok(match s.as_str() {
                "true" => "1".into(),
                "false" => "0".into(),
                _ => format!("(ite {s} 1 0)"),
            }),
            _ => Err("expected a whole number".into()),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Return(Val),
    Failure(String),
    Unsupported(String),
}

pub type Site = (String, u32);

#[derive(Clone, Debug)]
pub struct Path {
    pub cond: Vec<String>,
    /// Final values of the model variables the path accessed.
    pub state: BTreeMap<String, String>,
    pub outcome: Outcome,
    /// Conditions under which every number on the path is exact.
    pub exact: Vec<String>,
    pub site: Option<Site>,
    /// The last write to a field the model describes.
    pub write: Option<Site>,
}

#[derive(Debug, Default)]
pub struct Run {
    pub paths: Vec<Path>,
    /// Declared inputs: whole numbers with their type, or booleans.
    pub symbols: BTreeMap<String, Option<Width>>,
    /// Host types of the model variables the code accessed.
    pub widths: BTreeMap<String, Width>,
    pub assumptions: BTreeSet<String>,
    pub atomic: Option<String>,
}

#[derive(Clone)]
struct Frame<'a> {
    function: &'a Function,
    block: usize,
    next: usize,
    regs: BTreeMap<&'a str, Val>,
    /// How often each block may still run.
    visits: BTreeMap<usize, u32>,
    /// Register of the caller that receives the result.
    result: Option<&'a str>,
}

#[derive(Clone)]
struct State<'a> {
    frames: Vec<Frame<'a>>,
    memory: BTreeMap<(usize, String), Val>,
    /// Structs in new objects whose fields are unknown instead of zero.
    opaque: BTreeSet<(usize, String)>,
    /// New objects that code outside the program can change at any time.
    escaped: BTreeSet<usize>,
    cond: Vec<String>,
    exact: Vec<String>,
    write: Option<Site>,
    /// The line that decided the result.
    mark: Option<Site>,
    /// The failure a handler caught last.
    caught: Option<(String, Site)>,
    objects: usize,
    held: Vec<String>,
    sections: usize,
    /// Lock and critical section of each access to the model's state.
    accesses: BTreeSet<Option<(String, usize)>>,
}

impl State<'_> {
    /// Record an access to a field the model describes.
    fn touched(&mut self) {
        let section = self.held.first().map(|l| (l.clone(), self.sections));
        self.accesses.insert(section);
    }

    /// Give a value to code outside the program, with all it refers to.
    fn escape(&mut self, value: &Val) -> Result<(), String> {
        let mut todo = vec![value.clone()];
        while let Some(value) = todo.pop() {
            let Val::Ref(object, _) = value else { continue };
            if object == 0 {
                return Err("other code gets a reference to the object".into());
            }
            if self.escaped.insert(object) {
                let own = self.memory.iter().filter(|((o, _), _)| *o == object);
                todo.extend(own.map(|(_, value)| value.clone()));
            }
        }
        Ok(())
    }

    /// Whether the field belongs to a struct with unknown contents.
    fn hides(&self, object: usize, path: &str) -> bool {
        self.opaque
            .iter()
            .any(|(o, p)| *o == object && below(p, path).is_some())
    }
}

struct Machine<'a> {
    program: &'a Program,
    bound: &'a BTreeMap<String, (String, Kind)>,
    run: Run,
    accesses: BTreeSet<Option<String>>,
    /// Every path keeps its accesses inside one critical section.
    single: bool,
}

fn constant(term: &str) -> Option<i128> {
    match term.strip_prefix("(- ").and_then(|s| s.strip_suffix(')')) {
        Some(n) => n.parse::<i128>().ok().map(|n| -n),
        None => term.parse().ok(),
    }
}

fn exact(op: Math, a: &str, b: &str) -> String {
    if let (Some(x), Some(y)) = (constant(a), constant(b)) {
        let value = match op {
            Math::Add => x.checked_add(y),
            Math::Sub => x.checked_sub(y),
            Math::Mul => x.checked_mul(y),
        };
        if let Some(value) = value {
            return number(value);
        }
    }
    let symbol = match op {
        Math::Add => "+",
        Math::Sub => "-",
        Math::Mul => "*",
    };
    format!("({symbol} {a} {b})")
}

/// Keep the low bits, as the host's fixed-size types do.
fn wrap(width: Width, term: &str) -> String {
    let size = width.hi - width.lo + 1;
    if let Some(n) = constant(term) {
        let low = n.rem_euclid(size);
        return number(if low > width.hi { low - size } else { low });
    }
    let (lo, size) = (number(width.lo), number(size));
    format!(
        "(let ((w {term})) (ite {} w (+ (mod (- w {lo}) {size}) {lo})))",
        width.contains("w")
    )
}

fn compare(test: Test, a: &str, b: &str) -> String {
    if let (Some(x), Some(y)) = (constant(a), constant(b)) {
        return match test {
            Test::Lt => x < y,
            Test::Le => x <= y,
            Test::Gt => x > y,
            Test::Ge => x >= y,
        }
        .to_string();
    }
    let symbol = match test {
        Test::Lt => "<",
        Test::Le => "<=",
        Test::Gt => ">",
        Test::Ge => ">=",
    };
    format!("({symbol} {a} {b})")
}

fn not(term: &str) -> String {
    match term {
        "true" => "false".into(),
        "false" => "true".into(),
        _ => format!("(not {term})"),
    }
}

/// The field `*` is the value an address points to.
fn join(path: &str, field: &str) -> String {
    if field == "*" {
        path.into()
    } else if path.is_empty() {
        field.into()
    } else {
        format!("{path}.{field}")
    }
}

/// The rest of `path` inside the struct at `start`, or `*` for the same place.
fn below<'p>(start: &str, path: &'p str) -> Option<&'p str> {
    if start.is_empty() && !path.is_empty() {
        return Some(path);
    }
    match path.strip_prefix(start)? {
        "" => Some("*"),
        rest => rest.strip_prefix('.'),
    }
}

fn leaf(path: &str) -> &str {
    path.rsplit('.').next().unwrap_or(path)
}

/// The name of a lock the receiver owns.
fn lock(of: &Val) -> Result<String, String> {
    match of {
        Val::Ref(0, path) if path.is_empty() => Ok("the lock of the receiver".into()),
        Val::Ref(0, path) => Ok(format!("the lock {path}")),
        _ => Err("cannot tell which lock is used".into()),
    }
}

/// `bound` maps field paths of the receiver to model variables.
pub fn run(program: &Program, bound: &BTreeMap<String, (String, Kind)>) -> Result<Run, String> {
    let entry = &program.functions[&program.entry];
    let mut machine = Machine {
        program,
        bound,
        run: Run::default(),
        accesses: BTreeSet::new(),
        single: true,
    };
    let mut regs = BTreeMap::new();
    for (i, (name, ty)) in entry.params.iter().enumerate() {
        let value = if i == 0 {
            Val::Ref(0, String::new())
        } else {
            machine.input(format!("arg_{name}"), *ty)
        };
        regs.insert(name.as_str(), value);
        if matches!(ty, Type::Int(w) if w.float) {
            let text = format!("{name} is a whole number within 2^53");
            machine.run.assumptions.insert(text);
        }
    }
    let mut work = vec![State {
        frames: vec![Frame {
            function: entry,
            block: 0,
            next: 0,
            regs,
            visits: BTreeMap::new(),
            result: None,
        }],
        memory: BTreeMap::new(),
        opaque: BTreeSet::new(),
        escaped: BTreeSet::new(),
        cond: vec![],
        exact: vec![],
        write: None,
        mark: None,
        caught: None,
        objects: 0,
        held: vec![],
        sections: 0,
        accesses: BTreeSet::new(),
    }];
    let mut steps = MAX_STEPS;
    while let Some(mut state) = work.pop() {
        loop {
            let used = machine.run.paths.len() + work.len();
            steps = steps.checked_sub(1).ok_or("the method is too long")?;
            MAX_PATHS
                .checked_sub(used)
                .ok_or("the method has too many paths")?;
            let frame = state.frames.last_mut().ok_or("no active call")?;
            let instr = &frame.function.blocks[frame.block][frame.next];
            frame.next += 1;
            let line = instr.line.unwrap_or(frame.function.line);
            let mut site = (frame.function.file.clone(), line);
            if let Op::Unreachable = instr.op {
                break;
            }
            let outcome = match machine.step(&mut state, instr, &site, &mut work) {
                Ok(None) => continue,
                Ok(Some(Outcome::Failure(mut why))) => {
                    if let Op::Fail(None) = instr.op {
                        (why, site) = state.caught.take().unwrap_or((why, site));
                    }
                    match unwind(&mut state) {
                        Ok(true) => {
                            state.caught = Some((why, site));
                            continue;
                        }
                        Ok(false) => Outcome::Failure(why),
                        Err(why) => Outcome::Unsupported(why),
                    }
                }
                Ok(Some(outcome)) => {
                    site = state.mark.take().unwrap_or(site);
                    outcome
                }
                Err(why) => Outcome::Unsupported(why),
            };
            machine.finish(state, outcome, site);
            break;
        }
    }
    let locks: Vec<_> = machine.accesses.iter().collect();
    machine.run.atomic = match locks.as_slice() {
        _ if entry.atomic.is_some() => entry.atomic.clone(),
        [Some(lock)] if machine.single => Some(format!("every access holds {lock}")),
        _ => None,
    };
    Ok(machine.run)
}

impl<'a> Machine<'a> {
    fn input(&mut self, name: String, ty: Type) -> Val {
        match ty {
            Type::Int(width) => {
                self.run.symbols.insert(name.clone(), Some(width));
                Val::Int(name)
            }
            Type::Bool => {
                self.run.symbols.insert(name.clone(), None);
                Val::Bool(name)
            }
            Type::Ref => Val::Unknown,
        }
    }

    fn unknown(&mut self, ty: Type) -> Val {
        let name = format!("unk_{}", self.run.symbols.len());
        self.input(name, ty)
    }

    fn finish(&mut self, state: State<'a>, outcome: Outcome, site: Site) {
        let sections: BTreeSet<_> = state.accesses.iter().flatten().map(|(_, n)| n).collect();
        self.single &= sections.len() <= 1;
        self.accesses.extend(
            state
                .accesses
                .iter()
                .map(|a| a.as_ref().map(|(l, _)| l.clone())),
        );
        let mut values = BTreeMap::new();
        for ((object, path), value) in &state.memory {
            if let (0, Some((name, _))) = (object, self.bound.get(path)) {
                if let Val::Int(s) | Val::Bool(s) = value {
                    values.insert(name.clone(), s.clone());
                }
            }
        }
        self.run.paths.push(Path {
            cond: state.cond,
            state: values,
            outcome,
            exact: state.exact,
            site: Some(site),
            write: state.write,
        });
    }

    fn touch(&mut self, state: &mut State<'a>, path: &str, ty: Type) -> Result<(), String> {
        let Some((name, kind)) = self.bound.get(path) else {
            let prefix = format!("{path}.");
            return match self.bound.keys().find(|k| k.starts_with(&prefix)) {
                Some(k) => Err(format!(
                    "{path} is accessed as a whole, but the model uses {k}"
                )),
                None => Ok(()),
            };
        };
        match (ty, kind) {
            (Type::Int(width), Kind::Int) => {
                if *self.run.widths.entry(name.clone()).or_insert(width) != width {
                    return Err(format!("{path} is accessed with two types"));
                }
                if width.float {
                    let text = format!("{path} starts as a whole number within 2^53");
                    self.run.assumptions.insert(text);
                }
            }
            (Type::Bool, Kind::Bool) => {}
            _ => return Err(format!("the type of {path} does not match the model")),
        }
        state.touched();
        Ok(())
    }

    fn get(
        &mut self,
        state: &mut State<'a>,
        of: Val,
        field: &str,
        ty: Type,
    ) -> Result<Option<Val>, String> {
        let (object, path) = match of {
            Val::Ref(object, path) => (object, join(&path, field)),
            Val::Null => return Ok(None),
            Val::Unknown | Val::Object => {
                self.unaliased(&of);
                return Ok(Some(self.unknown(ty)));
            }
            _ => return Err("expected an object".into()),
        };
        if state.escaped.contains(&object) {
            return Ok(Some(self.unknown(ty)));
        }
        if object == 0 {
            self.touch(state, &path, ty)?;
        }
        if let Some(value) = state.memory.get(&(object, path.clone())) {
            return Ok(Some(value.clone()));
        }
        let zero = object != 0 && !state.hides(object, &path);
        let value = if zero {
            match ty {
                Type::Int(_) => Val::Int("0".into()),
                Type::Bool => Val::Bool("false".into()),
                Type::Ref => Val::Null,
            }
        } else if let (0, Some((name, kind))) = (object, self.bound.get(&path)) {
            let name = format!("pre_{name}");
            if *kind == Kind::Bool {
                Val::Bool(name)
            } else {
                Val::Int(name)
            }
        } else {
            self.unknown(ty)
        };
        state.memory.insert((object, path), value.clone());
        Ok(Some(value))
    }

    fn unaliased(&mut self, of: &Val) {
        if *of == Val::Unknown {
            self.run
                .assumptions
                .insert("references the method follows are not null".into());
        }
    }

    /// Returns false if the object is null.
    fn put(
        &mut self,
        state: &mut State<'a>,
        of: Val,
        field: &str,
        ty: Type,
        value: Val,
        site: &Site,
    ) -> Result<bool, String> {
        let value = match ty {
            Type::Int(_) => Val::Int(value.integer()?),
            Type::Bool => Val::Bool(value.boolean()?),
            Type::Ref => value,
        };
        let shared = !matches!(of, Val::Ref(object, _) if object != 0);
        if shared && matches!(value, Val::Ref(object, _) if object != 0) {
            return Err("a new object becomes reachable from outside the method".into());
        }
        match of {
            Val::Ref(object, path) => {
                if state.escaped.contains(&object) {
                    state.escape(&value)?;
                    return Ok(true);
                }
                let path = join(&path, field);
                if object == 0 {
                    self.touch(state, &path, ty)?;
                    if self.bound.contains_key(&path) {
                        state.write = Some(site.clone());
                    }
                }
                state.memory.insert((object, path), value);
                Ok(true)
            }
            Val::Null => Ok(false),
            Val::Unknown | Val::Object => {
                self.unaliased(&of);
                if field == "*" || self.bound.keys().any(|k| leaf(k) == leaf(field)) {
                    return Err(format!(
                        "a write to {field} through another reference may change the modeled state"
                    ));
                }
                // The object may still be the receiver.
                state
                    .memory
                    .retain(|(object, path), _| *object != 0 || leaf(path) != leaf(field));
                Ok(true)
            }
            _ => Err("expected an object".into()),
        }
    }

    /// Returns false if an address is null.
    fn copy(
        &mut self,
        state: &mut State<'a>,
        from: Val,
        to: Val,
        site: &Site,
    ) -> Result<bool, String> {
        let (object, path) = match (&from, to) {
            (Val::Null, _) | (_, Val::Null) => return Ok(false),
            (_, Val::Ref(object, path)) => (object, path),
            (_, Val::Unknown | Val::Object) => {
                return Err("a struct is copied through another reference".into())
            }
            _ => return Err("expected an object".into()),
        };
        let outside = |v: &Val| matches!(v, Val::Ref(o, _) if state.escaped.contains(o));
        if outside(&from) || state.escaped.contains(&object) {
            return Err("copies a struct that other code can change".into());
        }
        let mut values = BTreeMap::new();
        let mut hidden = BTreeSet::new();
        match from {
            Val::Ref(source, start) => {
                for ((o, p), value) in &state.memory {
                    if let (true, Some(rest)) = (*o == source, below(&start, p)) {
                        values.insert(join(&path, rest), value.clone());
                    }
                }
                for (o, p) in &state.opaque {
                    if let (true, Some(rest)) = (*o == source, below(&start, p)) {
                        hidden.insert(join(&path, rest));
                    }
                }
                if source == 0 {
                    // Fields that were not read yet.
                    hidden.insert(path.clone());
                    for (p, (name, kind)) in self.bound {
                        if let Some(rest) = below(&start, p) {
                            state.touched();
                            let term = format!("pre_{name}");
                            let value = match kind {
                                Kind::Int => Val::Int(term),
                                Kind::Bool => Val::Bool(term),
                            };
                            values.entry(join(&path, rest)).or_insert(value);
                        }
                    }
                } else if state.hides(source, &start) {
                    hidden.insert(path.clone());
                }
            }
            Val::Unknown | Val::Object => {
                self.unaliased(&from);
                hidden.insert(path.clone());
            }
            _ => return Err("expected an object".into()),
        }
        if object == 0 {
            if values
                .values()
                .any(|v| matches!(v, Val::Ref(object, _) if *object != 0))
            {
                return Err("a new object becomes reachable from outside the method".into());
            }
            for (p, (_, kind)) in self.bound {
                if below(&path, p).is_none() {
                    continue;
                }
                state.touched();
                state.write = Some(site.clone());
                let value = match (values.remove(p), kind) {
                    (Some(v), Kind::Int) => Val::Int(v.integer()?),
                    (Some(v), Kind::Bool) => Val::Bool(v.boolean()?),
                    (None, _) if hidden.iter().any(|h| below(h, p).is_some()) => {
                        return Err(format!("{p} is overwritten with an unknown value"))
                    }
                    (None, Kind::Int) => Val::Int("0".into()),
                    (None, Kind::Bool) => Val::Bool("false".into()),
                };
                values.insert(p.clone(), value);
            }
            hidden.clear();
        }
        let inside = |o: &usize, p: &str| *o == object && below(&path, p).is_some();
        state.memory.retain(|(o, p), _| !inside(o, p));
        state.opaque.retain(|(o, p)| !inside(o, p));
        state
            .memory
            .extend(values.into_iter().map(|(p, v)| ((object, p), v)));
        state.opaque.extend(hidden.into_iter().map(|p| (object, p)));
        Ok(true)
    }

    fn equal(&mut self, a: &Val, b: &Val) -> Result<String, String> {
        Ok(match (a, b) {
            (Val::Int(_) | Val::Bool(_), Val::Int(_) | Val::Bool(_)) => {
                let (a, b) = (a.integer()?, b.integer()?);
                match (constant(&a), constant(&b)) {
                    (Some(x), Some(y)) => (x == y).to_string(),
                    _ => format!("(= {a} {b})"),
                }
            }
            (Val::Null, Val::Null) => "true".into(),
            (Val::Ref(x, p), Val::Ref(y, q)) => (x == y && p == q).to_string(),
            (Val::Null, Val::Ref(..) | Val::Object) | (Val::Ref(..) | Val::Object, Val::Null) => {
                "false".into()
            }
            (Val::Ref(object, _), _) | (_, Val::Ref(object, _)) if *object != 0 => "false".into(),
            (Val::Int(_) | Val::Bool(_), _) | (_, Val::Int(_) | Val::Bool(_)) => {
                return Err("compares a number with an object".into())
            }
            _ => self.unknown(Type::Bool).boolean()?,
        })
    }

    /// Returns the outcome if the path ends here. An error is an operation
    /// the proof cannot express.
    fn step(
        &mut self,
        state: &mut State<'a>,
        instr: &'a Instr,
        site: &Site,
        work: &mut Vec<State<'a>>,
    ) -> Result<Option<Outcome>, String> {
        let null = || Ok(Some(Outcome::Failure("null reference".into())));
        let value = {
            let frame = state.frames.last().ok_or("no active call")?;
            |operand: &Operand| -> Result<Val, String> {
                Ok(match operand {
                    Operand::Reg(name) => frame
                        .regs
                        .get(name.as_str())
                        .cloned()
                        .ok_or_else(|| format!("register {name} has no value"))?,
                    Operand::Int(n) => Val::Int(number(*n)),
                    Operand::Bool(b) => Val::Bool(b.to_string()),
                    Operand::Null => Val::Null,
                })
            }
        };
        let int = |operand: &Operand| value(operand)?.integer();
        let truth = |operand: &Operand| value(operand)?.boolean();
        let result = match &instr.op {
            Op::Let(a) => value(a)?,
            Op::Math(op, width, a, b) => {
                let term = exact(*op, &int(a)?, &int(b)?);
                if width.float && term.contains("unk_") {
                    // It may be rounded, so nothing is known about it.
                    self.unknown(Type::Int(*width))
                } else if width.float {
                    state.exact.push(width.contains(&term));
                    Val::Int(term)
                } else {
                    Val::Int(wrap(*width, &term))
                }
            }
            Op::Overflows(op, width, a, b) => {
                let term = exact(*op, &int(a)?, &int(b)?);
                Val::Bool(not(&match constant(&term) {
                    Some(n) => (width.lo <= n && n <= width.hi).to_string(),
                    None => width.contains(&term),
                }))
            }
            Op::Cast(width, a) => Val::Int(wrap(*width, &int(a)?)),
            Op::Same(wanted, a, b) => {
                let (a, b) = (value(a)?, value(b)?);
                let same = self.equal(&a, &b)?;
                Val::Bool(if *wanted { same } else { not(&same) })
            }
            Op::Test(test, a, b) => Val::Bool(compare(*test, &int(a)?, &int(b)?)),
            Op::Compare(a, b) => {
                let (a, b) = (int(a)?, int(b)?);
                let less = compare(Test::Lt, &a, &b);
                Val::Int(format!("(ite {less} (- 1) (ite (= {a} {b}) 0 1))"))
            }
            Op::Not(a) => Val::Bool(not(&truth(a)?)),
            Op::And(a, b) => Val::Bool(format!("(and {} {})", truth(a)?, truth(b)?)),
            Op::Or(a, b) => Val::Bool(format!("(or {} {})", truth(a)?, truth(b)?)),
            Op::Get(of, field, ty) => {
                let of = value(of)?;
                match self.get(state, of, field, *ty)? {
                    Some(value) => value,
                    None => return null(),
                }
            }
            Op::At(of, field) => match value(of)? {
                Val::Ref(object, path) => Val::Ref(object, join(&path, field)),
                Val::Null => return null(),
                Val::Unknown | Val::Object => Val::Object,
                _ => return Err("expected an object".into()),
            },
            Op::New => {
                state.objects += 1;
                Val::Ref(state.objects, String::new())
            }
            Op::Object => Val::Object,
            Op::Unknown(ty) => self.unknown(*ty),
            Op::Call(id, args) => {
                let function = self
                    .program
                    .functions
                    .get(id)
                    .ok_or_else(|| format!("missing function {id}"))?;
                MAX_CALLS
                    .checked_sub(state.frames.len())
                    .ok_or("calls nest too deeply")?;
                if function.params.len() != args.len() {
                    return Err(format!("wrong number of arguments for {id}"));
                }
                let mut regs = BTreeMap::new();
                for ((name, _), arg) in function.params.iter().zip(args) {
                    regs.insert(name.as_str(), value(arg)?);
                }
                state.frames.push(Frame {
                    function,
                    block: 0,
                    next: 0,
                    regs,
                    visits: BTreeMap::new(),
                    result: instr.to.as_deref(),
                });
                return Ok(None);
            }
            Op::Put(of, field, ty, v) => {
                let (of, v) = (value(of)?, value(v)?);
                return if self.put(state, of, field, *ty, v, site)? {
                    Ok(None)
                } else {
                    null()
                };
            }
            Op::Lock(of) => {
                if state.held.is_empty() {
                    state.sections += 1;
                }
                state.held.push(lock(&value(of)?)?);
                return Ok(None);
            }
            Op::Unlock(of) => {
                let lock = lock(&value(of)?)?;
                let held = state.held.iter().rposition(|held| *held == lock);
                state
                    .held
                    .remove(held.ok_or("releases a lock it does not hold")?);
                return Ok(None);
            }
            Op::Assume(why) => {
                self.run.assumptions.insert(why.clone());
                return Ok(None);
            }
            Op::Jump(to) => {
                enter(state, *to)?;
                return Ok(None);
            }
            Op::Branch(test, then, otherwise) => {
                let test = truth(test)?;
                if let Ok(known) = test.parse::<bool>() {
                    enter(state, if known { *then } else { *otherwise })?;
                    return Ok(None);
                }
                let mut other = state.clone();
                other.cond.push(not(&test));
                match enter(&mut other, *otherwise) {
                    Ok(()) => work.push(other),
                    Err(why) => self.finish(other, Outcome::Unsupported(why), site.clone()),
                }
                state.cond.push(test);
                enter(state, *then)?;
                return Ok(None);
            }
            Op::Return(v) => {
                let v = value(v)?;
                let done = state.frames.pop().ok_or("no active call")?;
                let Some(caller) = state.frames.last_mut() else {
                    return Ok(Some(Outcome::Return(v)));
                };
                if let Some(to) = done.result {
                    caller.regs.insert(to, v);
                }
                return Ok(None);
            }
            Op::Fail(why) => {
                let why = why.clone().unwrap_or_else(|| "failure".into());
                return Ok(Some(Outcome::Failure(why)));
            }
            Op::Unique(of) => match value(of)? {
                Val::Unknown | Val::Object => {
                    state.objects += 1;
                    state.opaque.insert((state.objects, String::new()));
                    Val::Ref(state.objects, String::new())
                }
                known => known,
            },
            Op::Escape(of) => {
                let value = value(of)?;
                state.escape(&value)?;
                match value {
                    Val::Ref(..) => Val::Object,
                    other => other,
                }
            }
            Op::Either => {
                let name = format!("any_{}", self.run.symbols.len());
                self.input(name, Type::Bool)
            }
            Op::Copy { from, to } => {
                return if self.copy(state, value(from)?, value(to)?, site)? {
                    Ok(None)
                } else {
                    null()
                };
            }
            Op::Mark => {
                state.mark = Some(site.clone());
                return Ok(None);
            }
            Op::Unreachable => return Ok(None),
            Op::Unsupported(why) => return Err(why.clone()),
        };
        if let (Some(to), Some(frame)) = (&instr.to, state.frames.last_mut()) {
            frame.regs.insert(to, result);
        }
        Ok(None)
    }
}

fn enter(state: &mut State, block: usize) -> Result<(), String> {
    let frame = state.frames.last_mut().ok_or("no active call")?;
    let left = frame.visits.entry(block).or_insert(MAX_VISITS);
    *left = left
        .checked_sub(1)
        .ok_or_else(|| format!("a loop that can run more than {MAX_VISITS} times"))?;
    (frame.block, frame.next) = (block, 0);
    Ok(())
}

/// Continue at the innermost handler of a failure. Returns false if there is
/// none.
fn unwind(state: &mut State) -> Result<bool, String> {
    while let Some(frame) = state.frames.last() {
        if let Some(handler) = frame.function.blocks[frame.block][frame.next - 1].catch {
            enter(state, handler)?;
            return Ok(true);
        }
        state.frames.pop();
    }
    Ok(false)
}
