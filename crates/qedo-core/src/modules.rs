//! Modules: `use "lock.qed" as Lock with N = 4`.
//!
//! [`expand`] puts the declarations of the named file into the model, with
//! `Lock.` before each name, so that every engine sees an ordinary model:
//!
//! ```text
//! use "lock.qed" as Lock            const Lock.N = 4
//!     with N = 4                    var Lock.held: 0..Lock.N = 0
//! expect "free": possible           expect "free": possible
//!     Lock.held == 0                    Lock.held == 0
//! ```
//!
//! A name with a dot cannot be written as one name in a source, so it never
//! hides or is hidden by a local name.

use crate::ast::*;
use crate::refine::Load;
use crate::{Diagnostic, LineIndex, Span};
use std::collections::{BTreeMap, BTreeSet};

/// A file whose declarations are part of a model. Their spans count from
/// `base`, after the end of every file before it.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub path: String,
    base: u32,
    text: String,
    /// Where the model names it.
    at: Span,
}

impl Model {
    /// Where in the model's own file `span` belongs. For a declaration from a
    /// module that is where the module is named, with the module's file and
    /// the line in it.
    pub fn locate(&self, span: Span) -> (Span, Option<(&str, usize)>) {
        let file = |span: Span| self.files.iter().rev().find(|f| f.base <= span.start);
        let Some(first) = file(span) else {
            return (span, None);
        };
        let lines = LineIndex::new(&first.text);
        let (line, _) = lines.line_col(&first.text, span.start - first.base);
        let mut at = first.at;
        while let Some(outer) = file(at) {
            at = outer.at;
        }
        (at, Some((&first.path, line)))
    }

    /// Moves a problem in a module to where the model names the module.
    pub fn place(&self, mut problem: Diagnostic) -> Diagnostic {
        let (span, place) = self.locate(problem.span);
        problem.span = span;
        if let Some((path, line)) = place {
            problem.message = format!("{path}, line {line}: {}", problem.message);
        }
        problem
    }
}

/// `path` as a model at `from` names it, seen from where `from` is seen.
fn join(from: &str, path: &str) -> String {
    if path.starts_with('/') || built_in(path).is_some() {
        return path.into();
    }
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in path.split('/') {
        match (part, parts.last()) {
            (".", _) => {}
            ("..", Some(last)) if !matches!(*last, ".." | "") => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    parts.join("/")
}

/// The source of a file that comes with Qedo.
fn built_in(path: &str) -> Option<Result<String, String>> {
    let name = path.strip_prefix("patterns/")?;
    let known = crate::patterns::ALL.map(|(n, _)| n).join(", ");
    let missing = format!("there is no pattern `{name}`; the patterns are {known}");
    Some(crate::patterns::source(name).map_or(Err(missing), |s| Ok(s.into())))
}

/// Replaces each `use` by the declarations of the file, whose spans start
/// after `end`. Without `load`, those that are not built in stay.
pub fn expand(model: &mut Model, end: usize, load: Option<Load>) -> Vec<Diagnostic> {
    let mut linker = Linker {
        load,
        files: vec![],
        end: end as u32 + 1,
        open: vec![],
        unread: false,
        errors: vec![],
    };
    linker.link(model, "");
    model.files = linker.files;
    linker.errors
}

/// What a name of a file declares.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Const,
    /// A value of an enum or union, which patterns can match.
    Value,
    Type,
    Var,
    Def,
    Action,
    Actor,
    Channel,
}

impl Kind {
    fn text(self) -> &'static str {
        match self {
            Kind::Const => "a constant",
            Kind::Value => "a value",
            Kind::Type => "a type",
            Kind::Var => "a variable",
            Kind::Def => "a definition",
            Kind::Action => "an action",
            Kind::Actor => "an actor",
            Kind::Channel => "a channel",
        }
    }
}

type Kinds = BTreeMap<String, Kind>;

/// The name that an item declares, if it can be used elsewhere.
fn declares(item: &mut ItemKind) -> Option<(&mut Ident, Kind)> {
    Some(match item {
        ItemKind::Const { name, .. } => (name, Kind::Const),
        ItemKind::Type { name, .. } => (name, Kind::Type),
        ItemKind::Var(v) => (&mut v.name, Kind::Var),
        ItemKind::Def(d) => (&mut d.name, Kind::Def),
        ItemKind::Action(a) => (&mut a.name, Kind::Action),
        ItemKind::Actor(a) => (&mut a.name, Kind::Actor),
        ItemKind::Channel(c) => (&mut c.name, Kind::Channel),
        _ => return None,
    })
}

