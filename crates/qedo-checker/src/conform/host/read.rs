//! Reads declarations with the parser of each language.
use super::{Gives, Host, Kind, Method, Param};
use crate::conform::{attach::receiver, native::package, project};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use tree_sitter::Node;

impl Host {
    /// Reads a type from the files that can declare it. `None` if they do not.
    pub fn find(lang: &str, code: &[&str], name: &str) -> Result<Option<Self>, String> {
        let mut files = Vec::new();
        let mut names = Names {
            go: lang == "go",
            ..Names::default()
        };
        for src in code {
            let tree = project::parse(lang, src)?;
            each(tree.root_node(), &mut |n| names.add(n, src));
            files.push((*src, tree));
        }
        let mut host = Self {
            closest: matches!(lang, "java" | "kt"),
            ..Self::default()
        };
        // Several declarations are together one type, such as those for several
        // systems, or an interface and a class of TypeScript.
        let mut structs = Vec::new();
        let mut packages = BTreeSet::new();
        for (src, tree) in &files {
            each(tree.root_node(), &mut |n| {
                // `None` for a type of Go made from another one, which may be
                // an interface.
                let is_struct = match n.kind() {
                    "struct_item" | "enum_item" | "union_item" => Some(true),
                    "type_spec" => match n.child_by_field_name("type").map(|ty| ty.kind()) {
                        Some("struct_type") => Some(true),
                        Some("interface_type") => Some(false),
                        _ => None,
                    },
                    "trait_item"
                    | "class_declaration"
                    | "abstract_class_declaration"
                    | "enum_declaration"
                    | "record_declaration"
                    | "object_declaration"
                    | "type_alias_declaration"
                    | "interface_declaration" => Some(false),
                    _ => {
                        if let Some((called, method)) = method(lang, n, src, name, &names) {
                            host.methods.entry(called).or_default().push(method);
                        }
                        return;
                    }
                };
                if field(n, "name", src) != Some(name) {
                    return;
                }
                structs.push(is_struct);
                host.internal |= children(n)
                    .into_iter()
                    .filter(|child| child.kind() == "modifiers")
                    .flat_map(children)
                    .any(|word| &src[word.byte_range()] == "internal");
                host.generic |= children(n)
                    .into_iter()
                    .filter(|child| {
                        matches!(child.kind(), "type_parameters" | "type_parameter_list")
                    })
                    .flat_map(children)
                    .any(|p| {
                        let default = |c: &Node| matches!(c.kind(), "=" | "default_type");
                        p.is_named() && !comment(p) && !children(p).iter().any(default)
                    });
                packages.insert(package(Path::new(&format!("_.{lang}")), src).unwrap_or_default());
            });
        }
        let is = |kind| structs.contains(&kind);
        if is(Some(true)) && is(Some(false)) {
            return Err(format!(
                "{name} is declared several times, as different kinds of types"
            ));
        }
        // Interfaces have no methods outside the declaration.
        let has_methods = !host.methods.is_empty() && !is(Some(false));
        host.is_struct = is(Some(true)) || has_methods;
        if packages.len() == 1 {
            host.package = packages.pop_first().flatten();
        }
        Ok((!structs.is_empty() || has_methods).then_some(host))
    }
}

fn each(root: Node, visit: &mut impl FnMut(Node)) {
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        stack.extend(n.named_children(&mut n.walk()));
        visit(n);
    }
}

fn children(n: Node) -> Vec<Node> {
    n.children(&mut n.walk()).collect()
}

fn field<'a>(n: Node, name: &str, src: &'a str) -> Option<&'a str> {
    n.child_by_field_name(name)
        .map(|child| &src[child.byte_range()])
}

/// A number in this language.
fn number(lang: &str, ty: &str) -> bool {
    let names: &[_] = match lang {
        "go" => &[
            "int", "int8", "int16", "int32", "int64", "uint", "uint8", "uint16", "uint32",
            "uint64", "uintptr", "byte", "rune", "float32", "float64",
        ],
        "rs" => &[
            "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize",
            "f32", "f64",
        ],
        "java" => &[
            "byte", "short", "int", "long", "float", "double", "Byte", "Short", "Integer", "Long",
            "Float", "Double",
        ],
        "kt" => &["Byte", "Short", "Int", "Long", "Float", "Double"],
        _ => &["number", "bigint"],
    };
    names.contains(&ty)
}

fn comment(n: Node) -> bool {
    matches!(n.kind(), "comment" | "line_comment" | "block_comment")
}

/// Code without comments, and without spaces except where they part words.
fn text(n: Node, src: &str) -> String {
    fn add(n: Node, src: &str, out: &mut String) {
        if comment(n) {
            return;
        }
        if n.child_count() > 0 {
            for child in children(n) {
                add(child, src, out);
            }
            return;
        }
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let token = src[n.byte_range()].trim();
        if out.ends_with(word) && token.starts_with(word) {
            out.push(' ');
        }
        out.push_str(token);
    }
    let mut out = String::new();
    add(n, src, &mut out);
    out
}

/// The last part of a path in Rust.
fn last(path: &str) -> &str {
    path.rsplit("::").next().unwrap_or_default()
}

/// The name of a type that the files can declare, without its path in Rust.
fn local(path: &str) -> &str {
    let own = ["self::", "crate::", "super::"];
    if own.iter().any(|start| path.starts_with(start)) {
        return last(path);
    }
    path
}

/// The name of a generic type of Rust and its arguments.
fn generic(ty: &str) -> (&str, Vec<&str>) {
    match ty.split_once('<') {
        Some((name, args)) => (name, split(args.strip_suffix('>').unwrap_or(args), ',')),
        None => (ty, Vec::new()),
    }
}

/// Types that the files declare by naming other types.
#[derive(Default)]
struct Names {
    go: bool,
    /// Other names for a type. `None` if one name stands for several.
    same: BTreeMap<String, Option<String>>,
    /// Rust: names for `Result<T, …>` and `Option<T>` whose first parameter is
    /// that `T`, and what `T` is if it is left out.
    wraps: BTreeMap<String, (String, Option<String>)>,
    /// What a type can hold: the target of an alias, the type that a type of Go
    /// is made from, or the types that an interface of Go embeds. Fields of
    /// structs are data and not here.
    inside: BTreeMap<String, Vec<String>>,
}

