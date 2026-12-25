//! Source-comment bindings. No host expressions are interpolated into templates.
use super::host::{Call, From, Gives, Host, Kind, Method, Param};
use super::testgen::{different_names, parameters};
use super::verify::short_name;
use crate::ir::{Actor, Model, SlotInfo, SlotInit, Unit, UnitKind};
use crate::ty::Ty;
use crate::value::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

mod arguments;
mod observe;
use arguments::{Argument, Source};

pub(super) fn ident(s: &str) -> bool {
    !s.is_empty()
        && !s.as_bytes()[0].is_ascii_digit()
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// The name of a package, or of a module of TypeScript: the name of its file,
/// such as `my-jar` or `jar.service`. [`generate_for`] knows which it must be.
pub(super) fn module(s: &str) -> bool {
    let part = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
    s.split('.').all(|p| !p.is_empty() && p.bytes().all(part))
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
    /// Variables that the type keeps under other names.
    fields: BTreeMap<&'a str, &'a str>,
    /// Variables that the tests do not compare.
    ignored: BTreeSet<&'a str>,
    /// The binding does not say in which order methods take or give them.
    unordered: bool,
}

/// The binding for an adapter. Proofs and checkpoints need more of it:
/// [`parse_contract`].
fn parse<'a>(model: &'a Model, source: &'a str) -> Result<Contract<'a>, String> {
    let mut c = directives(model, source)?;
    if c.host.is_empty() {
        return Err("required directives: model".into());
    }
    let names: BTreeSet<_> = model.slots.iter().map(|s| s.name.as_str()).collect();
    let mut named = c.ignored.iter().chain(c.fields.keys());
    if let Some(name) = named.find(|name| !names.contains(*name)) {
        return Err(format!("{name} is not one of the variables {names:?}"));
    }
    if let Some(name) = c.ignored.iter().find(|name| c.fields.contains_key(*name)) {
        return Err(format!("{name} is ignored, so it needs no field"));
    }
    if !c.observe.is_empty() && !c.fields.is_empty() {
        return Err(format!(
            "{} already gives every variable, so `field` has no use. Leave out one of them",
            c.observe
        ));
    }
    let kept: BTreeSet<_> = names.difference(&c.ignored).copied().collect();
    if kept.is_empty() {
        return Err("every variable is ignored, so the tests would compare nothing".into());
    }
    let listed: BTreeSet<_> = c.state.iter().copied().collect();
    if c.state.is_empty() {
        let all = model.slots.iter().map(|s| s.name.as_str());
        c.state = all.filter(|name| kept.contains(name)).collect();
        // With one variable left, a method can still give the others.
        c.unordered = names.len() > 1;
    } else if c.state.len() != kept.len() || listed != kept {
        return Err(format!("state must list each of {kept:?} exactly once"));
    }
    if c.unordered && !c.observe.is_empty() {
        return Err(format!(
            "{} can give several values. List the variables that it gives, in that order, \
             with `state`, or leave out `observe`",
            c.observe
        ));
    }
    Ok(c)
}

/// The binding for proofs and checkpoints. `direct` ones need no `reset` and
/// `observe`.
#[cfg(not(target_family = "wasm"))]
pub(super) fn parse_contract<'a>(
    model: &Model,
    source: &'a str,
    direct: bool,
) -> Result<Contract<'a>, String> {
    let c = directives(model, source)?;
    let missing_api = c.reset.is_empty() || c.observe.is_empty();
    if c.host.is_empty() || (!direct && missing_api) || c.state.is_empty() {
        return Err("required directives: model, state, reset, observe".into());
    }
    if let Some(name) = c.ignored.first() {
        return Err(format!(
            "{name} is ignored, which only generated tests can do. This command needs every variable"
        ));
    }
    if let Some(name) = c.fields.keys().next() {
        return Err(format!(
            "{name} has a `field`, which only generated tests can read. \
             For this command, give both the same name or use annotations in the model"
        ));
    }
    let names: BTreeSet<_> = model.slots.iter().map(|s| s.name.as_str()).collect();
    if c.state.len() != names.len() || c.state.iter().copied().collect::<BTreeSet<_>>() != names {
        return Err(format!("state must list each of {names:?} exactly once"));
    }
    for slot in &model.slots {
        whole(model, slot).map_err(|e| format!("{}: {e}", slot.name))?;
    }
    Ok(c)
}

