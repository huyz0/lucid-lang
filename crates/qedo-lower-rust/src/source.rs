//! Names that MIR leaves out: fields, variants and the types of `impl`s.
use crate::types::{arguments, base, segments};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};
use tree_sitter::{Node, Parser};

#[derive(Debug, PartialEq)]
pub struct Field {
    pub name: String,
    pub ty: String,
}

/// The type of an `impl`, and the trait if there is one.
#[derive(Clone, Debug, PartialEq)]
pub struct Owner {
    pub ty: String,
    pub of: Option<String>,
    /// The first argument of the trait.
    pub from: Option<String>,
}

#[derive(Debug, Default)]
pub struct Source {
    /// Fields of each struct, in order.
    pub structs: BTreeMap<String, Vec<Field>>,
    /// Variants of each enum with their numbers.
    pub enums: BTreeMap<String, BTreeMap<String, i128>>,
    /// Names of the types that the structs and enums contain.
    pub contents: BTreeMap<String, String>,
    pub traits: BTreeSet<String>,
    pub modules: BTreeSet<String>,
    /// The `impl` that starts at a line of a file.
    impls: BTreeMap<Site, Owner>,
    /// The type below a `#[derive(...)]` that covers a line of a file.
    derived: BTreeMap<(PathBuf, u32), Owner>,
    /// Types that run code when they are dropped.
    pub drops: BTreeSet<String>,
    /// Names of several types, or of a type whose parts depend on the build.
    pub unclear: BTreeSet<String>,
}

/// File, line and column.
type Site = (PathBuf, u32, u32);

/// Types that the translation treats in a special way.
const RESERVED: [&str; 20] = [
    "Arc",
    "Atomic",
    "Box",
    "BoxRaw",
    "Cell",
    "ControlFlow",
    "ManuallyDrop",
    "Mutex",
    "MutexGuard",
    "NonNull",
    "Option",
    "Ordering",
    "Range",
    "Rc",
    "RefCell",
    "Result",
    "RwLock",
    "RwLockReadGuard",
    "RwLockWriteGuard",
    "Unique",
];

impl Source {
    /// Read a crate from its first file, following `mod name;`.
    pub fn read(root: &Path) -> Result<Self, String> {
        let mut source = Source::default();
        source.modules.insert("crate".into());
        let mut files = vec![root.to_owned()];
        while let Some(file) = files.pop() {
            let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            files.extend(source.add(&file, &text, file == root)?);
        }
        for name in RESERVED {
            let own = source.structs.contains_key(name) || source.enums.contains_key(name);
            if own || source.unclear.contains(name) {
                return Err(format!("the crate has a type of its own named {name}"));
            }
        }
        for (name, variants) in [
            ("Result", ["Ok", "Err"]),
            ("Option", ["None", "Some"]),
            ("ControlFlow", ["Continue", "Break"]),
        ] {
            let numbers = variants.map(str::to_owned).into_iter().zip(0..).collect();
            source.enums.insert(name.into(), numbers);
        }
        let order = ["Less", "Equal", "Greater"].map(str::to_owned);
        let order = order.into_iter().zip(-1..).collect();
        source.enums.insert("Ordering".into(), order);
        Ok(source)
    }

