//! Reads declarations with the parser of each language.
use super::{Gives, Host, Method};
use crate::conform::{attach::receiver, native::package, project};
use std::path::Path;
use tree_sitter::Node;

impl Host {
    /// Reads a type from the files that can declare it. `None` if they do not,
    /// or not exactly once.
    pub fn find(lang: &str, code: &[&str], name: &str) -> Result<Option<Self>, String> {
        let mut host = Self::default();
        let mut found = 0;
        for src in code.iter().filter(|src| src.contains(name)) {
            let tree = project::parse(lang, src)?;
            let mut stack = vec![tree.root_node()];
            while let Some(n) = stack.pop() {
                stack.extend(n.named_children(&mut n.walk()));
                let named = n
                    .child_by_field_name("name")
                    .is_some_and(|id| &src[id.byte_range()] == name);
                let is_struct = match n.kind() {
                    "struct_item" => true,
                    "type_spec" => n
                        .child_by_field_name("type")
                        .is_some_and(|t| t.kind() != "interface_type"),
                    "trait_item"
                    | "class_declaration"
                    | "abstract_class_declaration"
                    | "interface_declaration" => false,
                    _ => {
                        if let Some(method) = method(lang, n, src, name) {
                            let id = n.child_by_field_name("name").expect("a named method");
                            host.methods
                                .entry(src[id.byte_range()].to_owned())
                                .or_default()
                                .push(method);
                        }
                        continue;
                    }
                };
                if named {
                    found += 1;
                    host.is_struct = is_struct;
                    host.generic = n.named_children(&mut n.walk()).any(|child| {
                        matches!(child.kind(), "type_parameters" | "type_parameter_list")
                    });
                    host.package = package(Path::new(&format!("_.{lang}")), src)?;
                }
            }
        }
        Ok((found == 1).then_some(host))
    }
}

/// The method of the type that `n` declares, if it is one.
fn method(lang: &str, n: Node, src: &str, host: &str) -> Option<Method> {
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
    ) || owner(lang, n, src)? != host
    {
        return None;
    }
    let children: Vec<_> = n.children(&mut n.walk()).collect();
    let has = |kind: &str| children.iter().any(|child| child.kind() == kind);
    let modifiers = |word: &str| {
        children
            .iter()
            .filter(|child| matches!(child.kind(), "modifiers" | "function_modifiers"))
            .any(|child| {
                src[child.byte_range()]
                    .split_whitespace()
                    .any(|w| w == word)
            })
    };
    let text = |n: Node| compact(&src[n.byte_range()]);
    let gives = match lang {
        "go" => go(n, src),
        "rs" if modifiers("async") => Gives::Async,
        "rs" => n
            .child_by_field_name("return_type")
            .map_or(Gives::Nothing, |ty| rust(&text(ty))),
        "kt" if modifiers("suspend") => Gives::Async,
        "kt" => {
            // The type follows the parameters. One before them is a receiver.
            let after = children
                .iter()
                .skip_while(|child| child.kind() != "function_value_parameters");
            let ty = after
                .skip(1)
                .find(|child| child.is_named() && child.kind() != "function_body");
            let expression = children
                .iter()
                .find(|child| child.kind() == "function_body")
                .is_some_and(|body| src[body.byte_range()].starts_with('='));
            match ty {
                Some(ty) => jvm(&text(*ty)),
                None if expression => Gives::Undeclared,
                None => Gives::Nothing,
            }
        }
        "java" => jvm(&text(n.child_by_field_name("type")?)),
        _ => n
            .child_by_field_name("return_type")
            .map_or(Gives::Undeclared, |ty| {
                typescript(text(ty).trim_start_matches(':'))
            }),
    };
    Some(Method {
        gives,
        changes: lang == "rs"
            && n.child_by_field_name("parameters")
                .and_then(|p| p.named_child(0))
                .is_some_and(|p| {
                    p.kind() == "self_parameter" && src[p.byte_range()].contains("mut ")
                }),
        throws: has("throws"),
    })
}

