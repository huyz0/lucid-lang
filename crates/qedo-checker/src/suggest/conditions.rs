//! Short conditions on the states of a model, to build helper rules from.
//!
//! They are text of a model about a few names: two copies of each actor, and
//! one value of each type that a message, a set or the key of a map has. A
//! condition can be wrong for some states, such as one that uses a key which a
//! map does not have. Whoever uses them must leave those out.

use qedo_core::ast::{
    ActionDecl, ActorDecl, ActorItem, BinaryOp, Block, ChannelDecl, DefDecl, Expr, ExprKind as X,
    Field, Handler, ItemKind, Model, Multiplicity, QuantKind, Stmt, StmtKind, TypeDef, TypeExpr,
    TypeKind, UnaryOp, VarDecl,
};
use qedo_core::lexer::{lex, Token, TokenKind};
use qedo_core::modules::FUNCTIONS;
use qedo_core::Span;
use std::collections::{BTreeSet, HashMap};

/// The most conditions. A set of them is kept in one number.
pub const MOST: usize = 128;

/// The most ways to write a message of one kind.
const MOST_MESSAGES: usize = 16;

/// The most names of a type that are compared one by one.
const MOST_NAMES: usize = 8;

/// How many types inside of each other are looked at. A type that is a part of
/// itself has no end.
const DEEPEST: usize = 6;

/// A name that conditions are about.
#[derive(Clone, Debug, PartialEq)]
pub struct Name {
    pub name: String,
    /// The type or the set that its values come from.
    pub of: String,
    /// The first of two names for different copies of one actor.
    pub not: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Condition {
    pub text: String,
    /// The names in it, by their place.
    pub uses: BTreeSet<usize>,
    /// It says how far a number is from the end of its values. With small limits
    /// such conditions are part of many rules that are only true by chance.
    pub limit: bool,
    /// The name of a value that a number is compared with here, and whether that
    /// is by order. A rule that only says of a value that it is larger, smaller
    /// or another one says that there is such a value, so it is about a limit.
    pub compares: Option<(usize, bool)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Conditions {
    pub names: Vec<Name>,
    pub all: Vec<Condition>,
}

/// What values without parts can be compared with.
#[derive(Clone, Debug, PartialEq)]
enum Kind {
    Bool,
    /// The names of a type.
    Names(Vec<String>),
    /// The copies of an actor.
    Copy(String),
    /// Numbers up to this one.
    Number(String),
    /// The members of a constant.
    Member(String),
}

#[derive(Clone, Debug)]
enum Shape {
    /// With its type or set in the words of the model.
    One(Kind, String),
    Optional(Box<Shape>),
    Set(Box<Shape>),
    /// The key like [`Shape::One`], and the value.
    Map(Kind, String, Box<Shape>),
    Record(Vec<(String, Shape)>),
    /// One of several, each with fields.
    Variants(Vec<(String, Vec<(String, Shape)>)>),
    Other,
}

/// A value in a state.
#[derive(Clone, Debug)]
struct Term {
    text: String,
    kind: Kind,
    /// It can be `none`.
    optional: bool,
    uses: BTreeSet<usize>,
    /// It is one of the names or the number of a copy, not a part of the state.
    fixed: bool,
}

struct Conditioner<'a> {
    src: &'a str,
    m: &'a Model,
    types: HashMap<&'a str, &'a TypeDef>,
    constants: HashMap<&'a str, &'a Expr>,
    actors: HashMap<&'a str, &'a ActorDecl>,
    /// The names that mean the same everywhere in the model.
    globals: BTreeSet<&'a str>,
    /// The names that a new one must not have. The members of a constant are
    /// among them.
    taken: BTreeSet<String>,
    names: Vec<Name>,
    /// The names for the copies of an actor.
    copies: HashMap<&'a str, Vec<usize>>,
    /// The name for a value of these.
    values: Vec<(Kind, usize)>,
    terms: Vec<Term>,
    all: Vec<Condition>,
    /// A map, a key that the model reads it at, and the names in the key.
    keys: Vec<(String, String, BTreeSet<usize>)>,
}

/// The conditions for a model. The parts of its own rules and guards come first.
pub fn conditions(src: &str, m: &Model) -> Conditions {
    let mut c = Conditioner::new(src, m);
    c.name_copies();
    c.read();
    c.state();
    c.compare();
    Conditions {
        names: c.names,
        all: c.all,
    }
}

fn join(a: &BTreeSet<usize>, b: &BTreeSet<usize>) -> BTreeSet<usize> {
    a.union(b).copied().collect()
}

impl<'a> Conditioner<'a> {
    fn new(src: &'a str, m: &'a Model) -> Self {
        let mut c = Conditioner {
            src,
            m,
            types: HashMap::new(),
            constants: HashMap::new(),
            actors: HashMap::new(),
            globals: BTreeSet::new(),
            taken: BTreeSet::new(),
            names: vec![],
            copies: HashMap::new(),
            values: vec![],
            terms: vec![],
            all: vec![],
            keys: vec![],
        };
        let mut labels = vec![];
        for item in &m.items {
            let name = match &item.kind {
                ItemKind::Type { name, .. } | ItemKind::Const { name, .. } => name,
                ItemKind::Var(VarDecl { name, .. }) | ItemKind::Def(DefDecl { name, .. }) => name,
                ItemKind::Actor(ActorDecl { name, .. }) => name,
                ItemKind::Channel(ChannelDecl { name, .. }) => name,
                _ => continue,
            };
            c.globals.insert(&name.name);
            match &item.kind {
                ItemKind::Type { name, def } => {
                    if let TypeDef::Union(all) = def {
                        c.globals.extend(all.iter().map(|v| v.name.name.as_str()));
                    }
                    c.types.insert(&name.name, def);
                }
                ItemKind::Const { name, value } => {
                    c.constants.insert(&name.name, value);
                    // The members of a set of names.
                    c.globals
                        .extend(src.get(value.span.range()).into_iter().flat_map(words));
                }
                ItemKind::Actor(actor) => {
                    c.actors.insert(&actor.name.name, actor);
                    for item in &actor.items {
                        if let ActorItem::Process { body, .. } = item {
                            steps(body, &mut labels);
                        }
                    }
                }
                _ => {}
            }
        }
        let taken = c.globals.iter().chain(&FUNCTIONS).chain(&labels);
        c.taken = taken.map(|name| (*name).to_owned()).collect();
        c
    }

