use super::*;
use qedo_core::ast::{ActionDecl, VarDecl};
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

impl Bindings {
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
            if let Some((host, method)) = value.rsplit_once('.') {
                t.host = host.to_owned();
                t.method = Some(method.to_owned());
            } else {
                t.method = Some(value);
            }
        }
        t.commit = self.tag(a.span, "commit");
        if t.files.is_empty() {
            return Err(format!("missing source for {key}"));
        }
        if out.actions.insert(key.clone(), t).is_some() {
            return Err(format!("duplicate action {key}"));
        }
        Ok(())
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
/// location at that scope, including for descendants.
pub fn bindings(path: &Path, model: &Model) -> Result<Bindings, String> {
    workspace_bindings(path, model, None)
}
pub fn workspace_bindings(
    path: &Path,
    model: &Model,
    workspace: Option<&Path>,
) -> Result<Bindings, String> {
    bindings_in(&Disk, path, model, workspace)
}

/// [`workspace_bindings`], with files from elsewhere than the disk.
pub fn bindings_in(
    at: &dyn Sources,
    path: &Path,
    model: &Model,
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
            _ => (),
        }
    }
    Ok(out)
}
