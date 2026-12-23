//! Conditional static refinement of an inline action, using QF_LIA.
mod calls;
pub(super) mod host;
mod spec;
use super::{bind, contracts};
use std::collections::BTreeMap;
type State = BTreeMap<String, String>;
fn number(n: i64) -> String {
    if n < 0 {
        format!("(- {})", n.unsigned_abs())
    } else {
        n.to_string()
    }
}

fn differs(a: &State, b: &State) -> String {
    let terms = a
        .iter()
        .map(|(k, v)| format!("(distinct {v} {})", b[k]))
        .collect::<Vec<_>>();
    format!("(or {})", terms.join(" "))
}

pub const ASSUMPTIONS:&str="Assumes compiled source, bound fields and observations, stable fresh account roots for heap proofs, portable integers, standard locks, non-mutating tracing and normal returns.";

#[derive(Debug, PartialEq)]
pub struct Query {
    pub label: &'static str,
    pub smt: String,
    pub symbols: Vec<String>,
}

/// Half-open byte ranges in the original host file, before normalization.
#[derive(Clone, Debug)]
pub struct Site {
    pub file: usize,
    /// Position of a helper result in the caller’s state tuple.
    pub field: Option<usize>,
    pub branch: Option<usize>,
    pub role: &'static str,
    pub range: std::ops::Range<usize>,
}
impl Site {
    fn new(role: &'static str, range: std::ops::Range<usize>) -> Self {
        Self {
            role,
            range,
            file: 0,
            field: None,
            branch: None,
        }
    }
}

/// Action clauses belong to the preceding action. Instrumentation belongs
/// only to the selected method, even if several types implement the action.
pub fn sites(source: &str, key: &str, method: Option<std::ops::Range<usize>>) -> Vec<Site> {
    let mut sites = vec![];
    let mut selected = false;
    let mut offset = 0;
    for line in source.split_inclusive('\n') {
        let start = offset + line.len() - line.trim_start().len();
        offset += line.len();
        let Some(d) = line.trim().strip_prefix("// @qedo.") else {
            continue;
        };
        let mut parts = d.split_whitespace();
        let inside = method.as_ref().is_some_and(|r| r.contains(&start));
        let role = match parts.next().unwrap_or_default() {
            "action" => {
                selected = parts.next() == Some(key);
                if !selected {
                    continue;
                }
                "action"
            }
            "enabled" if selected => "enabled",
            "ensures" if selected => "ensures",
            "unchanged" if selected => "unchanged",
            "commit" if inside && parts.next() == Some(key) => "commit",
            "yield" if inside => "yield",
            "invariant" => "invariant",
            "var" => "var",
            _ => continue,
        };
        sites.push(Site::new(role, start..start + line.trim().len()));
    }
    sites
}

pub struct Obligations {
    pub sites: Vec<Site>,
    pub queries: Vec<Query>,
    pub partial: bool,
    pub scope: &'static str,
}

/// Reuse the same statement boundaries as the direct-field proof recognizer.
pub(super) fn commit_offset(
    p: &super::project::Project,
    m: &crate::ir::Model,
    ty: &str,
    key: &str,
) -> Result<usize, String> {
    let target = super::symbols::locate(p, ty, key, None)?;
    let contract = bind::parse_contract(m, &p.bindings, p.attached)?;
    let method = host::lower(
        m,
        &contract,
        p.language(),
        &p.source,
        ty,
        key,
        Some((p, &target)),
    )?;
    if !method.returns_success {
        return Err("no successful return to instrument".into());
    }
    method
        .sites
        .iter()
        .find(|s| s.role == "return")
        .map(|s| s.range.start)
        .ok_or_else(|| "missing commit site".into())
}

struct Context {
    declarations: String,
    symbols: Vec<String>,
    queries: Vec<Query>,
}
impl Context {
    fn check(&mut self, label: &'static str, assertion: String) {
        self.queries.push(Query {
            label,
            smt: format!(
                "; {label}\n{}(assert {assertion})\n(check-sat)\n",
                self.declarations
            ),
            symbols: self.symbols.clone(),
        });
    }
    fn expose(&mut self, prefix: &str, state: &State) {
        for (name, expr) in state {
            let symbol = format!("{prefix}_{name}");
            self.declarations
                .push_str(&format!("(define-fun {symbol} () Int {expr})\n"));
            self.symbols.push(symbol);
        }
    }
}