    /// The text of the model there. What comes from another file has none.
    fn text(&self, span: Span) -> Option<String> {
        write(self.src.get(span.range())?, |_, _, word| {
            Some(word.to_owned())
        })
    }

    /// A new name, one of the letters if possible.
    fn name(&mut self, letters: &str, of: String, not: Option<usize>) -> usize {
        let short = letters.chars().map(String::from);
        let more = (1..).map(|n| format!("{}{n}", &letters[..1]));
        let mut free = short.chain(more).filter(|name| !self.taken.contains(name));
        let name = free.next().expect("there is no last number");
        self.taken.insert(name.clone());
        self.names.push(Name { name, of, not });
        self.names.len() - 1
    }

    fn name_copies(&mut self) {
        for item in &self.m.items {
            let ItemKind::Actor(actor) = &item.kind else {
                continue;
            };
            if actor.multiplicity == Multiplicity::Single {
                continue;
            }
            let of = &actor.name.name;
            let a = self.name("abcdefgh", of.clone(), None);
            let b = self.name("abcdefgh", of.clone(), Some(a));
            self.copies.insert(of, vec![a, b]);
        }
    }

    fn add(&mut self, text: String, uses: BTreeSet<usize>) {
        if self.all.len() == MOST {
            return;
        }
        if self.all.iter().all(|other| other.text != text) {
            self.all.push(Condition {
                text,
                uses,
                limit: false,
                compares: None,
            });
        }
    }

    // --- Types -------------------------------------------------------------

