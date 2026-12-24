//! A self-contained local snapshot. Host byte offsets never cross the JSON
//! boundary. Columns count Unicode scalar values, matching Qedo diagnostics.
use qedo_checker::conform::{
    events::{Event, Kind},
    project::Project,
    proof::{self, Site},
    verify::{Conformance, RunResult},
};
use serde_json::{json, Value};
use std::{collections::BTreeMap, io::Write};

pub struct Report<'a> {
    project: &'a Project,
    ty: Option<&'a str>,
    sites: BTreeMap<String, Vec<Site>>,
}

fn position(source: &str, i: usize) -> (usize, usize) {
    let prefix = &source[..i];
    (
        prefix.matches('\n').count() + 1,
        prefix.rsplit('\n').next().unwrap().chars().count() + 1,
    )
}

fn roles(label: &str) -> &'static [&'static str] {
    match label {
        "early-refusal" | "guard" => &["guard", "enabled", "action"],
        "refusal-after-write" => &["return", "write", "ensures", "action"],
        "account-open-guard" => &[
            "open-guard",
            "insert",
            "open-return",
            "allocation",
            "action",
        ],
        "account-close-guard" => &[
            "close-guard",
            "delete",
            "close-return",
            "allocation",
            "action",
        ],
        "account-open" => &[
            "insert",
            "open-return",
            "open-guard",
            "allocation",
            "action",
        ],
        "account-close" => &[
            "delete",
            "close-return",
            "close-guard",
            "allocation",
            "action",
        ],
        "dynamic-transfer" => &[
            "dynamic-credit",
            "dynamic-debit",
            "transfer-guard",
            "target-lookup",
            "action",
        ],
        "dynamic-reopen" => &[
            "presence-only",
            "target-lookup",
            "identity",
            "suspend",
            "delete",
            "insert",
            "dynamic-credit",
            "action",
        ],
        "dynamic-interference" => &[
            "source-lookup",
            "identity",
            "suspend",
            "dynamic-debit",
            "action",
        ],
        "alias-update" => &[
            "route",
            "misdirected",
            "lookup",
            "reassign",
            "alias-write",
            "alias",
            "dispatch",
            "allocation",
            "implementation",
            "ensures",
            "action",
        ],
        "helper-range" | "update" => &[
            "helper",
            "call",
            "write",
            "implementation",
            "dispatch",
            "interface",
            "delegate",
            "ensures",
            "invariant",
            "action",
        ],
        "initial-domain" => &["invariant", "var"],
        "interference-guard" => &["guard", "read", "yield", "enabled", "action"],
        "interference-update" | "interference-initial" => &[
            "write",
            "read",
            "yield",
            "commit",
            "helper",
            "call",
            "dispatch",
            "implementation",
            "delegate",
            "ensures",
            "action",
        ],
        _ => &["action"],
    }
}

impl<'a> Report<'a> {
    pub fn new(project: &'a Project, ty: Option<&'a str>) -> Self {
        Self {
            project,
            ty,
            sites: BTreeMap::new(),
        }
    }
    pub fn add(&mut self, key: &str, sites: &[Site]) {
        self.sites.insert(key.into(), sites.to_vec());
    }
    pub fn prioritize(&mut self, key: &str, details: &str) {
        let Ok(values) = integers(details) else {
            return;
        };
        if let Some(teller) = values.get("dispatch_teller") {
            self.sites
                .get_mut(key)
                .unwrap()
                .retain(|s| s.branch.is_none_or(|i| i as i64 == *teller));
        }
        let Some(fields) = self
            .project
            .bindings
            .lines()
            .find_map(|l| l.trim().strip_prefix("// @qedo.state "))
        else {
            return;
        };
        let Some((i, name)) = fields.split_whitespace().enumerate().find(|(_, name)| {
            values.get(&format!("expected_{name}")) != values.get(&format!("actual_{name}"))
        }) else {
            return;
        };
        let sites = self.sites.get_mut(key).unwrap();
        sites.retain(|s| {
            !matches!(s.role, "helper" | "call")
                || s.field == Some(i)
                || !values.contains_key("dispatch_teller")
                || values.keys().any(|key| key.starts_with("peer_"))
        });
        for role in ["write", "helper", "call"] {
            if let Some(pos) = sites
                .iter()
                .enumerate()
                .filter(|(_, s)| s.role == role)
                .enumerate()
                .find(|(order, (_, s))| s.field.unwrap_or(*order) == i)
                .map(|(_, entry)| entry)
                .map(|(pos, _)| pos)
            {
                let primary = sites.remove(pos);
                sites.insert(0, primary);
            }
        }
        if let Some(pos) = sites.iter().position(|s| {
            s.role == "ensures"
                && self.project.text(s.file)[s.range.clone()]
                    .split_whitespace()
                    .nth(2)
                    == Some(name)
        }) {
            let primary = sites.remove(pos);
            sites.insert(0, primary);
        }
    }

