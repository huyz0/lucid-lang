//! Export to TLA+: a model as a module that TLC and the other TLA+ tools can
//! read, with the configuration to check it.
//!
//! The export starts from the compiled model, so channels, faults, timers
//! and pools need no treatment of their own: each is a variable and some
//! actions. States match one to one, so TLC should count as many states as
//! `qedo check --no-symmetry`, unless a rule looks at the last step: TLA+
//! has no such thing, so the module then remembers it in extra variables.
//!
//! What has no counterpart is refused ([`Why`]) when a step needs it, and
//! left out with a note ([`Export::left_out`]) when only a rule does.

mod enabled;
mod expr;
mod module;
mod step;
mod types;

use crate::ir::*;
use crate::ty::Ty;
use crate::value::Value;
use expr::{quoted, Cx, AND, COMPARE, IMPLIES, NOT, OPEN, OPERATOR, OR, X};
use qedo_core::ast::{BinaryOp, QuantKind};
use qedo_core::Span;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use step::{Item, Kept, Progress, Val};

/// Why something cannot be written in TLA+.
#[derive(Clone, Debug)]
pub struct Why {
    pub span: Span,
    pub message: String,
}

impl Why {
    fn new(span: Span, message: impl Into<String>) -> Why {
        let message = message.into();
        Why { span, message }
    }
}

type R<T> = Result<T, Why>;

/// How often the type of a recursive definition is worked out anew at most,
/// unless there are more definitions than that.
const ROUNDS: usize = 12;

/// The type of a recursive definition has fewer parts than this.
const PARTS: usize = 2000;

/// A model written in TLA+.
#[derive(Clone, Debug)]
pub struct Export {
    /// The module (`<name>.tla`).
    pub module: String,
    /// The configuration that checks the rules which must hold (`<name>.cfg`).
    pub config: String,
    /// A configuration for each thing that must be possible: TLC has to
    /// report its invariant as violated, and the trace shows how. With the
    /// name of the invariant and the property it is for.
    pub possible: Vec<(String, String, String)>,
    /// The properties that TLA+ cannot express, and why.
    pub left_out: Vec<(String, String)>,
}

/// Operators the module defines when it uses them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Helper {
    Abs,
    Quot,
    Min,
    Max,
    Elems,
    Copies,
    Before,
    Sorted,
    First,
    Fold,
    Sum,
    Closure,
}

impl Helper {
    const ALL: [Helper; 12] = [
        Helper::Abs,
        Helper::Quot,
        Helper::Min,
        Helper::Max,
        Helper::Elems,
        Helper::Copies,
        Helper::Before,
        Helper::Sorted,
        Helper::First,
        Helper::Fold,
        Helper::Sum,
        Helper::Closure,
    ];

    fn name(self) -> &'static str {
        match self {
            Helper::Abs => "Abs",
            Helper::Quot => "Quot",
            Helper::Min => "Min",
            Helper::Max => "Max",
            Helper::Elems => "Elems",
            Helper::Copies => "Copies",
            Helper::Before => "Before",
            Helper::Sorted => "Sorted",
            Helper::First => "First",
            Helper::Fold => "Fold",
            Helper::Sum => "Sum",
            Helper::Closure => "Closure",
        }
    }

    fn text(self) -> &'static str {
        match self {
            Helper::Abs => "Abs(n) == IF n < 0 THEN -n ELSE n\n",
            Helper::Quot => {
                "\\* Division that rounds towards zero.\n\
                 Quot(n, d) ==\n    \
                 LET q == (IF n < 0 THEN -n ELSE n) \\div (IF d < 0 THEN -d ELSE d)\n    \
                 IN  IF (n < 0) = (d < 0) THEN q ELSE -q\n"
            }
            // TLC may compute an argument again wherever its name is used, but
            // not what a bound name stands for. So most helpers bind theirs.
            Helper::Min => {
                "Min(set) ==\n    \
                 CHOOSE x \\in {CHOOSE m \\in S: \\A n \\in S: m <= n: S \\in {set}}: TRUE\n"
            }
            Helper::Max => {
                "Max(set) ==\n    \
                 CHOOSE x \\in {CHOOSE m \\in S: \\A n \\in S: m >= n: S \\in {set}}: TRUE\n"
            }
            Helper::Elems => "Elems(seq) == UNION {{s[i]: i \\in DOMAIN s}: s \\in {seq}}\n",
            Helper::Copies => {
                "\\* The members of a bag, each with a number for every time it is there.\n\
                 Copies(bag) ==\n    \
                 UNION {UNION {{<<m, i>>: i \\in 1..b[m]}: m \\in DOMAIN b}: b \\in {bag}}\n"
            }
            Helper::Before => {
                "Before(a, b) ==\n    \
                 \\E i, j \\in DOMAIN NameOrder:\n        \
                 i < j /\\ NameOrder[i] = a /\\ NameOrder[j] = b\n"
            }
            Helper::Sorted => {
                "\\* The members of a set as a sequence.\n\
                 Sorted(set, Less(_, _)) ==\n    \
                 CHOOSE s \\in {\n        \
                 [i \\in 1..Cardinality(S) |->\n            \
                 CHOOSE x \\in S: Cardinality({y \\in S: Less(y, x)}) = i - 1]: S \\in {set}}: TRUE\n"
            }
            Helper::First => {
                "\\* The first element of a sequence that fits. SubSeq computes all elements.\n\
                 First(seq, Fits(_)) ==\n    \
                 CHOOSE x \\in {\n        \
                 s[CHOOSE i \\in DOMAIN s: Fits(s[i]) /\\ \\A j \\in 1..(i - 1): ~Fits(s[j])]:\n            \
                 s \\in {SubSeq(seq, 1, Len(seq))}}: TRUE\n"
            }
            Helper::Fold => {
                "\\* The last of the results: each comes from the one before and an element.\n\
                 Fold(seq, start, Step(_, _)) ==\n    \
                 CHOOSE x \\in {\n        \
                 LET f[i \\in 0..Len(s)] ==\n            \
                 IF i = 0 THEN start ELSE CHOOSE y \\in {Step(t, s[i]): t \\in {f[i - 1]}}: TRUE\n        \
                 IN  f[Len(s)]: s \\in {SubSeq(seq, 1, Len(seq))}}: TRUE\n"
            }
            Helper::Sum => {
                "RECURSIVE SumOver(_, _)\n\
                 SumOver(f, S) ==\n    \
                 IF S = {} THEN 0\n    \
                 ELSE CHOOSE n \\in {\n        \
                 f[p[1]] + SumOver(f, p[2]):\n            \
                 p \\in {LET x == CHOOSE x \\in S: TRUE IN <<x, S \\ {x}>>}}: TRUE\n\
                 Sum(fun) == CHOOSE n \\in {SumOver(f, DOMAIN f): f \\in {fun}}: TRUE\n"
            }
            Helper::Closure => {
                "RECURSIVE Closure(_)\n\
                 Closure(set) ==\n    \
                 CHOOSE C \\in {\n        \
                 IF p[2] \\subseteq p[1] THEN p[1] ELSE Closure(p[1] \\cup p[2]):\n            \
                 p \\in {\n                \
                 <<R, {<<q[1][1], q[2][2]>>: q \\in {q \\in R \\X R: q[1][2] = q[2][1]}}>>:\n                    \
                 R \\in {set}}}: TRUE\n"
            }
        }
    }
}