    fn shape(&self, ty: &TypeExpr, depth: usize) -> Shape {
        let shape = |ty: &TypeExpr| self.shape(ty, depth);
        match &ty.kind {
            TypeKind::Named(name) => self.named(&name.name, depth),
            TypeKind::Range { hi, .. } => match self.text(hi.span) {
                Some(hi) => {
                    let of = self.text(ty.span).unwrap_or_default();
                    Shape::One(Kind::Number(hi), of)
                }
                None => Shape::Other,
            },
            TypeKind::Optional(of) => Shape::Optional(Box::new(shape(of))),
            TypeKind::Set(of) => Shape::Set(Box::new(shape(of))),
            TypeKind::Map { key, value } => match shape(key) {
                Shape::One(key, of) => Shape::Map(key, of, Box::new(shape(value))),
                _ => Shape::Other,
            },
            TypeKind::List { .. } | TypeKind::Tuple(_) => Shape::Other,
        }
    }

    fn named(&self, name: &str, depth: usize) -> Shape {
        let Some(depth) = depth.checked_sub(1) else {
            return Shape::Other;
        };
        let one = |kind| Shape::One(kind, name.to_owned());
        if name == "bool" {
            return one(Kind::Bool);
        }
        if let Some(def) = self.types.get(name) {
            let fields = |fields: &[Field]| {
                let shape = |f: &Field| (f.name.name.clone(), self.shape(&f.ty, depth));
                fields.iter().map(shape).collect::<Vec<_>>()
            };
            return match def {
                TypeDef::Alias(ty) => self.shape(ty, depth),
                TypeDef::Record(of) => Shape::Record(fields(of)),
                TypeDef::Union(all) if all.iter().all(|v| v.fields.is_empty()) => one(Kind::Names(
                    all.iter().map(|v| v.name.name.clone()).collect(),
                )),
                TypeDef::Union(all) => {
                    let variant =
                        |v: &qedo_core::ast::Variant| (v.name.name.clone(), fields(&v.fields));
                    Shape::Variants(all.iter().map(variant).collect())
                }
            };
        }
        if self.actors.contains_key(name) {
            return one(Kind::Copy(name.to_owned()));
        }
        match self.constants.get(name).map(|value| &value.kind) {
            Some(X::Binary {
                op: BinaryOp::Range,
                ..
            }) => one(Kind::Number(name.to_owned())),
            Some(_) => one(Kind::Member(name.to_owned())),
            None => Shape::Other,
        }
    }

    /// The names for values of this kind, the copies of an actor for example.
    /// `of` is where they come from, in the words of the model.
    fn values(&mut self, kind: &Kind, of: &str) -> Vec<Term> {
        let place = |uses: usize, text: String| Term {
            text,
            kind: kind.clone(),
            optional: false,
            uses: BTreeSet::from([uses]),
            fixed: true,
        };
        let mut found = vec![];
        for (actor, copies) in &self.copies {
            let numbered = match &self.actors[actor].multiplicity {
                Multiplicity::Count(n) => self.text(n.span),
                _ => None,
            };
            for &a in copies {
                let name = &self.names[a].name;
                match kind {
                    Kind::Copy(of) if of == actor => found.push(place(a, name.clone())),
                    Kind::Number(hi) if Some(hi) == numbered.as_ref() => {
                        found.push(place(a, format!("{name}.id")))
                    }
                    _ => {}
                }
            }
        }
        found.sort_by(|a, b| a.uses.cmp(&b.uses));
        if matches!(kind, Kind::Copy(_)) {
            return found;
        }
        if matches!(kind, Kind::Number(_) | Kind::Member(_)) {
            let known = self
                .values
                .iter()
                .find(|(k, _)| k == kind)
                .map(|(_, at)| *at);
            let at = known.unwrap_or_else(|| {
                let at = self.name("vwxyzuts", of.to_owned(), None);
                self.values.push((kind.clone(), at));
                at
            });
            found.push(place(at, self.names[at].name.clone()));
        }
        let constants = match kind {
            Kind::Bool => vec!["true".to_owned(), "false".to_owned()],
            Kind::Names(names) if names.len() <= MOST_NAMES => names.clone(),
            _ => vec![],
        };
        found.extend(constants.into_iter().map(|text| Term {
            text,
            kind: kind.clone(),
            optional: false,
            uses: BTreeSet::new(),
            fixed: true,
        }));
        found
    }

    // --- What the model says itself ----------------------------------------

