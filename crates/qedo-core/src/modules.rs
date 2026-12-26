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
//! Local names get the same prefix, so whatever the checker finds for a name in
//! the module alone, it finds for the name with the prefix. Only the variables
//! and definitions of an actor or monitor keep their names, which the model
//! uses as well: `Lock.User[1].turns`. A name with a dot cannot be written as
//! one name in a source, so it is never one of the model's own.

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

/// The text of a model and of its modules.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sources {
    own: String,
    files: Vec<Source>,
    /// Whether the text was put together from annotations in code, so that
    /// the lines of it are not those of any file.
    pub made: bool,
}

impl Sources {
    /// `src` is the source of `model`.
    pub fn new(src: &str, model: &Model) -> Sources {
        Sources {
            own: src.to_owned(),
            files: model.files.clone(),
            made: false,
        }
    }

    /// The text at `span`, unless the model does not write this, and its
    /// place, if it has one: `line 3`, or `lock.qed, line 3`.
    pub fn read(&self, span: Span) -> Option<(&str, Option<String>)> {
        let file = self.files.iter().rev().find(|f| f.base <= span.start);
        let (text, base) = file.map_or((&self.own, 0), |f| (&f.text, f.base));
        let start = span.start - base;
        let part = text.get(start as usize..span.end.checked_sub(base)? as usize)?;
        if part.trim().is_empty() {
            return None;
        }
        let (line, _) = LineIndex::new(text).line_col(text, start);
        let place = match file {
            Some(file) => Some(format!("{}, line {line}", file.path)),
            None if self.made => None,
            None => Some(format!("line {line}")),
        };
        Some((part, place))
    }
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
pub(crate) fn join(from: &str, path: &str) -> String {
    if path.starts_with('/') || built_in(path).is_some() {
        return path.into();
    }
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in path.split('/') {
        match (part, parts.last()) {
            (".", _) => {}
            ("..", Some(last)) if !matches!(*last, ".." | "." | "") => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    let path = parts.join("/");
    // A folder that has the name of the built-in one.
    match built_in(&path) {
        Some(_) => format!("./{path}"),
        None => path,
    }
}

/// The source of a file that comes with Qedo.
fn built_in(path: &str) -> Option<Result<String, String>> {
    use crate::{library, patterns};
    let (folder, name) = path.split_once('/')?;
    let all: &[(&str, &'static str)] = match folder {
        "patterns" => &patterns::ALL,
        // A folder of the model can have this name.
        "library" if !name.ends_with(".qed") => &library::ALL,
        _ => return None,
    };
    let known: Vec<_> = all.iter().map(|(n, _)| *n).collect();
    let known = known.join(", ");
    let missing = match folder {
        "patterns" => format!("there is no pattern `{name}`; the patterns are {known}"),
        _ => format!("there is no `{path}`; the library has {known}"),
    };
    Some(patterns::find(all, name).map_or(Err(missing), |s| Ok(s.into())))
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
    let mut names = vec![];
    for item in items {
        match &item.kind {
            ItemKind::Type {
                def: TypeDef::Union(variants),
                ..
            } => all.extend(variants.iter().map(|v| (v.name.name.clone(), Kind::Value))),
            // `const Names = {ana, ben}` declares the names it lists.
            ItemKind::Const { name, value } => {
                names.extend(listed(name, value).map(|n| n.name.clone()));
            }
            _ => {}
        }
        if let Some((name, kind)) = declares(&mut item.kind) {
            all.insert(name.name.clone(), kind);
        }
    }
    for name in names {
        all.entry(name).or_insert(Kind::Value);
    }
    all
}

/// The values that a file declares, with the name of the type or constant that
/// declares each. A constant declares only names that nothing else does.
fn value_sources(items: &mut [Item]) -> BTreeMap<String, String> {
    let mut all = BTreeMap::new();
    for item in items.iter_mut() {
        if let ItemKind::Type {
            name,
            def: TypeDef::Union(variants),
        } = &item.kind
        {
            all.extend(
                variants
                    .iter()
                    .map(|v| (v.name.name.clone(), name.name.clone())),
            );
        }
    }
    for item in items {
        if let ItemKind::Const { name, value } = &item.kind {
            for value in listed(name, value) {
                let source = || name.name.clone();
                all.entry(value.name.clone()).or_insert_with(source);
            }
        }
    }
    all
}

/// Whether `const Names = {ana, ben}`, called `constant`, can declare the
/// `value` that it lists. `Lock.ana` is a value of `Lock`, or one that `Lock`
/// gives to a module that it uses, such as `Lock.Queue`.
pub fn can_list(constant: &str, value: &str) -> bool {
    value.rsplit_once('.').is_none_or(|(module, _)| {
        let inside = constant.strip_prefix(module);
        inside.is_some_and(|name| name.starts_with('.'))
    })
}

/// The names that `const Names = {ana, ben}` can declare.
fn listed<'e>(name: &'e Ident, e: &'e Expr) -> impl Iterator<Item = &'e Ident> {
    let items = match &e.kind {
        ExprKind::Set(items) => items.as_slice(),
        _ => &[],
    };
    items.iter().filter_map(|e| match &e.kind {
        ExprKind::Name(n) if can_list(&name.name, &n.name) => Some(n),
        _ => None,
    })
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
        let dotted = self.walk(&aliases, None, |names| names.items(&mut rest));
        for module in &mut modules {
            self.walk(&aliases, None, |names| {
                for (_, value) in &mut module.with {
                    names.expr(value);
                }
            });
        }
        let mut known = kinds(&mut rest);
        // What a module gets from another one can be given to that one.
        let mut same = BTreeMap::new();
        for module in &mut modules {
            let place = |name: &str| format!("{}.{name}", module.alias.name);
            let inside = kinds(&mut module.items).into_iter();
            known.extend(inside.map(|(name, kind)| (place(&name), kind)));
            for (name, value) in &module.with {
                let kind = known.get(&place(&name.name));
                let passed = matches!(kind, Some(Kind::Var | Kind::Actor | Kind::Channel));
                if let (true, ExprKind::Name(n)) = (passed, &value.kind) {
                    same.insert(place(&name.name), n.name.clone());
                }
            }
        }
        for mut module in modules {
            for (_, value) in &mut module.with {
                if let ExprKind::Name(n) = &mut value.kind {
                    // At most once through each, if they go in a circle.
                    for _ in 0..same.len() {
                        if let Some(other) = same.get(&n.name) {
                            n.name.clone_from(other);
                        }
                    }
                    if same.contains_key(&n.name) {
                        let message = format!("`{}` is given to itself", n.name);
                        self.error(n.span, message);
                    }
                }
            }
            let items = self.embed(module, &known);
            rest.extend(items);
        }
        self.dotted(&dotted, &kinds(&mut rest));
        model.items = rest;
        self.roles(model);
        aliases
    }

    /// The checker takes an unknown name in a pattern for a new local name,
    /// and in a constant for a new value, which a name of a module never is.
    fn dotted(&mut self, names: &[(Ident, bool)], known: &Kinds) {
        for (n, matched) in names {
            let message = match known.get(&n.name) {
                Some(Kind::Const | Kind::Value) => continue,
                Some(_) if !matched => continue,
                Some(kind) => format!(
                    "`{}` is {}, and a pattern can only match a value or a constant",
                    n.name,
                    kind.text()
                ),
                None if self.unread => continue,
                None => format!("`{}` is not defined", n.name),
            };
            self.error(n.span, message);
        }
    }

    /// The declarations of a file, and the names of its modules, unless the
    /// file has a mistake.
    fn read(
        &mut self,
        path: String,
        text: String,
        at: Span,
    ) -> Option<(Vec<Item>, BTreeSet<String>)> {
        let errors = self.errors.len();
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
        place_refines(&mut parsed.model.items, &path);
        // The rules for a `refines` depend on what the names in it are, so they
        // are made once the module is part of a whole model. This reports
        // mistakes in the words of the module.
        if self.errors.len() == errors {
            let mut alone = parsed.model.clone();
            self.errors
                .extend(crate::refine::expand(&mut alone, self.load));
        }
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
                        // It may be in the file that could not be read.
                        _ if self.unread => continue,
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
        let replaced = |name: &str| given.contains_key(name);
        let gone: BTreeSet<String> = value_sources(&mut items)
            .into_iter()
            .filter(|(_, source)| replaced(source))
            .map(|(value, _)| value)
            .collect();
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
        let mut left = kinds(&mut items);
        // `const Bad = {busy}` does not declare what `with` took away.
        left.retain(|name, _| !gone.contains(name));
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
                ItemKind::Refines {
                    within: Some(within),
                    ..
                } => {
                    within.module = match within.module.as_str() {
                        "" => alias.name.clone(),
                        inner => place(inner),
                    };
                    for placed in &mut within.names {
                        placed.name = place(&placed.name);
                    }
                }
                _ => {}
            }
            declare_as(&mut item.kind, &place);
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
        let mine = Uses::of(&mut actor.items);
        let theirs = Uses::of(&mut role.items);
        let (actor_name, role_name) = (&actor.name.name, &role.name.name);
        let both = mine
            .own
            .keys()
            .filter(|name| theirs.own.contains_key(*name));
        for name in both.chain(mine.steps.intersection(&theirs.steps)) {
            let message = format!("`{actor_name}` declares `{name}`, and so does `{role_name}`");
            self.error(at, message);
        }
        for (name, kind) in &mine.own {
            if theirs.values.contains(name) || (*kind == Kind::Def && theirs.calls.contains(name)) {
                let message = format!(
                    "`{actor_name}` declares `{name}`, which `{role_name}` uses for something else"
                );
                self.error(at, message);
            }
        }
        for (name, kind) in &theirs.own {
            let around = around.get(name);
            let hidden = mine.values.contains(name) && around.is_some()
                || mine.matched.contains(name) && matches!(around, Some(Kind::Const | Kind::Value))
                || mine.calls.contains(name)
                    && *kind == Kind::Def
                    && (around.is_some() || FUNCTIONS.contains(&name.as_str()));
            if hidden {
                let message = format!(
                    "`{actor_name}` uses `{name}` for something else than what `{role_name}` \
                     declares"
                );
                self.error(actor.name.span, message);
            }
        }
        if mine.ignores && !theirs.queues.is_subset(&mine.queues)
            || theirs.ignores && !mine.queues.is_subset(&theirs.queues)
        {
            let message = format!(
                "`{actor_name}` and `{role_name}` receive from different channels, and an \
                 `ignore` would be about both"
            );
            self.error(at, message);
        }
        actor.items.append(&mut role.items);
    }

    /// Gives the names of modules in patterns, and whether each is matched.
    fn walk(
        &mut self,
        aliases: &BTreeSet<String>,
        rename: Option<Rename>,
        visit: impl FnOnce(&mut Names),
    ) -> Vec<(Ident, bool)> {
        let mut names = Names::new(aliases, rename);
        visit(&mut names);
        self.errors.append(&mut names.errors);
        names.dotted
    }
}

/// Notes for each `refines` in the file at `path` where it is, and what it can
/// say something about.
fn place_refines(items: &mut [Item], path: &str) {
    let names = kinds(items);
    for item in items {
        let span = item.span;
        if let ItemKind::Refines { within, .. } = &mut item.kind {
            let same = |(name, kind): (&String, &Kind)| Placed {
                name: name.clone(),
                is_actor: *kind == Kind::Actor,
                now: Ident {
                    name: name.clone(),
                    span,
                },
            };
            within.get_or_insert_with(|| Within {
                file: path.into(),
                module: String::new(),
                names: names.iter().map(same).collect(),
            });
        }
    }
}

/// Gives what `simple` declares the names that it would have in a `module` of
/// `model`, as the model that a `refines` in that module names.
pub(crate) fn rename_as_in(module: &str, simple: &mut Model, model: &Model) -> Vec<Diagnostic> {
    let around = kinds(&mut model.items.clone());
    let inside = kinds(&mut simple.items);
    let place = |name: &str| format!("{module}.{name}");
    let map = inside.keys().map(|name| (name.clone(), place(name)));
    let map = map.collect();
    let aliases = BTreeSet::new();
    let rename = Rename {
        map: &map,
        inside: &inside,
        module: Some((module, &around)),
    };
    let mut names = Names::new(&aliases, Some(rename));
    names.items(&mut simple.items);
    for item in &mut simple.items {
        declare_as(&mut item.kind, &place);
    }
    names.errors
}

/// Gives what an item declares the names that `place` gives them.
fn declare_as(item: &mut ItemKind, place: &dyn Fn(&str) -> String) {
    if let ItemKind::Type {
        def: TypeDef::Union(variants),
        ..
    } = item
    {
        for v in variants {
            v.name.name = place(&v.name.name);
        }
    }
    if let Some((name, _)) = declares(item) {
        name.name = place(&name.name);
    }
}

/// Whether a part of a module that declares no name becomes part of the
/// model. What can happen, how it ends and how it is checked and drawn is
/// about the module alone.
fn belongs(item: &ItemKind) -> bool {
    match item {
        ItemKind::Expect { formula, .. } => !asks_possible(formula),
        ItemKind::Monitor(_)
        | ItemKind::Assume(_)
        | ItemKind::Refines { .. }
        | ItemKind::Fair { .. } => true,
        _ => false,
    }
}

/// `possible e`, also for each of several values.
pub(crate) fn asks_possible(e: &Expr) -> bool {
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

/// The functions of the language, which nothing declares.
pub const FUNCTIONS: [&str; 16] = [
    "len",
    "min",
    "max",
    "abs",
    "first",
    "last",
    "rest",
    "append",
    "with",
    "without",
    "keys",
    "values",
    "range",
    "powerset",
    "closure",
    "reachable",
];

/// The variables, timers and definitions of an actor.
fn own_names(items: &[ActorItem]) -> Kinds {
    let names = items.iter().filter_map(|item| match item {
        ActorItem::Var(v) => Some((&v.name, Kind::Var)),
        ActorItem::Timer { name, .. } => Some((name, Kind::Var)),
        ActorItem::Def(d) => Some((&d.name, Kind::Def)),
        _ => None,
    });
    names.map(|(n, kind)| (n.name.clone(), kind)).collect()
}

/// The names that an actor declares, and those from outside of it.
#[derive(Default)]
struct Uses {
    own: Kinds,
    /// Its actions and the steps of its process.
    steps: BTreeSet<String>,
    values: BTreeSet<String>,
    calls: BTreeSet<String>,
    /// The names in its patterns.
    matched: BTreeSet<String>,
    /// The channels that it receives from.
    queues: BTreeSet<String>,
    ignores: bool,
}

impl Uses {
    fn of(items: &mut [ActorItem]) -> Uses {
        let mut uses = Uses {
            own: own_names(items),
            ..Uses::default()
        };
        let aliases = BTreeSet::new();
        let mut names = Names::new(&aliases, None);
        names.uses = Some(&mut uses);
        names.actor_items(items);
        uses
    }
}

#[derive(Clone, Copy)]
struct Rename<'n> {
    map: &'n BTreeMap<String, String>,
    /// What the file declares, also what `with` replaces.
    inside: &'n Kinds,
    /// The module that the names are in, and what the model around it
    /// declares.
    module: Option<(&'n str, &'n Kinds)>,
}

/// Visits every name, with the scopes of the checker. It joins `Lock.held`
/// into one name for each module `Lock`, and renames.
struct Names<'n> {
    aliases: &'n BTreeSet<String>,
    rename: Option<Rename<'n>>,
    /// Local names before and after, innermost last, and whether a message in
    /// an event is compared with their value (`for each v`, not `let v`).
    scope: Vec<(String, String, bool)>,
    /// What the actor or monitor around declares, which keeps its names.
    own: Kinds,
    /// In an event that can bind a copy, as in `on Client[c] sends Ask`.
    binds: bool,
    /// Inside `enabled`, where names in patterns are values.
    asks: bool,
    /// Inside the message of `A receives M` or `A sends M`.
    message: bool,
    /// The name `p` of the event around this message, `A[p] receives M`.
    copy: Option<String>,
    /// Collects what an actor uses.
    uses: Option<&'n mut Uses>,
    /// Names of modules in patterns, and whether they are matched.
    dotted: Vec<(Ident, bool)>,
    errors: Vec<Diagnostic>,
}

impl<'n> Names<'n> {
    fn new(aliases: &'n BTreeSet<String>, rename: Option<Rename<'n>>) -> Self {
        Names {
            aliases,
            rename,
            scope: vec![],
            own: Kinds::new(),
            binds: false,
            asks: false,
            message: false,
            copy: None,
            uses: None,
            dotted: vec![],
            errors: vec![],
        }
    }