/// Words that cannot name anything in the module: those of TLA+, and what
/// the modules it extends define.
const RESERVED: &[&str] = &[
    // Words of the configuration.
    "ACTION_CONSTRAINT",
    "ACTION_CONSTRAINTS",
    "ALIAS",
    "CHECK_DEADLOCK",
    "CONSTRAINT",
    "CONSTRAINTS",
    "INIT",
    "INVARIANT",
    "INVARIANTS",
    "NEXT",
    "POSTCONDITION",
    "PROPERTIES",
    "PROPERTY",
    "SPECIFICATION",
    "SYMMETRY",
    "TYPE",
    "TYPE_CONSTRAINT",
    "VIEW",
    // Words of TLA+.
    "ACTION",
    "ASSUME",
    "ASSUMPTION",
    "AXIOM",
    "BY",
    "CASE",
    "CHOOSE",
    "CONSTANT",
    "CONSTANTS",
    "COROLLARY",
    "DEF",
    "DEFINE",
    "DEFS",
    "DOMAIN",
    "ELSE",
    "ENABLED",
    "EXCEPT",
    "EXTENDS",
    "HAVE",
    "HIDE",
    "IF",
    "IN",
    "INSTANCE",
    "LAMBDA",
    "LEMMA",
    "LET",
    "LOCAL",
    "MODULE",
    "NEW",
    "OBVIOUS",
    "OMITTED",
    "ONLY",
    "OTHER",
    "PICK",
    "PROOF",
    "PROPOSITION",
    "PROVE",
    "QED",
    "RECURSIVE",
    "SF_",
    "STATE",
    "SUBSET",
    "SUFFICES",
    "TAKE",
    "TEMPORAL",
    "THEN",
    "THEOREM",
    "UNCHANGED",
    "UNION",
    "USE",
    "VARIABLE",
    "VARIABLES",
    "WF_",
    "WITH",
    "WITNESS",
    "TRUE",
    "FALSE",
    "BOOLEAN",
    "STRING",
    "Nat",
    "Int",
    "Seq",
    "Len",
    "Head",
    "Tail",
    "Append",
    "SubSeq",
    "SelectSeq",
    "Cardinality",
    "IsFiniteSet",
    "Print",
    "PrintT",
    "Assert",
    "JavaTime",
    "TLCGet",
    "TLCSet",
    "Permutations",
    "SortSeq",
    "RandomElement",
    "Any",
    "ToString",
    "TLCEval",
    "TLCExt",
    "IsABag",
    "BagToSet",
    "SetToBag",
    "BagIn",
    "EmptyBag",
    "BagUnion",
    "SubBag",
    "BagOfAll",
    "BagCardinality",
    "CopiesIn",
    "Sum",
    "SumOver",
    "NameOrder",
];

/// Names the module itself uses.
const OWN: &[&str] = &[
    "none",
    "self",
    "vars",
    "Init",
    "Next",
    "Spec",
    "TypeOK",
    "FieldOrder",
    "Record",
    "Ended",
    "Terminating",
    "Finish",
    "Explored",
    "Fairness",
    "ProgressStep",
    "FairStep",
    "Stopped",
    "View",
    "last",
    "events",
    "progress",
    "Fits",
];

/// `s` as a TLA+ name.
fn identifier(s: &str) -> String {
    let keep = |c: char| if c.is_ascii_alphanumeric() { c } else { '_' };
    let mut out: String = s.chars().map(keep).collect();
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, '_');
    }
    let no_letter = !out.contains(|c: char| c.is_ascii_alphabetic());
    if no_letter || out.starts_with("WF_") || out.starts_with("SF_") {
        out.insert(0, 'x');
    }
    if RESERVED.contains(&out.as_str()) {
        out.push('_');
    }
    out
}

/// What fields with these names are called in `module`. No two are the same,
/// and none is a word that comes before `FieldOrder`: TLC would compare that
/// field before `type`, which tells what the others hold.
fn field_names(names: &[String], module: &str) -> Vec<String> {
    let mut early = vec![module, "none"];
    early.extend(module::EXTENDS);
    let changes = |n: &String| identifier(n) != *n || early.contains(&n.as_str());
    let mut taken: HashSet<String> = names.iter().filter(|n| !changes(n)).cloned().collect();
    taken.extend(early.iter().map(|n| n.to_string()));
    let one = |n: &String| {
        let mut out = identifier(n);
        while changes(n) && !taken.insert(out.clone()) {
            out.push('_');
        }
        out
    };
    names.iter().map(one).collect()
}

/// A TLA+ variable: one of the model, or one variable of every copy of an
/// actor.
#[derive(Clone, Debug)]
struct Var {
    name: String,
    /// The actor with a value per copy, for a function.
    per: Option<u32>,
    /// The type of each value.
    ty: Ty,
    init: Start,
    /// A queue without order, kept as a bag.
    bag: bool,
    /// Values are checked against `ty`.
    typed: bool,
}

#[derive(Clone, Debug)]
enum Start {
    Var(Init),
    Text(String),
}

type Changes = Rc<BTreeMap<usize, Val>>;

/// Which value of a variable is meant.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Src {
    /// The current one (with the changes made in this step so far).
    Now,
    /// The one after the step, `x'`.
    Next,
    /// The one before the last step, remembered as `was_x`.
    Before,
}

/// The states an expression looks at.
#[derive(Clone, Debug)]
struct View {
    cur: Src,
    changes: Changes,
    /// What `was` means.
    prev: Src,
    events: String,
    progress: String,
}

impl View {
    fn now() -> View {
        View {
            cur: Src::Now,
            changes: Changes::default(),
            prev: Src::Now,
            events: "<<>>".into(),
            progress: "FALSE".into(),
        }
    }

    /// In a rule: the last step is remembered.
    fn rule() -> View {
        View {
            prev: Src::Before,
            events: "last.events".into(),
            progress: "last.progress".into(),
            ..View::now()
        }
    }

    /// In `Record`: the step is the one being taken.
    fn step() -> View {
        View {
            cur: Src::Next,
            events: "events".into(),
            ..View::now()
        }
    }

    fn before(&self) -> View {
        View {
            cur: self.prev,
            prev: self.prev,
            ..View::now()
        }
    }
}