    pub fn diagnose(&self, key: &str, label: &str) {
        for role in roles(label) {
            for site in self.sites[key].iter().filter(|s| s.role == *role) {
                let (line, col) = position(self.project.text(site.file), site.range.start);
                eprintln!(
                    "{}:{line}:{col}: {role} | {}",
                    self.project.files[site.file].display(),
                    self.project.text(site.file)[site.range.clone()]
                        .lines()
                        .next()
                        .unwrap_or("")
                );
            }
        }
    }
    fn save(&self, out: &str, runs: Value) -> Result<(), String> {
        let model = &self.project.model;
        let parts: Vec<_> = self
            .project
            .files
            .iter()
            .enumerate()
            .skip(1)
            .map(|(i, path)| json!({"path":path,"source":self.project.text(i)}))
            .collect();
        let mut actions = BTreeMap::new();
        for (key, sites) in &self.sites {
            let ranges:Vec<_>=sites.iter().map(|s|{
                let (line,column)=position(self.project.text(s.file),s.range.start);
                let (end_line,end_column)=position(self.project.text(s.file),s.range.end);
                json!({"file":s.file,"branch":s.branch,"field":s.field,"role":s.role,"line":line,"column":column,"endLine":end_line,"endColumn":end_column})
            }).collect();
            actions.insert(key, ranges);
        }
        let report = json!({"format":"qedo-studio/1","path":self.project.path,"source":self.project.source,"parts":parts,"model":model,
            "implementation":self.ty,"actions":actions,"runs":runs});
        std::fs::File::create_new(out)
            .and_then(|mut f| f.write_all(report.to_string().as_bytes()))
            .map_err(|e| format!("{out}: {e}"))
    }
    pub fn proof(
        &self,
        out: &str,
        key: &str,
        status: &str,
        label: &str,
        details: &str,
        scope: &str,
    ) -> Result<(), String> {
        let mut steps = vec![];
        let values = if status == "COUNTEREXAMPLE" {
            integers(details)?
        } else {
            BTreeMap::new()
        };
        let mut push = |prefix: &str, text: &str, roles: &[&str]| {
            let state: BTreeMap<_, _> = values
                .iter()
                .filter_map(|(name, n)| Some((name.strip_prefix(prefix)?, n)))
                .collect();
            steps.push(json!({"action":key,"roles":roles,"text":text,"values":state,"expected":prefix=="expected_"}));
        };
        if label.starts_with("dynamic-") {
            push(
                "pre_",
                "Capture the requested account identities",
                &["capture", "suspend"],
            );
            push(
                "peer_",
                if label == "dynamic-reopen" {
                    "Destination closed and reopened under the same ID"
                } else {
                    "Live accounts at commit"
                },
                &["suspend", "target-lookup"],
            );
            push(
                "expected_",
                "Expected transfer outcome",
                &["transfer-guard"],
            );
        } else if values.keys().any(|k| k.starts_with("peer_")) {
            push(
                "pre_",
                "Read before the checkpoint",
                &["read", "yield", "action"],
            );
            push(
                "peer_",
                "Another invocation commits",
                &["commit", "ensures", "action"],
            );
            if label != "interference-guard" {
                push(
                    "expected_",
                    "Expected after both commits",
                    &["ensures", "action"],
                );
            }
        }
        if label.starts_with("account-") && !values.is_empty() {
            push("pre_", "Account before the operation", &["allocation"]);
            push(
                "expected_",
                "Expected account state",
                if label.starts_with("account-close") {
                    &["close-guard"]
                } else {
                    &["open-guard"]
                },
            );
        }
        if matches!(label, "update" | "alias-update") && !values.is_empty() {
            push("pre_", "Before the action", &["guard", "enabled"]);
            push("expected_", "Expected balances", &["ensures", "action"]);
        }
        let prefix = if label.starts_with("dynamic-")
            || label.starts_with("account-")
            || matches!(label, "update" | "alias-update")
            || label.starts_with("interference-") && label != "interference-guard"
        {
            "actual_"
        } else {
            "pre_"
        };
        let title = match (status, label) {
            ("COUNTEREXAMPLE", "interference-initial" | "interference-update") => {
                "Lost update · The resumed call overwrote the peer’s changes"
            }
            ("COUNTEREXAMPLE", "early-refusal") => "The guard refused an enabled action",
            ("COUNTEREXAMPLE", "guard") => "The guard disagrees with the contract",
            ("COUNTEREXAMPLE", "refusal-after-write") => {
                "The call changed state and reported failure"
            }
            ("COUNTEREXAMPLE", "account-open-guard") => {
                "The bank accepts the wrong account IDs for opening"
            }
            ("COUNTEREXAMPLE", "account-close-guard") => {
                "The bank closes an ineligible account or rejects an eligible one"
            }
            ("COUNTEREXAMPLE", "account-open") => {
                "Opening must insert a fresh empty account at the requested ID"
            }
            ("COUNTEREXAMPLE", "account-close") => "Closing must remove only the requested account",
            ("COUNTEREXAMPLE", "dynamic-reopen") => "The transfer credited a replacement account",
            ("COUNTEREXAMPLE", "dynamic-interference") => {
                "The transfer used an invalid account after interference"
            }
            ("COUNTEREXAMPLE", "dynamic-transfer") => {
                "The transfer violates the requested debit and credit"
            }
            ("COUNTEREXAMPLE", "alias-update") => {
                "Account references route the update to the wrong balance"
            }
            ("COUNTEREXAMPLE", "update") => "The update violates the contract",
            ("PROVED", _) => "All proof obligations passed",
            _ => label,
        };
        let title = if let Some(teller) = values.get("dispatch_teller").filter(|_| {
            matches!(
                label,
                "alias-update"
                    | "update"
                    | "interference-initial"
                    | "interference-update"
                    | "helper-range"
            )
        }) {
            format!("Teller {teller} · {title}")
        } else {
            title.to_string()
        };
        push(prefix, &title, roles(label));
        self.save(out,json!([{"status":status,"message":format!("{key} · {label} · {scope} {}",proof::ASSUMPTIONS),"steps":steps}]))
    }
}

