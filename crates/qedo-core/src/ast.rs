//! The abstract syntax tree produced by the parser.
//!
//! The tree mirrors the surface syntax of spec v0.3 closely. Nothing is desugared
//! here: processes keep their `then` statements, channels and faults stay as
//! declarations, and event patterns stay as expressions. Later passes (name
//! resolution, type checking, desugaring) work on this tree. Every node carries
//! a [`Span`] so errors and the visualizer can point back at source text.

use crate::span::Span;

#[derive(Clone, Debug, PartialEq)]
pub struct Ident {
    pub name: String,
    pub span: Span,
}

/// Text in double quotes, already unescaped.
#[derive(Clone, Debug, PartialEq)]
pub struct StrLit {
    pub value: String,
    pub span: Span,
}

/// One parsed `.qed` file.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Model {
    pub items: Vec<Item>,
    /// Declaration keyword byte offset to annotations in source order.
    pub annotations: std::collections::BTreeMap<u32, Vec<Annotation>>,
    /// The files that `use` names, once their declarations are in `items`.
    pub files: Vec<crate::modules::Source>,
}

impl Model {
    pub fn annotations_for(&self, declaration: Span) -> &[Annotation] {
        self.annotations
            .get(&declaration.start)
            .map_or(&[], Vec::as_slice)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Annotation {
    pub name: Ident,
    pub args: Vec<(Option<Ident>, StrLit)>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub kind: ItemKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ItemKind {
    /// `model "Crossing"`
    Model(StrLit),
    /// `const N = 3`
    Const {
        name: Ident,
        value: Expr,
    },
    /// `type Colour = red | yellow | green`
    Type {
        name: Ident,
        def: TypeDef,
    },
    Var(VarDecl),
    Def(DefDecl),
    Action(ActionDecl),
    Actor(ActorDecl),
    Channel(ChannelDecl),
    Monitor(MonitorDecl),
    /// `expect "name": formula`
    Expect {
        name: StrLit,
        formula: Expr,
    },
    /// `scenario "name" (impossible): pattern`
    Scenario {
        name: StrLit,
        modifiers: Vec<Modifier>,
        pattern: Expr,
    },
    /// `done when P`
    DoneWhen(Expr),
    /// `assume P`
    Assume(Expr),
    /// `fair: Take or Give`, `strongly fair for each p in Phil: p.Take`
    Fair {
        strongly: bool,
        /// The actions, joined by `or`, inside of any `for each`.
        steps: Expr,
    },
    /// `view:` block
    View(Vec<ViewItem>),
    /// `check:` block
    Check(Vec<CheckItem>),
    /// `use "lock.qed" as Lock with N = 4`
    Use {
        path: StrLit,
        alias: Option<Ident>,
        with: Vec<(Ident, Expr)>,
    },
    /// `refines "bank.qed" (progress) where money means alice + bob`
    Refines {
        path: StrLit,
        /// Whether what the simpler model does must happen here too.
        progress: bool,
        /// `money`, `Client.money`, `Client is at pay` or `Client is done`,
        /// and what it means.
        means: Vec<(Ident, Expr)>,
        /// Nothing if it is written in the model itself.
        within: Option<Within>,
    },
}

/// Where a `refines` that comes from a module is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Within {
    /// The file that it is written in.
    pub file: String,
    /// The name of the module in the model, such as `Lock` or `Lock.Queue`.
    pub module: String,
    /// The names that the file declares.
    pub names: Vec<Placed>,
}

/// A name that a module declares.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    /// The name in the model, such as `Lock.held`.
    pub name: String,
    pub is_actor: bool,
    /// What it is in the model. That is another name if `with` or `is`
    /// replaced it.
    pub now: Ident,
}

/// A word list in parentheses after a declaration: `(unfair)`, `(strongly fair)`,
/// `(lossy, reorder)`, `(may crash, restart resetting log)`. Interpreted by later passes.
#[derive(Clone, Debug, PartialEq)]
pub struct Modifier {
    pub words: Vec<Ident>,
    pub span: Span,
}

impl Modifier {
    /// The words joined by spaces, e.g. `"strongly fair"`.
    pub fn text(&self) -> String {
        self.words
            .iter()
            .map(|w| w.name.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct VarDecl {
    pub name: Ident,
    pub ty: TypeExpr,
    pub init: Option<Init>,
    pub span: Span,
}

/// The initial value of a variable.
#[derive(Clone, Debug, PartialEq)]
pub enum Init {
    /// `= e`
    Value(Expr),
    /// `= any`: every value of the type.
    Any(Span),
    /// `= any of S`
    AnyOf(Expr),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub name: Ident,
    pub ty: TypeExpr,
}

/// `def name(params) = body`
#[derive(Clone, Debug, PartialEq)]
pub struct DefDecl {
    pub name: Ident,
    pub params: Vec<Param>,
    pub body: Expr,
    pub span: Span,
}

/// `action Name(params) (modifiers): body`
#[derive(Clone, Debug, PartialEq)]
pub struct ActionDecl {
    pub name: Ident,
    pub params: Vec<Param>,
    pub modifiers: Vec<Modifier>,
    pub body: Block,
    pub span: Span,
}

/// How many copies an actor has.
#[derive(Clone, Debug, PartialEq)]
pub enum Multiplicity {
    /// `actor A`: one copy, referred to as `A`.
    Single,
    /// `actor A count N`: copies `A[1]` to `A[N]`.
    Count(Expr),
    /// `actor A in Names`: one copy per element.
    In(Expr),
    /// `actor A pool N`: up to N copies, created with `spawn`.
    Pool(Expr),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ActorDecl {
    pub name: Ident,
    pub multiplicity: Multiplicity,
    /// `actor Client is Lock.User`
    pub is: Option<Expr>,
    pub modifiers: Vec<Modifier>,
    pub items: Vec<ActorItem>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ActorItem {
    Var(VarDecl),
    Def(DefDecl),
    Action(ActionDecl),
    /// `process (modifiers): body`
    Process {
        modifiers: Vec<Modifier>,
        body: Block,
        span: Span,
    },
    Handler(Handler),
    /// `timer election: 0..5`
    Timer {
        name: Ident,
        ty: TypeExpr,
        span: Span,
    },
    /// `ignore Msg, Other`
    Ignore {
        messages: Vec<Expr>,
        span: Span,
    },
    /// `defer Msg, Other`
    Defer {
        messages: Vec<Expr>,
        span: Span,
    },
}

/// `on Pattern from channel: body` in an actor, or `on Event: body` in a monitor.
#[derive(Clone, Debug, PartialEq)]
pub struct Handler {
    pub event: Expr,
    pub channel: Option<Expr>,
    pub body: Block,
    pub span: Span,
}

/// `channel net per Server: Msg max 3 (lossy, reorder)`
#[derive(Clone, Debug, PartialEq)]
pub struct ChannelDecl {
    pub name: Ident,
    pub per: Option<Ident>,
    pub message: TypeExpr,
    pub capacity: Expr,
    pub modifiers: Vec<Modifier>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MonitorDecl {
    pub name: StrLit,
    pub items: Vec<MonitorItem>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MonitorItem {
    Var(VarDecl),
    Handler(Handler),
    /// `pending when P`
    Pending(Expr),
    /// `assert P, "message"`
    Assert {
        cond: Expr,
        message: Option<StrLit>,
        span: Span,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum ViewItem {
    Group {
        name: Ident,
        levels: Vec<Expr>,
        /// The actor whose names the levels may use as its own steps do. The
        /// language has no word for it: a debugger asks for it.
        actor: Option<String>,
        span: Span,
    },
    StateColour {
        condition: Expr,
        colour: StrLit,
        span: Span,
    },
    /// `show total = alice + bob`
    Show {
        name: Ident,
        value: Expr,
        span: Span,
    },
    /// `holder as edges from key to value`, `light as chip colours {red: "#d33"}`
    Layout {
        targets: Vec<Expr>,
        widget: Vec<Ident>,
        options: Option<Expr>,
        span: Span,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum CheckItem {
    /// `N in 2..4`, `int in -8..8`
    Sweep {
        name: Ident,
        domain: Expr,
        span: Span,
    },
    /// `max depth 40`, `symmetry auto`, `explore only where P`, `seed 42`
    Setting {
        words: Vec<Ident>,
        value: Option<Expr>,
        span: Span,
    },
}

// ---------------------------------------------------------------------------
// Types

#[derive(Clone, Debug, PartialEq)]
pub enum TypeDef {
    /// `type T = <type expression>`
    Alias(TypeExpr),
    /// `type Msg = Data(n: 0..3) | Ack(n: 0..3) | Ping`; an enum is a union
    /// whose variants have no fields.
    Union(Vec<Variant>),
    /// `type Account = { owner: Name, money: 0..100 }`
    Record(Vec<Field>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Variant {
    pub name: Ident,
    pub fields: Vec<Field>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub name: Ident,
    pub ty: TypeExpr,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TypeExpr {
    pub kind: TypeKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TypeKind {
    /// `bool`, `int`, `Colour`, an actor name.
    Named(Ident),
    /// `0..10`, `-5..5`, `0..N`
    Range { lo: Box<Expr>, hi: Box<Expr> },
    /// `(T, U)`
    Tuple(Vec<TypeExpr>),
    /// `set of T`
    Set(Box<TypeExpr>),
    /// `list of T max N`
    List { elem: Box<TypeExpr>, max: Box<Expr> },
    /// `map K to V`
    Map {
        key: Box<TypeExpr>,
        value: Box<TypeExpr>,
    },
    /// `T or none`
    Optional(Box<TypeExpr>),
}

// ---------------------------------------------------------------------------
// Statements

pub type Block = Vec<Stmt>;

#[derive(Clone, Debug, PartialEq)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssignOp {
    Set,
    Add,
    Sub,
}

#[derive(Clone, Debug, PartialEq)]
pub enum StmtKind {
    /// `x = e`, `x += e`, `m[k] = e`, `r.f -= e`
    Assign {
        target: Expr,
        op: AssignOp,
        value: Expr,
    },
    /// `let x = e`, `let (a, b) = t`
    Let { names: Vec<Ident>, value: Expr },
    /// `when c`
    When(Expr),
    /// `pick v from S weighted {a: 9, b: 1}`
    Pick {
        name: Ident,
        domain: Expr,
        weights: Option<Expr>,
    },
    /// `if c: … elif c: … else: …`
    If {
        branches: Vec<(Expr, Block)>,
        otherwise: Option<Block>,
    },
    /// `match e: case P: …`
    Match { scrutinee: Expr, cases: Vec<Case> },
    /// `for x in S: …`
    For {
        names: Vec<Ident>,
        domain: Expr,
        body: Block,
    },
    /// `loop: …`
    Loop(Block),
    /// `then` / `then label` / `then label (progress)`: ends an atomic step in
    /// a process; the modifiers apply to the step that follows.
    Then {
        label: Option<Ident>,
        modifiers: Vec<Modifier>,
    },
    /// `stop`
    Stop,
    /// `fail "message"`
    Fail(StrLit),
    /// `assert P, "message"`
    Assert { cond: Expr, message: Option<StrLit> },
    /// `send m on c`
    Send { message: Expr, channel: Expr },
    /// `broadcast m on c`
    Broadcast { message: Expr, channel: Expr },
    /// `receive Pattern from c`
    Receive { pattern: Expr, channel: Expr },
    /// `spawn Worker(job: j)`
    Spawn(Expr),
    /// `start t for k`
    StartTimer { timer: Expr, duration: Expr },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Case {
    pub pattern: Expr,
    pub body: Block,
    pub span: Span,
}

// ---------------------------------------------------------------------------
// Expressions

#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
    /// `was x`: the value before the most recent step.
    Was,
    /// `enabled A`
    Enabled,
    Always,
    Eventually,
    Never,
    Possible,
    Next,
    /// `conserved e`
    Conserved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    Mul,
    Div,
    Mod,
    /// `a & b` (set intersection)
    Intersect,
    Add,
    Sub,
    /// `a | b` (set union)
    Union,
    /// `a..b`
    Range,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    In,
    NotIn,
    /// `a subset of b`
    Subset,
    And,
    Or,
    Implies,
    Until,
    LeadsTo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuantKind {
    /// `all x in S: P`
    All,
    /// `some x in S: P`
    Some,
    /// `count x in S: P`
    Count,
    /// `sum x in S: e`
    Sum,
    /// `map k in K: e` (builds a map)
    Map,
    /// `for each x in S: F` (temporal; quantifies a whole formula)
    ForEach,
    /// `choose x in S: P` (the first that fits)
    Choose,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollectionKind {
    List,
    Set,
    Map,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Sends,
    Receives,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SeqKind {
    /// `A then B`: other events may happen in between.
    Then,
    /// `A then immediately B`
    Immediately,
    /// `A then, without E, B`
    Without(Box<Expr>),
}

/// A call argument, positional or named (`Data(n: 2)`).
#[derive(Clone, Debug, PartialEq)]
pub struct Arg {
    pub name: Option<Ident>,
    pub value: Expr,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExprKind {
    Int(i64),
    Bool(bool),
    None,
    Str(String),
    Name(Ident),
    /// `x.f`
    Field {
        base: Box<Expr>,
        field: Ident,
    },
    /// `x[i]`
    Index {
        base: Box<Expr>,
        index: Box<Expr>,
    },
    /// `f(a, b)`, `Data(n: 2)`, `Worker(job: j)`
    Call {
        callee: Box<Expr>,
        args: Vec<Arg>,
    },
    /// `Account { owner: ana, money: 5 }`
    Record {
        name: Ident,
        fields: Vec<(Ident, Expr)>,
    },
    Unary {
        op: UnaryOp,
        operand: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    /// `a if c else b`
    Cond {
        then: Box<Expr>,
        cond: Box<Expr>,
        otherwise: Box<Expr>,
    },
    /// `(a, b)`
    Tuple(Vec<Expr>),
    /// `[a, b]`; a one-element list in an event pattern is a state condition.
    List(Vec<Expr>),
    /// `{a, b}`
    Set(Vec<Expr>),
    /// `{a: 0, b: 3}`
    MapLit(Vec<(Expr, Expr)>),
    /// `{}`: an empty set or map, decided by context.
    EmptyBraces,
    /// `[e for x in S if c]`, `{e for …}`, `{k: v for …}`
    Comprehension {
        kind: CollectionKind,
        element: Box<Expr>,
        /// The value expression of a map comprehension.
        value: Option<Box<Expr>>,
        names: Vec<Ident>,
        domain: Box<Expr>,
        filter: Option<Box<Expr>>,
    },
    /// `all x in S: P`, `for each p, q in Phil where p != q: F`, …
    Quantifier {
        kind: QuantKind,
        names: Vec<Ident>,
        domain: Box<Expr>,
        filter: Option<Box<Expr>>,
        body: Box<Expr>,
    },
    /// `fold t from 0 for x in S where P: t + x`
    Fold {
        /// The name of the result so far.
        result: Ident,
        first: Box<Expr>,
        names: Vec<Ident>,
        domain: Box<Expr>,
        filter: Option<Box<Expr>>,
        body: Box<Expr>,
    },
    /// `p is at eat`
    IsAt {
        subject: Box<Expr>,
        step: Ident,
    },
    /// `t is done`
    IsDone(Box<Expr>),
    /// `election expired`
    Expired(Box<Expr>),
    /// `Client[1] sends Request`, `Server receives Request(from: c)`
    Message {
        subject: Box<Expr>,
        direction: Direction,
        message: Box<Expr>,
    },
    /// `last step is E`
    LastStep(Box<Expr>),
    /// Event sequence: `A then B`, `A then immediately B`, `A then, without E, B`
    Seq {
        kind: SeqKind,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
}

impl Expr {
    pub fn new(kind: ExprKind, span: Span) -> Self {
        Expr { kind, span }
    }
}

/// Compact, span-free rendering of expressions as S-expressions, for tests and
/// debugging: `always (x >= 0)` becomes `(always (>= x 0))`.
pub fn sexpr(e: &Expr) -> String {
    fn names(ns: &[Ident]) -> String {
        ns.iter()
            .map(|n| n.name.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    }
    fn list(prefix: &str, es: &[Expr]) -> String {
        let mut s = format!("({prefix}");
        for e in es {
            s.push(' ');
            s.push_str(&sexpr(e));
        }
        s.push(')');
        s
    }
    match &e.kind {
        ExprKind::Int(n) => n.to_string(),
        ExprKind::Bool(b) => b.to_string(),
        ExprKind::None => "none".into(),
        ExprKind::Str(s) => format!("{s:?}"),
        ExprKind::Name(i) => i.name.clone(),
        ExprKind::Field { base, field } => format!("(. {} {})", sexpr(base), field.name),
        ExprKind::Index { base, index } => format!("([] {} {})", sexpr(base), sexpr(index)),
        ExprKind::Call { callee, args } => {
            let mut s = format!("(call {}", sexpr(callee));
            for a in args {
                s.push(' ');
                if let Some(n) = &a.name {
                    s.push_str(&n.name);
                    s.push_str(": ");
                }
                s.push_str(&sexpr(&a.value));
            }
            s.push(')');
            s
        }
        ExprKind::Record { name, fields } => {
            let mut s = format!("(record {}", name.name);
            for (f, v) in fields {
                s.push_str(&format!(" {}: {}", f.name, sexpr(v)));
            }
            s.push(')');
            s
        }
        ExprKind::Unary { op, operand } => {
            let o = match op {
                UnaryOp::Neg => "neg",
                UnaryOp::Not => "not",
                UnaryOp::Was => "was",
                UnaryOp::Enabled => "enabled",
                UnaryOp::Always => "always",
                UnaryOp::Eventually => "eventually",
                UnaryOp::Never => "never",
                UnaryOp::Possible => "possible",
                UnaryOp::Next => "next",
                UnaryOp::Conserved => "conserved",
            };
            format!("({o} {})", sexpr(operand))
        }
        ExprKind::Binary { op, lhs, rhs } => {
            let o = match op {
                BinaryOp::Mul => "*",
                BinaryOp::Div => "/",
                BinaryOp::Mod => "mod",
                BinaryOp::Intersect => "&",
                BinaryOp::Add => "+",
                BinaryOp::Sub => "-",
                BinaryOp::Union => "|",
                BinaryOp::Range => "..",
                BinaryOp::Eq => "==",
                BinaryOp::Ne => "!=",
                BinaryOp::Lt => "<",
                BinaryOp::Le => "<=",
                BinaryOp::Gt => ">",
                BinaryOp::Ge => ">=",
                BinaryOp::In => "in",
                BinaryOp::NotIn => "not-in",
                BinaryOp::Subset => "subset",
                BinaryOp::And => "and",
                BinaryOp::Or => "or",
                BinaryOp::Implies => "implies",
                BinaryOp::Until => "until",
                BinaryOp::LeadsTo => "leads-to",
            };
            format!("({o} {} {})", sexpr(lhs), sexpr(rhs))
        }
        ExprKind::Cond {
            then,
            cond,
            otherwise,
        } => format!("(if {} {} {})", sexpr(cond), sexpr(then), sexpr(otherwise)),
        ExprKind::Tuple(es) => list("tuple", es),
        ExprKind::List(es) => list("list", es),
        ExprKind::Set(es) => list("set", es),
        ExprKind::MapLit(kvs) => {
            let mut s = "(map".to_string();
            for (k, v) in kvs {
                s.push_str(&format!(" {}: {}", sexpr(k), sexpr(v)));
            }
            s.push(')');
            s
        }
        ExprKind::EmptyBraces => "{}".into(),
        ExprKind::Comprehension {
            kind,
            element,
            value,
            names: ns,
            domain,
            filter,
        } => {
            let k = match kind {
                CollectionKind::List => "list-for",
                CollectionKind::Set => "set-for",
                CollectionKind::Map => "map-for",
            };
            let mut s = format!("({k} {}", sexpr(element));
            if let Some(v) = value {
                s.push_str(&format!(": {}", sexpr(v)));
            }
            s.push_str(&format!(" [{} in {}]", names(ns), sexpr(domain)));
            if let Some(f) = filter {
                s.push_str(&format!(" if {}", sexpr(f)));
            }
            s.push(')');
            s
        }
        ExprKind::Quantifier {
            kind,
            names: ns,
            domain,
            filter,
            body,
        } => {
            let k = match kind {
                QuantKind::All => "all",
                QuantKind::Some => "some",
                QuantKind::Count => "count",
                QuantKind::Sum => "sum",
                QuantKind::Map => "map-of",
                QuantKind::ForEach => "for-each",
                QuantKind::Choose => "choose",
            };
            let mut s = format!("({k} [{} in {}]", names(ns), sexpr(domain));
            if let Some(f) = filter {
                s.push_str(&format!(" where {}", sexpr(f)));
            }
            s.push_str(&format!(" {})", sexpr(body)));
            s
        }
        ExprKind::Fold {
            result,
            first,
            names: ns,
            domain,
            filter,
            body,
        } => {
            let (first, domain) = (sexpr(first), sexpr(domain));
            let mut s = format!("(fold {} {first} [{} in {domain}]", result.name, names(ns));
            if let Some(f) = filter {
                s.push_str(&format!(" where {}", sexpr(f)));
            }
            s + &format!(" {})", sexpr(body))
        }
        ExprKind::IsAt { subject, step } => format!("(is-at {} {})", sexpr(subject), step.name),
        ExprKind::IsDone(s) => format!("(is-done {})", sexpr(s)),
        ExprKind::Expired(s) => format!("(expired {})", sexpr(s)),
        ExprKind::Message {
            subject,
            direction,
            message,
        } => {
            let d = match direction {
                Direction::Sends => "sends",
                Direction::Receives => "receives",
            };
            format!("({d} {} {})", sexpr(subject), sexpr(message))
        }
        ExprKind::LastStep(e) => format!("(last-step {})", sexpr(e)),
        ExprKind::Seq { kind, lhs, rhs } => match kind {
            SeqKind::Then => format!("(then {} {})", sexpr(lhs), sexpr(rhs)),
            SeqKind::Immediately => format!("(then-immediately {} {})", sexpr(lhs), sexpr(rhs)),
            SeqKind::Without(w) => {
                format!("(then-without {} {} {})", sexpr(w), sexpr(lhs), sexpr(rhs))
            }
        },
    }
}