/// Queries are ordered. Peer obligations rely on the sequential checks.
pub fn generate(src: &str, lang: &str, ty: &str, key: &str) -> Result<Obligations, String> {
    generate_for_model(src, lang, ty, key, &contracts::extract(src)?, src, None)
}

/// Check one implementation against the assembled project contract.
pub fn generate_for_project(
    project: &super::project::Project,
    ty: &str,
    key: &str,
) -> Result<Obligations, String> {
    let target = super::symbols::locate(project, ty, key, None)?;
    generate_at(project, ty, key, &target)
}

pub fn generate_at(
    project: &super::project::Project,
    ty: &str,
    key: &str,
    target: &super::symbols::Target,
) -> Result<Obligations, String> {
    let mut plan = generate_for_model(
        project.text(target.file),
        project.language(),
        ty,
        key,
        &project.model,
        &project.bindings,
        Some((project, target)),
    )?;
    // Preserve each file's own byte offsets. Never join host sources.
    plan.sites.retain(|s| {
        !matches!(
            s.role,
            "action" | "enabled" | "ensures" | "unchanged" | "invariant" | "var"
        )
    });

    if project.attached {
        return Ok(plan);
    }
    host::lifecycle::verify(project, &mut plan)?;
    host::dynamic::verify(project, ty, target.file, &mut plan)?;
    plan.sites.extend(project_sites(project, key));
    Ok(plan)
}

/// Link directives even when there is no implementation or lowering failed.
pub fn project_sites(project: &super::project::Project, key: &str) -> Vec<Site> {
    let mut result = vec![];
    for file in 0..project.files.len() {
        let source = project.text(file);
        let Ok(tree) = super::project::parse(project.language(), source) else {
            continue;
        };
        for mut site in sites(source, key, None) {
            if !project.scopes[file].contains(&site.range.start) {
                continue;
            }
            if tree
                .root_node()
                .named_descendant_for_byte_range(site.range.start, site.range.end)
                .is_some_and(|n| {
                    n.start_byte() == site.range.start
                        && matches!(n.kind(), "line_comment" | "comment")
                })
            {
                site.file = file;
                result.push(site);
            }
        }
    }
    result
}

