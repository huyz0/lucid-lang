//! Which field or getter of a type holds a variable of the model.
use super::call::plain;
use super::{Field, Gives, Holds, Host, Member, Method};
use std::collections::BTreeMap;

/// Whether a look at the state can call the method, and gets one value.
fn gives(method: &Method) -> bool {
    // TypeScript: a field of an unknown type may hold no function.
    let Some(params) = &method.params else {
        return false;
    };
    let context = params.iter().any(|p| p.holds == Holds::Context);
    if method.changes || method.private || method.barred || context {
        return false;
    }
    match &method.gives {
        Gives::Bool | Gives::Option(_) | Gives::Undeclared => true,
        Gives::Value(types) => types.len() == 1,
        Gives::Other(ty) => ty != "a generator",
        _ => false,
    }
}

impl Host {
    /// `exact` is a name that the binding gives. Otherwise upper case and `_`
    /// make no difference, and `getN` and `isN` are names of `n` too. Methods
    /// in `taken` are actions, which must not run for a look at the state.
    pub fn member(
        &self,
        lang: &str,
        name: &str,
        exact: bool,
        taken: &[&str],
    ) -> Result<Member, String> {
        let wanted = plain(name);
        let alike = |other: &str| !exact && plain(other.trim_start_matches('#')) == wanted;
        let getter = |method: &str| {
            ["get", "is"].iter().any(|start| {
                method
                    .split_at_checked(start.len())
                    .is_some_and(|(first, rest)| {
                        let word = rest.starts_with(|c: char| c == '_' || c.is_uppercase());
                        word && first.eq_ignore_ascii_case(start) && plain(rest) == wanted
                    })
            })
        };
        let field = |f: &Field| Member::Field {
            name: f.name.clone(),
            ty: f.ty.clone(),
            private: f.private,
        };
        let jvm = matches!(lang, "java" | "kt");
        let hidden = |f: &&Field| f.private && (jvm || f.name.starts_with('#'));
        let (closed, open): (Vec<_>, Vec<_>) = self.fields.iter().partition(hidden);
        if let Some(found) = open.iter().find(|f| f.name == name) {
            return Ok(field(found));
        }
        // Next to a private field, another one of nearly the same name can be
        // something else.
        let closed = closed.iter().find(|f| f.name == name || alike(&f.name));
        // The binding can name a private field, which then needs its getter.
        let getter = |method: &str| (!exact || closed.is_some()) && getter(method);
        let methods = |fits: &dyn Fn(&str) -> bool| {
            let mut found = BTreeMap::new();
            for (method, all) in &self.methods {
                if !fits(method) || taken.contains(&method.as_str()) {
                    continue;
                }
                for one in all.iter().filter(|one| one.takes(&[]) && gives(one)) {
                    let getter = Member::Getter {
                        name: method.clone(),
                        ty: one.value.clone(),
                        throws: one.throws,
                    };
                    found.insert(method.as_str(), getter);
                }
            }
            found
        };
        if exact {
            if let Some(named) = methods(&|method| method == name).into_values().next() {
                return Ok(named);
            }
        }
        let getters = methods(&getter);
        let near = |f: &&&Field| closed.is_none() && alike(&f.name) || getter(&f.name);
        let near: Vec<_> = open.iter().filter(near).collect();
        let public = !getters.is_empty() || near.iter().any(|f| !f.private && getter(&f.name));
        let near = near.into_iter().filter(|f| !(public && f.private));
        let mut found: BTreeMap<&str, Member> = near.map(|f| (f.name.as_str(), field(f))).collect();
        found.extend(getters);
        if found.is_empty() {
            let own = methods(&|method| method == name || alike(method));
            // `open()` can say whether something is open, or open it. Rust
            // tells by `&self`.
            if let (Some(method), false) = (own.keys().next(), exact || lang == "rs") {
                return Err(format!(
                    "has a method {method}, which may do more than return it"
                ));
            }
            found = own;
        }
        let names: Vec<_> = found.keys().copied().collect();
        if names.len() > 1 {
            return Err(format!(
                "has {}, and it is not clear which one holds it",
                names.join(" and ")
            ));
        }
        let missing = || {
            let fits =
                |method: &&String| *method == name || alike(method) || getter(method.as_str());
            if let Some(field) = closed {
                return format!("keeps {} private", field.name);
            }
            let unfit = self.methods.keys().find(fits);
            match unfit.filter(|method| !taken.contains(&method.as_str())) {
                Some(method) => format!(
                    "has {method}, but a test cannot use it: that needs a public method of the \
                     object that takes nothing, changes nothing and returns one value at once"
                ),
                None => format!("has no field or getter called {name}"),
            }
        };
        found.into_values().next().ok_or_else(missing)
    }
}