    fn error(&mut self, n: &Ident, message: String) {
        self.errors.push(Diagnostic::error(n.span, message));
    }

    fn uses(&mut self, add: impl FnOnce(&mut Uses)) {
        if let Some(uses) = &mut self.uses {
            add(uses);
        }
    }

    fn local(&self, n: &Ident) -> bool {
        self.scope.iter().any(|(name, ..)| *name == n.name)
    }

    /// Whether `n` is what the actor or monitor around declares.
    fn owned(&self, n: &Ident) -> bool {
        self.own.contains_key(&n.name) && !self.local(n)
    }

    /// The kind of what the module declares as `n`.
    fn inside(&self, n: &Ident) -> Option<Kind> {
        self.rename?.inside.get(&n.name).copied()
    }

    /// The name in the model of what is not an actor's or monitor's own.
    fn outside(&self, n: &mut Ident) {
        let Some(rename) = self.rename else { return };
        if let Some(new) = rename.map.get(&n.name) {
            n.name.clone_from(new);
        } else if let Some((module, _)) = rename.module {
            n.name = format!("{module}.{}", n.name);
        }
    }

    fn bind(&mut self, n: &mut Ident) {
        self.bind_as(n, false);
    }

    fn bind_as(&mut self, n: &mut Ident, compared: bool) {
        if n.name == "_" {
            return;
        }
        let name = n.name.clone();
        self.outside(n);
        self.apart(&name, n);
        self.scope.push((name, n.name.clone(), compared));
    }

