//! Reads the variables of a model from the fields and getters of a type, for one
//! without a method that gives all of them.
use super::super::host::{Host, Member};
use crate::ty::Ty;

/// Go: a missing list is empty.
const LISTED: &str = "
// listed$Host gives an empty list for nil.
func listed$Host[T any](all []T) []any {
	list := make([]any, 0, len(all))
	for _, one := range all {
		list = append(list, one)
	}
	return list
}
";
/// Go: a map can stand for a set.
const KEYS: &str = "
// keys$Host gives the members of a set that is a map.
func keys$Host[K comparable, V any](all map[K]V, in func(V) bool) []any {
	list := make([]any, 0, len(all))
	for key, value := range all {
		if in(value) {
			list = append(list, key)
		}
	}
	return list
}
";
const MAPPED: &str = "
// mapped$Host gives an empty map for nil.
func mapped$Host[K comparable, V any](all map[K]V) map[K]V {
	if all == nil {
		return map[K]V{}
	}
	return all
}
";

/// How the adapter reads a variable.
pub(super) struct Read {
    /// The expression.
    pub value: String,
    /// Go: a function that the expression needs.
    pub helper: Option<&'static str>,
    /// Java: the expression needs `checked`.
    pub throws: bool,
}

pub(super) fn read(
    lang: &str,
    host: &Host,
    variable: &str,
    member: Option<&str>,
    ty: &Ty,
    taken: &[&str],
) -> Result<Read, String> {
    let found = host.member(lang, member.unwrap_or(variable), member.is_some(), taken)?;
    let on = match lang {
        "go" => "a.target",
        "rs" => "self.0",
        "ts" => "this.target",
        _ => "target",
    };
    let mut throws = false;
    let (value, of) = match &found {
        // Only TypeScript, where a test can look at a private field in this way.
        Member::Field {
            name,
            private: true,
            ty,
        } => (format!("{on}[{name:?}]"), ty),
        Member::Field { name, ty, .. } => (format!("{on}.{name}"), ty),
        Member::Getter {
            name,
            throws: true,
            ty,
        } => {
            throws = true;
            (format!("checked(() -> {on}.{name}())"), ty)
        }
        Member::Getter { name, ty, .. } => (format!("{on}.{name}()"), ty),
    };
    let set = matches!(ty, Ty::Set(_));
    let (value, helper) = match lang {
        "go" if of.strip_prefix('*').unwrap_or(of).starts_with("atomic.") => {
            (format!("{value}.Load()"), None)
        }
        "go" if of.starts_with("[]") && (set || matches!(ty, Ty::List(..))) => {
            (format!("listed$Host({value})"), Some(LISTED))
        }
        "go" if of.starts_with("map[") && set && of.ends_with("]struct{}") => (
            format!("keys$Host({value}, func(struct{{}}) bool {{ return true }})"),
            Some(KEYS),
        ),
        "go" if of.starts_with("map[") && set && of.ends_with("]bool") => (
            format!("keys$Host({value}, func(in bool) bool {{ return in }})"),
            Some(KEYS),
        ),
        "go" if of.starts_with("map[") && matches!(ty, Ty::Map(..)) => {
            (format!("mapped$Host({value})"), Some(MAPPED))
        }
        _ => (value, None),
    };
    Ok(Read {
        value,
        helper,
        throws,
    })
}
