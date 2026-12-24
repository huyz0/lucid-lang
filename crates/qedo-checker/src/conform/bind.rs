//! Source-comment bindings. No host expressions are interpolated into templates.
use super::host::{Call, From, Gives, Host, Kind, Method, Param};
use super::testgen::{different_names, parameters};
use super::verify::short_name;
use crate::ir::{Model, Unit, UnitKind};
use crate::ty::Ty;
use crate::value::Value;
use std::collections::{BTreeMap, BTreeSet};

mod arguments;
use arguments::{Argument, Source};

pub(super) fn ident(s: &str) -> bool {
    !s.is_empty()
        && !s.as_bytes()[0].is_ascii_digit()
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

#[derive(Default)]
pub(super) struct Contract<'a> {
    host: &'a str,
    reset: &'a str,
    pub(super) observe: &'a str,
    pub(super) state: Vec<&'a str>,
    pub(super) actions: BTreeMap<&'a str, &'a str>,
    package: &'a str,
    getters: Vec<&'a str>,
}

pub(super) fn parse<'a>(model: &Model, source: &'a str) -> Result<Contract<'a>, String> {
    parse_contract(model, source, false)
}

pub(super) fn parse_contract<'a>(
    model: &Model,
    source: &'a str,
    direct: bool,
) -> Result<Contract<'a>, String> {
    if let Some(slot) = model.slots.iter().find(|s| s.name.contains('.')) {
        return Err(format!(
            "code cannot be bound to {}, which is in a module: declare the variable in this model \
             and give it to the module using `with`",
            slot.name
        ));
    }
    let mut c = Contract::default();
    for (i, line) in source.lines().enumerate() {
        let Some(body) = line.trim().strip_prefix("// @qedo.") else {
            continue;
        };
        let parts: Vec<_> = body.split_whitespace().collect();
        let invalid = || format!("line {}: invalid or duplicate directive: {body}", i + 1);
        match parts.as_slice() {
            ["default" | "include" | "part" | "yield" | "commit" | "var" | "actor" | "enabled"
            | "ensures" | "unchanged" | "done" | "invariant" | "possible", ..] => continue,
            ["model", name, host] if c.host.is_empty() && ident(host) => {
                if *name != word(&model.name) {
                    return Err(format!("line {}: expected model {}", i + 1, model.name));
                }
                c.host = host;
            }
            ["package", p] if c.package.is_empty() && p.split('.').all(ident) => c.package = p,
            ["state", vars @ ..]
                if c.state.is_empty() && !vars.is_empty() && vars.iter().all(|v| ident(v)) =>
            {
                c.state = vars.to_vec()
            }
            ["reset", method] if c.reset.is_empty() && ident(method) => c.reset = method,
            ["observe", method, getters @ ..]
                if c.observe.is_empty() && ident(method) && getters.iter().all(|v| ident(v)) =>
            {
                c.observe = method;
                c.getters = getters.to_vec();
            }
            ["action", key, method] if ident(method) && key.split('.').all(ident) => {
                if c.actions.insert(key, method).is_some() {
                    return Err(invalid());
                }
            }
            _ => return Err(invalid()),
        }
    }
    let missing_api = c.reset.is_empty() || c.observe.is_empty();
    if c.host.is_empty() || (!direct && missing_api) || c.state.is_empty() {
        return Err("required directives: model, state, reset, observe".into());
    }
    let names: BTreeSet<_> = model.slots.iter().map(|s| s.name.as_str()).collect();
    if c.state.len() != names.len() || c.state.iter().copied().collect::<BTreeSet<_>>() != names {
        return Err(format!("state must list each of {names:?} exactly once"));
    }
    for slot in &model.slots {
        let (lo, hi) = match slot.ty {
            Ty::Bool => continue,
            Ty::Int => model.settings.int_bound,
            Ty::Range(lo, hi) => (lo, hi),
            _ => return Err(format!("{}: expected integer or boolean state", slot.name)),
        };
        if i32::try_from(lo).is_err() || i32::try_from(hi).is_err() {
            return Err(format!(
                "{}: portable bindings require signed 32-bit ranges",
                slot.name
            ));
        }
    }
    Ok(c)
}

