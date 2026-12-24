//! Reads declarations with the parser of each language.
use super::{Field, Gives, Holds, Host, Method, Param};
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
            host: name.to_owned(),
            go: lang == "go",
            jvm: matches!(lang, "java" | "kt"),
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
                        host.fields.extend(fields(lang, n, src, name, &names));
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

/// Types that the files declare.
#[derive(Default)]
struct Names {
    /// Classes, structs, enums and the like: no number is one of them.
    own: BTreeSet<String>,
    /// Java and Kotlin: enums, with the types around them.
    enums: BTreeSet<String>,
    /// The type that is bound.
    host: String,
    go: bool,
    jvm: bool,
    /// Other names for a type. `None` if one name stands for several.
    same: BTreeMap<String, Option<String>>,
    /// Rust: names for `Result<T, …>` and `Option<T>` whose first parameter is
    /// that `T`, and what `T` is if it is left out.
    wraps: BTreeMap<String, (String, Option<String>)>,
    /// What a type can hold: the target of an alias, the type that a type of Go
    /// is made from, or the types that an interface of Go embeds. Fields of
    /// structs are data and not here.
    inside: BTreeMap<String, Vec<String>>,
    /// Go: types that hold any value with their methods.
    interfaces: BTreeSet<String>,
}

impl Names {
    /// Java and Kotlin: the enum that this type means in the type that is bound.
    fn choice(&self, ty: &str) -> Option<&str> {
        let ends = |path: &str, end: &str| {
            let before = path.strip_suffix(end);
            before.is_some_and(|before| before.is_empty() || before.ends_with('.'))
        };
        let all: Vec<_> = self.enums.iter().filter(|path| ends(path, ty)).collect();
        let host = &self.host;
        let own = [format!("{host}.{ty}"), format!("{host}.Companion.{ty}")];
        let own = all
            .iter()
            .find(|path| own.iter().any(|own| ends(path, own)));
        let found = own.or_else(|| all.iter().find(|path| **path == ty));
        let only = all.first().filter(|_| all.len() == 1);
        found.or(only).map(|path| path.as_str())
    }