/// A kind of step, as an action.
#[derive(Clone, Debug)]
struct Unit {
    name: String,
    /// The actor whose copies can take it, as the parameter `self`.
    each: Option<u32>,
    /// The first of the model's units that this is.
    of: crate::ir::Unit,
    text: String,
    fairness: Fairness,
    progress: Progress,
    /// The state always changes.
    moves: bool,
    /// The steps marked as progress always take a process to another place,
    /// which no other step does.
    leaves: bool,
    /// The steps of a process.
    parts: Vec<(String, String)>,
}

/// What a definition looks at, itself or through others.
#[derive(Clone, Debug, Default)]
struct Reads {
    vars: BTreeSet<usize>,
    /// The last step.
    step: bool,
    me: bool,
    /// `all` or `some`.
    each: bool,
}

/// A definition written as an operator, for arguments of these types.
#[derive(Clone, Debug)]
struct Operator {
    def: u32,
    params: Vec<Ty>,
    name: String,
    ty: Ty,
    /// Being written: a call to it now is recursive.
    busy: bool,
    recursive: bool,
}

/// The types of a recursive definition that was called with `args` first.
#[derive(Clone)]
struct Known {
    def: u32,
    args: Vec<Ty>,
    params: Vec<Ty>,
    ty: Ty,
}

#[derive(Clone)]
struct Writer<'m> {
    m: &'m Model,
    vars: Vec<Var>,
    /// For each slot, its variable and copy.
    slots: Vec<(usize, u32)>,
    /// The first variable of each actor.
    first: Vec<usize>,
    /// The names of the loops each process keeps between steps.
    frames: Vec<Vec<(Local, usize)>>,
    kept: Kept,
    actor_names: Vec<String>,
    actor_sets: BTreeSet<u32>,
    /// How each step of each process is called.
    steps: HashMap<(u32, usize), String>,
    taken: HashSet<String>,
    /// Names that several actors use: each gets the name of its actor.
    shared: HashSet<String>,
    /// Every name ever bound inside an expression.
    binders: HashSet<String>,
    /// A definition was written without knowing the type of one it uses.
    guessed: bool,
    /// What the last round found out about recursive definitions.
    known: Vec<Known>,
    /// This round found out more than the last one.
    learned: bool,
    /// What definitions give back for arguments of these types.
    results: Vec<(u32, Vec<Ty>, Option<Ty>)>,
    /// The definitions whose result is being worked out for this.
    resolving: Vec<u32>,
    /// Those of the current unit, with the number to try next.
    step_names: HashMap<String, usize>,
    helpers: BTreeSet<Helper>,
    operators: Vec<Operator>,
    /// The operators with `\/` inside.
    splits: Vec<String>,
    /// Those that call themselves, declared before all others.
    recursive: Vec<String>,
    /// Their text, each after those it uses.
    definitions: Vec<String>,
    /// Steps end with `Record(…)`.
    record: bool,
    /// Steps say what they did.
    events: bool,
    fuel: usize,
    /// How many values were not certain to be of their type.
    doubts: usize,
    /// What a field is called, by its symbol.
    fields: Vec<String>,
    /// What a field of a message that is called `type` is called.
    type_field: String,
    /// The variables that remember what others were before the last step.
    was: BTreeMap<usize, String>,
    /// Every path of the current unit changes the state.
    still: bool,
    /// Those marked as progress take a process to another place.
    leaves: bool,
    reached: Vec<(u32, usize)>,
    /// The step is not taken: a rule asks whether it is possible.
    asks: Option<step::Asks>,
    /// It may have a message of the kind that is asked about.
    found: bool,
    asked: Vec<enabled::Asked>,
    /// The places that processes get to.
    places: HashSet<(u32, usize)>,
    /// The steps are written, so the types of what processes keep are known.
    settled: bool,
}