    /// Returns the files of the modules in this one.
    fn add(&mut self, file: &Path, text: &str, root: bool) -> Result<Vec<PathBuf>, String> {
        let mut files = vec![];
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_rust::LANGUAGE.into())
            .map_err(|e| e.to_string())?;
        let tree = parser.parse(text, None).ok_or("cannot parse the source")?;
        let mut stack = vec![tree.root_node()];
        while let Some(node) = stack.pop() {
            stack.extend(node.named_children(&mut node.walk()));
            let get = |key: &str| node.child_by_field_name(key).map(|n| &text[n.byte_range()]);
            match node.kind() {
                "struct_item" | "enum_item" => {
                    let name = get("name").unwrap_or("").to_owned();
                    let body = node.child_by_field_name("body");
                    let known = self.contents.entry(name.clone()).or_default();
                    for ty in body.iter().flat_map(|b| types(*b)) {
                        known.push_str(&text[ty.byte_range()]);
                        known.push(' ');
                    }
                    self.derived(file, node, &name);
                    let known = self.structs.contains_key(&name) || self.enums.contains_key(&name);
                    if known || get("body").is_some_and(|b| b.contains("cfg")) {
                        self.unclear.insert(name);
                        continue;
                    }
                    if node.kind() == "struct_item" {
                        let fields = body.map_or(vec![], |b| fields(b, text));
                        self.structs.insert(name, fields);
                    } else if let Some(numbers) = body.and_then(|b| variants(b, text)) {
                        self.enums.insert(name, numbers);
                    }
                }
                "impl_item" => {
                    let ty = base(get("type").unwrap_or("")).to_owned();
                    if get("trait").is_some_and(|t| base(t) == "Drop") {
                        self.drops.insert(ty.clone());
                    }
                    let of = get("trait");
                    let owner = Owner {
                        ty,
                        of: of.map(|t| base(t).to_owned()),
                        from: of.and_then(|t| arguments(t).first().map(|a| (*a).to_owned())),
                    };
                    let place = node.start_position();
                    let place = (place.row as u32 + 1, place.column as u32 + 1);
                    self.impls
                        .insert((file.to_owned(), place.0, place.1), owner);
                }
                "type_item" => {
                    let known = self.contents.entry(get("name").unwrap_or("").into());
                    let known = known.or_default();
                    known.push_str(get("type").unwrap_or(""));
                    known.push(' ');
                }
                "mod_item" => {
                    let name = get("name").unwrap_or("");
                    self.modules.insert(name.to_owned());
                    if node.child_by_field_name("body").is_none() {
                        files.extend(module(node, text, file, root));
                    }
                }
                "trait_item" => {
                    self.traits.insert(get("name").unwrap_or("").to_owned());
                }
                _ => {}
            }
        }
        Ok(files)
    }

    /// Remember where `#[derive(...)]` adds code for a type.
    fn derived(&mut self, file: &Path, item: Node, name: &str) {
        let mut before = item.prev_named_sibling();
        while let Some(node) = before.filter(|n| n.kind() == "attribute_item" || n.is_extra()) {
            for row in node.start_position().row..=node.end_position().row {
                let owner = Owner {
                    ty: name.into(),
                    // One line can derive several traits.
                    of: None,
                    from: None,
                };
                self.derived
                    .insert((file.to_owned(), row as u32 + 1), owner);
            }
            before = node.prev_named_sibling();
        }
    }

    /// The type of `<impl at src/a.rs:10:1: 10:13>`.
    pub fn implementor(&self, root: &Path, segment: &str) -> Option<&Owner> {
        let place = segment.strip_prefix("<impl at ")?;
        let mut parts = place.rsplitn(5, ':');
        let column = parts.nth(2)?.trim().parse().ok()?;
        let line = parts.next()?.trim().parse().ok()?;
        let file = root.join(parts.next()?);
        self.impls
            .get(&(file.clone(), line, column))
            .or_else(|| self.derived.get(&(file, line)))
    }

    /// The name of a field, or its position in a tuple or a foreign type.
    pub fn field(&self, ty: &str, index: usize) -> Result<String, String> {
        let name = base(ty);
        if self.unclear.contains(name) {
            return Err(unclear(name));
        }
        let field = self.structs.get(name).and_then(|f| f.get(index));
        Ok(field.map_or_else(|| index.to_string(), |f| f.name.clone()))
    }

    /// The variants of an enum with their numbers.
    pub fn variants(&self, ty: &str) -> Option<&BTreeMap<String, i128>> {
        let parts = segments(ty);
        let (name, outer) = parts.split_last()?;
        let known = match outer.first() {
            Some(&"std" | &"core") => RESERVED.contains(name) && !outer.contains(&"atomic"),
            _ => outer.iter().all(|part| self.modules.contains(*part)),
        };
        self.enums.get(*name).filter(|_| known)
    }

    /// Whether a type, or a type of the crate inside it, passes a test.
    pub fn mentions(&self, ty: &str, test: impl Fn(&str) -> bool) -> bool {
        let mut seen = BTreeSet::new();
        let mut todo = vec![ty];
        while let Some(ty) = todo.pop() {
            if test(ty) {
                return true;
            }
            for name in ty.split(|c: char| !c.is_alphanumeric() && c != '_') {
                if seen.insert(name) {
                    todo.extend(self.contents.get(name).map(String::as_str));
                }
            }
        }
        false
    }
}