/// Every name that a file declares.
fn kinds(items: &mut [Item]) -> Kinds {
    let mut all = Kinds::new();
    let mut listed = vec![];
    for item in items {
        match &item.kind {
            ItemKind::Type {
                def: TypeDef::Union(variants),
                ..
            } => all.extend(variants.iter().map(|v| (v.name.name.clone(), Kind::Value))),
            // `const Names = {ana, ben}` declares the names it lists.
            ItemKind::Const { value, .. } => {
                if let ExprKind::Set(es) = &value.kind {
                    listed.extend(es.iter().filter_map(|e| match &e.kind {
                        ExprKind::Name(n) => Some(n.name.clone()),
                        _ => None,
                    }));
                }
            }
            _ => {}
        }
        if let Some((name, kind)) = declares(&mut item.kind) {
            all.insert(name.name.clone(), kind);
        }
    }
    for name in listed {
        all.entry(name).or_insert(Kind::Value);
    }
    all
}

struct Linker<'l> {
    load: Option<Load<'l>>,
    files: Vec<Source>,
    /// Where the spans of the next file start.
    end: u32,
    /// The files being read, from the outermost.
    open: Vec<String>,
    /// Some file could not be read, so a missing name may be in it.
    unread: bool,
    errors: Vec<Diagnostic>,
}

/// A `use` whose file has been read.
struct Module {
    path: StrLit,
    alias: Ident,
    with: Vec<(Ident, Expr)>,
    items: Vec<Item>,
}