impl<'m> Writer<'m> {
    fn new(m: &'m Model, name: &str) -> Writer<'m> {
        let words = RESERVED.iter().chain(OWN);
        let mut w = Writer {
            m,
            vars: vec![],
            slots: vec![(0, 0); m.slots.len()],
            first: vec![],
            frames: vec![vec![]; m.actors.len()],
            kept: Kept::new(),
            actor_names: vec![],
            actor_sets: BTreeSet::new(),
            steps: HashMap::new(),
            taken: words.map(|s| s.to_string()).collect(),
            binders: HashSet::new(),
            guessed: false,
            known: vec![],
            learned: false,
            results: vec![],
            resolving: vec![],
            step_names: HashMap::new(),
            helpers: BTreeSet::new(),
            operators: vec![],
            splits: vec![],
            recursive: vec![],
            definitions: vec![],
            shared: HashSet::new(),
            record: false,
            events: false,
            fuel: step::FUEL,
            doubts: 0,
            fields: field_names(m.syms.names(), name),
            type_field: String::new(),
            was: BTreeMap::new(),
            still: true,
            leaves: true,
            reached: vec![],
            asks: None,
            found: false,
            asked: vec![],
            places: HashSet::new(),
            settled: false,
        };
        for h in Helper::ALL {
            w.taken.insert(h.name().into());
        }
        w.lay_out();
        w
    }

    /// A name for something at the top of the module.
    fn global(&mut self, name: &str, of: Option<&str>) -> String {
        let free = |w: &Self, n: &str| !w.taken.contains(n) && !w.binders.contains(n);
        let mut out = identifier(name);
        let alone = free(self, &out) && !self.shared.contains(&out);
        if let (false, Some(of)) = (alone, of) {
            out = identifier(&format!("{of}_{name}"));
        }
        let base = out.clone();
        let mut k = 2;
        while !free(self, &out) {
            out = format!("{base}_{k}");
            k += 1;
        }
        self.taken.insert(out.clone());
        out
    }

    fn actor_var(&self, a: u32, offset: u32) -> usize {
        self.first[a as usize] + offset as usize
    }

    /// Gives every slot a variable.
    fn lay_out(&mut self) {
        let m = self.m;
        for a in &m.actors {
            let name = self.global(&a.name, None);
            self.actor_names.push(name);
        }
        let mut seen = HashSet::new();
        for a in &m.actors {
            let vars = a.vars.iter().map(|v| m.syms.name(v.name));
            let steps = a.step_names.iter().map(|s| m.syms.name(*s));
            let own = [("pc", a.pc), ("alive", a.alive), ("crashed", a.crashed)];
            let own = own.iter().filter(|o| o.1.is_some()).map(|o| o.0);
            let own = own.chain(a.crashed.iter().flat_map(|_| ["Crash", "Restart"]));
            let own: HashSet<String> = vars.chain(steps).chain(own).map(identifier).collect();
            for name in own {
                if !seen.insert(name.clone()) {
                    self.shared.insert(name);
                }
            }
        }
        let globals = m.actors.first().map(|a| a.base as usize);
        let own: u32 = m.actors.iter().map(|a| a.stride * a.copies).sum();
        let queues = m.channels.first().map(|c| c.base as usize);
        let start = globals.unwrap_or(queues.unwrap_or(m.slots.len()));
        let var = |w: &mut Self, name: &str, of: Option<&str>, per, ty: &Ty, init, typed| {
            let name = w.global(name, of);
            w.vars.push(Var {
                name,
                per,
                ty: ty.clone(),
                init,
                bag: false,
                typed,
            });
            w.vars.len() - 1
        };
        let given = |s: &SlotInfo| match &s.init {
            SlotInit::Var(init, _) => Start::Var(init.clone()),
            SlotInit::Fixed(_) => Start::Text("<<>>".into()),
        };
        for (i, s) in m.slots[..start].iter().enumerate() {
            // The variables of monitors come last, and have a longer name.
            self.slots[i] = (var(self, &s.name, None, None, &s.ty, given(s), true), 0);
        }
        for (a, actor) in m.actors.iter().enumerate() {
            let per = (!actor.single).then_some(a as u32);
            let of = Some(actor.name.as_str());
            self.first.push(self.vars.len());
            for v in &actor.vars {
                let init = Start::Var(v.init.clone());
                var(self, m.syms.name(v.name), of, per, &v.ty, init, true);
            }
            if let Some(p) = &actor.process {
                let entry = self.name_steps(a as u32, p);
                let init = Start::Text(quoted(&entry));
                var(self, "pc", of, per, &types::nothing(), init, false);
            }
            for (flag, name) in [(actor.alive, "alive"), (actor.crashed, "crashed")] {
                if flag.is_some() {
                    let init = Start::Text("FALSE".into());
                    var(self, name, of, per, &Ty::Bool, init, true);
                }
            }
            for c in 0..actor.copies {
                for o in 0..actor.stride {
                    self.slots[actor.slot(c, o)] = (self.actor_var(a as u32, o), c);
                }
            }
        }
        for ch in &m.channels {
            let per = ch.per.filter(|a| !m.actors[*a as usize].single);
            let ty = Ty::List(Box::new(ch.msg_ty.clone()), ch.capacity);
            let bag = ch.delivery == Delivery::Reorder;
            let init = Start::Text(if bag { "EmptyBag" } else { "<<>>" }.into());
            let v = var(self, &ch.name, None, per, &ty, init, true);
            self.vars[v].bag = bag;
            for i in 0..ch.instances {
                self.slots[(ch.base + i) as usize] = (v, i);
            }
        }
        let end = m.channels.iter().map(|c| c.base + c.instances).max();
        let end = end.map_or(start + own as usize, |e| e as usize);
        for (i, s) in m.slots.iter().enumerate().skip(end) {
            if let SlotInit::Var(..) = s.init {
                let name = s.name.trim_end_matches(" (monitor)");
                self.slots[i] = (
                    var(self, name, Some("seen"), None, &s.ty, given(s), true),
                    0,
                );
            }
        }
        // Most names of a process end with the step; those of loops stay.
        for (a, actor) in m.actors.iter().enumerate() {
            let (Some(p), Some((_, n))) = (&actor.process, actor.frame) else {
                continue;
            };
            let prog = &m.programs[p.prog as usize];
            let per = (!actor.single).then_some(a as u32);
            for l in 0..n {
                let stays = |i: &Ins| matches!(&i.i, I::Then { clear, .. } if !clear.contains(&l));
                if !prog.code.iter().any(stays) {
                    continue;
                }
                let name = prog.names[l as usize].trim_matches(|c| c == '<' || c == '>');
                let init = Start::Text("none".into());
                let of = Some(actor.name.as_str());
                let v = var(self, name, of, per, &types::nothing(), init, false);
                self.frames[a].push((l, v));
            }
        }
        // TLC finds no states without a variable.
        if self.vars.is_empty() {
            let init = Start::Text("0".into());
            var(self, "unused", None, None, &types::nothing(), init, false);
        }
        let fields = m.variant_fields.values().flatten();
        let fields: HashSet<String> = fields.map(|f| self.field_name(*f)).collect();
        self.type_field = "type_".into();
        while fields.contains(&self.type_field) {
            self.type_field.push('_');
        }
    }

    /// Names the steps of a process and returns the first.
    fn name_steps(&mut self, a: u32, p: &Process) -> String {
        let mut used = HashSet::from(["Done".to_string()]);
        let mut all: Vec<usize> = p.label_at.keys().copied().collect();
        all.sort();
        for at in all {
            let base = self.m.syms.name(p.label_at[&at]).to_string();
            let mut name = base.clone();
            let mut k = 2;
            while !used.insert(name.clone()) {
                name = format!("{base} {k}");
                k += 1;
            }
            self.steps.insert((a, at), name);
        }
        self.steps[&(a, p.entry)].clone()
    }

    /// What `e` looks at, through every definition it calls.
    fn reads_of(&self, e: &E, seen: &mut HashSet<u32>, out: &mut Reads) {
        let m = self.m;
        crate::visit::walk(e, &mut |x| match &x.k {
            K::Global(s) => {
                out.vars.insert(self.slots[*s as usize].0);
            }
            K::Own { actor, var } => {
                out.vars.insert(self.actor_var(*actor, *var));
                out.me = true;
            }
            K::Me => out.me = true,
            K::Queue(c, _) => {
                let base = m.channels[*c as usize].base;
                out.vars.insert(self.slots[base as usize].0);
            }
            K::Quant { kind, .. } => out.each |= matches!(kind, QuantKind::All | QuantKind::Some),
            // A field of an actor's copy is one of its variables.
            K::Field(_, f) => {
                for (a, actor) in m.actors.iter().enumerate() {
                    if let Some(var) = actor.var_index.get(f) {
                        out.vars.insert(self.actor_var(a as u32, *var));
                    }
                }
            }
            K::IsAt(..) | K::IsDone(_) => {
                for (a, actor) in m.actors.iter().enumerate() {
                    let places = actor.pc.iter().chain(&actor.alive);
                    out.vars
                        .extend(places.map(|o| self.actor_var(a as u32, *o)));
                }
            }
            K::Was(_) | K::LastStep(_) => out.step = true,
            K::Enabled(p) => {
                self.asked_reads(p, out);
                out.each = true;
            }
            K::Call(id, _) if seen.insert(*id) => {
                self.reads_of(&m.defs[*id as usize].body, seen, out)
            }
            _ => {}
        });
    }

    fn reads(&self, id: u32) -> Reads {
        let mut out = Reads::default();
        let mut seen = HashSet::from([id]);
        self.reads_of(&self.m.defs[id as usize].body, &mut seen, &mut out);
        out
    }

    /// The type to write a definition for, given that of an argument: wide
    /// enough for other calls too.
    pub(super) fn widen(&self, t: &Ty) -> Ty {
        let t = types::plain(self.m, t).unwrap_or_else(|| t.clone());
        let wide = |t: &Ty| Box::new(self.widen(t));
        match &t {
            Ty::Range(..) => Ty::Int,
            Ty::OneOf(s) => match s.first() {
                Some(Value::Int(_)) => Ty::Int,
                Some(Value::Bool(_)) => Ty::Bool,
                // The declared type these names come from.
                Some(Value::Sym(_)) => {
                    let types = self.m.slots.iter().map(|s| types::present(&s.ty));
                    let mut types = types.filter(|u| matches!(u, Ty::OneOf(_)));
                    let known = types.find(|u| types::fits(self.m, &t, u));
                    known.unwrap_or(&t).clone()
                }
                _ => t,
            },
            Ty::Optional(t) => Ty::Optional(wide(t)),
            Ty::Set(t) => Ty::Set(wide(t)),
            Ty::List(t, _) => Ty::List(wide(t), usize::MAX),
            Ty::Map(k, t) => Ty::Map(k.clone(), wide(t)),
            Ty::Tuple(ts) => Ty::Tuple(ts.iter().map(|t| self.widen(t)).collect()),
            _ => t,
        }
    }

    /// Drops what was written after there were this many operators,
    /// declarations and definitions.
    fn forget(&mut self, (operators, recursive, definitions): (usize, usize, usize)) {
        for o in self.operators.drain(operators..) {
            self.taken.remove(&o.name);
        }
        self.recursive.truncate(recursive);
        self.definitions.truncate(definitions);
        let taken = &mut self.taken;
        self.asked.retain(|a| {
            let stays = a.definitions <= definitions;
            if let (false, Some(name)) = (stays, &a.name) {
                taken.remove(name);
            }
            stays
        });
    }

    /// Writes definition `id` for arguments of these types. What a recursive
    /// one gives back is worked out in rounds: the first knows nothing about
    /// the calls of itself, and each round knows what the last one found.
    fn write_operator(&mut self, id: u32, args: Vec<Ty>, me: Option<u32>, own: bool) -> R<usize> {
        if self.operators.iter().any(|o| o.busy) {
            return self.write_once(id, args, me, own);
        }
        let before = (
            self.operators.len(),
            self.recursive.len(),
            self.definitions.len(),
        );
        self.known.clear();
        for _ in 0..self.m.defs.len().max(ROUNDS) {
            (self.guessed, self.learned) = (false, false);
            let k = self.write_once(id, args.clone(), me, own);
            let guessed = std::mem::take(&mut self.guessed);
            if k.is_err() || !(guessed || self.learned) {
                return k;
            }
            self.forget(before);
            if !self.learned {
                break;
            }
        }
        Err(self.unclear(id))
    }

    fn unclear(&self, id: u32) -> Why {
        Why::new(
            self.m.defs[id as usize].body.span,
            "it is not clear what kind of value this gives back, as it uses itself",
        )
    }

    /// Writes definition `id` with what is known in this round.
    fn write_once(&mut self, id: u32, args: Vec<Ty>, me: Option<u32>, own: bool) -> R<usize> {
        let name = self.global(&self.m.defs[id as usize].name, None);
        let at = (self.known.iter()).position(|o| o.def == id && o.args == args);
        let (params, ty) = match at {
            Some(i) => (self.known[i].params.clone(), self.known[i].ty.clone()),
            None => (args.clone(), types::nothing()),
        };
        let k = self.operators.len();
        let before = (k, self.recursive.len(), self.definitions.len());
        self.operators.push(Operator {
            def: id,
            params: params.clone(),
            name,
            ty: ty.clone(),
            busy: true,
            recursive: false,
        });
        if let Err(why) = self.define(k, me, own) {
            self.forget(before);
            return Err(why);
        }
        let o = &mut self.operators[k];
        o.busy = false;
        if o.recursive && (&o.params, &o.ty) != (&params, &ty) {
            self.learned = true;
            let now = Known {
                def: id,
                args,
                params: o.params.clone(),
                ty: o.ty.clone(),
            };
            match at {
                Some(i) => self.known[i] = now,
                None => self.known.push(now),
            }
        }
        Ok(k)
    }

    /// The type of definition `id` for just these arguments.
    fn result(&mut self, id: u32, args: &[X], me: Option<u32>) -> Option<Ty> {
        let args: Vec<Ty> = args.iter().map(|a| a.ty.clone()).collect();
        let known = |r: &&(u32, Vec<Ty>, Option<Ty>)| r.0 == id && r.1 == args;
        if let Some(r) = self.results.iter().find(known) {
            return r.2.clone();
        }
        let mut other = self.clone();
        // One that uses itself would go on with other arguments each time.
        other.resolving.push(id);
        let (mut cx, _) = other.enter(id, &args, me);
        let body = other.expr(&self.m.defs[id as usize].body, &mut cx, None);
        let ty = body.ok().map(|x| x.ty);
        self.results = other.results;
        self.results.push((id, args, ty.clone()));
        ty
    }

    /// A call of a definition that looks at the current state.
    fn operator(&mut self, id: u32, args: Vec<X>, cx: &Cx, span: Span) -> R<X> {
        let me = self.reads(id).me.then(|| cx.me.clone()).flatten();
        let me = me.filter(|(a, _)| !self.m.actors[*a as usize].single);
        let of = cx.me.as_ref().map(|m| m.0);
        let fits = |o: &Operator| {
            o.def == id
                && (o.params.iter().zip(&args)).all(|(p, a)| {
                    let a = self.as_map(a, p).ty;
                    types::fits(self.m, &a, p) && !types::confuses(self.m, &a, p, false)
                })
        };
        let busy = |o: &Operator| o.def == id && o.busy;
        let k = match (
            self.operators.iter().position(fits),
            self.operators.iter().position(busy),
        ) {
            (Some(k), _) => k,
            (None, Some(k)) => {
                let mut params = vec![];
                for (p, a) in self.operators[k].params.iter().zip(&args) {
                    let a = self.widen(&self.as_map(a, p).ty);
                    // The `{}` that it was called with first is a map then.
                    let p = self.as_map(&X::tight("{}", p.clone()), &a).ty;
                    params.push(self.kept(&p, &a, span)?);
                }
                self.operators[k].params = params;
                k
            }
            (None, None) => {
                let wide = args.iter().map(|a| self.widen(&a.ty)).collect();
                self.write_operator(id, wide, of, me.is_some())?
            }
        };
        let params = &self.operators[k].params;
        let args: Vec<X> = (args.iter().zip(params))
            .map(|(a, p)| self.as_map(a, p))
            .collect();
        let o = &mut self.operators[k];
        o.recursive |= o.busy;
        self.guessed |= o.busy && types::is_nothing(&o.ty);
        let mut ty = o.ty.clone();
        let known = o.recursive || self.resolving.contains(&id);
        if !known && !self.operators.iter().any(|o| o.busy) {
            // How many values there may be depends on the arguments.
            ty = self.result(id, &args, of).unwrap_or(ty);
        }
        let o = &self.operators[k];
        let all: Vec<&str> = (me.iter().map(|m| m.1.as_str()))
            .chain(args.iter().map(|a| a.s.as_str()))
            .collect();
        Ok(match all.is_empty() {
            true => X::tight(o.name.clone(), ty),
            false => X::tight(format!("{}({})", o.name, all.join(", ")), ty),
        })
    }

    /// The names in the body of definition `id`, for arguments of these types.
    fn enter(&mut self, id: u32, args: &[Ty], me: Option<u32>) -> (Cx, Vec<String>) {
        let me = me.map(|a| match self.m.actors[a as usize].single {
            true => (a, "1".to_string()),
            false => (a, "self".to_string()),
        });
        let mut cx = Cx::new(View::now(), me, &self.m.defs[id as usize].names);
        let params = args.iter().enumerate();
        let params = params.map(|(l, ty)| self.bind(&mut cx, l as Local, ty.clone()));
        let params = params.collect();
        (cx, params)
    }

    /// Writes operator `k`; `me` is the actor it is defined in, and `own`
    /// says that it needs to know which copy.
    fn define(&mut self, k: usize, me: Option<u32>, own: bool) -> R<()> {
        let o = self.operators[k].clone();
        let def = &self.m.defs[o.def as usize];
        let (mut cx, names) = self.enter(o.def, &o.params, me);
        let mut params: Vec<String> = own.then(|| "self".to_string()).into_iter().collect();
        params.extend(names);
        let body = self.expr(&def.body, &mut cx, None)?;
        let ty = match self.operators[k].recursive {
            true => {
                // The `{}` of the last round may be a map after all.
                let old = self.as_map(&X::tight("{}", o.ty.clone()), &body.ty).ty;
                self.kept(&old, &self.widen(&body.ty), def.body.span)?
            }
            false => body.ty,
        };
        if (PARTS..).contains(&types::parts(&ty)) {
            return Err(self.unclear(o.def));
        }
        let o = &mut self.operators[k];
        o.ty = ty;
        if o.recursive {
            let holes = match params.len() {
                0 => String::new(),
                n => format!("({})", vec!["_"; n].join(", ")),
            };
            self.recursive
                .push(format!("RECURSIVE {}{holes}\n", o.name));
        }
        let text = match params.is_empty() {
            true => format!("{} == {}\n", o.name, body.s),
            false => format!("{}({}) == {}\n", o.name, params.join(", "), body.s),
        };
        if text.contains("\\/") || self.splits.iter().any(|n| text.contains(n)) {
            self.splits.push(self.operators[k].name.clone());
        }
        self.definitions.push(text);
        Ok(())
    }

    /// The values a variable may start with, when there is a choice.
    fn start_set(&mut self, init: &Init, ty: &Ty, cx: &mut Cx, span: Span) -> R<X> {
        if let Init::Value(e) | Init::AnyOf(e) = init {
            let x = self.expr(e, cx, None)?;
            return Ok(self.as_set(&x, e.span)?.0);
        }
        if let Some(x) = self.set_of(ty) {
            return Ok(x);
        }
        let all = ty
            .values()
            .map_err(|e| Why::new(span, format!("this type {e}")))?;
        Ok(self.value(&Value::set(all)))
    }

    /// `Init`, one line per variable.
    fn start(&mut self) -> R<Vec<String>> {
        let span = Span::default();
        let mut out = vec![];
        for v in self.vars.clone() {
            let name = &v.name;
            let me = v.per.map(|a| (a, "self".to_string()));
            let single = self.m.actors.iter().enumerate().find(|(_, a)| a.single);
            let me = me.or(single.map(|(a, _)| (a as u32, "1".to_string())));
            let mut cx = Cx::new(View::now(), me, &[]);
            let copies = v.per.map(|a| self.copies(a));
            let each = |s: &str| match &copies {
                Some(c) => format!("{name} = [self \\in {c} |-> {s}]"),
                None => format!("{name} = {s}"),
            };
            out.push(match &v.init {
                Start::Text(s) => each(s),
                Start::Var(Init::Value(e)) => each(&self.expr(e, &mut cx, Some(&v.ty))?.s),
                Start::Var(init) => {
                    let set = self.start_set(init, &v.ty, &mut cx, span)?;
                    let mut own = false;
                    if let Init::AnyOf(e) = init {
                        let mut reads = Reads::default();
                        self.reads_of(e, &mut HashSet::new(), &mut reads);
                        own = reads.me;
                    }
                    let f = self.binder_around(&mut cx, "f", &set.s);
                    match &copies {
                        None => format!("{name} \\in {}", set.at(OPERATOR)),
                        Some(c) if !own => format!("{name} \\in [{c} -> {}]", set.s),
                        Some(c) => format!(
                            "{name} \\in {{{f} \\in [{c} -> UNION {{{0}: self \\in {c}}}]: \\A self \\in {c}: {f}[self] \\in {1}}}",
                            set.s,
                            set.at(OPERATOR)
                        ),
                    }
                }
            });
        }
        Ok(out)
    }

    /// Whether every variable is of its type.
    fn typed(&mut self) -> R<Vec<Item>> {
        if let Some(s) = self.m.slots.iter().find(|s| types::mixes(self.m, &s.ty)) {
            let span = match &s.init {
                SlotInit::Var(Init::Value(e) | Init::AnyOf(e), _) => e.span,
                _ => Span::default(),
            };
            let msg = format!(
                "the type of `{}` mixes different kinds of values, which TLA+ tools may not compare",
                s.name
            );
            return Err(Why::new(span, msg));
        }
        let mut out = vec![];
        for v in self.vars.clone().iter().filter(|v| v.typed) {
            let (ty, name) = (v.ty.clone(), v.name.clone());
            let mut cx = Cx::new(View::now(), None, &[]);
            let copies = v.per.map(|a| self.copies(a));
            // The members of a bag are its keys.
            let (each, most) = match (&ty, v.bag) {
                (Ty::List(t, n), true) => ((**t).clone(), Some(*n)),
                _ => (ty, None),
            };
            let text = match (&copies, most) {
                (Some(c), None) => match self.set_of(&each) {
                    Some(set) => format!("{name} \\in [{c} -> {}]", set.s),
                    None => {
                        let i = self.binder(&mut cx, "c");
                        let t = self.has_type(
                            &format!("{name}[{i}]"),
                            &each,
                            &mut cx,
                            Span::default(),
                        )?;
                        format!("\\A {i} \\in {c}: {}", t.s)
                    }
                },
                (None, None) => self
                    .has_type(&name, &each, &mut cx, Span::default())?
                    .at(AND),
                (copies, Some(n)) => {
                    let (all, q) = match copies {
                        Some(c) => {
                            let i = self.binder(&mut cx, "c");
                            (format!("\\A {i} \\in {c}: "), format!("{name}[{i}]"))
                        }
                        None => (String::new(), name.clone()),
                    };
                    let m = self.binder(&mut cx, "m");
                    let t = self.has_type(&m, &each, &mut cx, Span::default())?;
                    format!(
                        "{all}BagCardinality({q}) <= {n} /\\ \\A {m} \\in DOMAIN {q}: {}",
                        t.s
                    )
                }
            };
            out.push(Item::Is(text));
        }
        Ok(out)
    }

    /// Whether the run may stop here.
    fn ended(&mut self) -> R<X> {
        let m = self.m;
        let mut any = vec![];
        if let Some(d) = &m.done_when {
            any.push(self.expr(d, &mut Cx::new(View::now(), None, &[]), None)?);
        }
        if m.has_processes {
            let mut all = vec![];
            for (a, actor) in m.actors.iter().enumerate() {
                if actor.process.is_none() {
                    continue;
                }
                let mut cx = Cx::new(View::now(), None, &[]);
                if actor.single {
                    all.push(self.done(a as u32, "1", &cx));
                } else {
                    let c = self.binder(&mut cx, "c");
                    let copies = self.copies(a as u32);
                    let done = self.done(a as u32, &c, &cx).s;
                    all.push(X::new(
                        format!("\\A {c} \\in {copies}: {done}"),
                        OPEN,
                        Ty::Bool,
                    ));
                }
            }
            any.push(self.all(&all));
        }
        let texts: Vec<String> = any.iter().map(|x| x.at(NOT)).collect();
        Ok(match any.len() {
            1 => any.remove(0),
            _ => X::new(texts.join(" \\/ "), OR, Ty::Bool),
        })
    }

    /// Whether `e` has a plain shape (`None` if not), and then whether its
    /// text depends on the state. TLC goes by the text: an argument may go
    /// unused, a field may belong to a constant, and so on, so only what
    /// surely names a variable counts. `copies` are names for copies of actors,
    /// and `calls` is how many definitions it may go into.
    fn plainly_reads(&self, e: &E, copies: &[Local], calls: usize) -> Option<bool> {
        let m = self.m;
        let all = |xs: &[&E]| {
            let mut any = false;
            for x in xs {
                any |= self.plainly_reads(x, copies, calls)?;
            }
            Some(any)
        };
        let copy = |x: &E| match &x.k {
            K::Lit(Value::Actor(..)) | K::Me => true,
            K::ActorIndex(_, i) => matches!(i.k, K::Lit(_)),
            K::Local(l) => copies.contains(l),
            _ => false,
        };
        match &e.k {
            K::Lit(_) | K::Local(_) => Some(false),
            // No definition gets here from inside a `was`, where there is no
            // last step.
            K::Global(_) | K::Own { .. } | K::LastStep(_) => Some(true),
            K::IsAt(x, _) => copy(x).then_some(true),
            // Without a process this is just `FALSE`.
            K::IsDone(x) => {
                let runs = m.actors.iter().all(|a| a.pc.is_some());
                (copy(x) && runs).then_some(true)
            }
            // The number of a copy is none of its variables.
            K::Field(x, f) => (copy(x) && m.syms.name(*f) != "id").then_some(true),
            K::Not(x) => all(&[x]),
            K::Binary(_, x, y) | K::Index(x, y) => all(&[x, y]),
            K::Quant {
                kind: QuantKind::All | QuantKind::Some,
                binds,
                domain,
                filter: None,
                body,
            } => {
                let actor = |v: &Value| matches!(v, Value::Actor(..));
                let copies = match &domain.k {
                    K::Lit(Value::Set(s)) if s.iter().all(actor) => &[copies, binds].concat(),
                    _ => return None,
                };
                self.plainly_reads(body, copies, calls)
            }
            K::Call(id, args) if args.is_empty() && calls > 0 => {
                self.plainly_reads(&m.defs[*id as usize].body, &[], calls - 1)
            }
            _ => None,
        }
    }

    /// A condition that TLC wants to look up in a state. Of one without
    /// variables, it gives wrong verdicts inside `[]` and `<>`, and it stops
    /// at a constraint that is false. It also takes `\A` and `\E` apart there
    /// and gets those over an empty set wrong, but not what they equal.
    fn condition(&mut self, e: &E, cx: &mut Cx) -> R<X> {
        let mut value = self.expr(e, cx, None)?;
        let mut reads = Reads::default();
        self.reads_of(e, &mut HashSet::new(), &mut reads);
        if reads.each {
            value = X::new(format!("{} = TRUE", value.atom()), COMPARE, Ty::Bool);
        }
        Ok(match self.plainly_reads(e, &[], 9) != Some(true) {
            true => X::new(format!("{} /\\ vars = vars", value.at(NOT)), AND, Ty::Bool),
            false => value,
        })
    }

    /// A temporal formula that is a whole rule. TLC stops at one that is just
    /// a variable, also as a part of a conjunction, which it takes apart.
    fn start_formula(&mut self, f: &Formula, cx: &mut Cx) -> R<X> {
        Ok(match f {
            Formula::Atom(e) if !self.multiplies(e, &mut HashSet::new()) => {
                self.condition(e, cx)?.compared()
            }
            Formula::And(a, b) => {
                let (a, b) = (self.start_formula(a, cx)?, self.start_formula(b, cx)?);
                let s = format!("{} /\\ {}", a.at(NOT), b.at(NOT));
                X::new(s, AND, Ty::Bool)
            }
            f => self.formula(f, cx)?,
        })
    }

    /// A temporal formula.
    fn formula(&mut self, f: &Formula, cx: &mut Cx) -> R<X> {
        let x = |s: String, level| X::new(s, level, Ty::Bool);
        Ok(match f {
            Formula::Atom(e) if self.multiplies(e, &mut HashSet::new()) => {
                // TLC 1.7.4 takes a product for a constant here, and asks for
                // it before there is a state, unless a variable comes first.
                let now = self.binder(cx, "now");
                let e = self.condition(e, cx)?;
                cx.bound.pop();
                x(format!("\\E {now} \\in {{vars}}: {}", e.s), OPEN)
            }
            Formula::Atom(e) => self.condition(e, cx)?,
            // `a leads to b` is `always (not a or eventually b)`.
            Formula::Always(g) => {
                if let Formula::Or(a, b) = &**g {
                    if let (Formula::Not(a), Formula::Eventually(b)) = (&**a, &**b) {
                        let (a, b) = (self.formula(a, cx)?, self.formula(b, cx)?);
                        return Ok(x(
                            format!("{} ~> {}", a.at(COMPARE), b.at(COMPARE)),
                            IMPLIES,
                        ));
                    }
                }
                x(format!("[]{}", self.formula(g, cx)?.atom()), NOT)
            }
            Formula::Eventually(g) => x(format!("<>{}", self.formula(g, cx)?.atom()), NOT),
            Formula::Not(g) => x(format!("~{}", self.formula(g, cx)?.atom()), NOT),
            Formula::And(a, b) | Formula::Or(a, b) => {
                let (a, b) = (self.formula(a, cx)?.at(NOT), self.formula(b, cx)?.at(NOT));
                match f {
                    Formula::And(..) => x(format!("{a} /\\ {b}"), AND),
                    _ => x(format!("{a} \\/ {b}"), OR),
                }
            }
            Formula::Next(_) => {
                return Err(Why::new(Span::default(), "TLA+ has no `next`"));
            }
            Formula::Until(..) => {
                return Err(Why::new(Span::default(), "TLA+ has no `until`"));
            }
        })
    }

    /// Whether `e` contains a product, also in the definitions it uses.
    fn multiplies(&self, e: &E, seen: &mut HashSet<u32>) -> bool {
        let mut found = false;
        let mut inner = vec![];
        crate::visit::walk(e, &mut |x| match &x.k {
            K::Binary(BinaryOp::Mul, ..) => found = true,
            K::Call(id, _) if seen.insert(*id) => {
                inner.push(self.m.defs[*id as usize].body.clone())
            }
            K::Enabled(p) => self.asked_about(p, &mut |e| inner.push(e.clone())),
            _ => {}
        });
        found || inner.iter().any(|e| self.multiplies(e, seen))
    }

    /// How far a pattern has matched after a step (or at the start): the set
    /// of the numbers of its events that may be the last one matched.
    fn matched(&mut self, p: &Pattern, seen: &str, names: &[String], start: bool) -> R<String> {
        let view = if start { View::now() } else { View::step() };
        let mut any = vec![];
        for (i, ev) in p.events.iter().enumerate() {
            let k = i + 1;
            if start && (i > 0 || !matches!(ev, EventPat::State(_))) {
                continue;
            }
            let mut cx = Cx::new(view.clone(), None, names);
            let test = self.step_matches(ev, &mut cx)?;
            let test = match i {
                0 => test.s,
                _ => format!("{i} \\in {seen} /\\ {}", test.at(NOT)),
            };
            any.push(format!("(IF {test} THEN {{{k}}} ELSE {{}})"));
        }
        for (i, link) in p.links.iter().enumerate().filter(|_| !start) {
            let k = i + 1;
            let stay = match link {
                Link::Immediately => continue,
                Link::Then => format!("{seen} \\cap {{{k}}}"),
                Link::Without(ev, _) => {
                    let mut cx = Cx::new(view.clone(), None, names);
                    let test = self.step_matches(ev, &mut cx)?;
                    format!("IF {} THEN {{}} ELSE {seen} \\cap {{{k}}}", test.s)
                }
            };
            any.push(format!("({stay})"));
        }
        Ok(match any.is_empty() {
            true => "{}".into(),
            false => any.join(" \\cup "),
        })
    }

    /// Whether the step being taken matches `p`.
    fn step_matches(&mut self, p: &EventPat, cx: &mut Cx) -> R<X> {
        // Every step looks at every pattern, so an error in one would leave
        // the other rules without an answer.
        let mut missing = None;
        let m = self.m;
        let mut look = |x: &E| {
            if let K::ActorIndex(a, i) = &x.k {
                let actor = &m.actors[*a as usize];
                let there = match (&i.k, &actor.keys) {
                    (K::Lit(Value::Actor(..)), _) => true,
                    (K::Lit(v), Some(keys)) => keys.contains(v),
                    (K::Lit(Value::Int(n)), None) => (1..=actor.copies.into()).contains(n),
                    _ => true,
                };
                if !there {
                    let why = format!("there is no such copy of {}", actor.name);
                    missing = Some(Why::new(x.span, &why));
                }
            }
        };
        crate::visit::event_pat(p, &mut |e| crate::visit::walk(e, &mut look));
        if let Some(why) = missing {
            return Err(why);
        }
        if let EventPat::State(c) = p {
            return self.expr(c, cx, None);
        }
        let ev = self.binder(cx, "e");
        let events = cx.view.events.clone();
        let test = self.event(p, &ev, cx)?;
        let elems = self.helper(Helper::Elems);
        Ok(X::new(
            format!("\\E {ev} \\in {elems}({events}): {}", test.s),
            OPEN,
            Ty::Bool,
        ))
    }
}

/// What the rules need to remember.
#[derive(Clone, Debug, Default)]
struct Memory {
    /// `last step is`.
    events: bool,
    progress: bool,
    /// Variables under `was`.
    was: BTreeSet<usize>,
}

impl Memory {
    fn note(&mut self, w: &Writer, e: &E) {
        let mut seen = HashSet::new();
        self.walk(w, e, &mut seen);
    }