    fn bind_all(&mut self, names: &mut [Ident]) {
        for n in names {
            self.bind_as(n, true);
        }
    }

    /// Reports a name given by `with` or `is` that something near `n`, which
    /// was called `old`, has already.
    fn apart(&mut self, old: &str, n: &Ident) {
        let local = |(name, new, _): &(String, String, bool)| name != old && *new == n.name;
        let taken = self.scope.iter().any(local) || self.own.contains_key(&n.name);
        if old != n.name && taken {
            let message = format!(
                "`{}` is also another name here, so give one of them another name",
                n.name
            );
            self.error(n, message);
        }
    }

    /// Runs `f` and forgets the names that it binds.
    fn within(&mut self, f: impl FnOnce(&mut Self)) {
        let outside = self.scope.len();
        f(self);
        self.scope.truncate(outside);
    }

    /// Runs `f` where the checker looks only for what a file declares.
    fn at_top(&mut self, f: impl FnOnce(&mut Self)) {
        let scope = std::mem::take(&mut self.scope);
        let own = std::mem::take(&mut self.own);
        let uses = self.uses.take();
        f(self);
        (self.scope, self.own, self.uses) = (scope, own, uses);
    }

    /// The name of a value.
    fn name(&mut self, n: &mut Ident) {
        if n.name == "me" || self.owned(n) {
            return;
        }
        if !self.local(n) {
            self.uses(|uses| {
                uses.values.insert(n.name.clone());
            });
            if self.inside(n) == Some(Kind::Value) {
                self.value(n);
                return;
            }
        }
        let old = n.name.clone();
        self.outside(n);
        self.apart(&old, n);
    }