impl Names {
    fn add(&mut self, n: Node, src: &str) {
        let target = match n.kind() {
            "type_alias" => n
                .child_by_field_name("type")
                .filter(|t| t.kind() != "identifier")
                // Kotlin has the name in the field `type`.
                .or_else(|| children(n).into_iter().rfind(|c| c.is_named())),
            "type_item" | "type_spec" => n.child_by_field_name("type"),
            "type_alias_declaration" => n.child_by_field_name("value"),
            // Rust: an own type called `Result` is not the one of the library. One
            // in a module needs its path.
            "struct_item" | "enum_item" | "union_item" => {
                if n.parent().is_some_and(|parent| parent.parent().is_none()) {
                    let name = field(n, "name", src).unwrap_or_default();
                    self.same.insert(name.to_owned(), None);
                }
                return;
            }
            _ => return,
        };
        let name = field(n, "name", src).or_else(|| field(n, "type", src));
        let (Some(name), Some(target)) = (name, target) else {
            return;
        };
        let inside = self.inside.entry(name.to_owned()).or_default();
        match target.kind() {
            "struct_type" => {}
            "interface_type" => inside.extend(
                children(target)
                    .into_iter()
                    .filter(|c| c.kind() == "type_elem")
                    .map(|c| text(c, src)),
            ),
            _ => inside.push(text(target, src)),
        }
        // `type Output = i64;` in an `impl` names nothing outside.
        let associated = n
            .parent()
            .is_some_and(|parent| parent.kind() == "declaration_list")
            && n.parent()
                .and_then(|parent| parent.parent())
                .is_some_and(|owner| owner.kind() != "mod_item");
        if n.kind() == "type_spec" || associated {
            return;
        }
        let target = text(target, src);
        let parameters = children(n)
            .into_iter()
            .find(|c| c.kind() == "type_parameters")
            .map(|c| text(c, src));
        if let Some(list) = &parameters {
            // `type Result<T> = std::result::Result<T, Full>`
            let first = split(&list[1..list.len() - 1], ',')[0];
            let (first, default) = match split(first, '=').as_slice() {
                [first, default] => (*first, Some((*default).to_owned())),
                _ => (first, None),
            };
            let first = first.split(':').next().unwrap_or_default();
            let (wrapper, args) = generic(&target);
            if args.first() == Some(&first) && matches!(last(wrapper), "Result" | "Option") {
                let wrapper = last(wrapper).to_owned();
                self.wraps.insert(name.to_owned(), (wrapper, default));
                return;
            }
        }
        // Others with type parameters may use them anywhere.
        let target = parameters.is_none().then_some(target);
        self.same
            .entry(name.to_owned())
            .and_modify(|seen| {
                if *seen != target {
                    *seen = None;
                }
            })
            .or_insert(target);
    }

    /// The type that a name stands for.
    fn resolve(&self, ty: &str) -> String {
        let mut ty = bare(ty).to_owned();
        // Names can go round in circles only in code that does not compile.
        for _ in 0..9 {
            match self.same.get(local(&ty)) {
                Some(Some(target)) => ty = bare(target).to_owned(),
                _ => break,
            }
        }
        ty
    }

    /// Whether a value of this type of Go or Rust can hold a yes or no, or an
    /// error, at any depth. Lists of them and functions are data.
    fn answers(&self, ty: &str) -> bool {
        self.holds_answer(ty, &mut Vec::new())
    }

    fn holds_answer<'a>(&'a self, ty: &'a str, seen: &mut Vec<&'a str>) -> bool {
        let data = [
            "[]",
            "map[",
            "func(",
            "Vec<",
            "VecDeque<",
            "HashMap<",
            "BTreeMap<",
            "HashSet<",
            "BTreeSet<",
        ];
        if data.iter().any(|list| ty.starts_with(list)) {
            return false;
        }
        ty.split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|word| {
                let answer = match word {
                    "bool" => true,
                    "error" => self.go,
                    "Result" | "Option" => !self.go,
                    _ => false,
                };
                if answer {
                    return true;
                }
                if seen.contains(&word) {
                    return false;
                }
                seen.push(word);
                self.inside
                    .get(word)
                    .is_some_and(|all| all.iter().any(|ty| self.holds_answer(ty, seen)))
            })
    }
}

/// The method of the type that `n` declares, if it is one, and its name.
fn method(lang: &str, n: Node, src: &str, host: &str, names: &Names) -> Option<(String, Method)> {
    if !matches!(
        n.kind(),
        "method_declaration"
            | "function_declaration"
            | "method_definition"
            | "method_signature"
            | "abstract_method_signature"
            | "function_item"
            | "function_signature_item"
            | "method_elem"
            | "public_field_definition"
            | "property_signature"
    ) || owner(lang, n, src)? != host
    {
        return None;
    }
    let called = field(n, "name", src)?;
    let parts: Vec<_> = children(n).into_iter().filter(|c| !comment(*c)).collect();
    let has = |kind: &str| parts.iter().any(|child| child.kind() == kind);
    let modifiers = |word: &str| {
        parts
            .iter()
            .filter(|child| matches!(child.kind(), "modifiers" | "function_modifiers"))
            // One by one: annotations and comments can hold any word.
            .flat_map(|child| children(*child))
            .any(|modifier| &src[modifier.byte_range()] == word)
    };
    // Java and Kotlin: the adapter cannot call it, so the compiler passes over it.
    if modifiers("private") || lang == "kt" && modifiers("protected") {
        return None;
    }
    // TypeScript: a property that holds a function.
    let property = matches!(n.kind(), "public_field_definition" | "property_signature");
    let function = if property { held(n) } else { Some(n) };
    if let (None, Some(ty)) = (function, n.child_by_field_name("type")) {
        // Parentheses or another name can hide the type of the function.
        let written = text(ty, src);
        let written = written.trim_start_matches(':');
        let ty = names.resolve(written);
        // Names that go round in circles have no last type.
        if ty != written && names.resolve(&ty) == ty {
            let plain = format!("interface {host} {{ {called}: {ty} }}");
            let tree = project::parse(lang, &plain).ok()?;
            let mut found = None;
            each(tree.root_node(), &mut |n| {
                found = found
                    .take()
                    .or_else(|| method(lang, n, &plain, host, names));
            });
            return found;
        }
    }
    let result = function.and_then(|f| f.child_by_field_name("return_type"));
    let gives = match lang {
        "go" => go(n.child_by_field_name("result"), src, names),
        "rs" if modifiers("async") => Gives::Async,
        "rs" => result.map_or(Gives::Nothing, |ty| rust(&text(ty, src), names)),
        "kt" => {
            let id = n.child_by_field_name("name")?;
            let before = |c: &&Node| c.is_named() && c.end_byte() <= id.start_byte();
            // `fun Int.put()` is called on a number.
            if parts
                .iter()
                .filter(before)
                .any(|c| !matches!(c.kind(), "modifiers" | "type_parameters"))
            {
                return None;
            }
            // The type follows the parameters.
            let ty = parts
                .iter()
                .skip_while(|c| c.kind() != "function_value_parameters")
                .skip(1)
                .find(|c| {
                    c.is_named() && !matches!(c.kind(), "function_body" | "type_constraints")
                });
            let body = parts.iter().find(|c| c.kind() == "function_body");
            match ty {
                _ if modifiers("suspend") => Gives::Async,
                Some(ty) => jvm(lang, &names.resolve(&text(*ty, src))),
                None if body.is_some_and(|b| src[b.byte_range()].starts_with('=')) => {
                    Gives::Undeclared
                }
                None => Gives::Nothing,
            }
        }
        "java" => jvm(lang, &text(n.child_by_field_name("type")?, src)),
        _ => {
            // Callers see the signatures of an overloaded method, not its body.
            let overloaded = n.kind() == "method_definition"
                && children(n.parent()?).into_iter().any(|other| {
                    other.kind() == "method_signature" && field(other, "name", src) == Some(called)
                });
            if overloaded {
                return None;
            }
            if has("*") {
                Gives::Other("a generator".to_owned())
            } else {
                result.map_or(Gives::Undeclared, |ty| {
                    typescript(text(ty, src).trim_start_matches(':'), names)
                })
            }
        }
    };
    let (params, changes) = match function {
        Some(function) => params(lang, function, src, names),
        None => (vec![Param::any()], false),
    };
    let fails = match lang {
        "go" => n.child_by_field_name("result").and_then(|result| {
            let types = results(result, src, names);
            types.last()?.eq("error").then_some(types.len() - 1)
        }),
        "rs" => result
            .is_some_and(|ty| is_result(&text(ty, src), names))
            .then_some(0),
        _ => None,
    };
    let method = Method {
        gives,
        fails,
        changes,
        throws: has("throws"),
        params,
    };
    Some((called.to_owned(), method))
}