/// The model's name as one word, for names such as `Cookie jar`.
pub(super) fn word(name: &str) -> String {
    let part = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let word = name.replace(|c| !part(c), "_");
    if word.starts_with(|c: char| c.is_ascii_digit()) {
        return format!("_{word}");
    }
    word
}

/// Produce a native Adapter. The host compiler checks its calls against the implementation.
pub fn generate(m: &Model, lang: &str, source: &str) -> Result<String, String> {
    generate_for(m, lang, source, &[source])
}

/// [`generate`], for a type that one of the files in `code` declares.
pub fn generate_for(m: &Model, lang: &str, source: &str, code: &[&str]) -> Result<String, String> {
    #[cfg(not(target_family = "wasm"))]
    let source = &source[super::project::scope(lang, source, &word(&m.name))?];
    let mut c = parse(m, source)?;
    #[cfg(any(not(target_family = "wasm"), feature = "sources"))]
    let host = Host::find(lang, code, c.host)?;
    // There are no parsers here.
    #[cfg(all(target_family = "wasm", not(feature = "sources")))]
    let (host, _) = (None::<Host>, code);
    let shown = host.is_some();
    let host = host.unwrap_or_default();
    if host.generic && lang != "java" {
        return Err(format!(
            "{} has type or lifetime parameters. Bind a type without them, such as a small one that holds it",
            c.host
        ));
    }
    if let (true, "go" | "java" | "kt", Some(name)) = (c.package.is_empty(), lang, &host.package) {
        c.package = name;
    }
    const RUST_ID: &str = concat!(
        "u32::try_from(s.id.as_ref().and_then(serde_json::Value::as_u64)",
        ".ok_or(\"missing ID\")?).map_err(|_| \"invalid ID\")?"
    );
    let (template, id) = match lang {
        "java" => (include_str!("bind/java.txt"), "s.intId()"),
        "kt" => (include_str!("bind/kt.txt"), "s.intId()"),
        "go" => (include_str!("bind/go.txt"), "s.IntID()"),
        "rs" => (include_str!("bind/rs.txt"), RUST_ID),
        "ts" => (include_str!("bind/ts.txt"), "s.id as number"),
        _ => return Err("expected .java, .kt, .go, .rs or .ts".into()),
    };
    if matches!(lang, "go" | "ts") && !ident(c.package) {
        return Err("Go and TypeScript require @qedo.package".into());
    }
    if !c.getters.is_empty() && (lang != "java" || c.getters.len() != c.state.len()) {
        return Err("snapshot getters require one Java getter per variable".into());
    }
    let actions = action_ids(m)?;
    if actions.is_empty()
        || actions
            .keys()
            .map(String::as_str)
            .ne(c.actions.keys().copied())
    {
        return Err(format!(
            "expected actions {:?}, found {:?}",
            actions.keys(),
            c.actions.keys()
        ));
    }
    let mut state = Vec::new();
    for name in &c.state {
        let slot = m.slots.iter().find(|s| s.name == **name);
        let (kind, range) = match slot.expect("validated state name").ty {
            Ty::Bool => (Kind::Bool, (0, 1)),
            Ty::Range(lo, hi) => (Kind::Int, (lo, hi)),
            _ => (Kind::Int, m.settings.int_bound),
        };
        state.push(Argument {
            name: (*name).to_owned(),
            kind,
            range,
        });
    }
    let kinds: Vec<_> = state.iter().map(|a| (a.name.clone(), a.kind)).collect();
    let init =
        |i: usize, param: Option<&Param>| arguments::read(lang, Source::State, &state[i], param);
    let (resets, given) = host
        .start(c.reset, &kinds, &|i, param| init(i, Some(param)).is_ok())
        .map_err(|e| format!("{}.{} {e}", c.host, c.reset))?;
    let init: Result<Vec<_>, _> = given.iter().map(|(i, param)| init(*i, *param)).collect();
    let init = init.map_err(|e| format!("{}.{} {e}", c.host, c.reset))?;
    let observes = host.meant(c.observe, &[]);
    if observes.iter().any(|method| method.changes) {
        return Err(format!(
            "{}.{} takes `&mut self`, but observing must not change the code. Take `&self`",
            c.host, c.observe
        ));
    }
    for (name, methods) in [(c.reset, &resets), (c.observe, &observes)] {
        let waits = methods.iter().any(|m| m.gives == Gives::Async);
        if waits {
            return Err(format!(
                "{}.{name} is asynchronous. Bind a small method that waits for its result",
                c.host
            ));
        }
    }
    let mut dispatch = Vec::new();
    let mut attempts = false;
    let mut throws = false;
    let mut takes_arguments = false;
    let mut context = false;
    for (key, counted) in actions {
        let given = arguments(m, &key)?;
        // Actors and parameters of a module have its name before their own.
        let own = |name: &str| name.rsplit('.').next().unwrap_or(name).to_owned();
        let kinds: Vec<_> = given.iter().map(|a| (own(&a.name), a.kind)).collect();
        let owner = key.rsplit_once('.').map(|(owner, _)| owner);
        let actor = owner.and_then(|owner| owner.rsplit('.').next());
        let call = Call {
            actor: actor.filter(|_| counted),
            args: &kinds,
        };
        takes_arguments |= !given.is_empty();
        let method = c.actions[key.as_str()];
        // The files do not show every method. The adapters of Kotlin and TypeScript
        // can look at the result. In the other languages compilers find a wrong guess.
        let unknown = match lang {
            "ts" | "kt" => Gives::Undeclared,
            _ => Gives::Bool,
        };
        let copies = m
            .actors
            .iter()
            .find(|a| counted && Some(a.name.as_str()) == owner);
        let copies = copies.map_or(0, |a| a.copies);
        let read = |from: From, param: Option<&Param>| match from {
            From::Context => Ok("context.Background()".to_owned()),
            From::Actor => arguments::number(lang, id, copies, param),
            From::Argument(i) => arguments::read(lang, Source::Argument, &given[i], param),
        };
        let (declared, passed) = match host
            .method(method, &call, &|from, param| {
                read(from, Some(param)).is_ok()
            })
            .map_err(|e| format!("{key}: {}{e}", c.host))?
        {
            Some((declared, passed)) => (Some(declared), passed),
            None => (
                None,
                call.in_order()
                    .into_iter()
                    .map(|from| (from, None))
                    .collect(),
            ),
        };
        let mut args = Vec::new();
        for (from, param) in &passed {
            let arg = read(*from, *param);
            args.push(arg.map_err(|e| format!("{key}: {}.{method} {e}", c.host))?);
            context |= *from == From::Context;
        }
        let mut notes: Vec<_> = passed
            .iter()
            .filter_map(|(from, param)| call.guess(*from, (*param)?))
            .collect();
        if let Some(actor) = call.actor {
            if passed.iter().all(|p| p.0 != From::Actor) {
                notes.push(format!("{method} does not take the number of the {actor}."));
            }
        }
        let nameless = passed
            .iter()
            .filter(|(from, param)| *from != From::Context && param.is_none_or(Param::blank));
        if nameless.count() > 1 {
            let missing = if declared.is_some_and(Method::shows_parameters) {
                "have no names"
            } else {
                "were not found"
            };
            notes.push(format!(
                "The parameters of {method} {missing}, so its arguments are in the order of the model."
            ));
        }
        let gives = declared.map_or(unknown, |method| method.gives.clone());
        let problem = match &gives {
            Gives::Other(ty) => format!(
                "returns {ty}, which does not say whether the code refused. \
                 Return true or false{}, or bind a small method that does",
                match lang {
                    "go" => " or an error",
                    "rs" => ", a Result or an Option",
                    _ => "",
                }
            ),
            Gives::Async => {
                "is asynchronous. Bind a small method that waits for its result".to_owned()
            }
            _ => String::new(),
        };
        if !problem.is_empty() {
            return Err(format!("{key}: {}.{method} {problem}", c.host));
        }
        throws |= declared.is_some_and(|method| method.throws);
        attempts |= gives != Gives::Bool;
        for note in notes {
            let tabs = match lang {
                "go" => "\t",
                "java" | "ts" => "      ",
                _ => "            ",
            };
            dispatch.push(format!("{tabs}// {note}"));
        }
        dispatch.push(take(lang, &gives, &format!("{key:?}"), method, &args));
    }
    let mut vars = Vec::new();
    let mut fields = Vec::new();
    for (i, name) in c.state.iter().enumerate() {
        let k = format!("{name:?}");
        let v = format!("v{i}");
        fields.push(match lang {
            "java" if !c.getters.is_empty() => {
                format!("values.put({k}, snapshot.{}());", c.getters[i])
            }
            "java" => format!("values.put({k}, snapshot[{i}]);"),
            "kt" => format!("{k} to {v}"),
            "rs" => format!("values.insert({k}.into(), serde_json::json!({v}));"),
            "ts" => format!("[{k}]: {v}"),
            _ => format!("{k}: {v}"),
        });
        vars.push(v);
    }
    let mut pattern = vars.join(", ");
    if vars.len() > 1 || lang == "ts" {
        pattern = match lang {
            "kt" | "rs" => format!("({pattern})"),
            "ts" => format!("[{pattern}]"),
            _ => pattern,
        };
    }
    let package = match lang {
        "java" if !c.package.is_empty() => format!("package {};\n\n", c.package),
        "kt" | "go" if !c.package.is_empty() => format!("package {}\n\n", c.package),
        _ => String::new(),
    };
    let note = if lang == "rs" && !shown {
        format!(
            "// {0} is not declared in the file with the comments, so it is taken for a trait.\n\
             // For a struct or enum, put the comments in the file that declares it.\n",
            c.host
        )
    } else {
        String::new()
    };
    let holder = match (lang, host.is_struct) {
        ("go", true) => format!("*{}", c.host),
        ("rs", false) => format!("Box<dyn {}>", c.host),
        _ => c.host.to_owned(),
    };
    // Java: `reset` and `observe` of an adapter cannot throw every exception.
    let checked = |methods: &[&Method]| methods.iter().any(|m| m.throws);
    let with = |methods: &[&Method]| {
        if methods.iter().any(|m| m.takes_context()) {
            vec!["context.Background()".to_owned()]
        } else {
            Vec::new()
        }
    };
    let (first, look) = (with(&resets), with(&observes));
    context |= !first.is_empty() || !look.is_empty();
    let init = [first, init].concat();
    let look = look.join(", ");
    let mut start = format!("target.{}({})", c.reset, init.join(", "));
    // An error of `reset` must not get lost.
    let fails = resets.first().and_then(|m| m.fails);
    if resets.iter().any(|m| m.fails != fails) {
        return Err(format!(
            "{} has several methods called {} with different results. \
             Bind a small method with a name of its own",
            c.host, c.reset
        ));
    }
    match (lang, fails) {
        ("go", Some(values)) => {
            let unused = "_, ".repeat(values);
            start = format!("if {unused}err := a.{start}; err != nil {{\n\t\tpanic(err)\n\t}}");
        }
        ("go", _) => start = format!("a.{start}"),
        ("rs", Some(_)) => {
            start = format!(
                "assert!(self.0.{}({}).is_ok(), \"reset failed\")",
                c.reset,
                init.join(", ")
            );
        }
        ("rs", _) => start = format!("self.0.{}({})", c.reset, init.join(", ")),
        _ => {}
    }
    if checked(&resets) {
        start = format!("checked(() -> {{ {start}; return true; }})");
    }
    let mut look = format!("target.{}({look})", c.observe);
    if checked(&observes) {
        look = format!("checked(() -> {look})");
    }
    let sep = match lang {
        "rs" => "\n        ",
        "java" => "\n    ",
        _ => ", ",
    };
    Ok(format!(
        "// Generated by qedo bind. Do not edit.\n{package}{note}{}",
        template
            .replace(
                "$import",
                if takes_arguments {
                    "import { arg, type Adapter, type Step } from \"@qedo/trace\";"
                } else {
                    "import type { Adapter, Step } from \"@qedo/trace\";"
                },
            )
            .replace("$holder", &holder)
            .replace("$visible", if host.internal { "internal " } else { "" })
            .replace(
                "$throws",
                if attempts || throws {
                    " throws Exception"
                } else {
                    ""
                }
            )
            .replace("$attempt", if attempts { attempt(lang) } else { "" })
            .replace(
                "$checked",
                if checked(&resets) || checked(&observes) {
                    include_str!("bind/checked.java.txt")
                } else {
                    ""
                }
            )
            .replace("$context", if context { "\t\"context\"\n" } else { "" })
            .replace("$start", &start)
            .replace("$look", &look)
            .replace("$module", c.package)
            .replace("$Host", c.host)
            .replace("$reset", c.reset)
            .replace("$observe", c.observe)
            .replace("$args", &init.join(", "))
            .replace("$pattern", &pattern)
            .replace("$fields", &fields.join(sep))
            .replace("$actions", &dispatch.join("\n"))
    ))
}