    /// The name of what is called.
    fn callee(&mut self, n: &mut Ident) {
        if self.own.get(&n.name) == Some(&Kind::Def) && !self.local(n) {
            return;
        }
        self.uses(|uses| {
            uses.calls.insert(n.name.clone());
        });
        if self.inside(n).is_some() || !FUNCTIONS.contains(&n.name.as_str()) {
            self.outside(n);
        } else if let Some(Rename {
            module: Some((_, around)),
            ..
        }) = self.rename
        {
            if matches!(around.get(&n.name), Some(Kind::Def | Kind::Value)) {
                let message = format!(
                    "`{}` is built in here, but the model that uses this module declares its \
                     own, so give that another name",
                    n.name
                );
                self.error(n, message);
            }
        }
    }

    /// A value that `with` can have taken away. The checker would then take
    /// its name in a pattern for a new local name, and in a constant for a
    /// new value.
    fn value(&mut self, n: &mut Ident) {
        if self.rename.is_some_and(|r| !r.map.contains_key(&n.name)) {
            let message = format!(
                "`{}` belongs to what `with` replaces, so it is no longer defined",
                n.name
            );
            self.error(n, message);
        }
        self.outside(n);
    }

    fn items(&mut self, items: &mut [Item]) {
        for item in items {
            self.within(|s| s.item(&mut item.kind));
            self.own.clear();
        }
    }