impl Linker<'_> {
    fn error(&mut self, span: Span, message: impl Into<String>) {
        self.errors.push(Diagnostic::error(span, message));
    }

    /// Replaces each `use` of the file at `from`. Gives the names of its
    /// modules, and of the modules in them.
    fn link(&mut self, model: &mut Model, from: &str) -> BTreeSet<String> {
        let mut aliases = BTreeSet::new();
        let mut modules = vec![];
        let mut rest = vec![];
        for item in std::mem::take(&mut model.items) {
            let ItemKind::Use { path, alias, with } = &item.kind else {
                rest.push(item);
                continue;
            };
            let at = join(from, &path.value);
            let source = match (built_in(&at), self.load) {
                (Some(source), _) => source,
                (None, Some(load)) => {
                    load(&at).map_err(|why| format!("cannot read this file: {why}"))
                }
                (None, None) => {
                    rest.push(item);
                    continue;
                }
            };
            let Some(alias) = alias else {
                let help = format!("write `use \"{}\" as` and a name", path.value);
                let error = Diagnostic::error(path.span, "this module needs a name");
                self.errors.push(error.with_help(help));
                continue;
            };
            if !aliases.insert(alias.name.clone()) {
                let message = format!("`{}` is declared more than once", alias.name);
                self.error(alias.span, message);
                continue;
            }
            if self.open.contains(&at) {
                self.error(path.span, "this module uses itself");
                continue;
            }
            match source {
                Err(why) => {
                    self.error(path.span, why);
                    self.unread = true;
                }
                Ok(source) => {
                    self.open.push(at.clone());
                    let read = self.read(at, source, path.span);
                    self.open.pop();
                    let Some((items, inner)) = read else {
                        self.unread = true;
                        continue;
                    };
                    let inside = inner.iter().map(|name| format!("{}.{name}", alias.name));
                    aliases.extend(inside);
                    modules.push(Module {
                        path: path.clone(),
                        alias: alias.clone(),
                        with: with.clone(),
                        items,
                    });
                }
            }
        }
        for item in &mut rest {
            if let Some((name, _)) = declares(&mut item.kind) {
                if aliases.contains(&name.name) {
                    let message = format!("`{}` is declared more than once", name.name);
                    self.errors.push(Diagnostic::error(name.span, message));
                }
            }
        }
        self.walk(&aliases, None, |names| names.items(&mut rest));
        for module in &mut modules {
            self.walk(&aliases, None, |names| {
                for (_, value) in &mut module.with {
                    names.expr(value);
                }
            });
        }
        let mut known = kinds(&mut rest);
        for module in &mut modules {
            let inside = kinds(&mut module.items).into_iter();
            known
                .extend(inside.map(|(name, kind)| (format!("{}.{name}", module.alias.name), kind)));
        }
        for module in modules {
            let items = self.embed(module, &known);
            rest.extend(items);
        }
        model.items = rest;
        self.roles(model);
        aliases
    }

    /// The declarations of a file, and the names of its modules, unless the
    /// file has a mistake.
    fn read(
        &mut self,
        path: String,
        text: String,
        at: Span,
    ) -> Option<(Vec<Item>, BTreeSet<String>)> {
        let base = self.end;
        // One more, so that the end of a file is not the start of the next.
        self.end = [base, text.len() as u32, 1].iter().sum();
        // Blank lines before the text move every span in it.
        let mut parsed = crate::parse(&("\n".repeat(base as usize) + &text));
        self.files.push(Source {
            path: path.clone(),
            base,
            text,
            at,
        });
        if parsed.has_errors() {
            self.errors.append(&mut parsed.diagnostics);
            return None;
        }
        let aliases = self.link(&mut parsed.model, &path);
        let load = self.load;
        let near = |other: &str| match load {
            Some(load) => load(&join(&path, other)),
            None => Err("only built-in models can be read here".into()),
        };
        self.errors
            .extend(crate::refine::expand(&mut parsed.model, Some(&near)));
        Some((parsed.model.items, aliases))
    }

    /// The items of a module under the names that they have outside of it.
    fn embed(&mut self, module: Module, known: &Kinds) -> Vec<Item> {
        let Module {
            path,
            alias,
            with,
            mut items,
        } = module;
        let inside = kinds(&mut items);
        let mut given = BTreeMap::new();
        let mut map = BTreeMap::new();
        for (name, value) in with {
            let kind = inside.get(&name.name).copied();
            match kind {
                Some(Kind::Const | Kind::Type) => {}
                Some(kind @ (Kind::Var | Kind::Actor | Kind::Channel)) => {
                    let other = match &value.kind {
                        ExprKind::Name(n) if known.get(&n.name) == Some(&kind) => n.name.clone(),
                        _ => {
                            let what = kind.text();
                            let message =
                                format!("`{}` is {what}, so this must be {what}", name.name);
                            self.error(value.span, message);
                            continue;
                        }
                    };
                    map.insert(name.name.clone(), other);
                }
                _ => {
                    let message = format!(
                        "{} has no constant, type, variable, actor or channel `{}`",
                        path.value, name.name
                    );
                    self.error(name.span, message);
                    continue;
                }
            }
            if given.insert(name.name.clone(), value).is_some() {
                self.error(name.span, format!("`{}` is given twice", name.name));
            }
        }
        let place = |name: &str| format!("{}.{name}", alias.name);
        // What `with` gives is not renamed, since it is written outside.
        let mut outside = vec![];
        items.retain_mut(|item| {
            let Some((name, _)) = declares(&mut item.kind) else {
                return belongs(&item.kind);
            };
            let Some(value) = given.get(&name.name) else {
                return true;
            };
            let name = Ident {
                name: place(&name.name),
                span: name.span,
            };
            let kind = match &item.kind {
                ItemKind::Const { .. } => ItemKind::Const {
                    name,
                    value: value.clone(),
                },
                ItemKind::Type { .. } => match alias_of(value) {
                    Some(ty) => ItemKind::Type {
                        name,
                        def: TypeDef::Alias(ty),
                    },
                    None => {
                        let message = "a type is given as the name of a type or a range";
                        self.errors.push(Diagnostic::error(value.span, message));
                        return false;
                    }
                },
                _ => return false,
            };
            outside.push(Item {
                kind,
                span: item.span,
            });
            false
        });
        let left = kinds(&mut items);
        for name in left.keys().chain(given.keys()) {
            map.entry(name.clone()).or_insert_with(|| place(name));
        }
        let rename = Rename {
            map: &map,
            inside: &inside,
            module: Some((&alias.name, known)),
        };
        self.walk(&BTreeSet::new(), Some(rename), |names| {
            names.items(&mut items)
        });
        for item in &mut items {
            let in_module = |name: &mut StrLit| name.value += &format!(" ({})", alias.name);
            match &mut item.kind {
                ItemKind::Expect { name, .. } => in_module(name),
                ItemKind::Monitor(m) => in_module(&mut m.name),
                ItemKind::Type {
                    def: TypeDef::Union(variants),
                    ..
                } => {
                    for v in variants {
                        v.name.name = place(&v.name.name);
                    }
                }
                _ => {}
            }
            if let Some((name, _)) = declares(&mut item.kind) {
                name.name = place(&name.name);
            }
        }
        items.extend(outside);
        items
    }

    /// `actor Client is Lock.User`: the actor of the model takes the place of
    /// the one in the module, with everything that it has.
    fn roles(&mut self, model: &mut Model) {
        let mut taken = BTreeMap::new();
        let around = kinds(&mut model.items);
        for i in 0..model.items.len() {
            let ItemKind::Actor(actor) = &mut model.items[i].kind else {
                continue;
            };
            let Some(is) = actor.is.take() else {
                continue;
            };
            let name = actor.name.name.clone();
            let role = match &is.kind {
                ExprKind::Name(n) if n.name.contains('.') => n.name.clone(),
                // The module could not be read, or is not read here.
                ExprKind::Field { .. } if self.load.is_none() => {
                    actor.is = Some(is);
                    continue;
                }
                _ => {
                    self.error(
                        is.span,
                        "an actor can only be an actor of a module, like `Lock.User`",
                    );
                    continue;
                }
            };
            if let Some(other) = taken.get(&role) {
                self.error(is.span, format!("`{other}` already is `{role}`"));
                continue;
            }
            let found = model
                .items
                .iter()
                .position(|item| matches!(&item.kind, ItemKind::Actor(a) if a.name.name == role));
            let Some(found) = found else {
                if !self.unread {
                    self.error(is.span, format!("there is no actor `{role}`"));
                }
                continue;
            };
            let place = model.items[found].span;
            let hole = ItemKind::Check(vec![]);
            let hole = std::mem::replace(&mut model.items[found].kind, hole);
            let (ItemKind::Actor(role_of), ItemKind::Actor(actor)) =
                (hole, &mut model.items[i].kind)
            else {
                unreachable!("both are actors")
            };
            self.take(actor, role_of, place, &around);
            taken.insert(role, name);
        }
        model
            .items
            .retain(|item| !matches!(&item.kind, ItemKind::Check(c) if c.is_empty()));
        if !taken.is_empty() {
            let rename = Rename {
                map: &taken,
                inside: &Kinds::new(),
                module: None,
            };
            let items = &mut model.items;
            self.walk(&BTreeSet::new(), Some(rename), |names| names.items(items));
        }
    }

    fn take(&mut self, actor: &mut ActorDecl, mut role: ActorDecl, at: Span, around: &Kinds) {
        if actor.multiplicity == Multiplicity::Single {
            actor.multiplicity = role.multiplicity.clone();
        }
        actor.modifiers.append(&mut role.modifiers);
        // No name may mean something else once the declarations are together.
        let mine = names_in(&actor.items);
        let uses = free_names(&mut role.items);
        let steps: Vec<_> = action_names(&actor.items).cloned().collect();
        let theirs = names_in(&role.items);
        let (actor_name, role_name) = (&actor.name.name, &role.name.name);
        for name in &mine {
            let why = if theirs.contains(name) {
                "also declares"
            } else if uses.contains(name) && !steps.contains(name) {
                "uses for something else"
            } else {
                continue;
            };
            let message = format!("`{actor_name}` declares `{name}`, which `{role_name}` {why}");
            self.error(at, message);
        }
        let free = free_names(&mut actor.items);
        for name in theirs.iter().filter(|name| free.contains(*name)) {
            if around.contains_key(name) {
                let message = format!(
                    "`{actor_name}` uses `{name}` of this model, but `{role_name}` declares one \
                     as well"
                );
                self.error(actor.name.span, message);
            }
        }
        actor.items.append(&mut role.items);
    }

    fn walk(
        &mut self,
        aliases: &BTreeSet<String>,
        rename: Option<Rename>,
        visit: impl FnOnce(&mut Names),
    ) {
        let mut names = Names {
            aliases,
            rename,
            scope: vec![],
            free: None,
            errors: vec![],
        };
        visit(&mut names);
        self.errors.append(&mut names.errors);
    }
}