    fn walk(&mut self, w: &Writer, e: &E, seen: &mut HashSet<u32>) {
        let mut inner = vec![];
        crate::visit::walk(e, &mut |x| match &x.k {
            K::LastStep(_) => self.events = true,
            K::Was(x) => {
                let mut reads = Reads::default();
                w.reads_of(x, &mut HashSet::new(), &mut reads);
                self.was.extend(reads.vars);
            }
            K::Call(id, _) if seen.insert(*id) => inner.push(*id),
            _ => {}
        });
        for id in inner {
            self.walk(w, &w.m.defs[id as usize].body, seen);
        }
    }

    fn is_empty(&self) -> bool {
        !self.events && !self.progress && self.was.is_empty()
    }
}

/// The formula that some step marked `(progress)` happens again and again.
fn is_progress(c: &Check) -> bool {
    let Check::Ltl(Formula::Always(f)) = c else {
        return false;
    };
    matches!(&**f, Formula::Eventually(f) if matches!(&**f, Formula::Atom(E { k: K::LastStep(p), .. })
        if matches!(**p, EventPat::Progress)))
}

/// Writes model `m` as the TLA+ module `name`.
pub fn export(m: &Model, name: &str) -> R<Export> {
    let mut w = Writer::new(m, name);
    let mut memory = Memory::default();
    let mut livelock = false;
    let mut patterns = vec![];
    for i in m.properties.iter().flat_map(|p| &p.instances) {
        match &i.check {
            c if is_progress(c) => livelock = true,
            Check::Never(p) | Check::Witness(p) => patterns.push((p, i.names.as_slice())),
            c => crate::visit::check(c, &mut |e| memory.note(&w, e)),
        }
    }
    let watched = !m.monitors.is_empty();
    let blank = w.clone();
    w.record = !patterns.is_empty() || !memory.is_empty();
    w.events = w.record || watched;
    let mut units = w.units()?;
    // Progress shows as a change of the state, if there always is one that no
    // other step makes.
    let marked = |u: &&Unit| u.progress != Progress::No;
    let all = |u: &Unit| match &u.progress {
        Progress::No => false,
        Progress::All => true,
        Progress::Parts(some) => some.len() == u.parts.len(),
    };
    let alone = units.iter().all(all) || units.iter().filter(marked).all(|u| u.leaves);
    let shows = alone && units.iter().filter(marked).all(|u| u.moves);
    if !w.record && !shows {
        w = blank;
        w.record = true;
        w.events = true;
        units = w.units()?;
    }
    memory.progress |= livelock && w.record;
    w.settled = true;
    module::write(w, name, &units, &memory, &patterns)
}