    /// The part of the model there, said about these names instead of its own.
    /// Nothing if it has other names of its own.
    fn said(&self, span: Span, about: &Scope) -> Option<(String, BTreeSet<usize>)> {
        let mut uses = BTreeSet::new();
        let text = write(self.src.get(span.range())?, |tokens, i, word| {
            let kind = &tokens[i].kind;
            if matches!(kind, TokenKind::Was | TokenKind::Enabled) {
                return None;
            }
            let after = |kind| i.checked_sub(1).is_some_and(|j| tokens[j].kind == kind);
            let before = |kind| tokens.get(i + 1).is_some_and(|t| t.kind == kind);
            // A field, the name of an argument, or a step as in `a is at eat`.
            let step = tokens[i.saturating_sub(2)..i]
                .iter()
                .any(|token| token.kind == TokenKind::Is);
            let other = after(TokenKind::Dot) || before(TokenKind::Colon) || step;
            if *kind != TokenKind::Ident || other {
                return Some(word.to_owned());
            }
            match about.names.get(word) {
                Some(new) => {
                    uses.extend(new.1);
                    Some(new.0.clone())
                }
                None => self.global(word).then(|| word.to_owned()),
            }
        })?;
        Some((bare(&text).to_owned(), uses))
    }

    /// The same as one side of `==`.
    fn side(&self, e: &Expr, about: &Scope) -> Option<(String, BTreeSet<usize>)> {
        let (text, uses) = self.said(e.span, about)?;
        let open = match &e.kind {
            X::Unary { .. } | X::Cond { .. } | X::Quantifier { .. } | X::Fold { .. } => true,
            X::Binary { op, .. } => !matches!(
                op,
                BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Mod
            ),
            _ => false,
        };
        let text = if open { format!("({text})") } else { text };
        Some((text, uses))
    }

    /// Whether a name means the same everywhere in the model.
    fn global(&self, word: &str) -> bool {
        self.globals.contains(word) || FUNCTIONS.contains(&word)
    }

    /// The names inside of an actor, once for each name of a copy.
    fn inside(&self, actor: &'a ActorDecl) -> Vec<Scope> {
        let name = &actor.name.name;
        let copies = match self.copies.get(name.as_str()) {
            Some(copies) => copies
                .iter()
                .map(|&at| (self.names[at].name.clone(), Some(at)))
                .collect(),
            None => vec![(name.clone(), None)],
        };
        let scope = |(copy, at): (String, Option<usize>)| {
            let own = actor.items.iter().filter_map(|item| match item {
                ActorItem::Var(var) => Some(&var.name.name),
                _ => None,
            });
            let own = own.map(|own| (own.clone(), (format!("{copy}.{own}"), at)));
            let me = ("me".to_owned(), (copy.clone(), at));
            Scope {
                names: own.chain([me]).collect(),
            }
        };
        copies.into_iter().map(scope).collect()
    }