/// Calls the method of the action `k` and sets whether the code accepted it.
fn take(lang: &str, gives: &Gives, k: &str, method: &str, args: &[String]) -> String {
    let call = format!("{method}({})", args.join(", "));
    // An argument that the test does not have must not look like a refusal, so
    // it is read before the attempt.
    let names: Vec<_> = (0..args.len()).map(|i| format!("a{i}")).collect();
    let keyword = match lang {
        "java" => "var",
        "kt" => "val",
        _ => "const",
    };
    let read: String = names
        .iter()
        .zip(args)
        .map(|(name, arg)| format!("{keyword} {name} = {arg}; "))
        .collect();
    let attempted = format!("{method}({})", names.join(", "));
    let failed = "if err != nil && !s.Refuse {\n\t\t\t\
                  return fmt.Errorf(\"refused enabled action: %w\", err)\n\t\t}";
    let silent = "// The method does not say if it refused: only the state is compared.";
    let unseen = |tabs: &str, types: &[String]| {
        if types.is_empty() {
            String::new()
        } else {
            format!("{tabs}// The model does not check: {}.\n", types.join(", "))
        }
    };
    let values = match gives {
        Gives::Value(types) => types.as_slice(),
        _ => &[],
    };
    let value = !values.is_empty();
    let tabs = match lang {
        "go" => "\t\t",
        "java" | "ts" => "      ",
        _ => "            ",
    };
    let named = unseen(tabs, values);
    let go = |types: &[String]| {
        format!(
            "\tcase {k}:\n{}\t\t{}",
            unseen("\t\t", types),
            "_, ".repeat(types.len())
        )
    };
    match (lang, gives) {
        ("java", Gives::Bool) => format!("      case {k} -> target.{call};"),
        ("java", _) if args.is_empty() => {
            format!("{named}      case {k} -> attempt(s, {value}, () -> target.{call});")
        }
        ("java", _) => format!(
            "{named}      case {k} -> {{ {read}yield attempt(s, {value}, () -> target.{attempted}); }}"
        ),
        ("kt", Gives::Bool) => format!("            {k} -> target.{call}"),
        ("kt", _) if args.is_empty() => {
            format!("{named}            {k} -> attempt(s, {value}) {{ target.{call} }}")
        }
        ("kt", _) => format!(
            "{named}            {k} -> {{ {read}attempt(s, {value}) {{ target.{attempted} }} }}"
        ),
        ("rs", Gives::Bool) => format!("            {k} => self.0.{call},"),
        ("rs", Gives::Result(value)) => format!(
            "{}            {k} => self.0.{call}.is_ok(),",
            unseen("            ", value.as_slice())
        ),
        ("rs", Gives::ResultBool) => {
            format!("            {k} => matches!(self.0.{call}, Ok(true)),")
        }
        ("rs", Gives::Option(value)) => format!(
            "{}            {k} => self.0.{call}.is_some(),",
            unseen("            ", std::slice::from_ref(value))
        ),
        ("rs", _) => format!(
            "{named}            {silent}\n            {k} => {{\n                \
             self.0.{call};\n                !s.refuse\n            }}"
        ),
        ("go", Gives::Bool) => format!("\tcase {k}:\n\t\taccepted = a.target.{call}"),
        ("go", Gives::ValueBool(n)) => format!("{}accepted = a.target.{call}", go(n)),
        ("go", Gives::Error(n)) => format!(
            "{}err := a.target.{call}\n\t\t{failed}\n\t\taccepted = err == nil",
            go(n)
        ),
        ("go", Gives::BoolError(n)) => format!(
            "{}ok, err := a.target.{call}\n\t\tif ok && err != nil {{\n\t\t\t\
             return fmt.Errorf(\"accepted with an error: %w\", err)\n\t\t}}\n\t\t{failed}\n\t\t\
             accepted = ok",
            go(n)
        ),
        ("go", _) => {
            format!("\tcase {k}:\n{named}\t\t{silent}\n\t\ta.target.{call}\n\t\taccepted = !s.Refuse")
        }
        (_, Gives::Bool) => format!("      case {k}: accepted = await this.target.{call}; break;"),
        _ if args.is_empty() => format!(
            "{named}      case {k}: accepted = await attempt(s, {value}, () => this.target.{call}); break;"
        ),
        _ => format!(
            "{named}      case {k}: {{ {read}accepted = await attempt(s, {value}, () => this.target.{attempted}); break; }}"
        ),
    }
}

