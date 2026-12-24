//! Works out expressions that are not part of a model in one of its states.
use crate::{
    eval::{eval, Env},
    explore::LoadFn,
    ir::Model,
    value::Value,
};
use qedo_core::{
    ast::{ItemKind, ViewItem},
    Diagnostic,
};

/// One model for each combination of constants. `load` reads the files that
/// the model names, as in [`Options::load`](crate::explore::Options::load).
pub fn compile(source: &str, load: Option<&LoadFn>) -> Result<Vec<Model>, Vec<Diagnostic>> {
    compile_as(source, load, None)
}

/// Compiles the groups whose names start with the first of `scope` as a part
/// of the second, an actor.
fn compile_as(
    source: &str,
    load: Option<&LoadFn>,
    scope: Option<(&str, &str)>,
) -> Result<Vec<Model>, Vec<Diagnostic>> {
    let mut parsed = qedo_core::refine::parse(source, load.map(|load| &**load as _));
    let items = parsed.model.items.iter_mut();
    let views = items.filter_map(|item| match &mut item.kind {
        ItemKind::View(items) => Some(items),
        _ => None,
    });
    for item in views.flatten() {
        if let (ViewItem::Group { name, actor, .. }, Some((ours, of))) = (item, scope) {
            if name.name.starts_with(ours) {
                *actor = Some(of.into());
            }
        }
    }
    match parsed.has_errors() {
        true => Err(parsed.diagnostics),
        false => crate::compile::compile(source, &parsed.model),
    }
}

/// Expressions compiled into a model, as groups of its `view`.
pub struct Expressions {
    name: String,
}

impl Expressions {
    /// Adds expressions to a model that has no mistakes itself. They can use
    /// the names of an actor as its steps do.
    pub fn add(
        source: &str,
        load: Option<&LoadFn>,
        expressions: &[String],
        actor: Option<&str>,
    ) -> Result<(Expressions, Vec<Model>), String> {
        // A name that the model does not use.
        let mut name = "QedoShown".to_string();
        while source.contains(&name) {
            name.push('_');
        }
        let mut more = format!("{source}\nview:\n");
        for (i, e) in expressions.iter().enumerate() {
            if e.contains(['\n', '\r', '#']) || e.trim().is_empty() {
                return Err(format!("expected an expression of one line, not `{e}`"));
            }
            more.push_str(&format!("    group {name}{i} = ({e})\n"));
        }
        let models =
            compile_as(&more, load, actor.map(|a| (name.as_str(), a))).map_err(|diagnostics| {
                let messages = diagnostics.iter().map(|d| d.message.as_str());
                messages.collect::<Vec<_>>().join("; ")
            })?;
        let added = Expressions { name };
        for (i, e) in expressions.iter().enumerate() {
            if added.levels(&models[0], i).len() != 1 {
                return Err(format!("expected one expression, not `{e}`"));
            }
        }
        Ok((added, models))
    }

    fn levels<'m>(&self, m: &'m Model, i: usize) -> &'m [crate::ir::E] {
        let name = format!("{}{i}", self.name);
        let group = m.view_groups.iter().find(|(n, _)| *n == name);
        &group.expect("added to every model").1
    }

    /// The value of expression `i` in a state reached from `prev`.
    pub fn value(
        &self,
        m: &Model,
        i: usize,
        prev: &[Value],
        state: &[Value],
        me: Option<(u32, u32)>,
    ) -> Result<Value, String> {
        let mut env = Env::new(m, state);
        env.prev = prev;
        env.me = me;
        eval(&env, &self.levels(m, i)[0], &mut vec![]).map_err(|e| e.message)
    }
}

/// A value of an argument as text. Some clients write 60 as 60.0.
pub fn whole(v: &serde_json::Value) -> String {
    let text = v.to_string();
    text.strip_suffix(".0").map_or(text.clone(), str::to_string)
}

/// Whether a model has the values that were chosen for its constants.
pub fn fits(m: &Model, chosen: &serde_json::Map<String, serde_json::Value>) -> bool {
    chosen.iter().all(|(name, v)| {
        let text = v.as_str().map_or_else(|| whole(v), str::to_string);
        let known = m.sweep.iter().find(|(n, _)| n == name);
        known.is_some_and(|(_, value)| m.show(value) == text)
    })
}

/// The constants of a sweep, such as `N = 3`.
pub fn constants(m: &Model) -> String {
    let values = m.sweep.iter().map(|(n, v)| format!("{n} = {}", m.show(v)));
    values.collect::<Vec<_>>().join(", ")
}