    /// The parts of the rules and the guards, and the keys of maps.
    fn read(&mut self) {
        for item in &self.m.items {
            match &item.kind {
                ItemKind::Expect { formula, .. } => self.rule(formula, &Scope::default()),
                ItemKind::Action(action) => self.block(&action.body, &[Scope::default()]),
                ItemKind::Actor(actor) => {
                    let scopes = self.inside(actor);
                    for scope in &scopes {
                        self.indexes(item.span, scope);
                    }
                    for item in &actor.items {
                        match item {
                            ActorItem::Action(ActionDecl { body, .. })
                            | ActorItem::Process { body, .. }
                            | ActorItem::Handler(Handler { body, .. }) => self.block(body, &scopes),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// The keys that the model uses for its maps in this part.
    fn indexes(&mut self, span: Span, about: &Scope) {
        let Some(src) = self.src.get(span.range()) else {
            return;
        };
        let (tokens, _) = lex(src);
        let at = |at: usize| span.range().start + at;
        for (i, pair) in tokens.windows(2).enumerate() {
            if pair[1].kind != TokenKind::LBracket {
                continue;
            }
            let map = pair[0].span.range();
            let Some((map, _)) = self.said(Span::new(at(map.start), at(map.end)), about) else {
                continue;
            };
            let mut depth = 0;
            let end = tokens[i + 1..].iter().find(|token| {
                match token.kind {
                    TokenKind::LBracket => depth += 1,
                    TokenKind::RBracket => depth -= 1,
                    _ => {}
                }
                depth == 0
            });
            let Some(end) = end else {
                continue;
            };
            let key = Span::new(at(pair[1].span.range().end), at(end.span.range().start));
            if let Some((key, uses)) = self.said(key, about) {
                let key = (map.clone(), key, uses);
                if !key.2.is_empty() && !self.keys.contains(&key) {
                    self.keys.push(key);
                }
            }
        }
    }

    fn block(&mut self, block: &Block, scopes: &[Scope]) {
        for stmt in block {
            match &stmt.kind {
                StmtKind::When(cond) | StmtKind::Assert { cond, .. } => self.parts(cond, scopes),
                StmtKind::If {
                    branches,
                    otherwise,
                } => {
                    for (cond, body) in branches {
                        self.parts(cond, scopes);
                        self.block(body, scopes);
                    }
                    if let Some(body) = otherwise {
                        self.block(body, scopes);
                    }
                }
                StmtKind::Match { cases, .. } => {
                    for case in cases {
                        self.block(&case.body, scopes);
                    }
                }
                StmtKind::For { body, .. } | StmtKind::Loop(body) => self.block(body, scopes),
                _ => {}
            }
        }
    }

    fn parts(&mut self, cond: &Expr, scopes: &[Scope]) {
        for scope in scopes {
            self.rule(cond, scope);
        }
    }

    /// The parts of a condition that are true or false by themselves.
    fn rule(&mut self, e: &Expr, about: &Scope) {
        match &e.kind {
            X::Unary {
                op: UnaryOp::Always | UnaryOp::Never | UnaryOp::Not,
                operand,
            } => self.rule(operand, about),
            X::Binary {
                op: BinaryOp::And | BinaryOp::Or | BinaryOp::Implies,
                lhs,
                rhs,
            } => {
                self.rule(lhs, about);
                self.rule(rhs, about);
            }
            X::Quantifier {
                kind: QuantKind::All | QuantKind::Some | QuantKind::ForEach,
                names,
                domain,
                body,
                ..
            } => {
                let mut about = about.clone();
                let X::Name(actor) = &domain.kind else {
                    return;
                };
                let copies = self.copies.get(actor.name.as_str());
                let copies = copies.into_iter().flatten();
                for (name, &at) in names.iter().zip(copies) {
                    let new = (self.names[at].name.clone(), Some(at));
                    about.names.insert(name.name.clone(), new);
                }
                self.rule(body, &about);
            }
            // A rule can say of each condition that it is false, so only one of
            // `==` and `!=` is needed.
            X::Binary {
                op: BinaryOp::Ne,
                lhs,
                rhs,
            } => {
                let sides = (self.side(lhs, about), self.side(rhs, about));
                if let (Some((lhs, one)), Some((rhs, other))) = sides {
                    self.add(format!("{lhs} == {rhs}"), join(&one, &other));
                }
            }
            _ if plain(e) => {
                if let Some((text, uses)) = self.said(e.span, about) {
                    self.add(text.clone(), uses);
                    let limit = self.limit(e);
                    let mut all = self.all.iter_mut();
                    if let Some(one) = all.find(|one| one.text == text) {
                        one.limit |= limit;
                    }
                }
            }
            _ => {}
        }
    }

    /// Whether this compares a part of the state with a constant other than 0.
    fn limit(&self, e: &Expr) -> bool {
        let X::Binary { op, lhs, rhs } = &e.kind else {
            return false;
        };
        let constant = |e: &Expr| match &e.kind {
            X::Int(n) => *n != 0,
            X::Name(name) => self.constants.contains_key(name.name.as_str()),
            _ => false,
        };
        let part = |e: &Expr| match &e.kind {
            X::Name(name) => !self.constants.contains_key(name.name.as_str()),
            X::Field { .. } | X::Index { .. } => true,
            _ => false,
        };
        let order = matches!(
            op,
            BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
        );
        order && (constant(lhs) && part(rhs) || part(lhs) && constant(rhs))
    }

    // --- The state ---------------------------------------------------------

    fn state(&mut self) {
        for item in &self.m.items {
            match &item.kind {
                ItemKind::Var(var) => self.var(var, String::new(), None),
                ItemKind::Actor(actor) => {
                    let of = |scope: &Scope| scope.names["me"].clone();
                    let copies: Vec<_> = self.inside(actor).iter().map(of).collect();
                    for (copy, at) in &copies {
                        for item in &actor.items {
                            match item {
                                ActorItem::Var(var) => self.var(var, format!("{copy}."), *at),
                                ActorItem::Process { body, .. } => {
                                    let mut labels = vec![];
                                    steps(body, &mut labels);
                                    for label in labels {
                                        let text = format!("{copy} is at {label}");
                                        self.add(text, at.iter().copied().collect());
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                ItemKind::Channel(channel) => {
                    let name = &channel.name.name;
                    let copies = channel
                        .per
                        .as_ref()
                        .map(|per| self.copies.get(per.name.as_str()));
                    let shape = self.shape(&channel.message, DEEPEST);
                    match copies {
                        Some(None) => {
                            let per = &channel.per.as_ref().expect("it is there").name;
                            self.messages(&format!("{name}[{per}]"), &shape, &BTreeSet::new());
                        }
                        Some(Some(copies)) => {
                            for at in copies.clone() {
                                let queue = format!("{name}[{}]", self.names[at].name);
                                self.messages(&queue, &shape, &BTreeSet::from([at]));
                            }
                        }
                        None => self.messages(name, &shape, &BTreeSet::new()),
                    }
                }
                _ => {}
            }
        }
    }

    fn var(&mut self, var: &VarDecl, before: String, at: Option<usize>) {
        let shape = self.shape(&var.ty, DEEPEST);
        let text = format!("{before}{}", var.name.name);
        self.part(text, &shape, &at.into_iter().collect());
    }

    fn part(&mut self, text: String, shape: &Shape, uses: &BTreeSet<usize>) {
        let term = |text: String, kind: &Kind, optional| Term {
            text,
            kind: kind.clone(),
            optional,
            uses: uses.clone(),
            fixed: false,
        };
        match shape {
            Shape::One(kind, _) => self.terms.push(term(text, kind, false)),
            Shape::Optional(of) => match &**of {
                Shape::One(kind, _) => self.terms.push(term(text, kind, true)),
                _ => self.add(format!("{text} == none"), uses.clone()),
            },
            Shape::Set(of) => {
                if let Shape::One(kind, of) = &**of {
                    for member in self.values(kind, of) {
                        let uses = join(uses, &member.uses);
                        self.add(format!("{} in {text}", member.text), uses);
                    }
                }
            }
            Shape::Map(kind, of, value) => {
                let known = self
                    .values(kind, of)
                    .into_iter()
                    .map(|key| (key.text, key.uses));
                let read = self.keys.iter().filter(|(map, ..)| *map == text);
                let read = read.map(|(_, key, uses)| (key.clone(), uses.clone()));
                let mut keys: Vec<_> = known.collect();
                keys.extend(read);
                keys.sort_by(|a, b| a.0.cmp(&b.0));
                keys.dedup();
                for (key, more) in keys {
                    self.part(format!("{text}[{key}]"), value, &join(uses, &more));
                }
            }
            Shape::Record(fields) => {
                for (name, field) in fields {
                    self.part(format!("{text}.{name}"), field, uses);
                }
            }
            Shape::Variants(_) | Shape::Other => {}
        }
    }

    /// Which messages wait in a channel.
    fn messages(&mut self, queue: &str, shape: &Shape, uses: &BTreeSet<usize>) {
        let all = match shape {
            Shape::Variants(all) => all,
            Shape::One(kind, of) => {
                for value in self.values(kind, of) {
                    let uses = join(uses, &value.uses);
                    self.add(format!("{} in {queue}", value.text), uses);
                }
                return;
            }
            _ => return,
        };
        for (name, fields) in all {
            let mut texts = vec![(String::new(), uses.clone())];
            for (field, shape) in fields {
                let mut values = match shape {
                    Shape::One(kind, of) => self.values(kind, of),
                    Shape::Optional(shape) => match &**shape {
                        Shape::One(kind, of) => self.values(kind, of),
                        _ => vec![],
                    },
                    _ => vec![],
                };
                values.retain(|value| value.fixed);
                let mut longer = vec![];
                for (text, uses) in &texts {
                    let comma = if text.is_empty() { "" } else { ", " };
                    for value in &values {
                        let text = format!("{text}{comma}{field}: {}", value.text);
                        longer.push((text, join(uses, &value.uses)));
                    }
                    if matches!(shape, Shape::Optional(_)) {
                        longer.push((format!("{text}{comma}{field}: none"), uses.clone()));
                    }
                }
                // The first ones only come from the first ones before.
                longer.truncate(MOST_MESSAGES);
                texts = longer;
            }
            for (fields, uses) in texts {
                let fields = match fields.as_str() {
                    "" => fields,
                    _ => format!("({fields})"),
                };
                self.add(format!("{name}{fields} in {queue}"), uses);
            }
        }
    }

    /// Compares the values in the state with names, constants and each other.
    fn compare(&mut self) {
        let terms = std::mem::take(&mut self.terms);
        let copies = |kind: &Kind| {
            let of = self.actors.values().map(|actor| &actor.multiplicity);
            let mut counts = of.filter_map(|of| match of {
                Multiplicity::Count(n) => self.text(n.span),
                _ => None,
            });
            matches!(kind, Kind::Number(hi) if counts.any(|n| n == *hi))
        };
        let ordered: Vec<_> = terms
            .iter()
            .map(|t| !t.optional && !copies(&t.kind))
            .collect();
        let mut pairs = vec![];
        for (i, a) in terms.iter().enumerate() {
            if a.optional {
                self.add(format!("{} == none", a.text), a.uses.clone());
            }
            if a.kind == Kind::Bool && !a.optional {
                self.add(a.text.clone(), a.uses.clone());
                continue;
            }
            for value in self.known(&a.kind) {
                pairs.push((a.clone(), value, ordered[i]));
            }
        }
        // The same part of two copies, or two parts of the same kind.
        for (i, a) in terms.iter().enumerate() {
            for (j, b) in terms.iter().enumerate().skip(i + 1) {
                let same = a.kind == b.kind && a.kind != Kind::Bool;
                // The places of a map are many, and `v` stands for all.
                let places = a.text.contains('[') || b.text.contains('[');
                if same && !places {
                    pairs.push((a.clone(), b.clone(), ordered[i] && ordered[j]));
                }
            }
        }
        for (at, kind) in self.values.clone().into_iter().map(|(kind, at)| (at, kind)) {
            for value in self.known(&kind) {
                if value.uses != BTreeSet::from([at]) {
                    let name = Term {
                        text: self.names[at].name.clone(),
                        kind: kind.clone(),
                        optional: false,
                        uses: BTreeSet::from([at]),
                        fixed: true,
                    };
                    pairs.push((name, value, false));
                }
            }
        }
        for (a, b, ordered) in pairs {
            let uses = join(&a.uses, &b.uses);
            let number = ordered && matches!(a.kind, Kind::Number(_));
            let value = [&a, &b].into_iter().find(|term| number && term.fixed);
            let value = value.and_then(|value| value.uses.first().copied());
            let mut add = |text: String, order| {
                self.add(text.clone(), uses.clone());
                let mut all = self.all.iter_mut();
                if let Some(one) = all.find(|one| one.text == text) {
                    one.compares = value.map(|value| (value, order));
                }
            };
            add(format!("{} == {}", a.text, b.text), false);
            if number {
                add(format!("{} < {}", a.text, b.text), true);
                add(format!("{} < {}", b.text, a.text), true);
            }
        }
    }

    /// The values of this kind that conditions have names for already.
    fn known(&mut self, kind: &Kind) -> Vec<Term> {
        let before = self.names.len();
        let mut values = self.values(kind, "");
        // No name only for a number that is not a key or a part of anything.
        if let Some(new) = self.names.drain(before..).next() {
            self.taken.remove(&new.name);
            self.values.pop();
            values.retain(|value| value.uses.iter().all(|&at| at < before));
        }
        values
    }
}

/// What the names of a part of the model stand for, with the name of a copy that
/// is in it.
#[derive(Clone, Default)]
struct Scope {
    names: HashMap<String, (String, Option<usize>)>,
}

/// Every word of this text.
fn words(src: &str) -> impl Iterator<Item = &str> {
    let (tokens, _) = lex(src);
    tokens.into_iter().map(|token| &src[token.span.range()])
}

/// The text in one line and without comments, with another word for some of its
/// tokens. Nothing if one of them has no word.
fn write(
    src: &str,
    mut word: impl FnMut(&[Token], usize, &str) -> Option<String>,
) -> Option<String> {
    let (tokens, _) = lex(src);
    let (mut text, mut end) = (String::new(), 0);
    for (i, token) in tokens.iter().enumerate() {
        let range = token.span.range();
        let old = &src[range.clone()];
        // The end of a line is a token too.
        if old.trim().is_empty() {
            continue;
        }
        if range.start > end && !text.is_empty() {
            text.push(' ');
        }
        text.push_str(&word(&tokens, i, old)?);
        end = range.end;
    }
    Some(text)
}

/// The text without brackets around all of it.
fn bare(text: &str) -> &str {
    let inside = text
        .strip_prefix('(')
        .and_then(|text| text.strip_suffix(')'));
    let mut depth = 0;
    let whole = |c| {
        depth += match c {
            '(' => 1,
            ')' => -1,
            _ => 0,
        };
        depth >= 0
    };
    match inside {
        // A comma can be that of a tuple.
        Some(inside) if !inside.contains(',') && inside.chars().all(whole) => bare(inside.trim()),
        _ => text,
    }
}

/// Whether a part of a rule is about one state and has no names of its own.
fn plain(e: &Expr) -> bool {
    match &e.kind {
        X::Name(_) | X::Field { .. } | X::Index { .. } | X::Call { .. } => true,
        X::IsAt { .. } | X::IsDone(_) => true,
        X::Binary { op, .. } => !matches!(op, BinaryOp::Until | BinaryOp::LeadsTo),
        _ => false,
    }
}

/// The labels of the steps in a process.
fn steps<'b>(block: &'b [Stmt], found: &mut Vec<&'b str>) {
    for stmt in block {
        match &stmt.kind {
            StmtKind::Then {
                label: Some(label), ..
            } => {
                if !found.contains(&label.name.as_str()) {
                    found.push(&label.name);
                }
            }
            StmtKind::If {
                branches,
                otherwise,
            } => {
                for (_, body) in branches {
                    steps(body, found);
                }
                if let Some(body) = otherwise {
                    steps(body, found);
                }
            }
            StmtKind::Match { cases, .. } => {
                for case in cases {
                    steps(&case.body, found);
                }
            }
            StmtKind::For { body, .. } | StmtKind::Loop(body) => steps(body, found),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names, and each condition in a line of its own.
    fn found(src: &str) -> (String, String) {
        let parsed = qedo_core::parse(src);
        assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
        let found = conditions(src, &parsed.model);
        let name = |name: &Name| match name.not {
            Some(other) => format!("{} in {} not {other}", name.name, name.of),
            None => format!("{} in {}", name.name, name.of),
        };
        let names: Vec<_> = found.names.iter().map(name).collect();
        let line = |c: &Condition| {
            let limit = if c.limit { " (limit)" } else { "" };
            let compares = match c.compares {
                Some((name, true)) => format!(" (order of {name})"),
                Some((name, false)) => format!(" (is {name})"),
                None => String::new(),
            };
            format!("{:?} {}{limit}{compares}\n", c.uses, c.text)
        };
        (names.join(", "), found.all.iter().map(line).collect())
    }

    /// Every kind of value, channel and guard, and names that are taken. With
    /// `UPDATE_GOLDEN=1` this writes the expected conditions.
    #[test]
    fn conditions_of_the_models() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/suggest/models");
        for name in ["values", "names", "keys"] {
            let read = |end| std::fs::read_to_string(format!("{dir}/{name}.{end}")).unwrap();
            let (names, all) = found(&read("qed"));
            let got = format!("{names}\n{all}");
            if std::env::var_os("UPDATE_GOLDEN").is_some() {
                std::fs::write(format!("{dir}/{name}.txt"), &got).unwrap();
            }
            assert_eq!(got, read("txt"));
        }
    }
}