/// The kind of a variable that every language can take as an argument, and its
/// smallest and largest number.
fn whole(model: &Model, slot: &SlotInfo) -> Result<(Kind, (i64, i64)), String> {
    let (lo, hi) = match slot.ty {
        Ty::Bool => return Ok((Kind::Bool, (0, 1))),
        Ty::Int => model.settings.int_bound,
        Ty::Range(lo, hi) => (lo, hi),
        _ => return Err("expected integer or boolean state".into()),
    };
    if i32::try_from(lo).is_err() || i32::try_from(hi).is_err() {
        return Err("portable bindings require signed 32-bit ranges".into());
    }
    Ok((Kind::Int, (lo, hi)))
}

/// Checks that every variable is one of the model itself.
pub(super) fn variables(model: &Model) -> Result<(), String> {
    let owned = |s: &&SlotInfo| matches!(s.init, SlotInit::Var(_, Some(_)));
    if let Some(slot) = model.slots.iter().find(owned) {
        return Err(format!(
            "code cannot be bound to {}, a variable of an actor: a test compares one object with \
             the variables of the model itself. Declare it there, as a map if the actor has \
             several copies",
            slot.name
        ));
    }
    if let Some(slot) = model.slots.iter().find(|s| s.name.contains('.')) {
        return Err(format!(
            "code cannot be bound to {}, which is in a module: declare the variable in this model \
             and give it to the module using `with`",
            slot.name
        ));
    }
    Ok(())
}

fn directives<'a>(model: &Model, source: &'a str) -> Result<Contract<'a>, String> {
    variables(model)?;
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
            ["package", p] if c.package.is_empty() && module(p) => c.package = p,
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
            ["field", name, member]
                if ident(name) && ident(member) && !c.fields.contains_key(name) =>
            {
                c.fields.insert(name, member);
            }
            ["ignore", vars @ ..] if !vars.is_empty() => {
                for name in vars {
                    if !c.ignored.insert(name) {
                        return Err(invalid());
                    }
                }
            }
            ["action", key, method] if ident(method) && key.split('.').all(ident) => {
                if c.actions.insert(key, method).is_some() {
                    return Err(invalid());
                }
            }
            _ => return Err(invalid()),
        }
    }
    Ok(c)
}

/// The model's name as one word, for names such as `Cookie jar`.
pub fn word(name: &str) -> String {
    let part = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let word = name.replace(|c| !part(c), "_");
    if word.is_empty() || word.starts_with(|c: char| c.is_ascii_digit()) {
        return format!("_{word}");
    }
    word
}

/// Produce a native Adapter. The host compiler checks its calls against the implementation.
pub fn generate(m: &Model, lang: &str, source: &str) -> Result<String, String> {
    generate_for(m, lang, source, &[source], &[])
}