fn generate_for_model(
    src: &str,
    lang: &str,
    ty: &str,
    key: &str,
    text: &str,
    bindings: &str,
    project: Option<(&super::project::Project, &super::symbols::Target)>,
) -> Result<Obligations, String> {
    let parsed = qedo_core::parse(text);
    if parsed.has_errors() {
        return Err("invalid contract".into());
    }
    let uses =
        |item: &qedo_core::ast::Item| matches!(item.kind, qedo_core::ast::ItemKind::Use { .. });
    if parsed.model.items.iter().any(uses) {
        return Err("cannot prove a model that uses modules yet".into());
    }
    let models = crate::compile::compile(text, &parsed.model)
        .map_err(|_| "contract failed type checking")?;
    let [m] = models.as_slice() else {
        return Err("expected one model".into());
    };
    let attached = project.is_some_and(|(p, _)| p.attached);
    let c = bind::parse_contract(m, bindings, attached)?;
    let spec = spec::Spec::read(m, text, key, attached)?;
    let mut host = host::lower(m, &c, lang, src, ty, key, project)?;
    if let Some((p, entry)) = project {
        let mut at = entry.location();
        let mut seen = std::collections::BTreeSet::from([at]);
        while let Some(base) = host.delegate.as_deref() {
            if seen.len() > 32 {
                return Err("delegate depth exceeds 32".into());
            }
            let mut target = super::symbols::locate(p, base, key, None)?;
            if let Some(graph) = &entry.graph {
                if graph.edge(at, p.method(key)?)? != target.location() {
                    return Err(format!("compiler delegate mismatch for {base}"));
                }
                target.graph = entry.graph.clone();
            }
            at = target.location();
            if !seen.insert(at) {
                return Err("recursive delegation".into());
            }
            let inner = host::lower(
                m,
                &c,
                lang,
                p.text(target.file),
                base,
                key,
                Some((p, &target)),
            )?;
            host = host.compose(inner)?;
        }
    }
    let x: State = c
        .state
        .iter()
        .map(|k| (k.to_string(), format!("pre_{k}")))
        .collect();
    let mut symbols: Vec<_> = x.values().cloned().collect();
    let peers = m.actors.iter().any(|a| {
        a.copies >= 2
            && key
                .split_once('.')
                .is_some_and(|(owner, _)| owner == a.name)
    });
    let scope = if attached {
        "Attached action only. Sequential, no interference. Assumes the named fields represent the model state and the selected implementation is invoked."
    } else if host.partial {
        "Early refusal only. Delegate body unchecked."
    } else if peers {
        "One action on invariant states with at most one successful peer at the checkpoint."
    } else {
        "One action on invariant states without interference."
    };
    let mut declarations = format!(
        "; {ASSUMPTIONS}\n; {scope}\n(set-logic QF_LIA)\n(set-option :produce-models true)\n"
    );
    for s in &symbols {
        declarations.push_str(&format!("(declare-const {s} Int)\n"));
    }
    if host.branches.is_some() {
        if !m
            .actors
            .iter()
            .any(|a| a.copies == 2 && key.split_once('.').is_some_and(|(id, _)| id == a.name))
        {
            return Err("posting selector requires two tellers".into());
        }
        declarations.push_str("(declare-const dispatch_teller Int)\n(assert (or (= dispatch_teller 1) (= dispatch_teller 2)))\n");
        symbols.push("dispatch_teller".into());
    }
    let mut ctx = Context {
        declarations,
        symbols,
        queries: vec![],
    };
    let domain = spec.domain(&x)?;
    let (enabled, y) = spec.step(&x)?;
    let (guard, actual) = host.step(&x, &x);
    ctx.check(
        "initial-domain",
        format!("(not {})", spec.domain(&spec.initial)?),
    );
    if let Some(gate) = host.entry_guard(&x) {
        ctx.check(
            "early-refusal",
            format!("(and {domain} {enabled} (not {gate}))"),
        );
    }
    if host.partial {
        ctx.check(
            "early-refusal",
            format!("(and {domain} {enabled} (not {guard}))"),
        );
    } else {
        ctx.check(
            "guard",
            format!("(and {domain} (distinct {enabled} {guard}))"),
        );
        let bounds = host.intermediate_bounds(&x);
        if !bounds.is_empty() {
            ctx.check(
                "helper-range",
                format!("(and {domain} {guard} (not (and {})))", bounds.join(" ")),
            );
        }
        if !host.returns_success {
            ctx.check("refusal-after-write", format!("(and {domain} {guard})"));
        }
        // Include both post-states so diagnostics can select the differing field.
        let before_update = (ctx.declarations.len(), ctx.symbols.len());
        ctx.expose("expected", &y);
        ctx.expose("actual", &actual);
        for branch in [1, 2] {
            if host.aliased[branch - 1] {
                ctx.check(
                    "alias-update",
                    format!(
                        "(and {domain} {enabled} (= dispatch_teller {branch}) {})",
                        differs(&actual, &y)
                    ),
                );
            }
        }
        ctx.check(
            "update",
            format!(
                "(and {domain} {enabled} (or {} (not {})))",
                differs(&actual, &y),
                spec.domain(&actual)?
            ),
        );
        ctx.declarations.truncate(before_update.0);
        ctx.symbols.truncate(before_update.1);
        // The previous obligations establish the peer step x -> y. A paused
        // invocation may retain reads of x, even though it now commits at y.
        if peers && !attached {
            let (again, z) = spec.step(&y)?;
            let (accept, resumed) = host.step(&x, &y);
            let bad = format!(
                "(and {domain} {enabled} {again} {accept} {})",
                differs(&resumed, &z)
            );
            ctx.expose("peer", &y);
            ctx.expose("expected", &z);
            ctx.expose("actual", &resumed);
            if host.snapshot {
                ctx.check(
                    "interference-initial",
                    format!("(and (not {}) {bad})", differs(&x, &spec.initial)),
                );
            }
            ctx.check("interference-update", bad);
            ctx.check(
                "interference-guard",
                format!("(and {domain} {enabled} (distinct {again} {accept}))"),
            );
        }
    }
    Ok(Obligations {
        sites: host.sites,
        queries: ctx.queries,
        partial: host.partial,
        scope,
    })
}