/// The function in a property of TypeScript, as far as the files show it.
fn held(property: Node) -> Option<Node> {
    match property.child_by_field_name("type") {
        Some(ty) => ty.named_child(0).filter(|ty| ty.kind() == "function_type"),
        None => property
            .child_by_field_name("value")
            .filter(|f| matches!(f.kind(), "arrow_function" | "function_expression")),
    }
}

/// The parameters without the object itself, and whether Rust changes that.
fn params(lang: &str, n: Node, src: &str, names: &Names) -> (Vec<Param>, bool) {
    let mut found: Vec<Param> = Vec::new();
    let mut changes = false;
    let list = n.child_by_field_name("parameters").or_else(|| {
        children(n)
            .into_iter()
            .find(|c| c.kind() == "function_value_parameters")
    });
    let mut rest = false;
    for p in list.map(children).unwrap_or_default() {
        let ty = p.child_by_field_name("type").or_else(|| {
            let mut parts = children(p).into_iter().filter(|c| c.is_named());
            match p.kind() {
                "parameter" => parts.nth(1),
                "spread_parameter" => parts.find(|c| c.kind() != "modifiers"),
                _ => None,
            }
        });
        let mut ty = ty.map_or_else(String::new, |ty| text(ty, src));
        // Java: `int k[]`
        if let Some(brackets) = p.child_by_field_name("dimensions") {
            ty += &text(brackets, src);
        }
        let ty = names.resolve(ty.trim_start_matches(':'));
        let pattern = p.child_by_field_name("pattern").map(|c| c.kind());
        match p.kind() {
            "self_parameter" => {
                changes = children(p).iter().any(|c| c.kind() == "mutable_specifier");
            }
            // Kotlin: before and after a parameter.
            "parameter_modifiers" => {
                rest = children(p).iter().any(|m| &src[m.byte_range()] == "vararg");
            }
            "=" => {
                if let Some(last) = found.last_mut() {
                    last.optional = true;
                }
            }
            "parameter"
            | "formal_parameter"
            | "spread_parameter"
            | "required_parameter"
            | "optional_parameter"
            | "parameter_declaration"
            | "variadic_parameter_declaration"
                if !matches!(pattern, Some("self" | "this")) =>
            {
                let (fits, exact) = fits(lang, &ty);
                let param = Param {
                    fits,
                    exact,
                    optional: p.kind() == "optional_parameter"
                        || p.child_by_field_name("value").is_some(),
                    rest: std::mem::take(&mut rest)
                        || pattern == Some("rest_pattern")
                        || matches!(
                            p.kind(),
                            "spread_parameter" | "variadic_parameter_declaration"
                        ),
                };
                let count = if lang == "go" {
                    p.children_by_field_name("name", &mut p.walk()).count()
                } else {
                    1
                };
                found.extend(vec![param; count.max(1)]);
            }
            _ => {}
        }
    }
    (found, changes)
}

/// The kinds of arguments that a parameter can take, and whether its type is
/// the one that the adapter gives.
fn fits(lang: &str, ty: &str) -> (Vec<Kind>, bool) {
    let ty = short(ty);
    let boolean = match lang {
        "go" | "rs" => "bool",
        "kt" => "Boolean",
        _ => "boolean",
    };
    let text = matches!(ty, "string" | "String" | "&str") || character(ty);
    let kinds = if text {
        vec![]
    } else if ty == boolean || ty == "Boolean" {
        vec![Kind::Bool]
    } else if number(lang, ty) {
        vec![Kind::Int]
    } else {
        vec![Kind::Bool, Kind::Int]
    };
    let int = if lang == "kt" { "Int" } else { "int" };
    (kinds, ty == boolean || ty == int)
}

/// The type that a method belongs to, without its type parameters.
fn owner<'a>(lang: &str, n: Node, src: &'a str) -> Option<&'a str> {
    if n.kind() == "method_declaration" && lang == "go" {
        return receiver(n, src);
    }
    let mut parent = n.parent()?;
    while matches!(
        parent.kind(),
        "class_body"
            | "enum_class_body"
            | "enum_body"
            | "enum_body_declarations"
            | "interface_body"
            | "interface_type"
            | "object_type"
            | "intersection_type"
            | "declaration_list"
            // The parser takes the end of a line in Kotlin for a part of the
            // language, and the body in `class A : B by c {` for a lambda.
            | "ERROR"
            | "lambda_literal"
            | "annotated_lambda"
            | "call_expression"
            | "explicit_delegation"
            | "delegation_specifier"
            | "delegation_specifiers"
    ) {
        parent = parent.parent()?;
    }
    let name = match parent.kind() {
        "impl_item" => "type",
        "trait_item"
        | "type_spec"
        | "class_declaration"
        | "abstract_class_declaration"
        | "enum_declaration"
        | "record_declaration"
        | "object_declaration"
        | "type_alias_declaration"
        | "interface_declaration" => "name",
        _ => return None,
    };
    field(parent, name, src)?.split('<').next()
}

/// The types of the results of a method of Go.
fn results(result: Node, src: &str, names: &Names) -> Vec<String> {
    let mut types = Vec::new();
    if result.kind() == "parameter_list" {
        for p in children(result) {
            let Some(ty) = p.child_by_field_name("type") else {
                continue;
            };
            let count = p.children_by_field_name("name", &mut p.walk()).count();
            types.extend(vec![names.resolve(&text(ty, src)); count.max(1)]);
        }
    } else {
        types.push(names.resolve(&text(result, src)));
    }
    types
}