    fn add(&mut self, n: Node, src: &str) {
        let own = match n.kind() {
            "struct_item"
            | "enum_item"
            | "union_item"
            | "class_declaration"
            | "abstract_class_declaration"
            | "enum_declaration"
            | "record_declaration"
            | "object_declaration"
            | "interface_declaration" => true,
            "type_spec" => n.child_by_field_name("type").is_some_and(|ty| {
                let method = |c: Node| c.kind() == "method_elem";
                ty.kind() == "struct_type"
                    || ty.kind() == "interface_type" && children(ty).into_iter().any(method)
            }),
            _ => false,
        };
        if own {
            let name = field(n, "name", src).unwrap_or_default();
            self.own.insert(name.to_owned());
            // `enum class Kid` in Kotlin.
            let word = |c: Node| &src[c.byte_range()] == "enum";
            let marked =
                |c: Node| word(c) || c.kind() == "modifiers" && children(c).into_iter().any(word);
            if self.jvm && (n.kind() == "enum_declaration" || children(n).into_iter().any(marked)) {
                let mut path = name.to_owned();
                let mut parent = n.parent();
                while let Some(around) = parent {
                    let companion = around.kind() == "companion_object";
                    if companion || around.kind().ends_with("_declaration") {
                        let name = field(around, "name", src);
                        path = format!("{}.{path}", name.unwrap_or("Companion"));
                    }
                    parent = around.parent();
                }
                self.enums.insert(path);
            }
        }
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
            "interface_type" => {
                self.interfaces.insert(name.to_owned());
                inside.extend(
                    children(target)
                        .into_iter()
                        .filter(|c| c.kind() == "type_elem")
                        .map(|c| text(c, src)),
                );
            }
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

    /// Go: the type that a type of the files is made from.
    fn base(&self, ty: &str) -> String {
        let mut ty = ty.to_owned();
        for _ in 0..9 {
            match self.inside.get(&ty).map(Vec::as_slice) {
                Some([below]) if !self.interfaces.contains(&ty) => ty = self.resolve(below),
                _ => break,
            }
        }
        ty
    }

    /// What a field of this type holds.
    fn kept(&self, lang: &str, written: &str) -> String {
        let ty = self.resolve(written);
        match self.base(&ty) {
            // A type made from one of these has none of its methods.
            base if lang == "go" && !base.starts_with("atomic.") => base,
            _ => ty,
        }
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
    // TypeScript: `get n()` is read like a field.
    if has("get") || has("set") {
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
        None => (None, false),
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
    let written = match lang {
        // `(n int)`
        "go" => {
            let result = n.child_by_field_name("result");
            result.and_then(|result| results(result, src, names).pop())
        }
        _ => {
            let ty = result.or_else(|| n.child_by_field_name("type"));
            ty.map(|ty| text(ty, src))
        }
    };
    let written = written.unwrap_or_default();
    let written = written.trim_start_matches(':');
    let later = [
        "Promise<",
        "Future<",
        "CompletableFuture<",
        "CompletionStage<",
    ];
    let barred = match lang {
        "go" => {
            let result = n.child_by_field_name("result");
            result.is_some_and(|result| results(result, src, names).len() > 1)
        }
        "rs" => {
            let list = n.child_by_field_name("parameters").map(children);
            let first = list.unwrap_or_default().into_iter().find(|c| c.is_named());
            let receiver = first.map_or_else(String::new, |p| text(p, src));
            let shared = receiver.starts_with('&') && receiver.ends_with("self");
            !(shared || receiver == "self:&Self") || modifiers("unsafe")
        }
        "ts" => {
            // `getN = async () => 1`
            let within = function.map(children).unwrap_or_default();
            has("static") || within.iter().any(|part| part.kind() == "async")
        }
        _ => modifiers("static"),
    };
    let access = parts.iter().find(|p| p.kind() == "accessibility_modifier");
    let private = access.is_some_and(|p| &src[p.byte_range()] != "public");
    let barred = barred
        || parts.iter().any(|part| {
            // Rust: a lifetime is found by the compiler.
            let life = |p: &Node| !p.is_named() || p.kind().contains("lifetime");
            part.kind() == "type_parameters" && !children(*part).iter().all(life)
        })
        || later.iter().any(|start| written.starts_with(start));
    let method = Method {
        gives,
        value: names.kept(lang, written),
        private: private || called.starts_with('#'),
        barred,
        fails,
        changes,
        throws: has("throws"),
        params,
    };
    Some((called.to_owned(), method))
}

/// The fields that a declaration of the type adds. Those of the class itself
/// (`static`) say nothing about one object.
fn fields(lang: &str, n: Node, src: &str, host: &str, names: &Names) -> Vec<Field> {
    let parts = children(n);
    let words: Vec<_> = parts
        .iter()
        .filter(|part| matches!(part.kind(), "modifiers" | "accessibility_modifier"))
        .flat_map(|part| children(*part))
        .map(|word| &src[word.byte_range()])
        .collect();
    let is = |word: &str| words.contains(&word) || parts.iter().any(|part| part.kind() == word);
    let ty = n.child_by_field_name("type");
    let mut within = n;
    let mut found = Vec::new();
    match n.kind() {
        "field_declaration" if lang == "java" => {
            for one in parts.iter().filter(|p| p.kind() == "variable_declarator") {
                found.extend(one.child_by_field_name("name"));
            }
        }
        "field_declaration" => {
            found.extend(n.children_by_field_name("name", &mut n.walk()));
            // Go: `type Jar struct { n int }`. Rust has one list less.
            let list = n.parent().and_then(|list| list.parent());
            within = match list {
                Some(list) if list.kind() == "struct_type" => list,
                _ => n.parent().unwrap_or(n),
            };
        }
        "property_declaration" => {
            let one = parts.iter().find(|p| p.kind() == "variable_declaration");
            found.extend(one.and_then(|one| one.named_child(0)));
        }
        // Kotlin: `class Jar(val n: Int)`
        "class_parameter" if is("val") || is("var") => {
            found.extend(parts.iter().find(|p| p.kind() == "identifier"));
            within = n.parent().and_then(|list| list.parent()).unwrap_or(n);
        }
        "public_field_definition" | "property_signature" if held(n).is_none() => {
            found.extend(n.child_by_field_name("name"));
        }
        "method_definition" | "method_signature" | "abstract_method_signature" if is("get") => {
            found.extend(n.child_by_field_name("name"));
        }
        // TypeScript: `constructor(private n: number)`
        "required_parameter" | "optional_parameter"
            if is("accessibility_modifier") || is("readonly") =>
        {
            found.extend(n.child_by_field_name("pattern"));
            within = n.parent().and_then(|list| list.parent()).unwrap_or(n);
        }
        _ => {}
    }
    if found.is_empty() || is("static") || owner(lang, within, src) != Some(host) {
        return Vec::new();
    }
    // Only the adapter for Go asks for the type.
    let ty = ty.map_or_else(String::new, |ty| {
        names.kept(lang, text(ty, src).trim_start_matches(':'))
    });
    let field = |name: Node| {
        let name = src[name.byte_range()].to_owned();
        Field {
            private: is("private")
                || lang == "kt" && is("protected")
                || lang == "ts" && is("protected")
                || name.starts_with('#'),
            name,
            ty: ty.clone(),
        }
    };
    found.into_iter().map(field).collect()
}

/// The function in a property of TypeScript, as far as the files show it.
fn held(property: Node) -> Option<Node> {
    match property.child_by_field_name("type") {
        Some(ty) => ty.named_child(0).filter(|ty| ty.kind() == "function_type"),
        None => property
            .child_by_field_name("value")
            .map(|value| {
                let mut value = value;
                while value.kind() == "parenthesized_expression" {
                    match value.named_child(0) {
                        Some(inner) => value = inner,
                        None => break,
                    }
                }
                value
            })
            .filter(|f| matches!(f.kind(), "arrow_function" | "function_expression")),
    }
}

/// The parameters without the object itself, and whether Rust changes that.
fn params(lang: &str, n: Node, src: &str, names: &Names) -> (Option<Vec<Param>>, bool) {
    let mut found: Vec<Param> = Vec::new();
    let mut changes = false;
    let list = n.child_by_field_name("parameters").or_else(|| {
        children(n)
            .into_iter()
            .find(|c| c.kind() == "function_value_parameters")
    });
    // TypeScript: `n => …`
    if let Some(name) = n.child_by_field_name("parameter") {
        let param = Param {
            name: text(name, src),
            ty: String::new(),
            holds: Holds::Other,
            exact: false,
            optional: false,
            rest: false,
        };
        return (Some(vec![param]), false);
    }
    let Some(list) = list else {
        return (None, false);
    };
    let mut rest = false;
    for p in children(list) {
        let ty = p.child_by_field_name("type").or_else(|| {
            let mut parts = children(p).into_iter().filter(|c| c.is_named());
            match p.kind() {
                "parameter" => parts.nth(1),
                "spread_parameter" => parts.find(|c| c.kind() != "modifiers"),
                _ => None,
            }
        });
        let mut ty = ty.map_or_else(String::new, |ty| text(ty, src));
        // Java: `int n[]`
        if let Some(after) = p.child_by_field_name("dimensions") {
            ty += &text(after, src);
        }
        // TypeScript: `n = 1` has the type of the value.
        let default = p.child_by_field_name("value").filter(|_| ty.is_empty());
        let guessed = default.map(|value| match value.kind() {
            "true" | "false" => "boolean",
            "number" if src[value.byte_range()].ends_with('n') => "bigint",
            "number" => "number",
            "string" | "template_string" => "string",
            "array" | "object" => "object",
            _ => "",
        });
        let ty = guessed.unwrap_or(ty.trim_start_matches(':'));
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
                // TypeScript: `...n: number[]`
                let one = match (lang, pattern) {
                    ("ts", Some("rest_pattern")) => ty.strip_suffix("[]").unwrap_or(ty),
                    _ => ty,
                };
                let (mut holds, exact) = holds(lang, one, names);
                if matches!(pattern, Some("object_pattern" | "array_pattern")) {
                    holds = Holds::Never;
                }
                let param = Param {
                    name: String::new(),
                    ty: ty.to_owned(),
                    holds,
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
                let called = param_names(lang, p, src);
                if called.is_empty() {
                    found.push(param.clone());
                }
                found.extend(called.into_iter().map(|name| Param {
                    name,
                    ..param.clone()
                }));
            }
            _ => {}
        }
    }
    (Some(found), changes)
}

/// The names of one declaration, which in Go can hold several parameters.
fn param_names(lang: &str, p: Node, src: &str) -> Vec<String> {
    let mut names: Vec<_> = match lang {
        "go" => p.children_by_field_name("name", &mut p.walk()).collect(),
        "java" => {
            let within = children(p)
                .into_iter()
                .find(|c| c.kind() == "variable_declarator");
            let name = within.unwrap_or(p).child_by_field_name("name");
            name.into_iter().collect()
        }
        "kt" => children(p).into_iter().filter(|c| c.is_named()).collect(),
        _ => p.child_by_field_name("pattern").into_iter().collect(),
    };
    if lang == "kt" {
        names.truncate(1);
    }
    let name = |n: Node| {
        let name = text(n, src);
        let name = name.trim_start_matches("...");
        name.strip_prefix("mut ").unwrap_or(name).to_owned()
    };
    names.into_iter().map(name).collect()
}

/// What a parameter of this type can take, and whether it is the very type that
/// the adapter gives.
fn holds(lang: &str, written: &str, names: &Names) -> (Holds, bool) {
    let given = match lang {
        "java" => ["boolean", "int", "String"],
        "kt" => ["Boolean", "Int", "String"],
        // Go and Rust have one method of a name, so there it does not matter.
        _ => ["boolean", "number", "string"],
    };
    let exact = given.contains(&short(written));
    if lang != "ts" {
        return (one(lang, written, names), exact);
    }
    // A union takes what one of its types takes.
    let mut kinds: Vec<Holds> = Vec::new();
    for part in split(names.resolve(written).trim_start_matches('|'), '|') {
        let part = bare(part);
        if !matches!(part, "undefined" | "null") {
            let part = names.resolve(part);
            let inner = split(part.trim_start_matches('|'), '|');
            kinds.extend(inner.into_iter().map(bare).map(|ty| one(lang, ty, names)));
        }
    }
    let first = |wanted: fn(&Holds) -> bool| kinds.iter().find(|kind| wanted(kind)).cloned();
    let boolean = first(|kind| *kind == Holds::Bool);
    let number = first(|kind| *kind == Holds::Number("number".to_owned()))
        .or_else(|| first(|kind| matches!(kind, Holds::Number(_))));
    let name = first(|kind| matches!(kind, Holds::Text(_)));
    let holds = match (first(|kind| *kind == Holds::Other), boolean, number) {
        (Some(other), ..) => other,
        (None, Some(_), Some(_)) => Holds::Other,
        (None, boolean, number) => match (boolean.or(number), name) {
            (Some(other), Some(_)) => Holds::OrText(Box::new(other)),
            (only, name) => only.or(name).unwrap_or(Holds::Never),
        },
    };
    (holds, exact)
}

/// The same for a type that is not a union.
fn one(lang: &str, written: &str, names: &Names) -> Holds {
    let mut resolved = names.resolve(written);
    match lang {
        "go" => resolved = names.base(&resolved),
        // Kotlin: `Long?`
        "kt" => resolved = names.resolve(resolved.trim_end_matches('?')),
        _ => {}
    }
    let ty = match short(&resolved) {
        "std::string::String" => "String",
        ty => ty,
    };
    let starts = |all: &[&str]| all.iter().any(|start| ty.starts_with(start));
    let never = match lang {
        "go" => starts(&["*", "[", "map[", "func(", "chan", "<-", "struct{"]),
        "rs" => {
            let into = ["impl Into<i64>", "impl Into<bool>"];
            starts(&["&", "(", "[", "fn(", "*"]) || ty.ends_with('>') && !into.contains(&ty)
        }
        "java" | "kt" => {
            starts(&["("])
                || ty.ends_with(['>', ']'])
                || lang == "kt" && ty.ends_with("Array")
                || matches!(
                    last_part(ty),
                    "BigDecimal"
                        | "BigInteger"
                        | "OptionalInt"
                        | "OptionalLong"
                        | "UInt"
                        | "ULong"
                        | "UByte"
                        | "UShort"
                )
        }
        _ => {
            starts(&["{", "[", "`"])
                || ty.ends_with("[]")
                || ty.contains("=>")
                // Branded: `number & { readonly brand: "Coins" }`
                || split(ty, '&').len() > 1
                || ty.ends_with('>')
                    && matches!(
                        generic(ty).0,
                        "Array" | "ReadonlyArray" | "Set" | "ReadonlySet" | "Map" | "ReadonlyMap"
                            | "Record" | "Promise"
                    )
                || matches!(ty, "Date" | "String" | "symbol" | "object" | "never" | "void")
                || ty.parse::<f64>().is_ok()
        }
    };
    let text = match lang {
        "rs" => {
            matches!(ty, "String" | "impl Into<String>" | "impl AsRef<str>")
                // `&'a str`
                || ty.starts_with('&') && ty.ends_with("str") && !ty.contains("mut ")
        }
        // The values of a type such as `"ana" | "ben"`.
        "ts" => ty == "string" || starts(&["\"", "'"]),
        "go" => ty == "string",
        _ => ty == "String",
    };
    if let Some(path) = names.choice(ty) {
        Holds::Enum(path.to_owned())
    } else if text {
        Holds::Text(ty.to_owned())
    } else if matches!(ty, "bool" | "boolean" | "Boolean") {
        Holds::Bool
    } else if number(lang, ty) {
        Holds::Number(ty.to_owned())
    } else if lang == "go" && ty == "context.Context" {
        Holds::Context
    } else if never || character(ty) || names.own.contains(local(ty)) {
        Holds::Never
    } else {
        Holds::Other
    }
}

/// The last part of a path in Java and Kotlin.
fn last_part(path: &str) -> &str {
    path.rsplit('.').next().unwrap_or_default()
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
        | "struct_item"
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
    use super::super::{Call, From, Kind};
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
        let gives = |name: &str| {
            host.method(name, &NOTHING, &|_, _| true)
                .unwrap()
                .map(|m| m.0.gives.clone())
        };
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

    const NOTHING: Call = Call {
        actor: None,
        copy: Kind::Int,
        args: &[],
    };

    /// What goes into the parameters of the method `m`: `a` and `b` are arguments
    /// of the action (`!` for a Boolean), and `Kid` is its actor.
    fn passed(lang: &str, params: &str, call: &str) -> Result<String, String> {
        let src = match lang {
            "go" => {
                format!("type A interface {{ m({params}) }}; type Coins int; type Box struct{{}}; type Clock interface {{ Now() int }}; type Named interface {{ fmt.Stringer; Now() int }}; type Any interface {{}}; type Same interface {{ any }}")
            }
            "rs" => format!("trait A {{ fn m(&self, {params}); }}"),
            "java" => format!("interface A {{ void m({params}); }}"),
            "kt" => format!("interface A {{ fun m({params}) }}"),
            _ => format!("class A {{ m({params}): void {{}} }}"),
        };
        let host = Host::find(lang, &[&src], "A").unwrap().unwrap();
        let args: Vec<_> = call
            .split_whitespace()
            .filter(|word| *word != "Kid")
            .map(|word| match word.strip_suffix('!') {
                Some(name) => (name.to_owned(), Kind::Bool),
                None => (word.to_owned(), Kind::Int),
            })
            .collect();
        let call = Call {
            actor: call.starts_with("Kid").then_some("Kid"),
            copy: Kind::Int,
            args: &args,
        };
        let (_, passed) = host
            .method("m", &call, &|_, _| true)?
            .expect("a method in the file");
        let shown = passed.iter().map(|(from, param)| {
            assert!(param.is_some());
            match from {
                From::Context => "context",
                From::Actor => "Kid",
                From::Argument(i) => &args[*i].0,
            }
        });
        Ok(shown.collect::<Vec<_>>().join(" "))
    }

    #[test]
    fn names_decide_where_arguments_go() {
        for (lang, params, call, expected) in [
            // By name, in any order and spelling.
            ("go", "", "", ""),
            ("go", "a, b int", "a b", "a b"),
            ("go", "b, a int", "a b", "b a"),
            ("java", "int theCoins, int b", "b the_coins", "the_coins b"),
            ("rs", "mut the_coins: i64", "theCoins", "theCoins"),
            // One place for one argument.
            ("go", "n int", "a", "a"),
            ("go", "n int, b bool", "a b!", "a b"),
            ("ts", "n: number", "a", "a"),
            // The number of the copy: by its name, or in the last free place.
            ("go", "kid, a int", "Kid a", "Kid a"),
            ("go", "a, kid int", "Kid a", "a Kid"),
            ("go", "a, kidID int", "Kid a", "a Kid"),
            ("ts", "a: number, id?: string", "Kid a", "a"),
            ("kt", "a: Int, id: UUID = next()", "Kid a", "a"),
            ("ts", "a: number, id?: number", "Kid a", "a Kid"),
            ("go", "a, id int", "Kid n", "n Kid"),
            ("kt", "a: Int, actor: Int", "Kid a", "a Kid"),
            ("go", "n int", "Kid", "Kid"),
            // The very name of the actor comes before `id`.
            ("go", "id, kidID int", "Kid item", "item Kid"),
            ("go", "actor, kid int", "Kid item", "item Kid"),
            // Two parameters whose names are nearly the same.
            ("go", "ab, a_b int", "a_b ab", "ab a_b"),
            ("go", "eF, cD, aB int", "a_b c_d e_f", "e_f c_d a_b"),
            ("go", "int, int", "Kid a b", "a b"),
            ("go", "N, n int", "n N", "N n"),
            // It may have no place.
            ("go", "", "Kid", ""),
            ("go", "a int", "Kid a", "a"),
            ("ts", "a: number, force = false", "Kid a", "a"),
            // Go: a method of an interface may name nothing.
            ("go", "int, bool", "a b!", "a b"),
            ("go", "int, int, bool", "Kid a b!", "Kid a b"),
            ("go", "_ int, _ bool", "a b!", "a b"),
            ("go", "ctx context.Context, a int", "a", "context a"),
            ("go", "context.Context, int", "Kid", "context Kid"),
            // Parameters that a call can leave out.
            ("go", "a int, more ...string", "a", "a"),
            ("go", "a ...int", "a", "a"),
            ("java", "final int a, boolean... b", "a b!", "a b"),
            ("kt", "a: Int, b: Boolean = true", "a", "a"),
            ("kt", "vararg a: Int, b: Boolean = true", "a b!", "a b"),
            ("kt", "@X(\"no vararg\") n: Int", "a", "a"),
            ("ts", "a: number, b?: boolean", "a", "a"),
            ("ts", "this: A, ...a: any", "a", "a"),
            // Types that can hold them.
            ("go", "a Coins", "a", "a"),
            ("go", "a Any", "a", "a"),
            ("go", "a Same", "a", "a"),
            ("java", "/* c */ long a", "a", "a"),
            ("java", "T a", "a!", "a"),
            ("java", "Object a", "a!", "a"),
            ("kt", "a: Long?", "a", "a"),
            ("kt", "a: Boolean?", "a!", "a"),
            ("rs", "a: impl Into<i64>", "a", "a"),
            ("ts", "a: number | null", "a", "a"),
            ("ts", "...a: number[]", "a", "a"),
            ("rs", "a: impl Into<bool>", "a!", "a"),
            ("ts", "a: string | bigint", "a", "a"),
            ("ts", "a: Id<Coins>", "a", "a"),
            ("ts", "a: 'x' | unknown", "a!", "a"),
            ("ts", "a: | number | boolean", "a!", "a"),
            ("ts", "a: (boolean | undefined)", "a!", "a"),
        ] {
            let found = passed(lang, params, call);
            assert_eq!(found.as_deref(), Ok(expected), "{lang} {params}: {call}");
        }
        let unclear = |takes: &str, name: &str| {
            format!(
                ".m takes {takes}, so it is not clear where the parameter {name} of the action \
                 goes. Give both the same name"
            )
        };
        let more = |names: &str| {
            format!(
                ".m also takes {names}, which the action does not have. \
                 Bind a small method without it"
            )
        };
        let optional = |name: &str| {
            format!(
                ".m takes {name}, but not the parameter a of the action. \
                 Give both the same name, or bind a small method that takes it"
            )
        };
        let unfit = |name: &str, ty: &str| {
            format!(
                ".m takes {name} as {ty}, but the parameter a of the action is a whole number. \
                 Bind a small method that takes that"
            )
        };
        let not_bool =
            |name: &str, ty: &str| unfit(name, ty).replace("a whole number", "true or false");
        for (lang, params, call, expected) in [
            ("go", "", "a", ".m takes nothing, but not the parameter a of the action. Bind a small method that takes it".to_owned()),
            ("go", "x, y int", "a b", unclear("x, y", "a")),
            ("go", "x, y int", "Kid a", unclear("x, y", "a")),
            ("go", "n int", "Kid a", unclear("n", "a")),
            (
                "go",
                "kid int",
                "Kid a",
                ".m takes kid, but not the parameter a of the action. \
                 Bind a small method that takes it"
                    .to_owned(),
            ),
            (
                "go",
                "ctx context.Context, x, y int",
                "a b",
                unclear("x, y", "a"),
            ),
            ("java", "int a, int c, int d", "a", more("c, d")),
            ("java", "int c, int d", "Kid", more("c, d")),
            ("go", "a string", "a", unfit("a", "string")),
            ("go", "a bool", "a", unfit("a", "bool")),
            ("go", "a *int", "a", unfit("a", "*int")),
            ("go", "a []int", "a", unfit("a", "[]int")),
            ("go", "a [2]int", "a", unfit("a", "[2]int")),
            ("go", "a map[int]int", "a", unfit("a", "map[int]int")),
            ("go", "a func(int)", "a", unfit("a", "func(int)")),
            ("go", "a chan int", "a", unfit("a", "chan int")),
            ("go", "a Box", "a", unfit("a", "Box")),
            ("go", "a Clock", "a", unfit("a", "Clock")),
            ("go", "a Named", "a", unfit("a", "Named")),
            ("rs", "a: &str", "a", unfit("a", "&str")),
            ("rs", "a: &i64", "a", unfit("a", "&i64")),
            ("rs", "a: Option<i64>", "a", unfit("a", "Option<i64>")),
            ("rs", "a: Vec<i64>", "a", unfit("a", "Vec<i64>")),
            ("rs", "a: (i64,)", "a", unfit("a", "(i64,)")),
            ("rs", "a: [i64;1]", "a", unfit("a", "[i64;1]")),
            ("rs", "a: String", "a", unfit("a", "String")),
            ("rs", "a: fn(i64)", "a", unfit("a", "fn(i64)")),
            ("java", "int[] a", "a", unfit("a", "int[]")),
            ("java", "List<Integer> a", "a", unfit("a", "List<Integer>")),
            ("java", "BigDecimal a", "a", unfit("a", "BigDecimal")),
            (
                "java",
                "java.math.BigInteger a",
                "a",
                unfit("a", "java.math.BigInteger"),
            ),
            ("java", "OptionalInt a", "a", unfit("a", "OptionalInt")),
            ("java", "String a", "a", unfit("a", "String")),
            ("java", "char a", "a", unfit("a", "char")),
            ("kt", "a: Char", "a", unfit("a", "Char")),
            ("kt", "a: String?", "a", unfit("a", "String?")),
            ("kt", "a: List<Int>", "a", unfit("a", "List<Int>")),
            ("kt", "a: (Int)->Unit", "a", unfit("a", "(Int)->Unit")),
            ("kt", "a: UInt", "a", unfit("a", "UInt")),
            ("ts", "a: string|null", "a", unfit("a", "string|null")),
            ("ts", "a: 'x'|'y'", "a", unfit("a", "'x'|'y'")),
            ("ts", "a: number[]", "a", unfit("a", "number[]")),
            ("ts", "a: [number]", "a", unfit("a", "[number]")),
            ("ts", "a: {a:number}", "a", unfit("a", "{a:number}")),
            ("ts", "a: Date", "a", unfit("a", "Date")),
            (
                "ts",
                "a: (number|null)[]",
                "a",
                unfit("a", "(number|null)[]"),
            ),
            ("ts", "a: Array<number>", "a", unfit("a", "Array<number>")),
            ("ts", "a: number&{b:1}", "a", unfit("a", "number&{b:1}")),
            ("ts", "a: {b:1|number}", "a", unfit("a", "{b:1|number}")),
            ("kt", "a: IntArray", "a", unfit("a", "IntArray")),
            ("rs", "a: impl Into<u64>", "a", unfit("a", "impl Into<u64>")),
            ("go", "a Clock", "a", unfit("a", "Clock")),
            (
                "ts",
                "{ a, b }: any",
                "a b",
                unclear("{a,b}", "a").replace(
                    "Give both the same name",
                    "Bind a small method that takes each value as a parameter",
                ),
            ),
            ("ts", "a: 1|2", "a", unfit("a", "1|2")),
            (
                "ts",
                "a: (a:number)=>void",
                "a",
                unfit("a", "(a:number)=>void"),
            ),
            ("ts", "a: A", "a", unfit("a", "A")),
            ("ts", "a: null", "a", unfit("a", "null")),
            ("ts", "a: \"x\"", "a", unfit("a", "\"x\"")),
            ("java", "int a[]", "a", unfit("a", "int[]")),
            ("go", "string", "a", unfit("a parameter", "string")),
            ("ts", "{ a }", "a", unfit("{a}", "an object")),
            ("go", "a Coins", "a!", not_bool("a", "Coins")),
            ("rs", "a: &str", "a!", not_bool("a", "&str")),
            (
                "ts",
                "kid: string",
                "Kid",
                ".m takes kid as string, but the number of the Kid is a whole number. \
                 Bind a small method that takes that"
                    .to_owned(),
            ),
            ("go", "int, int", "a", unclear("int, int", "a")),
            ("go", "int, int, int", "a b", unclear("int, int, int", "a")),
            ("go", "id, kid_id int", "Kid", more("id")),
            (
                "go",
                "b bool",
                "a b!",
                ".m takes b, but not the parameter a of the action. \
                 Bind a small method that takes it"
                    .to_owned(),
            ),
            (
                "go",
                "args Box",
                "a b",
                unclear("args", "a").replace(
                    "Give both the same name",
                    "Bind a small method that takes each value as a parameter",
                ),
            ),
            ("go", "x, y string", "a b", unclear("x, y", "a")),
            ("ts", "n = 1", "a", optional("n")),
            ("kt", "n: Int = 1", "a", optional("n")),
            ("ts", "...n: number[]", "a", optional("n")),
            (
                "ts",
                "n = 'x'",
                "a",
                optional("n").replace("Give both the same name, or bind", "Bind"),
            ),
            ("ts", "a = 'x'", "a", unfit("a", "string")),
            ("ts", "a = []", "a", unfit("a", "object")),
            ("ts", "a = 1", "a!", not_bool("a", "number")),
            ("ts", "a = false", "a", unfit("a", "boolean")),
            ("go", "a, n int", "Kid a", {
                let hint = "If that is the number of the Kid, call it kid. Otherwise bind";
                more("n").replace("Bind", hint)
            }),
            ("go", "ab, x int", "a_b AB", unclear("ab, x", "a_b")),
            (
                "ts",
                "a = 1, b?: number, c?: number",
                "c",
                ".m takes a before c. Bind a small method without it".to_owned(),
            ),
        ] {
            let found = passed(lang, params, call);
            assert_eq!(found, Err(expected), "{lang} {params}: {call}");
        }
    }

    #[test]
    fn reset_takes_the_state_in_order_or_by_name() {
        let state = ["n", "the_cap"].map(|name| (name.to_owned(), Kind::Int));
        let start = |lang: &str, src: &str| {
            let host = Host::find(lang, &[src], "A").unwrap().unwrap();
            let large = |_: usize, param: &Param| param.ty != "byte";
            host.start("r", &state, &large).map(|(methods, passed)| {
                let shown = passed.iter().map(|(i, param)| {
                    let ty = param.map_or("?", |param| param.ty.as_str());
                    format!("{i} {ty}")
                });
                (methods.len(), shown.collect::<Vec<_>>().join(", "))
            })
        };
        for (lang, src, count, expected) in [
            ("rs", "trait A { fn r(&mut self, n: u8, the_cap: u16); }", 1, "0 u8, 1 u16"),
            ("rs", "trait A { fn r(&mut self, the_cap: u8, n: u16); }", 1, "1 u8, 0 u16"),
            ("rs", "trait A { fn r(&mut self, a: u8, b: u16); }", 1, "0 u8, 1 u16"),
            ("rs", "trait A { fn r(&mut self, a: u8, the_cap: u16); }", 1, "0 u8, 1 u16"),
            ("rs", "trait A { }", 0, "0 ?, 1 ?"),
            ("go", "type A interface { r(ctx context.Context, theCap, n int) }", 1, "1 int, 0 int"),
            ("go", "type A interface { r(int, int8) }", 1, "0 int, 1 int8"),
            ("java", "class A { void r(int... all) {} }", 1, "0 int, 1 int"),
            ("java", "class A { void r(int a, int b, int... more) {} }", 1, "0 int, 1 int"),
            ("java", "class A { void r(long n, int theCap) {} void r(int n, int theCap) {} }", 1, "0 int, 1 int"),
            ("java", "class A { void r(byte n, int c) {} void r(long n, long c) {} }", 1, "0 long, 1 long"),
            ("ts", "interface A { r(n: bigint, the_cap: number): void; r(n: number, the_cap: number): void }", 2, "0 number, 1 number"),
            ("ts", "interface A { r(n?: number, the_cap?: number, seed?: number): void }", 1, "0 number, 1 number"),
            ("ts", "interface A { r: Reset }", 1, "0 ?, 1 ?"),
            ("java", "class A { void r() {} }", 1, ""),
            ("go", "type A interface { r(ctx context.Context) }", 1, ""),
            ("java", "class A { void r() {} void r(int n, int c) {} }", 1, "0 int, 1 int"),
            ("java", "class A { void r() {} void r(String n) {} }", 1, ""),
        ] {
            let found = start(lang, src).unwrap();
            assert_eq!(found, (count, expected.to_owned()), "{src}");
        }
        let name = "takes the_cap, but no parameter has the name of the variable n. \
                    Bind a small method whose parameters have the names of all variables";
        let each = "Bind a small method with a parameter for each variable";
        let only = "Bind a small method that takes only the state";
        for (lang, src, expected) in [
            ("rs", "trait A { fn r(&mut self, the_cap: u8, x: u16); }", name.to_owned()),
            ("kt", "class A { fun r(theCap: Int) {} }", name.to_owned()),
            ("kt", "class A { fun r(x: Int = 1, y: Int = 1, theCap: Int = 1) {} }", name.to_owned()),
            ("ts", "class A { r({ n, the_cap }) {} }", format!("has no parameter for the variable the_cap. {each}")),
            ("kt", "class A { fun r(n: Int = 0, seed: Int = 1, theCap: Int = 5) {} }", format!("takes seed before theCap. {only}")),
            ("kt", "class A { fun r(seed: Int = 1, n: Int = 0, theCap: Int = 5) {} }", format!("takes seed before n. {only}")),
            ("go", "type A interface { r(n, theCap, seed int) }", format!("also takes seed, which is no variable of the model. {only}")),
            ("go", "type A interface { r(n, seed, theCap int) }", format!("also takes seed, which is no variable of the model. {only}")),
            ("go", "type A interface { r(a, b, c int) }", format!("also takes c, which is no variable of the model. {only}")),
            ("go", "type A interface { r(n string, theCap int) }", "takes n as string, but the variable n is a whole number. Bind a small method that takes that".to_owned()),
        ] {
            assert_eq!(start(lang, src), Err(expected), "{src}");
        }
        for (lang, src, expected) in [
            (
                "java",
                "class A { void r(int theCap) {} void r(int n, int theCap) {} }",
                Some("0 int, 1 int"),
            ),
            (
                "java",
                "class A { void r(long n, long theCap) {} void r(int a, int b) {} }",
                Some("0 long, 1 long"),
            ),
            (
                "java",
                "class A { void r(int a, int b) {} void r(long theCap, long n) {} }",
                Some("1 long, 0 long"),
            ),
            (
                "java",
                "class A { void r(long n, long theCap) {} void r(long theCap, short n) {} }",
                None,
            ),
            (
                "java",
                "class A { void r(Object n, Object theCap) {} void r(int a, int b) {} }",
                None,
            ),
            (
                "kt",
                "class A { fun r(n: Int, theCap: Int, z: Int = 1) {}\n fun r(a: Int, b: Int) {} }",
                None,
            ),
        ] {
            let found = start(lang, src);
            match expected {
                Some(expected) => assert_eq!(found, Ok((1, expected.to_owned())), "{src}"),
                None => assert!(found.unwrap_err().contains("several methods"), "{src}"),
            }
        }
    }

    #[test]
    fn a_call_means_the_method_that_takes_its_arguments() {
        let find = |lang: &str, src: &str| Host::find(lang, &[src], "A").unwrap().unwrap();
        let one = [("n".to_owned(), Kind::Int)];
        let one = Call {
            actor: None,
            copy: Kind::Int,
            args: &one,
        };
        let java = "class A { void a() throws Full {} void b() {} boolean b(int n) { return true; }
                    void c(int n) {} void c(long n) {} int d(int n) { return 1; } void d(long n) {}
                    boolean e(Coin c) { return true; } boolean e(T c) throws Full { return true; } }";
        let host = find("java", java);
        let of = |name: &str, call: &Call| {
            host.method(name, call, &|_, _| true)
                .unwrap()
                .unwrap()
                .0
                .clone()
        };
        assert!(of("a", &NOTHING).throws && !of("b", &NOTHING).throws);
        assert_eq!(of("b", &NOTHING).gives, Gives::Nothing);
        assert_eq!(of("b", &one).gives, Gives::Bool);
        assert_eq!(of("c", &one).gives, Gives::Nothing);
        assert_eq!(of("d", &one).gives, Gives::Value(all(&["int"])));
        assert!(host.method("f", &one, &|_, _| true).unwrap().is_none());
        assert_eq!(
            host.method("e", &one, &|_, _| true).unwrap_err(),
            " has several methods called e that could take these arguments, and they \
             differ. Bind a small method with a name of its own"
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
            let gives = &host.method("f", &one, &|_, _| true).unwrap().unwrap().0.gives;
            assert_eq!(*gives, Gives::Bool, "{src}");
        }
        // The names decide first, then the types.
        for java in [
            "class A { boolean f(long n) {} void f(int boxes) {} }",
            "class A { void f(int boxes) {} boolean f(long n) {} }",
            "class A { void f(Object other) {} boolean f(long n) {} }",
            "class A { boolean f(long n) {} void f(double boxes) {} }",
            "class A { void f(long boxes) {} boolean f(int kids) {} }",
        ] {
            assert_eq!(
                find("java", java)
                    .method("f", &one, &|_, _| true)
                    .unwrap()
                    .unwrap()
                    .0
                    .gives,
                Gives::Bool,
                "{java}"
            );
        }
        // The compiler would not take the one with the name.
        for (lang, src) in [
            (
                "java",
                "class A { boolean f(Object n) {} void f(int boxes) {} }",
            ),
            (
                "java",
                "class A { boolean f(int... n) {} void f(int boxes) {} }",
            ),
            (
                "kt",
                "class A { fun f(n: Int?) = true\n fun f(boxes: Int) {} }",
            ),
            (
                "kt",
                "class A { fun f(n: Int, z: Int = 1) = true\n fun f(boxes: Int) {} }",
            ),
            (
                "ts",
                "interface A { f(boxes: number): void; f(n: number | string): boolean }",
            ),
            (
                "kt",
                "class A { fun f(n: Int, z: Int = 1) = true\n fun f(boxes: Int) = true }",
            ),
            (
                "java",
                "class A { boolean f(Object n) {} boolean f(int a, int... b) {} }",
            ),
        ] {
            assert!(
                find(lang, src).method("f", &one, &|_, _| true).is_err(),
                "{src}"
            );
        }
        let two = "class A { void f(long boxes) {} void f(double kids) {} }";
        assert!(find("java", two).method("f", &one, &|_, _| true).is_err());
        let two = "class A { void f(long boxes) {} void f(double boxes) {} }";
        assert!(find("java", two).method("f", &one, &|_, _| true).is_ok());
        // The same for the number of a copy.
        let quit = Call {
            actor: Some("Kid"),
            copy: Kind::Int,
            args: &[],
        };
        for (java, fine) in [
            (
                "class A { boolean f(Object kid) {} boolean f(int seconds) {} }",
                false,
            ),
            (
                "class A { boolean f(int kid) {} boolean f(int seconds, int... more) {} }",
                true,
            ),
            (
                "class A { boolean f(Object kid) {} boolean f(String name) {} }",
                true,
            ),
        ] {
            let found = find("java", java).method("f", &quit, &|_, _| true).is_ok();
            assert_eq!(found, fine, "{java}");
        }
        // One without the number of the copy calls the other.
        let kid = Call {
            actor: Some("Kid"),
            copy: Kind::Int,
            args: &[("n".to_owned(), Kind::Int)],
        };
        for java in [
            "class A { void f(int n) {} boolean f(int kid, int n) { return true; } }",
            "class A { boolean f(int kid, int n) { return true; } void f(int n) {} }",
        ] {
            let host = find("java", java);
            let (method, passed) = host.method("f", &kid, &|_, _| true).unwrap().unwrap();
            assert_eq!((&method.gives, passed.len()), (&Gives::Bool, 2));
        }
        // But an unnamed or unclear parameter is only taken for it if it must be.
        let nothing = Call {
            actor: Some("Kid"),
            copy: Kind::Int,
            args: &[],
        };
        for (java, count) in [
            ("class A { void f() {} void f(int times) {} }", 0),
            ("class A { void f(int kid) {} void f() {} }", 1),
            ("class A { void f(int times) {} }", 1),
        ] {
            let host = find("java", java);
            let (_, passed) = host.method("f", &nothing, &|_, _| true).unwrap().unwrap();
            assert_eq!(passed.len(), count, "{java}");
        }
        // One that can hold all values comes before one that cannot.
        for java in [
            "class A { void f(long n) {} boolean f(byte n) {} }",
            "class A { boolean f(byte n) {} void f(long n) {} }",
        ] {
            let host = find("java", java);
            let large = |_: From, param: &Param| param.ty == "long";
            let (method, _) = host.method("f", &one, &large).unwrap().unwrap();
            assert_eq!(method.gives, Gives::Nothing);
            assert!(host.method("f", &one, &|_, _| true).is_err());
        }
        let host = find(
            "ts",
            "class A { f = n => n; g = (n) => n; h = ((n) => n); }",
        );
        for name in ["f", "g", "h"] {
            assert_eq!(
                host.method(name, &one, &|_, _| true)
                    .unwrap()
                    .unwrap()
                    .1
                    .len(),
                1
            );
        }
        let yes = Call {
            actor: None,
            copy: Kind::Int,
            args: &[("b".to_owned(), Kind::Bool)],
        };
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
            let (method, _) = host.method("f", &yes, &|_, _| true).unwrap().unwrap();
            assert_eq!(method.gives, Gives::Bool, "{src}");
        }
        // TypeScript prefers the first one that fits, whatever its type.
        for ts in [
            "interface A { f(n: any): void; f(n: number): boolean }",
            "interface A { f(n: number | string): boolean; f(n: number): void }",
        ] {
            assert!(
                find("ts", ts).method("f", &one, &|_, _| true).is_err(),
                "{ts}"
            );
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
            let method = host.method("f", &one, &|_, _| true).unwrap().expect(src).0;
            assert!(matches!(method.gives, Gives::Value(_)), "{src}");
        }
        let ts = "interface A { f(n?: number): void; f(): boolean }";
        assert!(find("ts", ts).method("f", &NOTHING, &|_, _| true).is_err());
        let java = "class A { boolean f(int n[]) {} void f(Object n) {} }";
        let host = find("java", java);
        let (method, _) = host.method("f", &one, &|_, _| true).unwrap().unwrap();
        assert_eq!(method.gives, Gives::Nothing);
        // Callers do not see the declaration that has the body.
        let ts = "class A { m(a: number): boolean; m(a: string): void; m(a: any): any {} }";
        let host = find("ts", ts);
        assert_eq!(host.methods("m").len(), 2);
        assert_eq!(
            host.method("m", &one, &|_, _| true)
                .unwrap()
                .unwrap()
                .0
                .gives,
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
            assert_eq!(method.params, None);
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