/// [`generate`], for a type that one of the files in `code` declares.
/// `files` are their paths, as far as they are known.
pub fn generate_for(
    m: &Model,
    lang: &str,
    source: &str,
    code: &[&str],
    files: &[&Path],
) -> Result<String, String> {
    #[cfg(not(target_family = "wasm"))]
    let source = &source[super::project::scope(lang, source, &word(&m.name))?];
    let actions = callers(m)?;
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
    // The file with the type is the module that an adapter for TypeScript imports.
    #[cfg(any(not(target_family = "wasm"), feature = "sources"))]
    let file = {
        let declares = |code| matches!(Host::find(lang, &[code], c.host), Ok(Some(_)));
        let mut found = files.iter().zip(code).filter(|(_, code)| declares(**code));
        // Of several, only the user knows which one the comments mean.
        found.next().filter(|_| found.next().is_none())
    };
    #[cfg(all(target_family = "wasm", not(feature = "sources")))]
    let (file, _) = (None::<(&&Path, &&str)>, files);
    if let (true, "ts", Some((file, _))) = (c.package.is_empty(), lang, file) {
        let stem = file.file_stem().and_then(|name| name.to_str());
        c.package = stem.filter(|name| module(name)).ok_or_else(|| {
            format!(
                "an adapter cannot import a file called {}. Use only letters, digits, `_`, `-` \
                 and `.` in its name",
                file.display()
            )
        })?;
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
    if c.package.is_empty() && matches!(lang, "go" | "ts") {
        let (what, example) = match lang {
            "go" => ("package", "jar"),
            _ => ("module", "jar` for the file `jar.ts"),
        };
        return Err(format!(
            "the {what} of {} is not known. Name it with `// @qedo.package {example}` in the \
             code, or with `package:` in a mapping file",
            c.host
        ));
    }
    let named = match lang {
        "go" => ident(c.package),
        "java" | "kt" => c.package.is_empty() || c.package.split('.').all(ident),
        _ => true,
    };
    if !named {
        return Err(format!("{} is not the name of a package", c.package));
    }
    if !c.getters.is_empty() && (lang != "java" || c.getters.len() != c.state.len()) {
        return Err("snapshot getters require one Java getter per variable".into());
    }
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
    let (resets, init) = start(m, lang, &c, &host)?;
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
    for (key, copy) in actions {
        let given = arguments(m, &key)?;
        // Actors and parameters of a module have its name before their own.
        let own = |name: &str| name.rsplit('.').next().unwrap_or(name).to_owned();
        let kinds: Vec<_> = given.iter().map(|a| (own(&a.name), a.kind)).collect();
        let owner = key.rsplit_once('.').map(|(owner, _)| owner);
        let actor = owner.and_then(|owner| owner.rsplit('.').next());
        let call = Call {
            actor: actor.filter(|_| copy.is_some()),
            copy: copy.as_ref().map_or(Kind::Int, |copy| copy.kind),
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
        let keyed = m
            .actors
            .iter()
            .any(|a| Some(a.name.as_str()) == owner && a.keys.is_some());
        let read = |from: From, param: Option<&Param>| match from {
            From::Context => Ok("context.Background()".to_owned()),
            From::Actor => {
                let copy = copy.as_ref().expect("an actor with copies");
                match keyed {
                    true => arguments::read(lang, Source::Copy, copy, param),
                    false => arguments::number(lang, id, copy, param),
                }
            }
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
        if call.actor.is_some() && passed.iter().all(|p| p.0 != From::Actor) {
            notes.push(format!("{method} does not take {}.", call.number()));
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
    let mut helpers = BTreeSet::new();
    let mut members = BTreeMap::new();
    let mut getters_throw = false;
    let taken: Vec<_> = c.actions.values().copied().chain([c.reset]).collect();
    for (i, name) in c.state.iter().enumerate() {
        let k = format!("{name:?}");
        let mut v = format!("v{i}");
        if c.observe.is_empty() {
            if !shown {
                return Err(format!(
                    "{} is not declared in the file with the comments, so its fields are not \
                     known. Bind a method that returns every variable (`observe`)",
                    c.host
                ));
            }
            let slot = m.slots.iter().find(|s| s.name == **name);
            let ty = &slot.expect("a variable of the model").ty;
            let member = c.fields.get(name).copied();
            let read = observe::read(lang, &host, name, member, ty, &taken).map_err(|e| {
                format!(
                    "the variable {name}: {} {e}. Add a method that returns it, name the member \
                     that holds it (`field`), bind a method that returns every variable \
                     (`observe`), or leave {name} out of the tests (`ignore`)",
                    c.host
                )
            })?;
            v = read.value.replace("$Host", c.host);
            if let Some(other) = members.insert(v.clone(), name) {
                return Err(format!(
                    "the variables {other} and {name} would both be read from one member of {}. \
                     Name another one for one of them (`field`)",
                    c.host
                ));
            }
            helpers.extend(read.helper);
            getters_throw |= read.throws;
        }
        fields.push(match lang {
            "java" if !c.getters.is_empty() => {
                format!("values.put({k}, snapshot.{}());", c.getters[i])
            }
            "java" if c.observe.is_empty() => format!("values.put({k}, {v});"),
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
    let mut note = if lang == "rs" && !shown {
        format!(
            "// {0} is not declared in the file with the comments, so it is taken for a trait.\n\
             // For a struct or enum, put the comments in the file that declares it.\n",
            c.host
        )
    } else {
        String::new()
    };
    if !c.ignored.is_empty() {
        let names: Vec<_> = c.ignored.iter().copied().collect();
        note += &format!("// Not compared: {}.\n", names.join(", "));
    }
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
    let init = [first, init].concat().join(", ");
    let look = look.join(", ");
    // An error of `reset` must not get lost.
    let fails = resets.first().and_then(|m| m.fails);
    if resets.iter().any(|m| m.fails != fails) {
        return Err(format!(
            "{} has several methods called {} with different results. \
             Bind a small method with a name of its own",
            c.host, c.reset
        ));
    }
    let call = format!("target.{}({init})", c.reset);
    let start = match (lang, fails) {
        // The test compares the first state, so a wrong one fails.
        _ if c.reset.is_empty() => {
            let used = match lang {
                "rs" => "\n        let _ = s;",
                "ts" => "\n    void s;",
                _ => "",
            };
            format!(
                "// Nothing to do: each test starts with a new {}.{used}",
                c.host
            )
        }
        ("go", Some(values)) => {
            let unused = "_, ".repeat(values);
            format!("if {unused}err := a.{call}; err != nil {{\n\t\tpanic(err)\n\t}}")
        }
        ("go", _) => format!("a.{call}"),
        ("rs", fails) => {
            let call = format!("self.0.{}({init})", c.reset);
            // The state of a test without parameters is not read.
            let unused = if init.is_empty() {
                "let _ = s;\n        "
            } else {
                ""
            };
            match fails {
                Some(_) => format!("{unused}assert!({call}.is_ok(), \"reset failed\");"),
                None => format!("{unused}{call};"),
            }
        }
        ("ts", _) if init.is_empty() => format!("void s;\n    await this.{call};"),
        ("ts", _) => format!("await this.{call};"),
        ("java", _) if checked(&resets) => {
            format!("checked(() -> {{ {call}; return true; }});")
        }
        ("java", _) => format!("{call};"),
        _ => call,
    };
    let look = format!("target.{}({look})", c.observe);
    let snapshot = match lang {
        _ if c.observe.is_empty() => String::new(),
        "go" => format!("\t{pattern} := a.{look}\n"),
        "java" if checked(&observes) => format!("    var snapshot = checked(() -> {look});\n"),
        "java" => format!("    var snapshot = {look};\n"),
        "kt" => format!("        val {pattern} = {look}\n"),
        "rs" => format!("        let {pattern} = self.0.{}();\n", c.observe),
        _ => format!("    const {pattern} = this.{look};\n"),
    };
    // A variable can be `none`.
    let none = |slot: &SlotInfo| matches!(slot.ty, Ty::Optional(_));
    let any = if c.observe.is_empty() || m.slots.iter().any(none) {
        "Any?"
    } else {
        "Any"
    };
    let sep = match lang {
        "rs" => "\n        ",
        "java" => "\n    ",
        _ => ", ",
    };
    Ok(format!(
        "// Generated by qedo bind. Do not edit.\n{package}{note}{}{}",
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
                if checked(&resets) || checked(&observes) || getters_throw {
                    include_str!("bind/checked.java.txt")
                } else {
                    ""
                }
            )
            .replace("$context", if context { "\t\"context\"\n" } else { "" })
            .replace("$start", &start)
            .replace("$snapshot", &snapshot)
            .replace("$any", any)
            .replace("$module", c.package)
            .replace("$Host", c.host)
            .replace("$fields", &fields.join(sep))
            .replace("$actions", &dispatch.join("\n")),
        helpers
            .into_iter()
            .collect::<String>()
            .replace("$Host", c.host)
    ))
}

/// Whether the method `name` that nobody chose is one to `reset` or `observe`
/// the state. One that does not take each variable by its name may set a fixed
/// state, which could hide that a new object is wrong.
#[cfg(any(not(target_family = "wasm"), feature = "sources"))]
pub fn usual(
    m: &Model,
    lang: &str,
    code: &[&str],
    host: &str,
    state: &[&str],
    key: &str,
    name: &str,
) -> Result<bool, String> {
    let Some(host) = Host::find(lang, code, host)? else {
        return Ok(true);
    };
    if !host.has(name) {
        return Ok(false);
    }
    if key == "observe" {
        return Ok(host.observes(name, state.len()));
    }
    let slots = m.slots.iter().filter(|s| state.contains(&s.name.as_str()));
    let kinds = slots.map(|slot| settable(m, slot).map(|found| (found.name, found.kind)));
    let Ok(kinds) = kinds.collect::<Result<Vec<_>, String>>() else {
        return Ok(false);
    };
    let found = host.start(name, &kinds, &|_, _| true);
    // Methods of an interface of Go can leave out the names.
    let sets = |(i, param): &(usize, Option<&Param>)| {
        param.is_none_or(|param| {
            param.is_called(&kinds[*i].0) || param.name.is_empty() && !host.is_struct
        })
    };
    Ok(found.is_ok_and(|(_, given)| !given.is_empty() && given.iter().all(sets)))
}

/// The methods that set the state before a test, and their arguments.
fn start<'a>(
    m: &Model,
    lang: &str,
    c: &Contract,
    host: &'a Host,
) -> Result<(Vec<&'a Method>, Vec<String>), String> {
    let at = |e: String| format!("{}.{} {e}", c.host, c.reset);
    let slot = |name: &str| m.slots.iter().find(|s| s.name == name);
    let mut state = Vec::new();
    let mut problem = None;
    for name in &c.state {
        match settable(m, slot(name).expect("a variable of the model")) {
            Ok(argument) => state.push(argument),
            Err(e) => problem = problem.or(Some(format!("{name}: {e}"))),
        }
    }
    let kinds: Vec<_> = state.iter().map(|a| (a.name.clone(), a.kind)).collect();
    let read =
        |i: usize, param: Option<&Param>| arguments::read(lang, Source::State, &state[i], param);
    let (resets, given) = if c.reset.is_empty() {
        (Vec::new(), Vec::new())
    } else if let Some(problem) = problem {
        // One without parameters can still set the only state.
        let fixed = host.meant(c.reset, &[]);
        if fixed.is_empty() {
            return Err(format!(
                "{problem}, as {} takes it. If the model starts in one state, leave out `reset`",
                c.reset
            ));
        }
        (fixed, Vec::new())
    } else {
        host.start(c.reset, &kinds, &|i, param| read(i, Some(param)).is_ok())
            .map_err(|e| match c.ignored.is_empty() {
                true => at(e),
                false => at(format!("{e}. It cannot take ignored variables")),
            })?
    };
    let known = |(i, param): &(usize, Option<&Param>)| {
        param.is_some_and(|param| param.is_called(&state[*i].name))
    };
    if c.unordered && !given.iter().all(known) {
        return Err(at(
            "takes the state, but its parameters do not have the \
                       names of the variables. List the variables in that order with `state`"
                .into(),
        ));
    }
    // Two starts that look the same here would be one test that is wrong.
    let set: Vec<_> = given.iter().map(|(i, _)| state[*i].name.as_str()).collect();
    let left: Vec<_> = (0..m.slots.len())
        .filter(|i| !set.contains(&m.slots[*i].name.as_str()))
        .collect();
    if !left.is_empty() {
        let starts = crate::explore::initial_states(m).map_err(|e| e.0.message)?;
        let differ = |i: &&usize| starts.iter().any(|s| s[**i] != starts[0][**i]);
        if let Some(name) = left.iter().find(differ).map(|i| &m.slots[*i].name) {
            let advice = if c.ignored.contains(name.as_str()) {
                "Do not ignore it, or give it one initial value in the model"
            } else {
                "Bind a method with a name of its own and a parameter for each variable (`reset`)"
            };
            return Err(format!(
                "{name} has several initial values in the model, and nothing sets it in {}. {advice}",
                c.host
            ));
        }
    }
    let init: Result<Vec<_>, _> = given.iter().map(|(i, param)| read(*i, *param)).collect();
    Ok((resets, init.map_err(at)?))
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
        foreign(m, &values).map_err(|e| format!("{key}: {e}"))?;
        found.push(argument(m, name, &values).ok_or_else(|| {
            format!(
                "{key}: the parameter {name} must be true or false, a name, or a whole number of \
                 32 bits. For other values, write the adapter by hand"
            )
        })?);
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

/// The actions of the model, and what tells the copies of their actors apart.
/// `None` for an action of one actor or of none.
fn callers(m: &Model) -> Result<BTreeMap<String, Option<Argument>>, String> {
    let halves = "A generated test calls one method at a time";
    let mut actions = BTreeMap::new();
    for unit in &m.units {
        let actor = unit.owner.map(|(a, _)| &m.actors[a as usize]);
        let of = actor.map_or("the model", |actor| &actor.name);
        match unit.kind {
            UnitKind::Program { event: Some(_), .. } => {}
            UnitKind::Process => {
                return Err(format!(
                    "{of} has a process, whose steps other actors can come between. {halves}, so \
                     it cannot stop a method halfway. Write what one method does as one action, \
                     or check logs of real runs with `qedo verify`"
                ))
            }
            _ => {
                return Err(format!(
                    "{of} has steps for messages, crashes or time. {halves}, and does not \
                     deliver messages. Write what one method does as an action, or check logs of \
                     real runs with `qedo verify`"
                ))
            }
        }
        let copy = match actor {
            Some(actor) if !actor.single => Some(copy(m, actor)?),
            _ => None,
        };
        actions.insert(action_key(m, unit), copy);
    }
    Ok(actions)
}

/// The actions that a generated adapter can call.
pub fn action_keys(m: &Model) -> Result<Vec<String>, String> {
    Ok(callers(m)?.into_keys().collect())
}

/// What tells the copies of an actor apart: their numbers, or their keys.
fn copy(m: &Model, actor: &Actor) -> Result<Argument, String> {
    let named = |keys: &Vec<Value>| matches!(keys.first(), Some(Value::Sym(_)));
    let what = match actor.keys.as_ref().is_some_and(named) {
        true => "name",
        false => "number",
    };
    let name = format!("the {what} of the {}", actor.name);
    let Some(keys) = &actor.keys else {
        return Ok(Argument {
            name,
            kind: Kind::Int,
            range: (1, actor.copies.into()),
            names: Vec::new(),
        });
    };
    foreign(m, keys).map_err(|e| format!("{}: {e}", actor.name))?;
    argument(m, &name, keys)
        .filter(|found| found.kind != Kind::Bool)
        .ok_or_else(|| {
            format!(
                "the copies of {} are neither names nor whole numbers of 32 bits, so a test cannot \
                 give them to a method. Use names or numbers, or write the adapter by hand",
                actor.name
            )
        })
}

/// Says why code cannot have a value, if it is a name of a type in a module.
fn foreign(m: &Model, values: &[Value]) -> Result<(), String> {
    let found = values.iter().find_map(|v| match v {
        Value::Sym(name) => Some(m.syms.name(*name)).filter(|name| name.contains('.')),
        _ => None,
    });
    found.map_or(Ok(()), |name| {
        Err(format!(
            "{name} is a name of a module, which code does not know. Declare the type in this \
             model and give it to the module using `with`"
        ))
    })
}

/// An argument with one of these values, if every language can take them.
fn argument(m: &Model, name: &str, values: &[Value]) -> Option<Argument> {
    let fits = |v: &Value| matches!(v, Value::Int(i) if i32::try_from(*i).is_ok());
    let kind = if values.iter().all(|v| matches!(v, Value::Bool(_))) {
        Kind::Bool
    } else if values.iter().all(fits) {
        Kind::Int
    } else if values.iter().all(|v| matches!(v, Value::Sym(_))) {
        Kind::Name
    } else {
        return None;
    };
    let numbers = values.iter().filter_map(|v| match v {
        Value::Int(i) => Some(*i),
        _ => None,
    });
    let names = values.iter().filter_map(|v| match v {
        Value::Sym(name) => Some(m.syms.name(*name).to_string()),
        _ => None,
    });
    Some(Argument {
        name: name.to_owned(),
        kind,
        range: (
            numbers.clone().min().unwrap_or_default(),
            numbers.max().unwrap_or_default(),
        ),
        names: names.collect(),
    })
}

/// A variable that every language can take as an argument.
fn settable(m: &Model, slot: &SlotInfo) -> Result<Argument, String> {
    if let Ty::OneOf(values) = &slot.ty {
        let values: Vec<_> = values.iter().cloned().collect();
        foreign(m, &values)?;
        let found = argument(m, &slot.name, &values).filter(|found| found.kind == Kind::Name);
        if let Some(found) = found {
            return Ok(found);
        }
    }
    let (kind, range) = whole(m, slot)?;
    Ok(Argument {
        name: slot.name.clone(),
        kind,
        range,
        names: Vec::new(),
    })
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

#[cfg(test)]
mod tests {
    use super::parse_contract;

    #[test]
    fn a_binding_for_proofs_is_complete() {
        let model =
            "model \"Jar\"\nvar n: 0..3 = 0\nvar lid: bool = true\naction put:\n    n = 1\n";
        let parsed = qedo_core::parse(model);
        let model = crate::compile::compile(model, &parsed.model)
            .unwrap()
            .remove(0);
        let wrong = |source: &str, direct| parse_contract(&model, source, direct).err();
        let all = [
            "// @qedo.model Jar Jar",
            "// @qedo.state n lid",
            "// @qedo.reset reset",
            "// @qedo.observe see",
        ];
        assert_eq!(wrong(&all.join("\n"), false), None);
        for (left_out, needed_for_direct) in [(0, true), (1, true), (2, false), (3, false)] {
            let mut some = all.to_vec();
            some.remove(left_out);
            let some = some.join("\n");
            let missing =
                |e: Option<String>| e.is_some_and(|e| e.starts_with("required directives"));
            assert!(missing(wrong(&some, false)), "{some}");
            assert_eq!(missing(wrong(&some, true)), needed_for_direct, "{some}");
        }
        for state in ["n", "n n", "n lid n", "n top"] {
            let source = all.join("\n").replace("n lid", state);
            let e = wrong(&source, false).unwrap();
            assert_eq!(e, "state must list each of {\"lid\", \"n\"} exactly once");
        }
    }
}