    fn item(&mut self, item: &mut ItemKind) {
        match item {
            ItemKind::Const { value: e, .. } => {
                if let ExprKind::Set(es) = &mut e.kind {
                    // A name of a module is not a new value either.
                    for e in es {
                        self.expect_dotted(e, false);
                    }
                }
                self.expr(e);
            }
            ItemKind::Expect { formula: e, .. }
            | ItemKind::Scenario { pattern: e, .. }
            | ItemKind::DoneWhen(e)
            | ItemKind::Assume(e) => self.expr(e),
            ItemKind::Fair { steps, .. } => self.promise(steps),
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
                    self.outside(per);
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
            ItemKind::Use { with: values, .. } => {
                for (_, value) in values {
                    self.expr(value);
                }
            }
            ItemKind::Refines { means, within, .. } => {
                for (_, value) in means {
                    self.expr(value);
                }
                for placed in within.iter_mut().flat_map(|w| &mut w.names) {
                    self.outside(&mut placed.now);
                }
            }
            ItemKind::Model(_) => {}
        }
    }

    fn view(&mut self, item: &mut ViewItem) {
        match item {
            ViewItem::Group { levels, .. } => self.exprs(levels),
            ViewItem::Layout {
                targets, options, ..
            } => {
                self.exprs(targets);
                if let Some(e) = options {
                    self.expr(e);
                }
            }
            ViewItem::StateColour { condition: e, .. } | ViewItem::Show { value: e, .. } => {
                self.expr(e);
            }
        }
    }

