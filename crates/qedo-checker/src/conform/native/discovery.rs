use super::{
    super::attach::{declarations, struct_methods},
    *,
};

fn conventional(explicit: Option<&str>, default: &str, go: bool) -> String {
    if let Some(name) = explicit {
        return name.to_owned();
    }
    let mut name = default.to_owned();
    if go {
        if let Some(first) = name.get_mut(..1) {
            first.make_ascii_uppercase();
        }
    }
    name
}

fn require(methods: &BTreeMap<&str, Vec<usize>>, host: &str, name: &str) -> Result<usize, String> {
    match methods.get(name).map(Vec::as_slice) {
        Some([offset]) => Ok(*offset),
        None => Err(format!("missing method {host}.{name}")),
        _ => Err(format!("ambiguous method {host}.{name}")),
    }
}

/// Resolve a single declaration. Search only its effective local roots.
/// A duplicate type requires disambiguation even if only one has the method.
pub fn resolve(key: &str, t: &mut Target) -> Result<(), String> {
    let (namespace, host) = match t.host.rsplit_once('.') {
        Some((pkg, name)) => (Some(pkg), name),
        None => (None, t.host.as_str()),
    };
    let mut matched: Option<(&Path, _)> = None;
    for file in &t.files {
        if let Some(pkg) = namespace {
            if !matches_package(file, pkg)? {
                continue;
            }
        }
        let src = fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let lang = ext(file);
        let found = declarations(lang, &src, host)
            .and_then(|found| match found {
                None => struct_methods(lang, &src, host),
                found => Ok(found),
            })
            .map_err(|e| format!("{}: {e}", file.display()))?;
        let Some(methods) = found else {
            continue;
        };
        if let Some((other, _)) = &matched {
            return Err(format!(
                "ambiguous host {} in {} and {}",
                t.host,
                Path::display(other),
                file.display()
            ));
        }
        let go = lang == "go";
        let method = conventional(t.method.as_deref(), key.rsplit('.').next().unwrap(), go);
        let result = (|| {
            let offset = require(&methods, host, &method)?;
            let api = |binding: &Option<String>, default: &str| -> Result<_, String> {
                let name = conventional(binding.as_deref(), default, go);
                if binding.is_some() || methods.contains_key(name.as_str()) {
                    require(&methods, host, &name)?;
                    Ok(Some(name))
                } else {
                    Ok(None)
                }
            };
            Ok::<_, String>((
                method,
                offset,
                api(&t.reset, "reset")?,
                api(&t.observe, "observe")?,
            ))
        })();
        matched = Some((file.as_path(), result));
    }
    let (file, result) = matched.ok_or_else(|| format!("missing host {} for {key}", t.host))?;
    let (method, offset, reset, observe) = result?;
    t.reset = reset;
    t.observe = observe;
    t.method = Some(method);
    t.definition = Some(offset);
    t.files = vec![file.to_owned()];
    Ok(())
}

pub fn discover_bindings(path: &Path, model: &Model) -> Result<Bindings, String> {
    let mut plan = bindings(path, model)?;
    let mut used = BTreeSet::new();
    for (key, t) in &mut plan.actions {
        resolve(key, t)?;
        if !used.insert((t.files[0].clone(), t.definition)) {
            return Err(format!("ambiguous action mapping for {key}"));
        }
    }
    Ok(plan)
}