/// Whether a part of a module that declares no name becomes part of the
/// model. What can happen, how it ends and how it is checked and drawn is
/// about the module alone.
fn belongs(item: &ItemKind) -> bool {
    match item {
        ItemKind::Expect { formula, .. } => !asks_possible(formula),
        ItemKind::Monitor(_) | ItemKind::Assume(_) => true,
        _ => false,
    }
}

/// `possible e`, also for each of several values.
fn asks_possible(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Unary { op, .. } => *op == UnaryOp::Possible,
        ExprKind::Quantifier { body, .. } => asks_possible(body),
        _ => false,
    }
}

/// The type that an expression stands for: a name or a range.
fn alias_of(e: &Expr) -> Option<TypeExpr> {
    let kind = match &e.kind {
        ExprKind::Name(n) => TypeKind::Named(n.clone()),
        ExprKind::Binary {
            op: BinaryOp::Range,
            lhs,
            rhs,
        } => TypeKind::Range {
            lo: lhs.clone(),
            hi: rhs.clone(),
        },
        _ => return None,
    };
    Some(TypeExpr { kind, span: e.span })
}

/// The name that a part of an actor declares.
fn own_name(item: &ActorItem) -> Option<(&Ident, Kind)> {
    Some(match item {
        ActorItem::Var(v) => (&v.name, Kind::Var),
        ActorItem::Timer { name, .. } => (name, Kind::Var),
        ActorItem::Def(d) => (&d.name, Kind::Def),
        _ => return None,
    })
}

