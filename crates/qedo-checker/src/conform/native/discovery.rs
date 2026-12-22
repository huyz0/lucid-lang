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

/// Where a type declares each of its methods.
type Methods = BTreeMap<String, Vec<usize>>;

/// What the files say, so that a plan with many actions parses each file once.
#[derive(Default)]
struct Seen {
    packages: BTreeMap<(PathBuf, String), bool>,
    hosts: BTreeMap<(PathBuf, String), Option<Methods>>,
}

impl Seen {
    fn in_package(&mut self, at: &dyn Sources, file: &Path, name: &str) -> Result<bool, String> {
        let key = (file.to_owned(), name.to_owned());
        if let Some(&answer) = self.packages.get(&key) {
            return Ok(answer);
        }
        let answer = matches_package(at, file, name)?;
        self.packages.insert(key, answer);
        Ok(answer)
    }

    fn methods(
        &mut self,
        at: &dyn Sources,
        file: &Path,
        host: &str,
    ) -> Result<Option<&Methods>, String> {
        let key = (file.to_owned(), host.to_owned());
        if !self.hosts.contains_key(&key) {
            let src = at.read(file)?;
            let lang = ext(file);
            // Most files of a folder say nothing about the type. Parsing is slow.
            let found = if src.contains(host) {
                declarations(lang, &src, host)
                    .and_then(|found| match found {
                        None => struct_methods(lang, &src, host),
                        found => Ok(found),
                    })
                    .map_err(|e| format!("{}: {e}", file.display()))?
            } else {
                None
            };
            let owned = found.map(|all| all.into_iter().map(|(k, v)| (k.to_owned(), v)).collect());
            self.hosts.insert(key.clone(), owned);
        }
        Ok(self.hosts[&key].as_ref())
    }
}

fn require(methods: &Methods, host: &str, name: &str) -> Result<usize, String> {
    match methods.get(name).map(Vec::as_slice) {
        Some([offset]) => Ok(*offset),
        None => Err(format!("missing method {host}.{name}")),
        _ => Err(format!("ambiguous method {host}.{name}")),
    }
}

/// Resolve a single declaration. Search only its effective local roots.
/// A duplicate type requires disambiguation even if only one has the method.
pub fn resolve(key: &str, t: &mut Target) -> Result<(), String> {
    resolve_in(&Disk, key, t, &mut Seen::default())
}

/// [`resolve`], with files from elsewhere than the disk.
fn resolve_in(at: &dyn Sources, key: &str, t: &mut Target, seen: &mut Seen) -> Result<(), String> {
    let (namespace, host) = match t.host.rsplit_once('.') {
        Some((pkg, name)) => (Some(pkg), name),
        None => (None, t.host.as_str()),
    };
    at.expect(&t.files)?;
    let mut matched: Option<(&Path, _)> = None;
    for file in &t.files {
        if let Some(pkg) = namespace {
            if !seen.in_package(at, file, pkg)? {
                continue;
            }
        }
        let Some(methods) = seen.methods(at, file, host)? else {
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
        let go = ext(file) == "go";
        let method = conventional(t.method.as_deref(), key.rsplit('.').next().unwrap(), go);
        let result = (|| {
            let offset = require(methods, host, &method)?;
            let api = |binding: &Option<String>, default: &str| -> Result<_, String> {
                let name = conventional(binding.as_deref(), default, go);
                if binding.is_some() || methods.contains_key(name.as_str()) {
                    require(methods, host, &name)?;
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

impl Bindings {
    /// Finds the method of every action, and says why for those without one.
    pub fn resolve_each(&mut self, at: &dyn Sources) -> Vec<(String, Result<(), String>)> {
        let mut used = BTreeSet::new();
        let mut seen = Seen::default();
        self.actions
            .iter_mut()
            .map(|(key, t)| {
                let result = resolve_in(at, key, t, &mut seen).and_then(|()| {
                    if used.insert((t.files[0].clone(), t.definition)) {
                        Ok(())
                    } else {
                        Err(format!("ambiguous action mapping for {key}"))
                    }
                });
                (key.clone(), result)
            })
            .collect()
    }
}

pub fn discover_bindings(path: &Path, model: &Model) -> Result<Bindings, String> {
    let mut plan = bindings(path, model)?;
    for (_, result) in plan.resolve_each(&Disk) {
        result?;
    }
    Ok(plan)
}