fn go(result: Option<Node>, src: &str, names: &Names) -> Gives {
    let Some(result) = result else {
        return Gives::Nothing;
    };
    let types = results(result, src, names);
    let types: Vec<_> = types.iter().map(String::as_str).collect();
    // A result that is not looked at must not be a yes or no.
    let values = |rest: &[&str]| !rest.iter().any(|ty| names.answers(ty));
    let unseen = |rest: &[&str]| rest.iter().map(|ty| (*ty).to_owned()).collect();
    match types.as_slice() {
        [rest @ .., "bool", "error"] if values(rest) => Gives::BoolError(unseen(rest)),
        [rest @ .., "error"] if values(rest) => Gives::Error(unseen(rest)),
        ["bool"] => Gives::Bool,
        [rest @ .., "bool"] if values(rest) => Gives::ValueBool(unseen(rest)),
        all if all.iter().all(|ty| *ty == "string" || number("go", ty)) => {
            Gives::Value(unseen(all))
        }
        _ => Gives::Other(text(result, src)),
    }
}

/// The arguments of a generic type, or the parts of a union.
fn split(list: &str, at: char) -> Vec<&str> {
    let mut depth = 0;
    let mut parts = Vec::new();
    let mut from = 0;
    let mut before = ' ';
    for (i, c) in list.char_indices() {
        match c {
            '<' | '(' | '[' | '{' => depth += 1,
            '>' if matches!(before, '-' | '=') => {}
            '>' | ')' | ']' | '}' => depth -= 1,
            _ if c == at && depth == 0 => {
                parts.push(&list[from..i]);
                from = i + 1;
            }
            _ => {}
        }
        before = c;
    }
    parts.push(&list[from..]);
    parts
}

/// A type without parentheses around it.
fn bare(mut ty: &str) -> &str {
    while let Some(inner) = ty.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        if inner.is_empty() || split(inner, ',').len() > 1 {
            break;
        }
        ty = inner;
    }
    ty
}

/// Whether this type of Rust is a `Result`, whatever it holds.
fn is_result(ty: &str, names: &Names) -> bool {
    let resolved = names.resolve(ty);
    let name = generic(&resolved).0;
    match names.wraps.get(local(name)) {
        Some((wrapper, _)) => wrapper == "Result",
        None => last(name) == "Result" && !names.same.contains_key(local(name)),
    }
}

fn rust(ty: &str, names: &Names) -> Gives {
    let other = || Gives::Other(ty.to_owned());
    let resolved = names.resolve(ty);
    let (name, args) = generic(&resolved);
    let wrapper = names.wraps.get(local(name));
    let default = wrapper.and_then(|(_, default)| default.as_deref());
    let value = names.resolve(args.first().copied().or(default).unwrap_or_default());
    match wrapper.map_or(last(name), |(wrapper, _)| wrapper) {
        // One that the files declare in another way can hold anything.
        "Result" | "Option" if wrapper.is_none() && names.same.contains_key(local(name)) => other(),
        "Result" if value == "bool" => Gives::ResultBool,
        "Result" | "Option" if names.answers(&value) => other(),
        "Result" if value == "()" || name.ends_with("fmt::Result") => Gives::Result(None),
        "Result" if value.is_empty() => other(),
        "Result" => Gives::Result(Some(value)),
        "Option" => Gives::Option(value),
        "bool" => Gives::Bool,
        "()" => Gives::Nothing,
        "String" | "&str" | "&'static str" => Gives::Value(vec![resolved]),
        _ if number("rs", name) => Gives::Value(vec![resolved]),
        _ => other(),
    }
}

/// One letter in one of the languages.
fn character(ty: &str) -> bool {
    matches!(ty, "char" | "Char" | "Character")
}

/// A type of Java or Kotlin without the package that is always imported.
fn short(ty: &str) -> &str {
    ty.strip_prefix("java.lang.")
        .or_else(|| ty.strip_prefix("kotlin."))
        .unwrap_or(ty)
}

fn jvm(lang: &str, ty: &str) -> Gives {
    match short(ty) {
        "boolean" | "Boolean" => Gives::Bool,
        "void" | "Unit" => Gives::Nothing,
        ty if ty == "String" || character(ty) || number(lang, ty) => {
            Gives::Value(vec![ty.to_owned()])
        }
        _ => Gives::Other(ty.to_owned()),
    }
}