fn action_names(items: &[ActorItem]) -> impl Iterator<Item = &String> {
    items.iter().filter_map(|item| match item {
        ActorItem::Action(a) => Some(&a.name.name),
        _ => None,
    })
}

/// Every variable, timer, definition and action of an actor.
fn names_in(items: &[ActorItem]) -> BTreeSet<String> {
    let own = items.iter().filter_map(own_name);
    let own = own.map(|(name, _)| &name.name);
    own.chain(action_names(items)).cloned().collect()
}

/// The names in the declarations of an actor that mean something outside it.
fn free_names(items: &mut [ActorItem]) -> BTreeSet<String> {
    let mut free = BTreeSet::new();
    let mut names = Names {
        aliases: &BTreeSet::new(),
        rename: None,
        scope: vec![],
        free: Some(&mut free),
        errors: vec![],
    };
    names.actor_items(items);
    free
}

struct Rename<'n> {
    map: &'n BTreeMap<String, String>,
    /// What the file declares, also what `with` replaces.
    inside: &'n Kinds,
    /// The module that the names are in, and what the model around it
    /// declares.
    module: Option<(&'n str, &'n Kinds)>,
}

/// A local name.
struct Local {
    name: String,
    /// What it is called in the model.
    new: String,
    /// A variable of an actor or monitor, which cannot hide what is called.
    var: bool,
}

impl Local {
    fn new(name: &str) -> Local {
        Local {
            name: name.into(),
            new: name.into(),
            var: false,
        }
    }
}

/// Visits every name that is not local where it is used, with the scopes of
/// the checker. It joins `Lock.held` into one name for each module `Lock`,
/// and renames.
struct Names<'n> {
    aliases: &'n BTreeSet<String>,
    rename: Option<Rename<'n>>,
    /// Local names, innermost last.
    scope: Vec<Local>,
    /// Collects the names.
    free: Option<&'n mut BTreeSet<String>>,
    errors: Vec<Diagnostic>,
}