// get-value for the proof fragment returns pairs of names and integer
// numerals. SMT-LIB represents a negative numeral as (- n).
fn integers(text: &str) -> Result<BTreeMap<String, i64>, String> {
    let mut values = BTreeMap::new();
    let mut words = text
        .split(|c: char| c == '(' || c == ')' || c.is_whitespace())
        .filter(|s| !s.is_empty());
    while let Some(name) = words.next() {
        let mut token = words.next().ok_or("missing model value")?;
        let negative = token == "-";
        if negative {
            token = words.next().ok_or("missing numeral")?;
        }
        let n = token.parse::<i64>().map_err(|_| "invalid model value")?;
        values.insert(name.into(), if negative { -n } else { n });
    }
    Ok(values)
}

pub fn logs(
    out: &str,
    project: &Project,
    ty: Option<&str>,
    runs: &[(Option<String>, Vec<Event>)],
    results: &[RunResult],
) -> Result<(), String> {
    let mut report = Report::new(project, ty);
    let mut traces = vec![];
    for ((name, events), r) in runs.iter().zip(results) {
        let (status, failure) = match &r.outcome {
            Conformance::Conforms => ("CONFORMS", None),
            Conformance::Deviates(d) => ("DEVIATES", Some(d)),
            Conformance::Breaks(d) => ("BREAKS", Some(d)),
            Conformance::Incomplete(_) => ("INCOMPLETE", None),
            Conformance::Unknown(_) => ("UNKNOWN", None),
        };
        let mut steps = vec![];
        for e in events.iter().take(r.events) {
            // With a space, so that no action has the same name.
            let step = match &e.kind {
                Kind::Init => "initial state",
                Kind::Step(name) => name,
                Kind::End => "final state",
            };
            let key = e
                .actor
                .as_ref()
                .map_or_else(|| step.to_owned(), |actor| format!("{actor}.{step}"));
            if !report.sites.contains_key(&key) {
                let sites = if let Some(ty) = ty.filter(|_| e.step().is_some()) {
                    match proof::generate_for_project(project, ty, &key) {
                        Ok(plan) => plan.sites,
                        Err(reason) => {
                            eprintln!(
                                "warning: {ty}.{key}: {reason}. Linking contract directives only."
                            );
                            proof::project_sites(project, &key)
                        }
                    }
                } else {
                    proof::project_sites(project, &key)
                };
                report.add(&key, &sites);
            }
            let failed = failure.is_some_and(|d| d.file == e.file && d.line == e.line);
            let roles: &[&str] = if e.step().is_none() {
                &["var"]
            } else if failed {
                &[
                    "write",
                    "commit",
                    "read",
                    "yield",
                    "ensures",
                    "enabled",
                    "invariant",
                    "action",
                ]
            } else {
                &["commit", "action", "ensures"]
            };
            let values: BTreeMap<_, _> = e.state.iter().map(|(k, v)| (k, v.text())).collect();
            steps.push(json!({"action":key,"branch":e.id.as_ref().and_then(|id|id.text().parse::<usize>().ok()),"roles":roles,"text":format!("{key}{} · log {} line {}",e.id.as_ref().map(|id|format!(" [{}]",id.text())).unwrap_or_default(),e.file+1,e.line),"values":values,"failed":failed}));
        }
        traces.push(json!({"status":status,"message":format!("{} · {}",name.as_deref().unwrap_or("Observed run"),r.trace.failure.as_deref().unwrap_or("All observed events conform")),"steps":steps}));
    }
    report.save(out, json!(traces))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replay_prioritizes_the_relevant_source_site() {
        for (label, primary) in [
            ("guard", "guard"),
            ("early-refusal", "guard"),
            ("refusal-after-write", "return"),
            ("account-open-guard", "open-guard"),
            ("account-close-guard", "close-guard"),
            ("account-open", "insert"),
            ("account-close", "delete"),
            ("dynamic-transfer", "dynamic-credit"),
            ("dynamic-reopen", "presence-only"),
            ("dynamic-interference", "source-lookup"),
            ("alias-update", "route"),
            ("helper-range", "helper"),
            ("update", "helper"),
            ("initial-domain", "invariant"),
            ("interference-guard", "guard"),
            ("interference-update", "write"),
            ("interference-initial", "write"),
            ("unknown", "action"),
        ] {
            assert_eq!(roles(label).first(), Some(&primary), "{label}");
        }
        assert_eq!(position("x\n🏦!", 6), (2, 2));
    }

    #[test]
    fn witness_selects_the_teller_and_the_field_that_diverged() {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../libs/go/examples/bank/bank.go");
        let project = qedo_checker::conform::project::load(&file, Some("Bank")).unwrap();
        let mut report = Report::new(&project, Some("Racy"));
        let key = "Teller.transfer";
        let site = |role, branch, field| Site {
            role,
            branch,
            field,
            file: 0,
            range: 0..1,
        };
        let clause = |role, needle: &str| {
            let start = project.source.find(needle).unwrap();
            Site {
                range: start..start + needle.len(),
                ..site(role, None, None)
            }
        };
        let sites = [
            site("action", None, None),
            clause("enabled", "// @qedo.enabled alice"),
            clause("ensures", "// @qedo.ensures alice"),
            clause("ensures", "// @qedo.ensures bob"),
            site("call", Some(2), Some(0)),
            site("call", Some(2), Some(1)),
            site("helper", Some(1), Some(1)),
            site("helper", Some(2), Some(0)),
            site("helper", Some(2), Some(1)),
            site("write", Some(2), Some(0)),
            site("write", Some(2), Some(1)),
        ];
        let diff = "(expected_alice 10)(actual_alice 10)(expected_bob 20)(actual_bob 10)";
        for (extra, helpers) in [
            ("(dispatch_teller 2)", 1),
            ("(dispatch_teller 2)(peer_bob 10)", 2),
            ("", 3),
        ] {
            report.add(key, &sites);
            report.prioritize(key, &format!("{diff}{extra}"));
            let chosen = &report.sites[key];
            assert_eq!(
                chosen.iter().filter(|s| s.role == "helper").count(),
                helpers
            );
            assert!(chosen.iter().any(|s| s.role == "action"));
            assert_eq!(chosen[0].role, "ensures");
            assert_eq!(
                &project.source[chosen[0].range.clone()],
                "// @qedo.ensures bob"
            );
            for (s, role) in chosen[1..4].iter().zip(["call", "helper", "write"]) {
                assert_eq!((s.role, s.field), (role, Some(1)));
            }
            assert_eq!(chosen.iter().filter(|s| s.role == "write").count(), 2);
            assert_eq!(
                chosen.iter().find(|s| s.role == "write").unwrap().field,
                Some(1)
            );
            if !extra.is_empty() {
                assert!(!chosen.iter().any(|s| s.branch == Some(1)));
                assert!(chosen
                    .iter()
                    .any(|s| s.role == "helper" && s.branch == Some(2) && s.field == Some(1)));
            }
        }
    }

    #[test]
    fn proof_replay_preserves_witness_values_titles_and_frame_order() {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../libs/go/examples/bank/bank.go");
        let project = qedo_checker::conform::project::load(&file, Some("Bank")).unwrap();
        let report = Report::new(&project, Some("Locked"));
        let file = std::env::temp_dir().join(format!("qedo-frames-{}.json", std::process::id()));
        let frames = |label: &str, status: &str, details: &str| {
            report
                .proof(
                    file.to_str().unwrap(),
                    "Teller.transfer",
                    status,
                    label,
                    details,
                    "scope",
                )
                .unwrap();
            let json: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
            std::fs::remove_file(&file).unwrap();
            assert_eq!(json["runs"][0]["status"], status);
            json["runs"][0]["steps"].as_array().unwrap().clone()
        };
        let witness = "((pre_n 30)(expected_n 10)(actual_n (- 5))(dispatch_teller 2))";
        for (label, title, states) in [
            ("guard", "disagrees", vec![30]),
            ("early-refusal", "refused", vec![30]),
            ("refusal-after-write", "reported failure", vec![30]),
            ("account-open-guard", "wrong account IDs", vec![30, 10, -5]),
            ("account-close-guard", "ineligible", vec![30, 10, -5]),
            ("account-open", "insert a fresh", vec![30, 10, -5]),
            ("account-close", "remove only", vec![30, 10, -5]),
            ("alias-update", "wrong balance", vec![30, 10, -5]),
            ("update", "violates the contract", vec![30, 10, -5]),
            ("interference-initial", "Lost update", vec![30, 20, 10, -5]),
            ("interference-update", "Lost update", vec![30, 20, 10, -5]),
            ("interference-guard", "interference-guard", vec![30, 20, 30]),
            ("dynamic-transfer", "requested debit", vec![30, 20, 10, -5]),
            (
                "dynamic-reopen",
                "replacement account",
                vec![30, 20, 10, -5],
            ),
            (
                "dynamic-interference",
                "invalid account",
                vec![30, 20, 10, -5],
            ),
        ] {
            let details = if states.contains(&20) {
                format!("{witness} (peer_n 20)")
            } else {
                witness.to_string()
            };
            let steps = frames(label, "COUNTEREXAMPLE", &details);
            check_frame_order(&steps, label, title, &states);
        }
        let success = frames("action", "PROVED", "");
        assert_eq!(success[0]["text"], "All proof obligations passed");
        assert!(integers("(n (-))").is_err());
        assert!(integers("(n)").is_err());
        assert!(integers("(n foo)").is_err());
    }

    fn check_frame_order(steps: &[Value], label: &str, title: &str, states: &[i32]) {
        assert_eq!(steps.len(), states.len(), "{label}");
        for (step, &n) in steps.iter().zip(states) {
            assert_eq!(step["values"]["n"], n, "{label}");
            assert_eq!(step["expected"], n == 10);
        }
        let text = steps.last().unwrap()["text"].as_str().unwrap();
        assert!(text.contains(title), "{text}");
        assert_eq!(
            text.starts_with("Teller 2"),
            matches!(
                label,
                "update" | "alias-update" | "interference-initial" | "interference-update"
            )
        );
        if label.starts_with("dynamic-") {
            assert_eq!(
                steps[1]["text"].as_str().unwrap().contains("reopened"),
                label == "dynamic-reopen"
            );
        }
        if label.starts_with("account-") {
            assert_eq!(
                steps[1]["roles"][0],
                if label.starts_with("account-close") {
                    "close-guard"
                } else {
                    "open-guard"
                }
            );
        }
    }
}
