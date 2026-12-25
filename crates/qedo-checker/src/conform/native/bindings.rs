use super::*;
use qedo_core::ast::{ActionDecl, Annotation, Item, VarDecl};
use serde_json::{json, Value};

#[derive(Clone, Debug, Default)]
pub struct Target {
    pub host: String,
    pub reset: Option<String>,
    pub observe: Option<String>,
    pub method: Option<String>,
    pub commit: Option<String>,
    pub files: Vec<PathBuf>,
    pub offset: u32,
    pub definition: Option<usize>,
}

#[derive(Debug, Default)]
pub struct Bindings {
    pub fields: BTreeMap<String, String>,
    /// Variables whose field `@field` names.
    pub named: BTreeSet<String>,
    pub actions: BTreeMap<String, Target>,
    pub ignored: BTreeSet<String>,
}

impl Target {
    /// `withdraw`, or `Alt.withdraw` for one of another type.
    fn set_method(&mut self, value: String) {
        if let Some((host, method)) = value.rsplit_once('.') {
            self.host = host.to_owned();
            self.method = Some(method.to_owned());
        } else {
            self.method = Some(value);
        }
    }
}

impl Bindings {
    fn add(&mut self, key: String, t: Target) -> Result<(), String> {
        if t.files.is_empty() {
            return Err(format!("missing source for {key}"));
        }
        if self.actions.insert(key.clone(), t).is_some() {
            return Err(format!("duplicate action {key}"));
        }
        Ok(())
    }

    pub fn report(&self) -> Value {
        let actions = self
            .actions
            .iter()
            .map(|(k, t)| {
                (
                    k,
                    json!({
                        "host":t.host,"method":t.method,"reset":t.reset,"observe":t.observe,
                        "commit":t.commit,"files":t.files,"offset":t.offset,"definition":t.definition
                    }),
                )
            })
            .collect::<BTreeMap<_, _>>();
        json!({"actions":actions,"fields":self.fields,"ignored":self.ignored})
    }
}

struct Context<'a> {
    model: &'a Model,
    files: BTreeMap<u32, Vec<PathBuf>>,
}

impl Context<'_> {
    fn tag(&self, span: Span, name: &str) -> Option<String> {
        self.model
            .annotations_for(span)
            .iter()
            .find(|a| a.name.name == name)
            .map(|a| {
                a.args
                    .last()
                    .map(|(_, v)| v.value.clone())
                    .unwrap_or_default()
            })
    }

    fn scope(&self, span: Span, parent: &Target) -> Target {
        Target {
            host: self
                .tag(span, "bind")
                .unwrap_or_else(|| parent.host.clone()),
            reset: self.tag(span, "reset").or_else(|| parent.reset.clone()),
            observe: self.tag(span, "observe").or_else(|| parent.observe.clone()),
            files: self.files.get(&span.start).unwrap_or(&parent.files).clone(),
            offset: span.start,
            ..Default::default()
        }
    }

    fn action(
        &self,
        out: &mut Bindings,
        parent: &Target,
        prefix: &str,
        a: &ActionDecl,
    ) -> Result<(), String> {
        let key = format!("{prefix}{}", a.name.name);
        if self.tag(a.span, "ignore").is_some() {
            out.ignored.insert(key);
            return Ok(());
        }
        let mut t = self.scope(a.span, parent);
        t.host = parent.host.clone();
        if let Some(value) = self.tag(a.span, "bind") {
            t.set_method(value);
        }
        t.commit = self.tag(a.span, "commit");
        out.add(key, t)
    }

    /// Adds the actions that `whole`, the model with its modules, has from
    /// them. `@action` before the `use` or the actor names their methods. One
    /// without a file is found out when its method is looked for, since a module
    /// can have more than the code does.
    fn module_actions(
        &self,
        out: &mut Bindings,
        all: &Target,
        whole: &Model,
    ) -> Result<(), String> {
        // For each `use` and each actor: its name, its item and its actions.
        let mut owners = BTreeMap::<&str, (&Item, BTreeSet<String>)>::new();
        for item in &self.model.items {
            let name = match &item.kind {
                ItemKind::Use { alias: Some(a), .. } => a,
                ItemKind::Actor(actor) => &actor.name,
                _ => continue,
            };
            owners.insert(&name.name, (item, BTreeSet::new()));
        }
        let mut add = |of: Option<&str>, a: &ActionDecl| {
            if whole.locate(a.span).1.is_none() {
                return;
            }
            let prefix = of.map(|of| format!("{of}.")).unwrap_or_default();
            let key = format!("{prefix}{}", a.name.name);
            // `Lock.User.take` is in a module, `Client.take` in an actor.
            let (owner, name) = key.split_once('.').expect("a module has a name");
            let (item, names) = owners.get_mut(owner).expect("a module is used");
            names.insert(name.to_owned());
            if self.tag(item.span, "ignore").is_some() {
                return;
            }
            let mut t = self.scope(item.span, all);
            if let Some(method) = self.renamed(item.span, name) {
                t.set_method(method);
            }
            out.actions.insert(key, t);
        };
        for item in &whole.items {
            match &item.kind {
                ItemKind::Action(a) => add(None, a),
                ItemKind::Actor(actor) => {
                    for member in &actor.items {
                        if let ActorItem::Action(a) = member {
                            add(Some(&actor.name.name), a);
                        }
                    }
                }
                _ => (),
            }
        }
        for (owner, (item, names)) in owners {
            let mut seen = BTreeSet::new();
            for tag in self.renames(item.span) {
                let name = &tag.args[0].1.value;
                let wrong = format!("@action at byte {} names {name}", tag.span.start);
                if !seen.insert(name) {
                    return Err(format!("{wrong} of {owner} twice"));
                }
                if names.contains(name) {
                    continue;
                }
                let mut why = match names.is_empty() {
                    true => format!("{owner} has no actions from a module"),
                    false => format!("the actions that {owner} has from a module are {names:?}"),
                };
                why += match item.kind {
                    ItemKind::Actor(_) => ". Those that an actor declares itself have `@bind`",
                    _ => ". Those of an actor with `is` are named before that actor",
                };
                return Err(format!("{wrong}, but {why}"));
            }
        }
        Ok(())
    }

    fn renames(&self, span: Span) -> impl Iterator<Item = &Annotation> {
        let tags = self.model.annotations_for(span).iter();
        tags.filter(|a| a.name.name == "action")
    }

    fn renamed(&self, span: Span, action: &str) -> Option<String> {
        self.renames(span)
            .find(|tag| tag.args[0].1.value == action)
            .map(|tag| tag.args[1].1.value.clone())
    }

    fn field(&self, out: &mut Bindings, prefix: &str, v: &VarDecl) -> Result<(), String> {
        let key = format!("{prefix}{}", v.name.name);
        if self.tag(v.span, "ignore").is_some() {
            out.ignored.insert(key);
            return Ok(());
        }
        let alias = self
            .tag(v.span, "field")
            .unwrap_or_else(|| v.name.name.clone());
        if out.fields.values().any(|existing| existing == &alias) {
            return Err(format!("duplicate implementation field {alias}"));
        }
        if self.tag(v.span, "field").is_some() {
            out.named.insert(key.clone());
        }
        out.fields.insert(key, alias);
        Ok(())
    }
}