/// For methods without a Boolean result: the function that calls them.
fn attempt(lang: &str) -> &'static str {
    match lang {
        "java" => include_str!("bind/attempt.java.txt"),
        "kt" => include_str!("bind/attempt.kt.txt"),
        "ts" => include_str!("bind/attempt.ts.txt"),
        _ => "",
    }
}

/// The parameters of an action, in the order of the model.
fn arguments(m: &Model, key: &str) -> Result<Vec<Argument>, String> {
    let u = m
        .units
        .iter()
        .position(|unit| action_key(m, unit) == key)
        .expect("an action of the model");
    different_names(m, u)?;
    let mut found = Vec::new();
    for (name, values) in parameters(m, u) {
        let fits = |v: &Value| matches!(v, Value::Int(i) if i32::try_from(*i).is_ok());
        let kind = if values.iter().all(|v| matches!(v, Value::Bool(_))) {
            Kind::Bool
        } else if values.iter().all(fits) {
            Kind::Int
        } else {
            return Err(format!(
                "{key}: the parameter {name} must be true or false, or a whole number of 32 bits. \
                 For other values, write the adapter by hand"
            ));
        };
        let numbers = values.iter().filter_map(|v| match v {
            Value::Int(i) => Some(*i),
            _ => None,
        });
        let least = numbers.clone().min().unwrap_or_default();
        let most = numbers.max().unwrap_or_default();
        found.push(Argument {
            name: name.to_owned(),
            kind,
            range: (least, most),
        });
    }
    Ok(found)
}

/// `Teller.transfer`, or the name of a top-level action.
fn action_key(m: &Model, unit: &Unit) -> String {
    let name = short_name(m, unit);
    match unit.owner {
        Some((a, _)) => format!("{}.{name}", m.actors[a as usize].name),
        None => name,
    }
}

/// Qualified action names and whether they take a numeric actor ID.
pub fn action_ids(m: &Model) -> Result<BTreeMap<String, bool>, String> {
    let mut actions = BTreeMap::new();
    for unit in &m.units {
        if !matches!(unit.kind, UnitKind::Program { event: Some(_), .. }) {
            return Err("only ordinary actions are supported".into());
        }
        let mut counted = false;
        if let Some((a, _)) = unit.owner {
            let actor = &m.actors[a as usize];
            if actor.keys.is_some() {
                return Err("keyed actors need a custom adapter".into());
            }
            counted = !actor.single;
        }
        actions.insert(action_key(m, unit), counted);
    }
    Ok(actions)
}