impl Names<'_> {
    fn local(&self, name: &str) -> Option<&Local> {
        self.scope.iter().rev().find(|n| n.name == name)
    }

    fn bind(&mut self, names: &[Ident]) {
        self.scope.extend(names.iter().map(|n| Local::new(&n.name)));
    }

    /// Binds a name that would mean something else if the model around the
    /// module declared it, so the module's name goes before it as well.
    fn bind_apart(&mut self, n: &mut Ident) {
        if n.name == "_" {
            return;
        }
        let mut local = Local::new(&n.name);
        if let Some(Rename {
            module: Some((module, _)),
            ..
        }) = &self.rename
        {
            local.new = format!("{module}.{}", n.name);
            n.name.clone_from(&local.new);
        }
        self.scope.push(local);
    }

    /// Runs `f` and forgets the names that it binds.
    fn within(&mut self, f: impl FnOnce(&mut Self)) {
        let outside = self.scope.len();
        f(self);
        self.scope.truncate(outside);
    }

    /// A name that is used. `known` says that it is fine if nothing declares it.
    fn name(&mut self, n: &mut Ident, known: bool) {
        if n.name == "me" {
            return;
        }
        if let Some(local) = self.local(&n.name) {
            n.name.clone_from(&local.new);
            return;
        }
        self.global(n, known);
        self.not_local(n);
    }

    fn not_local(&mut self, n: &Ident) {
        if self.scope.iter().any(|local| local.new == n.name) {
            let message = format!(
                "`{}` is also a local name here, so give one of them another name",
                n.name
            );
            self.errors.push(Diagnostic::error(n.span, message));
        }
    }

    /// [`Self::name`] where the checker does not look for local names.
    fn global(&mut self, n: &mut Ident, known: bool) {
        if let Some(free) = &mut self.free {
            free.insert(n.name.clone());
        }
        let Some(rename) = &self.rename else { return };
        if let Some(new) = rename.map.get(&n.name) {
            n.name.clone_from(new);
        } else if let Some((module, around)) = rename.module {
            if !known {
                n.name = format!("{module}.{}", n.name);
            } else if matches!(around.get(&n.name), Some(Kind::Def | Kind::Value)) {
                let message = format!(
                    "`{}` is not declared in this module, but the model that uses it declares \
                     one, so give that another name",
                    n.name
                );
                self.errors.push(Diagnostic::error(n.span, message));
            }
        }
    }

    /// Whether the checker reads a name in a pattern as a value.
    fn is_value(&self, name: &str) -> bool {
        let rename = self.rename.as_ref();
        let kind = rename.and_then(|r| r.inside.get(name));
        matches!(kind, Some(Kind::Const | Kind::Value))
    }

    /// A value in a pattern, which `with` can have taken away. The checker
    /// would then take it for a new local name.
    fn value(&mut self, n: &mut Ident) {
        if self
            .rename
            .as_ref()
            .is_some_and(|r| !r.map.contains_key(&n.name))
        {
            let message = format!(
                "`{}` belongs to what `with` replaces, so it is no longer defined",
                n.name
            );
            self.errors.push(Diagnostic::error(n.span, message));
        }
        self.not_local(n);
        self.global(n, false);
    }

    fn items(&mut self, items: &mut [Item]) {
        for item in items {
            self.within(|s| s.item(&mut item.kind));
        }
    }

    fn item(&mut self, item: &mut ItemKind) {
        match item {
            ItemKind::Const { value: e, .. }
            | ItemKind::Expect { formula: e, .. }
            | ItemKind::Scenario { pattern: e, .. }
            | ItemKind::DoneWhen(e)
            | ItemKind::Assume(e) => self.expr(e),
            ItemKind::Type { def, .. } => match def {
                TypeDef::Alias(t) => self.ty(t),
                TypeDef::Record(fields) => self.fields(fields),
                TypeDef::Union(variants) => {
                    for v in variants {
                        self.fields(&mut v.fields);
                    }
                }
            },
            ItemKind::Var(v) => self.var(v),
            ItemKind::Def(d) => self.def(d),
            ItemKind::Action(a) => self.action(a),
            ItemKind::Actor(a) => {
                if let Multiplicity::Count(e) | Multiplicity::In(e) | Multiplicity::Pool(e) =
                    &mut a.multiplicity
                {
                    self.expr(e);
                }
                if let Some(e) = &mut a.is {
                    self.expr(e);
                }
                self.actor_items(&mut a.items);
            }
            ItemKind::Channel(c) => {
                if let Some(per) = &mut c.per {
                    self.name(per, false);
                }
                self.ty(&mut c.message);
                self.expr(&mut c.capacity);
            }
            ItemKind::Monitor(m) => self.monitor(m),
            ItemKind::View(items) => {
                for item in items {
                    self.view(item);
                }
            }
            ItemKind::Check(items) => {
                for item in items {
                    if let CheckItem::Sweep { domain: e, .. }
                    | CheckItem::Setting { value: Some(e), .. } = item
                    {
                        self.expr(e);
                    }
                }
            }
            ItemKind::Use { with: values, .. } | ItemKind::Refines { means: values, .. } => {
                for (_, value) in values {
                    self.expr(value);
                }
            }
            ItemKind::Model(_) => {}
        }
    }

    fn view(&mut self, item: &mut ViewItem) {
        match item {
            ViewItem::Group { levels: es, .. } | ViewItem::Layout { targets: es, .. } => {
                self.exprs(es);
            }
            ViewItem::StateColour { condition: e, .. } | ViewItem::Show { value: e, .. } => {
                self.expr(e);
            }
        }
    }

    fn monitor(&mut self, m: &mut MonitorDecl) {
        for item in &m.items {
            if let MonitorItem::Var(v) = item {
                let var = true;
                self.scope.push(Local {
                    var,
                    ..Local::new(&v.name.name)
                });
            }
        }
        for item in &mut m.items {
            self.within(|s| match item {
                MonitorItem::Var(v) => s.var(v),
                MonitorItem::Handler(h) => {
                    s.event(&mut h.event);
                    s.block(&mut h.body);
                }
                MonitorItem::Pending(e) | MonitorItem::Assert { cond: e, .. } => s.expr(e),
            });
        }
    }

    fn actor_items(&mut self, items: &mut [ActorItem]) {
        self.scope
            .extend(items.iter().filter_map(own_name).map(|(n, kind)| Local {
                var: kind == Kind::Var,
                ..Local::new(&n.name)
            }));
        for item in items {
            self.within(|s| match item {
                ActorItem::Var(v) => s.var(v),
                ActorItem::Def(d) => s.def(d),
                ActorItem::Action(a) => s.action(a),
                ActorItem::Process { body, .. } => s.block(body),
                ActorItem::Handler(h) => {
                    if let Some(channel) = &mut h.channel {
                        s.channel(channel);
                    }
                    s.pattern(&mut h.event);
                    s.block(&mut h.body);
                }
                ActorItem::Timer { ty, .. } => s.ty(ty),
                ActorItem::Ignore { messages, .. } | ActorItem::Defer { messages, .. } => {
                    for message in messages {
                        s.pattern(message);
                    }
                }
            });
        }
    }

    fn var(&mut self, v: &mut VarDecl) {
        self.ty(&mut v.ty);
        if let Some(Init::Value(e) | Init::AnyOf(e)) = &mut v.init {
            self.expr(e);
        }
    }

    fn params(&mut self, params: &mut [Param]) {
        for p in params {
            self.ty(&mut p.ty);
            self.scope.push(Local::new(&p.name.name));
        }
    }

    fn def(&mut self, d: &mut DefDecl) {
        self.params(&mut d.params);
        self.expr(&mut d.body);
    }

    fn action(&mut self, a: &mut ActionDecl) {
        self.params(&mut a.params);
        self.block(&mut a.body);
    }

    fn fields(&mut self, fields: &mut [Field]) {
        for f in fields {
            self.ty(&mut f.ty);
        }
    }

    fn ty(&mut self, t: &mut TypeExpr) {
        match &mut t.kind {
            // A type is never a local name.
            TypeKind::Named(n) => {
                let known = matches!(n.name.as_str(), "bool" | "int");
                self.global(n, known);
            }
            TypeKind::Range { lo, hi } => {
                self.expr(lo);
                self.expr(hi);
            }
            TypeKind::Tuple(ts) => {
                for t in ts {
                    self.ty(t);
                }
            }
            TypeKind::Set(t) | TypeKind::Optional(t) => self.ty(t),
            TypeKind::List { elem, max } => {
                self.ty(elem);
                self.expr(max);
            }
            TypeKind::Map { key, value } => {
                self.ty(key);
                self.ty(value);
            }
        }
    }

    fn block(&mut self, body: &mut [Stmt]) {
        self.within(|s| {
            for stmt in body {
                s.stmt(&mut stmt.kind);
            }
        });
    }

    fn stmt(&mut self, stmt: &mut StmtKind) {
        match stmt {
            StmtKind::Assign { target, value, .. } => {
                self.expr(value);
                self.expr(target);
            }
            StmtKind::Let { names, value } => {
                self.expr(value);
                self.bind(names);
            }
            StmtKind::When(e) | StmtKind::Assert { cond: e, .. } | StmtKind::Spawn(e) => {
                self.expr(e);
            }
            StmtKind::Pick {
                name,
                domain,
                weights,
            } => {
                self.expr(domain);
                if let Some(e) = weights {
                    self.expr(e);
                }
                self.scope.push(Local::new(&name.name));
            }
            StmtKind::If {
                branches,
                otherwise,
            } => {
                for (cond, body) in branches {
                    self.expr(cond);
                    self.block(body);
                }
                if let Some(body) = otherwise {
                    self.block(body);
                }
            }
            StmtKind::Match { scrutinee, cases } => {
                self.expr(scrutinee);
                for case in cases {
                    self.within(|s| {
                        s.pattern(&mut case.pattern);
                        s.block(&mut case.body);
                    });
                }
            }
            StmtKind::For {
                names,
                domain,
                body,
            } => {
                self.expr(domain);
                self.within(|s| {
                    s.bind(names);
                    s.block(body);
                });
            }
            StmtKind::Loop(body) => self.block(body),
            StmtKind::Send { message, channel } | StmtKind::Broadcast { message, channel } => {
                self.expr(message);
                self.channel(channel);
            }
            StmtKind::Receive { pattern, channel } => {
                self.channel(channel);
                self.pattern(pattern);
            }
            StmtKind::StartTimer { timer, duration } => {
                self.expr(timer);
                self.expr(duration);
            }
            StmtKind::Then { .. } | StmtKind::Stop | StmtKind::Fail(_) => {}
        }
    }

    /// A pattern binds every name in it that is not a value.
    fn pattern(&mut self, e: &mut Expr) {
        match &mut e.kind {
            ExprKind::Name(n) if self.is_value(&n.name) => self.value(n),
            ExprKind::Name(n) => self.bind_apart(n),
            ExprKind::Call { callee, args } => {
                self.expr(callee);
                for arg in args {
                    self.pattern(&mut arg.value);
                }
            }
            _ => self.expr(e),
        }
    }

    /// An event, which can bind a copy as in `on Client[c] sends Ask`.
    fn event(&mut self, e: &mut Expr) {
        match &mut e.kind {
            ExprKind::Message {
                subject, message, ..
            } => {
                self.who(subject);
                self.pattern(message);
            }
            ExprKind::Seq { kind, lhs, rhs } => {
                self.event(lhs);
                if let SeqKind::Without(other) = kind {
                    self.event(other);
                }
                self.event(rhs);
            }
            ExprKind::Field { base, .. } => {
                self.who(base);
                self.join(e);
            }
            _ => self.expr(e),
        }
    }

    fn who(&mut self, e: &mut Expr) {
        if let ExprKind::Index { base, index } = &mut e.kind {
            if let ExprKind::Name(i) = &mut index.kind {
                let declared = |r: &Rename| r.inside.contains_key(&i.name);
                let free = self.local(&i.name).is_none();
                if free && !self.rename.as_ref().is_some_and(declared) {
                    self.expr(base);
                    self.bind_apart(i);
                    return;
                }
            }
        }
        self.expr(e);
    }

    /// A channel, or the queue of one copy. The checker does not look for
    /// local names here.
    fn channel(&mut self, e: &mut Expr) {
        match &mut e.kind {
            ExprKind::Name(n) => self.global(n, false),
            ExprKind::Index { base, index } => {
                self.channel(base);
                self.expr(index);
            }
            _ => self.expr(e),
        }
    }

    fn exprs(&mut self, es: &mut [Expr]) {
        for e in es {
            self.expr(e);
        }
    }

    /// Makes one name of `Lock.held`.
    fn join(&mut self, e: &mut Expr) {
        let ExprKind::Field { base, field } = &e.kind else {
            return;
        };
        let ExprKind::Name(module) = &base.kind else {
            return;
        };
        if self.aliases.contains(&module.name) && self.local(&module.name).is_none() {
            let name = format!("{}.{}", module.name, field.name);
            e.kind = ExprKind::Name(Ident { name, span: e.span });
        }
    }

    fn expr(&mut self, e: &mut Expr) {
        match &mut e.kind {
            ExprKind::Name(n) => self.name(n, false),
            ExprKind::Field { base, .. } => {
                self.expr(base);
                self.join(e);
            }
            ExprKind::Index { base: a, index: b } | ExprKind::Binary { lhs: a, rhs: b, .. } => {
                self.expr(a);
                self.expr(b);
            }
            ExprKind::Call { callee, args } => {
                match &mut callee.kind {
                    // It can be built in.
                    ExprKind::Name(n) if self.local(&n.name).is_some_and(|l| l.var) => {
                        self.global(n, true);
                    }
                    ExprKind::Name(n) => self.name(n, true),
                    _ => self.expr(callee),
                }
                for arg in args {
                    self.expr(&mut arg.value);
                }
            }
            ExprKind::Record { name, fields } => {
                self.global(name, false);
                for (_, value) in fields {
                    self.expr(value);
                }
            }
            ExprKind::Unary { operand: e, .. }
            | ExprKind::IsAt { subject: e, .. }
            | ExprKind::IsDone(e)
            | ExprKind::Expired(e) => self.expr(e),
            ExprKind::Cond {
                then,
                cond,
                otherwise,
            } => {
                self.expr(cond);
                self.expr(then);
                self.expr(otherwise);
            }
            ExprKind::Tuple(es) | ExprKind::List(es) | ExprKind::Set(es) => self.exprs(es),
            ExprKind::MapLit(pairs) => {
                for (key, value) in pairs {
                    self.expr(key);
                    self.expr(value);
                }
            }
            ExprKind::Comprehension {
                element,
                value,
                names,
                domain,
                filter,
                ..
            } => {
                self.expr(domain);
                self.within(|s| {
                    s.bind(names);
                    if let Some(e) = filter {
                        s.expr(e);
                    }
                    s.expr(element);
                    if let Some(e) = value {
                        s.expr(e);
                    }
                });
            }
            ExprKind::Quantifier {
                names,
                domain,
                filter,
                body,
                ..
            } => {
                self.expr(domain);
                self.within(|s| {
                    s.bind(names);
                    if let Some(e) = filter {
                        s.expr(e);
                    }
                    s.expr(body);
                });
            }
            ExprKind::Message { .. } | ExprKind::Seq { .. } => self.within(|s| s.event(e)),
            ExprKind::LastStep(event) => self.within(|s| s.event(event)),
            ExprKind::Int(_)
            | ExprKind::Bool(_)
            | ExprKind::None
            | ExprKind::Str(_)
            | ExprKind::EmptyBraces => {}
        }
    }
}