    fn monitor(&mut self, m: &mut MonitorDecl) {
        self.own = m
            .items
            .iter()
            .filter_map(|item| match item {
                MonitorItem::Var(v) => Some((v.name.name.clone(), Kind::Var)),
                _ => None,
            })
            .collect();
        for item in &mut m.items {
            self.within(|s| match item {
                MonitorItem::Var(v) => s.at_top(|s| s.var(v)),
                MonitorItem::Handler(h) => {
                    s.binds = true;
                    s.event(&mut h.event);
                    s.binds = false;
                    s.block(&mut h.body);
                }
                MonitorItem::Pending(e) | MonitorItem::Assert { cond: e, .. } => s.expr(e),
            });
        }
    }

    fn actor_items(&mut self, items: &mut [ActorItem]) {
        self.own = own_names(items);
        for item in items {
            self.within(|s| match item {
                ActorItem::Var(v) => s.var(v),
                ActorItem::Def(d) => s.def(d),
                ActorItem::Action(a) => {
                    s.step(&a.name);
                    s.action(a);
                }
                ActorItem::Process { body, .. } => s.block(body),
                ActorItem::Handler(h) => {
                    if let Some(channel) = &mut h.channel {
                        s.queue(channel);
                    }
                    s.pattern(&mut h.event);
                    s.block(&mut h.body);
                }
                ActorItem::Timer { ty, .. } => s.ty(ty),
                ActorItem::Ignore { messages, .. } | ActorItem::Defer { messages, .. } => {
                    s.uses(|uses| uses.ignores = true);
                    for message in messages {
                        s.within(|s| s.pattern(message));
                    }
                }
            });
        }
    }

    fn step(&mut self, name: &Ident) {
        self.uses(|uses| {
            uses.steps.insert(name.name.clone());
        });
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
            self.bind_as(&mut p.name, true);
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
        self.at_top(|s| s.type_at_top(t));
    }