/// Lower a parsed, valid model. A file supplied to bind acts as a single
/// location at that scope, including for descendants. `whole` is the model
/// with its modules put in, whose actions are left out without it.
pub fn bindings(path: &Path, model: &Model, whole: Option<&Model>) -> Result<Bindings, String> {
    bindings_in(&Disk, path, model, whole, None)
}
pub fn workspace_bindings(
    path: &Path,
    model: &Model,
    workspace: Option<&Path>,
) -> Result<Bindings, String> {
    bindings_in(&Disk, path, model, None, workspace)
}

/// [`bindings`], with files from elsewhere than the disk.
pub fn bindings_in(
    at: &dyn Sources,
    path: &Path,
    model: &Model,
    whole: Option<&Model>,
    workspace: Option<&Path>,
) -> Result<Bindings, String> {
    let ctx = Context {
        model,
        files: locations_in(at, path, model, workspace)?,
    };
    let mut defaults = Target::default();
    for item in &model.items {
        if let ItemKind::Model(name) = &item.kind {
            defaults.host = name.value.clone();
            defaults = ctx.scope(item.span, &defaults);
        }
    }
    let mut out = Bindings::default();
    for item in &model.items {
        match &item.kind {
            ItemKind::Var(v) => ctx.field(&mut out, "", v)?,
            ItemKind::Action(a) => ctx.action(&mut out, &defaults, "", a)?,
            ItemKind::Actor(actor) => {
                if ctx.tag(item.span, "ignore").is_some() {
                    out.ignored.insert(actor.name.name.clone());
                    continue;
                }
                let scope = ctx.scope(item.span, &defaults);
                let prefix = format!("{}.", actor.name.name);
                for member in &actor.items {
                    match member {
                        ActorItem::Action(a) => ctx.action(&mut out, &scope, &prefix, a)?,
                        ActorItem::Var(v) => ctx.field(&mut out, &prefix, v)?,
                        _ => (),
                    }
                }
            }
            ItemKind::Use { alias: Some(a), .. } if ctx.tag(item.span, "ignore").is_some() => {
                out.ignored.insert(a.name.clone());
            }
            _ => (),
        }
    }
    if let Some(whole) = whole {
        ctx.module_actions(&mut out, &defaults, whole)?;
    }
    Ok(out)
}