pub fn unclear(name: &str) -> String {
    format!("the crate has several types named {name}, or its parts depend on the build")
}

/// The file of `mod name;`, unless the module is left out of this build.
fn module(item: Node, text: &str, file: &Path, root: bool) -> Option<PathBuf> {
    let name = |node: Node| {
        let name = node.child_by_field_name("name")?;
        Some(text[name.byte_range()].trim_start_matches("r#").to_owned())
    };
    let mut dir = file.parent()?.to_owned();
    let mut before = item.prev_named_sibling();
    while let Some(node) = before.filter(|n| n.kind() == "attribute_item" || n.is_extra()) {
        // `#[path = "other.rs"]`
        let attribute = &text[node.byte_range()];
        if let Some((_, rest)) = attribute.split_once("path = \"") {
            return Some(dir.join(rest.split('"').next()?));
        }
        before = node.prev_named_sibling();
    }
    if !root && file.file_name()? != "mod.rs" {
        dir.push(file.file_stem()?);
    }
    let mut outer = vec![];
    let mut parent = item.parent();
    while let Some(node) = parent {
        if node.kind() == "mod_item" {
            outer.push(name(node)?);
        }
        parent = node.parent();
    }
    dir.extend(outer.iter().rev());
    let name = name(item)?;
    let files = [
        dir.join(format!("{name}.rs")),
        dir.join(name).join("mod.rs"),
    ];
    files.into_iter().find(|path| path.is_file())
}

/// The types of the fields of a struct or an enum.
fn types(body: Node) -> Vec<Node> {
    let (mut found, mut todo) = (vec![], vec![body]);
    while let Some(node) = todo.pop() {
        if node.kind().ends_with("_type") || node.kind() == "type_identifier" {
            found.push(node);
        } else {
            todo.extend(node.named_children(&mut node.walk()));
        }
    }
    found
}

fn fields(body: Node, text: &str) -> Vec<Field> {
    let mut found = vec![];
    for node in body.named_children(&mut body.walk()) {
        let get = |key: &str| node.child_by_field_name(key).map(|n| &text[n.byte_range()]);
        if node.kind() == "field_declaration" {
            found.push(Field {
                name: get("name").unwrap_or("").into(),
                ty: get("type").unwrap_or("").into(),
            });
        } else if body.kind() == "ordered_field_declaration_list"
            && !["visibility_modifier", "attribute_item"].contains(&node.kind())
            && !node.is_extra()
        {
            found.push(Field {
                name: found.len().to_string(),
                ty: text[node.byte_range()].into(),
            });
        }
    }
    found
}

/// Nothing if a number is an expression.
fn variants(body: Node, text: &str) -> Option<BTreeMap<String, i128>> {
    let mut found = BTreeMap::new();
    let mut next = 0;
    for node in body.named_children(&mut body.walk()) {
        if node.kind() != "enum_variant" {
            continue;
        }
        let get = |key: &str| node.child_by_field_name(key).map(|n| &text[n.byte_range()]);
        let name = get("name").unwrap_or("");
        if let Some(value) = get("value") {
            next = value.replace('_', "").parse().ok()?;
        }
        found.insert(name.to_owned(), next);
        next += 1;
    }
    Some(found)
}