fn typescript(ty: &str, names: &Names) -> Gives {
    let resolved = names.resolve(ty);
    // Formatters start each line of a long union with `|`.
    let parts = |ty: &str| -> Vec<String> {
        let union = bare(ty).trim_start_matches('|');
        split(union, '|').into_iter().map(str::to_owned).collect()
    };
    let mut kinds: Vec<_> = parts(&resolved)
        .into_iter()
        .flat_map(|part| {
            let part = bare(&part);
            let inner = part
                .strip_prefix("Promise<")
                .and_then(|rest| rest.strip_suffix('>'))
                .unwrap_or(part);
            parts(&names.resolve(inner))
                .into_iter()
                .map(|part| match bare(&part) {
                    "boolean" => Gives::Bool,
                    "void" => Gives::Nothing,
                    "any" | "unknown" => Gives::Undeclared,
                    part if part == "string" || number("ts", part) => {
                        Gives::Value(vec![ty.to_owned()])
                    }
                    // Also `undefined`: a value or none can mean yes or no.
                    _ => Gives::Other(ty.to_owned()),
                })
                .collect::<Vec<_>>()
        })
        .collect();
    let first = kinds.remove(0);
    if ty == "undefined" {
        Gives::Nothing
    } else if kinds.iter().any(|kind| *kind != first) {
        Gives::Other(ty.to_owned())
    } else {
        first
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gives(lang: &str, src: &str) -> Vec<(String, Gives)> {
        let host = Host::find(lang, &[src], "A").unwrap().unwrap();
        host.methods
            .into_iter()
            .map(|(name, mut all)| (name, all.remove(0).gives))
            .collect()
    }

    /// Compares the result of each method, named `a`, `b` and so on.
    fn check(lang: &str, src: &str, expected: &[Gives]) {
        let found = gives(lang, src);
        assert_eq!(found.len(), expected.len(), "{found:?}");
        for ((name, found), expected) in found.iter().zip(expected) {
            assert_eq!(found, expected, "{lang} {name}");
        }
    }

    fn all(types: &[&str]) -> Vec<String> {
        types.iter().map(|ty| (*ty).to_owned()).collect()
    }

    fn other(ty: &str) -> Gives {
        Gives::Other(ty.into())
    }

    #[test]
    fn results_of_go() {
        use Gives::*;
        let results = [
            ("", Nothing),
            ("bool", Bool),
            ("error", Error(all(&[]))),
            ("(int, error)", Error(all(&["int"]))),
            ("(bool, error)", BoolError(all(&[]))),
            ("(n int, ok bool, err error)", BoolError(all(&["int"]))),
            ("(Coin, bool)", ValueBool(all(&["Coin"]))),
            (
                "(a, b string, ok bool)",
                ValueBool(all(&["string", "string"])),
            ),
            ("(a, b int64)", Value(all(&["int64", "int64"]))),
            ("uint8", Value(all(&["uint8"]))),
            ("rune", Value(all(&["rune"]))),
            ("float32", Value(all(&["float32"]))),
            ("(error, bool)", other("(error,bool)")),
            ("(bool, bool)", other("(bool,bool)")),
            ("(bool, int, error)", other("(bool,int,error)")),
            ("((bool), error)", BoolError(all(&[]))),
            ("(*bool, error)", other("(*bool,error)")),
            ("(*int, error)", Error(all(&["*int"]))),
            ("(Below, error)", other("(Below,error)")),
            ("(Coin, []bool, error)", Error(all(&["Coin", "[]bool"]))),
            ("Alias", Bool),
            ("(/* c */ Alias, error)", BoolError(all(&[]))),
            ("(Added, error)", other("(Added,error)")),
            ("Added", other("Added")),
            ("*Coin", other("*Coin")),
            ("(int, Coin)", other("(int,Coin)")),
        ];
        let types =
            "package jar\ntype Alias = bool\ntype Added bool\ntype Below Added\ntype Coin int\n";
        let mut src = format!("{types}type A struct{{}}\n");
        let mut interface = format!("{types}type A interface {{\n");
        for (i, (result, _)) in results.iter().enumerate() {
            let name = char::from(b'a' + i as u8);
            src += &format!("func (x *A) {name}(n int) {result} {{ panic(0) }}\n");
            interface += &format!("{name}(n int) {result}\n");
        }
        let expected: Vec<_> = results.into_iter().map(|(_, gives)| gives).collect();
        check("go", &src, &expected);
        check("go", &(interface + "}\n"), &expected);
    }

    #[test]
    fn results_of_rust() {
        use Gives::*;
        let results = [
            ("", Nothing),
            ("-> bool", Bool),
            ("-> ()", Nothing),
            ("-> Result<(), Full>", Result(None)),
            ("-> std::io::Result<u8>", Result(Some("u8".into()))),
            ("-> Result</* added */ bool, Full>", ResultBool),
            ("-> Result<(bool), Full>", ResultBool),
            ("-> Result<Alias, Full>", ResultBool),
            (
                "-> Result<(u8, i64), Full>",
                Result(Some("(u8,i64)".into())),
            ),
            (
                "-> Result<(i64, Alias), Full>",
                other("Result<(i64,Alias),Full>"),
            ),
            (
                "-> Option<((bool, u8), i64)>",
                other("Option<((bool,u8),i64)>"),
            ),
            ("-> std::fmt::Result", Result(None)),
            (
                "-> Result<Result<bool, Full>, Full>",
                other("Result<Result<bool,Full>,Full>"),
            ),
            (
                "-> Option<Result<(), Full>>",
                other("Option<Result<(),Full>>"),
            ),
            ("-> Alias", Bool),
            ("-> (bool)", Bool),
            ("-> Result< bool, Full>", ResultBool),
            ("-> anyhow::Result<bool>", ResultBool),
            ("-> Option<Coin>", Option("Coin".into())),
            ("-> Option<bool>", other("Option<bool>")),
            ("-> &'static str", Value(all(&["&'static str"]))),
            ("-> i64", Value(all(&["i64"]))),
            ("-> Coin", other("Coin")),
            ("-> Vec<bool>", other("Vec<bool>")),
        ];
        let alias = "type Alias = bool;\n";
        let mut inherent = format!("{alias}pub struct A;\nimpl A {{\n");
        let mut contract = format!("{alias}trait A {{\n");
        for (i, (result, _)) in results.iter().enumerate() {
            let name = char::from(b'a' + i as u8);
            inherent += &format!("pub fn {name}(&self) {result} {{ todo!() }}\n");
            contract += &format!("fn {name}(&self) {result};\n");
        }
        let mut expected: Vec<_> = results.into_iter().map(|(_, gives)| gives).collect();
        check("rs", &(contract + "}\n"), &expected);
        inherent += "async fn z(&self) -> bool { true }\n}\n";
        expected.push(Async);
        check("rs", &inherent, &expected);
    }

    #[test]
    fn results_of_java_and_kotlin() {
        use Gives::*;
        let java = "class A { boolean a() { return true; } void b() {} int c() { return 1; }
            Coin d() { return null; } Boolean e() { return true; } static String f() { return null; }
            int[] g() { return null; } java.lang.Boolean h() { return true; }
            /* said no */ boolean i() { return true; } }";
        check(
            "java",
            java,
            &[
                Bool,
                Nothing,
                Value(all(&["int"])),
                other("Coin"),
                Bool,
                Value(all(&["String"])),
                other("int[]"),
                Bool,
                Bool,
            ],
        );
        let kotlin = "class A {\n fun a(): Boolean = true\n fun b() {}\n fun c() = 3\n \
            suspend fun d(): Boolean = true\n fun e(): Unit {}\n fun f(): Boolean? = null\n \
            fun <T> g(): List<T> = listOf()\n fun Int.a() {}\n fun i(n: Int): Long { return 1 }\n \
            fun j(): /* c */ kotlin.Boolean = true\n fun k() // adds\n {\n }\n \
            fun l(): Alias = true\n fun <T> m(n: T) where T : Any {}\n}\ntypealias Alias = Boolean\n";
        check(
            "kt",
            kotlin,
            &[
                Bool,
                Nothing,
                Undeclared,
                Async,
                Nothing,
                other("Boolean?"),
                other("List<T>"),
                Value(all(&["Long"])),
                Bool,
                Nothing,
                Bool,
                Nothing,
            ],
        );
    }

    #[test]
    fn results_of_typescript() {
        use Gives::*;
        let src = "export class A { a(): boolean { return true } async b(): Promise<void> {}
            c() {} d(): Promise<boolean> { return e } e(): number { return 1 }
            f(): boolean | undefined { return } g(): unknown {} h(): Coin { return c }
            i(): boolean | Promise<boolean> { return e } j(): /* c */ Alias { return e }
            k(): Promise<Alias | string> { return e } *l() {} m(): number | string { return 1 }
            n(): undefined {} o(): (boolean) { return e } p(): number | undefined { return 1 }
            q():\n | boolean\n | Promise<boolean> { return e } }
            type Alias = boolean;";
        check(
            "ts",
            src,
            &[
                Bool,
                Nothing,
                Undeclared,
                Bool,
                Value(all(&["number"])),
                other("boolean|undefined"),
                Undeclared,
                other("Coin"),
                Bool,
                Bool,
                other("Promise<Alias|string>"),
                other("a generator"),
                Value(all(&["number|string"])),
                Nothing,
                Bool,
                other("number|undefined"),
                Bool,
            ],
        );
        let src = "interface A { a(): boolean; b(n: number): void }";
        check("ts", src, &[Bool, Nothing]);
        let src = "export abstract class A { abstract a(): Promise<string>; }";
        check("ts", src, &[Value(all(&["Promise<string>"]))]);
    }

    #[test]
    fn errors_are_found_beside_any_value() {
        let fails = |lang: &str, src: &str| {
            let host = Host::find(lang, &[src], "A").unwrap().unwrap();
            host.methods("f")[0].fails
        };
        for (result, expected) in [
            ("", None),
            ("int", None),
            ("error", Some(0)),
            ("Failure", Some(0)),
            ("(n int, err error)", Some(1)),
            ("(a, b bool, err error)", Some(2)),
            ("(error, int)", None),
        ] {
            let src = format!("type Failure = error; type A interface {{ f() {result} }}");
            assert_eq!(fails("go", &src), expected, "{result}");
        }
        for (result, expected) in [
            ("i64", None),
            ("Option<i64>", None),
            ("Result<(i64, bool), E>", Some(0)),
            ("std::io::Result<()>", Some(0)),
            ("Outcome<bool>", Some(0)),
            ("Maybe<bool>", None),
            ("Done", Some(0)),
        ] {
            let src = format!(
                "type Outcome<T> = Result<T, E>; type Maybe<T> = Option<T>; type Done = Result<(), E>;
                 trait A {{ fn f(&mut self) -> {result}; }}"
            );
            assert_eq!(fails("rs", &src), expected, "{result}");
        }
        let own = "type Result = i64; trait A { fn f(&mut self) -> Result; }";
        assert_eq!(fails("rs", own), None);
        let own = "enum Result { Ok, Bad } trait A { fn f(&mut self) -> Result; }";
        assert_eq!(fails("rs", own), None);
        let far = "mod report { pub struct Result; } trait A { fn f(&mut self) -> Result<(), E>; }";
        assert_eq!(fails("rs", far), Some(0));
        let own = "type Result<T> = Vec<T>; trait A { fn f(&mut self) -> Result<i64>; }";
        assert_eq!(fails("rs", own), None);
    }

    #[test]
    fn answers_beside_other_values_are_not_passed_over() {
        for result in [
            "(bool, bool)",
            "(error, bool)",
            "(bool, int, error)",
            "(error, bool, error)",
            "(bool, bool, error)",
        ] {
            let src = format!("type A interface {{ f() {result} }}");
            let expected = Gives::Other(result.replace(", ", ","));
            assert_eq!(gives("go", &src), [("f".to_owned(), expected)]);
        }
        // The arrow is not the end of the list.
        let src = "trait A { fn f(&mut self) -> Result<fn(i64) -> i64, E>; }";
        let expected = Gives::Result(Some("fn(i64)->i64".to_owned()));
        assert_eq!(gives("rs", src), [("f".to_owned(), expected)]);
    }

    #[test]
    fn aliases_that_go_round_in_circles_end() {
        for aliases in [
            "type B = C; type C = B;",
            "type B = B;",
            "type B = (() => B) | null;",
        ] {
            let src = format!("{aliases} interface A {{ f: B; }}");
            assert_eq!(gives("ts", &src), [("f".to_owned(), Gives::Undeclared)]);
        }
    }

    #[test]
    fn the_type_itself() {
        let find = |lang: &str, code: &[&str]| Host::find(lang, code, "A").unwrap();
        // Methods of other types, and of functions inside methods, are not its own.
        let go = "package jar\ntype A struct{}\ntype B struct{}\nfunc (b B) Take() {}\n\
                  func (a A) Put() {}\nfunc Take() {}\n";
        let host = find(
            "go",
            &[go, "package jar\nfunc (a *A) Get() bool { return true }"],
        )
        .unwrap();
        assert!(host.is_struct && !host.generic);
        assert_eq!(host.package.as_deref(), Some("jar"));
        let gives = |name: &str| host.method(name, &[]).unwrap().map(|m| m.gives.clone());
        assert_eq!(gives("Take"), None);
        assert_eq!(gives("Put"), Some(Gives::Nothing));
        assert_eq!(gives("Get"), Some(Gives::Bool));
        for (lang, src, is_struct, generic) in [
            ("go", "type A interface{ M() }", false, false),
            ("go", "type A int; func (a *A) M() {}", true, false),
            ("go", "type A B; type B interface{}", false, false),
            ("go", "type A[T any] struct{}", true, true),
            ("rs", "trait A {}", false, false),
            ("rs", "struct A<'a>(&'a str);", true, true),
            ("rs", "trait A<T> {}", false, true),
            ("rs", "trait A<T = i64> {}", false, false),
            ("rs", "struct A<T: Default = i64>(T);", true, false),
            ("rs", "struct A<const N: usize = 3>;", true, false),
            ("rs", "struct A<T: Iterator<Item = i64>>(T);", true, true),
            ("ts", "class A<T extends { f: () => void }> {}", false, true),
            ("ts", "class A<T extends object = {}> {}", false, false),
            ("ts", "class A<T = number, U = T> {}", false, false),
            ("ts", "class A<T, U = T> {}", false, true),
            ("java", "class A {}", false, false),
            ("kt", "class A<T>", false, true),
            ("ts", "abstract class A {}", false, false),
        ] {
            let host = find(lang, &[src]).expect(src);
            assert_eq!(
                (host.is_struct, host.generic),
                (is_struct, generic),
                "{src}"
            );
        }
        for (src, internal) in [
            ("class A", false),
            ("internal class A", true),
            ("@Internal open class A", false),
            ("@Suppress(\"x\")\ninternal open class A", true),
            ("internal interface A", true),
            ("internal class B\nclass A { internal fun f() {} }", false),
        ] {
            assert_eq!(find("kt", &[src]).unwrap().internal, internal, "{src}");
        }
        assert!(find("go", &["type B struct{}"]).is_none());
        let twice = find("rs", &["struct A;", "struct A<T>(T);"]).unwrap();
        assert!(twice.is_struct && twice.generic);
        assert_eq!(
            Host::find("rs", &["struct A;", "trait A {}"], "A").unwrap_err(),
            "A is declared several times, as different kinds of types"
        );
        let packages = |code: &[&str]| find("java", code).unwrap().package;
        let (one, two) = ("package a; class A {}", "package b; class A {}");
        assert_eq!(packages(&[one, one]).as_deref(), Some("a"));
        assert_eq!(packages(&[one, two]), None);

        let rust = "struct A; impl A { fn a(&mut self) {} fn b(&self) {} fn c(self) {} }";
        let host = find("rs", &[rust]).unwrap();
        let changes = |name| host.methods(name)[0].changes;
        assert_eq!(
            [changes("a"), changes("b"), changes("c")],
            [true, false, false]
        );
    }

    #[test]
    fn a_call_means_the_method_that_takes_its_arguments() {
        use Kind::*;
        let find = |lang: &str, src: &str| Host::find(lang, &[src], "A").unwrap().unwrap();
        let takes = |lang: &str, params: &str, args: &[Kind]| {
            let src = match lang {
                "go" => format!("type A interface {{ m({params}) }}"),
                "rs" => format!("trait A {{ fn m(&self, {params}); }}"),
                "java" => format!("interface A {{ void m({params}); }}"),
                "kt" => format!("interface A {{ fun m({params}) }}"),
                _ => format!("interface A {{ m({params}): void }}"),
            };
            let host = find(lang, &src);
            host.method("m", args).unwrap().is_some()
        };
        for (lang, params, args, fits) in [
            ("go", "", &[][..], true),
            ("go", "", &[Int], false),
            ("go", "a, b int", &[Int, Int], true),
            ("go", "a, b int", &[Int], false),
            ("go", "int, bool", &[Int, Bool], true),
            ("go", "int, bool", &[Bool, Int], false),
            ("go", "string", &[Int], false),
            ("go", "a ...int", &[], true),
            ("go", "a ...int", &[Int, Int], true),
            ("go", "a ...int", &[Int, Bool], false),
            ("go", "a Coin", &[Int], true),
            ("go", "a bool", &[Int], false),
            ("go", "a int", &[Bool], false),
            ("rs", "a: bool", &[Int], false),
            ("rs", "a: i64", &[Bool], false),
            ("java", "boolean a", &[Int], false),
            ("java", "Boolean a", &[Int], false),
            ("java", "Boolean a", &[Bool], true),
            ("java", "int... a", &[Bool], false),
            ("java", "final int... a", &[Bool], false),
            ("java", "final int... a", &[Int, Int], true),
            ("ts", "this: A, a: number", &[Int], true),
            ("rs", "a: i64, b: bool", &[Int, Bool], true),
            ("rs", "a: &str", &[Bool], false),
            (
                "java",
                "final int a, boolean... b",
                &[Int, Bool, Bool],
                true,
            ),
            ("java", "String a", &[Int], false),
            ("java", "/* c */ long a", &[Int], true),
            ("java", "T a", &[Bool], true),
            ("kt", "a: Int, b: Boolean = true", &[Int], true),
            ("kt", "a: Int, b: Boolean = true", &[Int, Bool], true),
            ("kt", "a: Int, b: Boolean = true", &[], false),
            ("kt", "vararg a: Int, b: Boolean = true", &[Int, Int], true),
            ("kt", "@X(\"no vararg\") a: Int", &[Int, Int], false),
            ("kt", "@X vararg a: Int", &[Int, Int], true),
            ("kt", "a: Char", &[Int], false),
            ("ts", "a: number, b?: boolean", &[Int], true),
            ("ts", "a: number, b?: boolean", &[Int, Bool, Int], false),
            ("ts", "this: A, ...a: any", &[Int, Bool], true),
            ("ts", "a: string", &[Bool], false),
        ] {
            assert_eq!(takes(lang, params, args), fits, "{lang} {params} {args:?}");
        }
        let ts = "class A { m(a: number, b = 3): void {} }";
        assert!(find("ts", ts).method("m", &[Int]).unwrap().is_some());

        let java = "class A { void a() throws Full {} void b() {} boolean b(int n) { return true; }
                    void c(int n) {} void c(long n) {} int d(int n) { return 1; } void d(long n) {}
                    boolean e(Coin c) { return true; } boolean e(T c) throws Full { return true; } }";
        let host = find("java", java);
        let gives = |name: &str, args: &[Kind]| host.method(name, args).unwrap().unwrap();
        assert!(gives("a", &[]).throws && !gives("b", &[]).throws);
        assert_eq!(gives("b", &[]).gives, Gives::Nothing);
        assert_eq!(gives("b", &[Int]).gives, Gives::Bool);
        assert_eq!(gives("c", &[Int]).gives, Gives::Nothing);
        assert_eq!(gives("d", &[Int]).gives, Gives::Value(all(&["int"])));
        assert_eq!(
            host.method("e", &[Int]).unwrap_err(),
            "has several methods called e with different results that could take \
             these arguments. Bind a small method with a name of its own"
        );
        // The compiler prefers the very type of the argument.
        for (lang, src) in [
            ("java", "class A { boolean f(int n) { return true; } void f(Coin c) {} void f(int... n) {} }"),
            ("java", "class A { void f(long n) {} void f(Object n) throws Full {} boolean f(int n) {} }"),
            ("kt", "class A { fun f(c: Coin) {}\n fun f(n: kotlin.Int): Boolean = true }"),
            ("java", "class A { void f(boolean b) {} boolean f(int n) {} void f(Object b) {} }"),
            ("java", "class A { boolean f(long n) {} private void f(int n) {} }"),
            ("java", "class A { boolean f(int n) {} void f(int n[]) {} }"),
            ("kt", "class A { fun f(n: Any): Boolean = true\n private fun f(n: Int) {} }"),
            ("kt", "class A { fun f(n: Any): Boolean = true\n protected fun f(n: Int) {} }"),
            ("java", "class A { void f(Object n) {} protected boolean f(int n) {} }"),
        ] {
            let host = find(lang, src);
            let gives = &host.method("f", &[Int]).unwrap().unwrap().gives;
            assert_eq!(*gives, Gives::Bool, "{src}");
        }
        for (lang, src) in [
            (
                "java",
                "class A { boolean f(boolean b) {} void f(Object b) {} void f(Boolean b) {} }",
            ),
            (
                "kt",
                "class A { fun f(b: Boolean): Boolean = true\n fun f(b: Any) {} }",
            ),
        ] {
            let host = find(lang, src);
            let gives = &host.method("f", &[Bool]).unwrap().unwrap().gives;
            assert_eq!(*gives, Gives::Bool, "{src}");
        }
        // TypeScript prefers the first one that fits, whatever its type.
        for ts in [
            "interface A { f(n: any): void; f(n: number): boolean }",
            "interface A { f(n: number | string): boolean; f(n: number): void }",
        ] {
            assert!(find("ts", ts).method("f", &[Int]).is_err(), "{ts}");
        }
        // Annotations and comments are not modifiers.
        for (lang, src) in [
            (
                "java",
                "class A { @X(\"a private one\") /* private */ public int f(int n) {} }",
            ),
            (
                "kt",
                "class A {\n @X(\"a private suspend one\") /* private */ fun f(n: Int): Int = 1\n}",
            ),
        ] {
            let host = find(lang, src);
            let method = host.method("f", &[Int]).unwrap().expect(src);
            assert!(matches!(method.gives, Gives::Value(_)), "{src}");
        }
        let ts = "interface A { f(n?: number): void; f(): boolean }";
        assert!(find("ts", ts).method("f", &[]).is_err());
        let java = "class A { boolean f(int n[]) {} void f(Object n) {} }";
        assert!(find("java", java).method("f", &[Int]).is_err());
        // Callers do not see the declaration that has the body.
        let ts = "class A { m(a: number): boolean; m(a: string): void; m(a: any): any {} }";
        let host = find("ts", ts);
        assert_eq!(host.methods("m").len(), 2);
        assert_eq!(
            host.method("m", &[Int]).unwrap().unwrap().gives,
            Gives::Bool
        );
    }

    #[test]
    fn other_names_for_types() {
        let rust = |types: &str, result: &str| {
            let src = format!("{types} trait A {{ fn a(&self) -> {result}; }}");
            gives("rs", &src).remove(0).1
        };
        let own = "type Result<T> = std::result::Result<T, Full>;";
        assert_eq!(rust(own, "Result<bool>"), Gives::ResultBool);
        assert_eq!(rust(own, "Result<()>"), Gives::Result(None));
        let odd = "type Result<E> = std::result::Result<bool, E>;";
        assert_eq!(rust(odd, "Result<Full>"), other("Result<Full>"));
        for (types, result, expected) in [
            (
                "type Result<T> = std::io::Result<T>;",
                "Result<()>",
                Gives::Result(None),
            ),
            (
                "type Result<T> = anyhow::Result<T>;",
                "self::Result<bool>",
                Gives::ResultBool,
            ),
            (
                "type Result = std::result::Result<(), Full>;",
                "Result",
                Gives::Result(None),
            ),
            (
                "type Put<T: Copy, E = Full> = Result<T, E>;",
                "Put<()>",
                Gives::Result(None),
            ),
            (
                "type Maybe<T> = Option<T>;",
                "Maybe<u8>",
                Gives::Option("u8".into()),
            ),
            (
                "type Result<T = ()> = std::result::Result<T, Full>;",
                "Result",
                Gives::Result(None),
            ),
            (
                "type Result<T = bool> = std::result::Result<T, Full>;",
                "Result",
                Gives::ResultBool,
            ),
            (
                "type Result<T> = std::result::Result<T, Full>;",
                "Result",
                other("Result"),
            ),
            // Not the one that the files declare.
            (odd, "std::result::Result<(), Full>", Gives::Result(None)),
        ] {
            assert_eq!(rust(types, result), expected, "{types}");
        }
        let whole = "type Answer = Result<bool, Full>;";
        assert_eq!(rust(whole, "Answer"), Gives::ResultBool);
        assert_eq!(rust("", "Result"), other("Result"));
        // One name for two types says nothing.
        let two = "mod a { type B = bool; } mod b { type B = i64; }";
        assert_eq!(rust(two, "B"), other("B"));
        assert_eq!(rust("type B = C; type C = B;", "B"), other("B"));
    }

    #[test]
    fn answers_do_not_hide_in_other_types() {
        let rust = |result: &str| {
            let src = format!(
                "type Added = bool; type Maybe<T> = Option<T>; type Flag<T> = (T, bool);
                 impl Not for B {{ type Output = i64; }} trait C {{ type Count = i64; }}
                 mod d {{ pub type Inner = bool; }}
                 trait A {{ fn a(&self) -> {result}; }}"
            );
            gives("rs", &src).remove(0).1
        };
        assert_eq!(rust("Result<self::Added, Full>"), Gives::ResultBool);
        assert_eq!(rust("crate::d::Inner"), Gives::Bool);
        for result in [
            "Result<Maybe<u8>,Full>",
            "Result<((bool,u8),u8),Full>",
            "Result<&'static bool,Full>",
            "Result<[bool;1],Full>",
            "Result<d::Inner,Full>",
            "Option<Box<Added>>",
            "Option<Flag<u8>>",
            "Flag<u8>",
            // Associated types and types of other languages.
            "Output",
            "Count",
            "Long",
        ] {
            assert_eq!(rust(result), other(result));
        }
        let list = Gives::Result(Some("Vec<bool>".into()));
        assert_eq!(rust("Result<Vec<bool>, Full>"), list);

        let go = |result: &str| {
            let types = "package a\ntype Failure interface{ error }\ntype Short bool\n\
                         type Order interface{ Save() error }\ntype Coin struct{ ok bool }\n\
                         type Loop []Loop\ntype Undo func() error\ntype Result struct{ ok bool }\ntype Round Trip\ntype Trip Round\n";
            let src = format!("{types}type A interface {{ a() {result} }}");
            gives("go", &src).remove(0).1
        };
        for result in [
            "(Failure,bool)",
            "(*Short,error)",
            "(struct{ok bool},error)",
            "(Maybe[bool],error)",
            "Short",
        ] {
            assert_eq!(go(result), other(result));
        }
        for value in [
            "Order",
            "Coin",
            "*Coin",
            "Result",
            "*sql.Result",
            "Undo",
            "func()error",
            "Loop",
            "Round",
            "map[string]bool",
        ] {
            assert_eq!(
                go(&format!("({value}, error)")),
                Gives::Error(all(&[value]))
            );
        }
    }

    #[test]
    fn every_way_to_declare_a_type() {
        for (lang, src, is_struct) in [
            ("rs", "enum A { B } impl A { fn m(&self) {} }", true),
            ("rs", "union A { b: u8 } impl A { fn m(&self) {} }", true),
            ("java", "enum A { B; void m() {} }", false),
            ("java", "record A(int n) { void m() {} }", false),
            ("kt", "object A { fun m() {} }", false),
            ("kt", "enum class A { B; fun m() {} }", false),
            (
                "kt",
                "class A(b: B) : B by b {\n val n = 0\n fun m() {}\n}",
                false,
            ),
            ("kt", "class A : B by C() {\n fun m() {}\n}", false),
            ("ts", "class A { m = (n: number): void => {} }", false),
            ("ts", "class A { m = function (): void {} }", false),
            ("ts", "class A { m: () => void = f; }", false),
            ("ts", "interface A { m: (n: number) => void }", false),
            ("ts", "type A = { m(): void }", false),
            ("ts", "type A = B & { m: () => void }", false),
            ("ts", "class A {} interface A { m(): void }", false),
            ("ts", "interface A { m: ((n: number) => void) }", false),
            (
                "ts",
                "type Put = Take; type Take = (n: number) => void; class A { m: Put = f }",
                false,
            ),
        ] {
            let host = Host::find(lang, &[src], "A").unwrap().expect(src);
            assert_eq!(host.is_struct, is_struct, "{src}");
            let gives: Vec<_> = host.methods("m").iter().map(|m| &m.gives).collect();
            assert_eq!(gives, [&Gives::Nothing], "{src}");
        }
    }

    #[test]
    fn properties_of_typescript_without_a_visible_function() {
        let gives = |member: &str| {
            let host = Host::find("ts", &[&format!("class A {{ {member} }}")], "A");
            let method = host.unwrap().unwrap().methods("m")[0].clone();
            assert!(method.takes(&[]) && method.takes(&[Kind::Int, Kind::Bool]));
            method.gives
        };
        assert_eq!(gives("m = later(f);"), Gives::Undeclared);
        assert_eq!(gives("m: Put = f;"), Gives::Undeclared);
        assert_eq!(gives("m: { (n: number): void } = f;"), Gives::Undeclared);
        assert_eq!(gives("m: (Put | string)[] = f;"), Gives::Undeclared);
    }

    #[test]
    fn a_go_package_has_several_files() {
        let method = "package a\nfunc (x A) M() (Added, error) { panic(0) }";
        let find = |code: &[&str]| Host::find("go", code, "A").unwrap();
        // Only a type that is no interface has a receiver.
        assert!(find(&[method]).unwrap().is_struct);
        assert!(find(&["package a"]).is_none());
        let types = "package a\ntype Added = bool";
        for more in [
            &[][..],
            &["package a\ntype A struct{}"],
            &["type A int", "type A int"],
        ] {
            let host = find(&[&[method, types], more].concat()).unwrap();
            assert!(host.is_struct);
            assert_eq!(host.methods("M")[0].gives, Gives::BoolError(all(&[])));
        }
    }
}