/// The type that a method belongs to, without its type parameters.
fn owner<'a>(lang: &str, n: Node, src: &'a str) -> Option<&'a str> {
    if n.kind() == "method_declaration" && lang == "go" {
        return receiver(n, src);
    }
    let mut parent = n.parent()?;
    if parent.kind() != "interface_type" {
        parent = parent.parent()?;
    } else {
        parent = parent.parent().filter(|spec| spec.kind() == "type_spec")?;
    }
    let field = match parent.kind() {
        "impl_item" => "type",
        "trait_item"
        | "type_spec"
        | "class_declaration"
        | "abstract_class_declaration"
        | "interface_declaration" => "name",
        _ => return None,
    };
    let ty = parent.child_by_field_name(field)?;
    Some(src[ty.byte_range()].split('<').next().unwrap_or_default())
}

/// A type without spaces, except where they part words.
fn compact(ty: &str) -> String {
    let mut out = String::new();
    for word in ty.split_whitespace() {
        let parts = |c: char| c.is_alphanumeric() || c == '_';
        if out.ends_with(parts) && word.starts_with(parts) {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

fn go(n: Node, src: &str) -> Gives {
    let Some(result) = n.child_by_field_name("result") else {
        return Gives::Nothing;
    };
    let mut types = Vec::new();
    if result.kind() == "parameter_list" {
        for p in result.named_children(&mut result.walk()) {
            let Some(ty) = p.child_by_field_name("type") else {
                continue;
            };
            let names = p.children_by_field_name("name", &mut p.walk()).count();
            types.extend(vec![&src[ty.byte_range()]; names.max(1)]);
        }
    } else {
        types.push(&src[result.byte_range()]);
    }
    let before = types.len().saturating_sub(1);
    let plain = |ty: &str| {
        matches!(ty, "string" | "byte" | "rune")
            || ["int", "uint", "float"]
                .iter()
                .any(|kind| matches!(ty.strip_prefix(kind), Some("" | "8" | "16" | "32" | "64")))
    };
    match types.as_slice() {
        [.., "bool", "error"] => Gives::BoolError(before - 1),
        [.., "error"] => Gives::Error(before),
        ["bool"] => Gives::Bool,
        [.., "bool"] => Gives::ValueBool(before),
        all if all.iter().all(|ty| plain(ty)) => Gives::Nothing,
        _ => Gives::Other(src[result.byte_range()].to_owned()),
    }
}

fn rust(ty: &str) -> Gives {
    let (name, first) = match ty.split_once('<') {
        Some((name, rest)) => (name, rest.split([',', '>']).next().unwrap_or_default()),
        None => (ty, ""),
    };
    match (name.rsplit("::").next().unwrap_or_default(), first) {
        ("Result", "bool") => Gives::ResultBool,
        ("Result", _) => Gives::Result,
        ("Option", "bool") => Gives::Other(ty.to_owned()),
        ("Option", _) => Gives::Option,
        ("bool", _) => Gives::Bool,
        (
            "()" | "String" | "&str" | "&'static str" | "i8" | "i16" | "i32" | "i64" | "i128"
            | "isize" | "u8" | "u16" | "u32" | "u64" | "u128" | "usize" | "f32" | "f64",
            _,
        ) => Gives::Nothing,
        _ => Gives::Other(ty.to_owned()),
    }
}

fn jvm(ty: &str) -> Gives {
    match ty {
        "boolean" | "Boolean" => Gives::Bool,
        "void" | "Unit" | "byte" | "short" | "int" | "long" | "char" | "float" | "double"
        | "Byte" | "Short" | "Int" | "Integer" | "Long" | "Char" | "Character" | "Float"
        | "Double" | "String" => Gives::Nothing,
        _ => Gives::Other(ty.to_owned()),
    }
}

fn typescript(ty: &str) -> Gives {
    let inner = ty
        .strip_prefix("Promise<")
        .and_then(|rest| rest.strip_suffix('>'))
        .unwrap_or(ty);
    match inner {
        "boolean" => Gives::Bool,
        "void" | "undefined" | "number" | "bigint" | "string" => Gives::Nothing,
        "any" | "unknown" => Gives::Undeclared,
        _ => Gives::Other(ty.to_owned()),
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

    fn other(ty: &str) -> Gives {
        Gives::Other(ty.into())
    }

    #[test]
    fn results_of_go() {
        use Gives::*;
        let results = [
            ("", Nothing),
            ("bool", Bool),
            ("error", Error(0)),
            ("(int, error)", Error(1)),
            ("(bool, error)", BoolError(0)),
            ("(n int, ok bool, err error)", BoolError(1)),
            ("(Coin, bool)", ValueBool(1)),
            ("(a, b string, ok bool)", ValueBool(2)),
            ("(a, b int64)", Nothing),
            ("uint8", Nothing),
            ("rune", Nothing),
            ("float32", Nothing),
            ("Coin", other("Coin")),
            ("interval", other("interval")),
            ("*Coin", other("*Coin")),
            ("(int, Coin)", other("(int, Coin)")),
        ];
        let mut src = "package jar\ntype A struct{}\n".to_owned();
        let mut interface = "package jar\ntype A interface {\n".to_owned();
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
            ("-> Result<(), Full>", Result),
            ("-> std::io::Result<u8>", Result),
            ("-> Result< bool, Full>", ResultBool),
            ("-> anyhow::Result<bool>", ResultBool),
            ("-> Option<Coin>", Option),
            ("-> Option<bool>", other("Option<bool>")),
            ("-> &'static str", Nothing),
            ("-> i64", Nothing),
            ("-> Coin", other("Coin")),
            ("-> Vec<bool>", other("Vec<bool>")),
        ];
        let mut inherent = "pub struct A;\nimpl A {\n".to_owned();
        let mut contract = "trait A {\n".to_owned();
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
            int[] g() { return null; } }";
        check(
            "java",
            java,
            &[
                Bool,
                Nothing,
                Nothing,
                other("Coin"),
                Bool,
                Nothing,
                other("int[]"),
            ],
        );
        let kotlin = "class A {\n fun a(): Boolean = true\n fun b() {}\n fun c() = 3\n \
            suspend fun d(): Boolean = true\n fun e(): Unit {}\n fun f(): Boolean? = null\n \
            fun <T> g(): List<T> = listOf()\n fun Int.h() {}\n fun i(n: Int): Long { return 1 }\n}\n";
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
                Nothing,
                Nothing,
            ],
        );
    }

    #[test]
    fn results_of_typescript() {
        use Gives::*;
        let src = "export class A { a(): boolean { return true } async b(): Promise<void> {}
            c() {} d(): Promise<boolean> { return e } e(): number { return 1 }
            f(): boolean | undefined { return } g(): unknown {} h(): Coin { return c } }";
        check(
            "ts",
            src,
            &[
                Bool,
                Nothing,
                Undeclared,
                Bool,
                Nothing,
                other("boolean|undefined"),
                Undeclared,
                other("Coin"),
            ],
        );
        let src = "interface A { a(): boolean; b(n: number): void }";
        check("ts", src, &[Bool, Nothing]);
        let src = "export abstract class A { abstract a(): Promise<string>; }";
        check("ts", src, &[Nothing]);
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
        assert_eq!(host.method("Take"), Ok(None));
        assert_eq!(host.method("Put").unwrap().unwrap().gives, Gives::Nothing);
        assert_eq!(host.method("Get").unwrap().unwrap().gives, Gives::Bool);
        for (lang, src, is_struct, generic) in [
            ("go", "type A interface{ M() }", false, false),
            ("go", "type A int", true, false),
            ("go", "type A[T any] struct{}", true, true),
            ("rs", "trait A {}", false, false),
            ("rs", "struct A<'a>(&'a str);", true, true),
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
        assert!(find("go", &["type B struct{}"]).is_none());
        assert!(find("go", &["type A struct{}", "type A struct{}"]).is_none());

        let rust = "struct A; impl A { fn a(&mut self) {} fn b(&self) {} fn c(self) {} }";
        let host = find("rs", &[rust]).unwrap();
        let changes = |name| host.method(name).unwrap().unwrap().changes;
        assert_eq!(
            [changes("a"), changes("b"), changes("c")],
            [true, false, false]
        );

        let java =
            "class A { void a() throws Full {} void b() {} boolean b(int n) { return true; } \
                    void c() {} void c(int n) {} }";
        let host = find("java", &[java]).unwrap();
        assert!(host.method("a").unwrap().unwrap().throws);
        assert!(!host.method("c").unwrap().unwrap().throws);
        assert_eq!(
            host.method("b").unwrap_err(),
            "there are several methods called b with different results"
        );
    }
}