    fn type_at_top(&mut self, t: &mut TypeExpr) {
        match &mut t.kind {
            TypeKind::Named(n) if matches!(n.name.as_str(), "bool" | "int") => {}
            TypeKind::Named(n) => self.outside(n),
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
                for n in names {
                    self.bind(n);
                }
            }
            StmtKind::Spawn(Expr {
                kind: ExprKind::Call { callee, args },
                ..
            }) => {
                self.declared(callee);
                for arg in args {
                    self.expr(&mut arg.value);
                }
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
                self.bind(name);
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
                    s.bind_all(names);
                    s.block(body);
                });
            }
            StmtKind::Loop(body) => self.block(body),
            StmtKind::Send { message, channel } | StmtKind::Broadcast { message, channel } => {
                self.expr(message);
                self.declared(channel);
            }
            StmtKind::Receive { pattern, channel } => {
                self.queue(channel);
                self.pattern(pattern);
            }
            StmtKind::StartTimer { timer, duration } => {
                self.expr(timer);
                self.expr(duration);
            }
            StmtKind::Then { label, .. } => {
                if let Some(label) = label {
                    self.step(label);
                }
            }
            StmtKind::Stop | StmtKind::Fail(_) => {}
        }
    }

    /// A pattern binds every name in it that is not a value.
    fn pattern(&mut self, e: &mut Expr) {
        self.expect_dotted(e, !self.asks);
        match &mut e.kind {
            ExprKind::Name(n) if self.asks && n.name != "_" => self.name(n),
            ExprKind::Name(n) if self.message && self.compared(n) => self.name(n),
            ExprKind::Name(n) => {
                self.uses(|uses| {
                    uses.matched.insert(n.name.clone());
                });
                match self.inside(n) {
                    Some(Kind::Const) if self.owned(n) => {
                        let message = format!(
                            "`{}` is a constant and also a variable here, so give one of them \
                             another name",
                            n.name
                        );
                        self.error(n, message);
                    }
                    Some(Kind::Const | Kind::Value) => self.value(n),
                    _ => self.bind(n),
                }
            }
            ExprKind::Call { callee, args } => {
                self.declared(callee);
                for arg in args {
                    self.pattern(&mut arg.value);
                }
            }
            _ => self.expr(e),
        }
    }

    /// Whether a message is compared with the value of `n`, whatever it is.
    fn compared(&self, n: &Ident) -> bool {
        let local = self.scope.iter().rev().find(|(name, ..)| *name == n.name);
        local.is_some_and(|l| l.2) || self.copy.as_ref() == Some(&n.name)
    }

    /// Notes `Lock.x` in a pattern, which has to be declared.
    fn expect_dotted(&mut self, e: &mut Expr, matched: bool) {
        self.join(e);
        if let (ExprKind::Name(n), None) = (&e.kind, self.rename) {
            if n.name.contains('.') {
                self.dotted.push((n.clone(), matched));
            }
        }
    }

    fn event(&mut self, e: &mut Expr) {
        match &mut e.kind {
            ExprKind::Message {
                subject, message, ..
            } => {
                let copy = self.who(subject);
                let copy = std::mem::replace(&mut self.copy, copy);
                let was = std::mem::replace(&mut self.message, true);
                self.pattern(message);
                (self.message, self.copy) = (was, copy);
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
            ExprKind::Name(n) => self.outside(n),
            _ => self.expr(e),
        }
    }

    /// The actions of a `fair` line.
    fn promise(&mut self, e: &mut Expr) {
        match &mut e.kind {
            ExprKind::Quantifier {
                names,
                domain,
                filter,
                body,
                ..
            } => {
                self.expr(domain);
                self.within(|s| {
                    s.bind_all(names);
                    if let Some(e) = filter {
                        s.expr(e);
                    }
                    s.promise(body);
                });
            }
            ExprKind::Binary { lhs, rhs, .. } => {
                self.promise(lhs);
                self.promise(rhs);
            }
            _ => {
                let binds = std::mem::replace(&mut self.binds, false);
                self.event(e);
                self.binds = binds;
            }
        }
    }

    /// Who does something: `Client`, `Client[1]`, or `Client[c]`, which can
    /// bind `c`. Returns that `c`.
    fn who(&mut self, e: &mut Expr) -> Option<String> {
        match &mut e.kind {
            ExprKind::Index { base, index } => {
                let other =
                    matches!(&base.kind, ExprKind::Name(n) if self.owned(n) || self.local(n));
                let copy = match (&base.kind, &index.kind) {
                    (ExprKind::Name(b), ExprKind::Name(n))
                        if !other && self.inside(b) == Some(Kind::Actor) =>
                    {
                        Some(n.name.clone())
                    }
                    _ => None,
                };
                self.expr(base);
                if self.binds && !other {
                    self.copy(index);
                } else {
                    self.expr(index);
                }
                copy
            }
            _ => {
                self.expr(e);
                None
            }
        }
    }

    fn copy(&mut self, e: &mut Expr) {
        self.expect_dotted(e, false);
        match &mut e.kind {
            ExprKind::Name(n) => match self.inside(n) {
                None => self.bind(n),
                Some(_) if self.owned(n) => {
                    let message = format!(
                        "`{}` is declared twice here, so give one of them another name",
                        n.name
                    );
                    self.error(n, message);
                }
                Some(_) => self.name(n),
            },
            _ => self.expr(e),
        }
    }

    /// The name of something that a file declares, or one of its copies. The
    /// checker does not look for other names here.
    fn declared(&mut self, e: &mut Expr) {
        match &mut e.kind {
            ExprKind::Name(n) => self.outside(n),
            ExprKind::Index { base, index } => {
                self.declared(base);
                self.expr(index);
            }
            _ => self.expr(e),
        }
    }

    /// A channel that an actor receives from.
    fn queue(&mut self, e: &mut Expr) {
        self.declared(e);
        let channel = match &e.kind {
            ExprKind::Index { base, .. } => &**base,
            _ => &*e,
        };
        if let ExprKind::Name(n) = &channel.kind {
            self.uses(|uses| {
                uses.queues.insert(n.name.clone());
            });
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
        if self.aliases.contains(&module.name) && !self.local(module) && !self.owned(module) {
            let name = format!("{}.{}", module.name, field.name);
            e.kind = ExprKind::Name(Ident { name, span: e.span });
        }
    }

    fn expr(&mut self, e: &mut Expr) {
        match &mut e.kind {
            ExprKind::Name(n) => self.name(n),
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
                    ExprKind::Name(n) => self.callee(n),
                    _ => self.expr(callee),
                }
                for arg in args {
                    self.expr(&mut arg.value);
                }
            }
            ExprKind::Record { name, fields } => {
                self.outside(name);
                for (_, value) in fields {
                    self.expr(value);
                }
            }
            ExprKind::Unary {
                op: UnaryOp::Enabled,
                operand: event,
            } => {
                let binds = std::mem::replace(&mut self.binds, false);
                let asks = std::mem::replace(&mut self.asks, true);
                self.event(event);
                self.asks = asks;
                self.binds = binds;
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
                    s.bind_all(names);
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
                    s.bind_all(names);
                    if let Some(e) = filter {
                        s.expr(e);
                    }
                    s.expr(body);
                });
            }
            ExprKind::Fold {
                result,
                first,
                names,
                domain,
                filter,
                body,
            } => {
                self.expr(first);
                self.expr(domain);
                self.within(|s| {
                    s.bind_all(std::slice::from_mut(result));
                    s.bind_all(names);
                    if let Some(e) = filter {
                        s.expr(e);
                    }
                    s.expr(body);
                });
            }
            ExprKind::Message { .. } | ExprKind::Seq { .. } => {
                let binds = std::mem::replace(&mut self.binds, true);
                self.within(|s| s.event(e));
                self.binds = binds;
            }
            // What it binds is known after it.
            ExprKind::LastStep(event) => self.event(event),
            ExprKind::Int(_)
            | ExprKind::Bool(_)
            | ExprKind::None
            | ExprKind::Str(_)
            | ExprKind::EmptyBraces => {}
        }
    }
}
