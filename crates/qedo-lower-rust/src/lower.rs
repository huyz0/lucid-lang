//! Translates functions from MIR to a flow program.
use crate::{
    mir::{Exits, Function, Kind, Place, Program, Step},
    source::{unclear, Source},
    types::{
        arguments, base, class, closing, find, is_guard, is_open, segments, split, target, Class,
    },
};
use serde_json::{json, Map, Value};
use std::{collections::BTreeSet, path::Path};

pub type Res<T> = Result<T, String>;

/// Types that hold one value and add nothing the model can see. A field of
/// the value is a field of the wrapper.
const WRAPPERS: [&str; 8] = [
    "Mutex",
    "RwLock",
    "Cell",
    "RefCell",
    "Arc",
    "Rc",
    "Atomic",
    "ManuallyDrop",
];

/// The type inside `Mutex<T>` and its like.
fn unwrapped(ty: &str) -> &str {
    let name = base(ty);
    match name {
        "AtomicBool" => "bool",
        "AtomicI8" => "i8",
        "AtomicI16" => "i16",
        "AtomicI32" => "i32",
        "AtomicI64" | "AtomicIsize" => "i64",
        "AtomicU8" => "u8",
        "AtomicU16" => "u16",
        "AtomicU32" => "u32",
        "AtomicU64" | "AtomicUsize" => "u64",
        // Other crates have locks with more arguments. The content is last.
        _ if WRAPPERS.contains(&name) => arguments(ty).last().map_or(ty, |inner| unwrapped(inner)),
        _ => ty,
    }
}

pub struct Lowering<'a> {
    program: &'a Program,
    pub source: &'a Source,
    root: &'a Path,
    functions: Map<String, Value>,
    /// Closures that only read what they take from around them.
    pub harmless: BTreeSet<String>,
    /// Functions that are called but not translated yet.
    queue: Vec<&'a Function>,
}

impl<'a> Lowering<'a> {
    pub fn new(program: &'a Program, source: &'a Source, root: &'a Path) -> Self {
        Lowering {
            program,
            source,
            root,
            functions: Map::new(),
            harmless: BTreeSet::new(),
            queue: vec![],
        }
    }

    pub fn program(mut self, ty: &str, method: &str) -> Res<Value> {
        if self.source.unclear.contains(ty) {
            return Err(unclear(ty));
        }
        let entry = self
            .resolve("fn", &format!("{ty}::{method}"))?
            .ok_or_else(|| format!("{ty} has no method {method}"))?;
        let own = entry.locals.get(&1).filter(|_| entry.params > 0);
        let own = own.map_or("", String::as_str);
        if !own.starts_with('&') || target(own).map(base) != Some(ty) {
            return Err(format!("{method} does not take self by reference"));
        }
        if entry.result.contains("{async") {
            return Err(format!("{method} is async"));
        }
        self.functions
            .insert("entry".into(), wrapper(entry, method));
        self.queue.push(entry);
        while let Some(f) = self.queue.pop() {
            if !self.functions.contains_key(&f.path) {
                self.functions.insert(f.path.clone(), Value::Null);
                let body = Body::translate(&mut self, f)?;
                self.functions.insert(f.path.clone(), body);
            }
        }
        let mut fields = vec![];
        let shared = self.fields(ty, "", &mut fields, 0);
        if own.contains("mut ") && !shared {
            self.functions["entry"]["atomic"] = json!("it needs &mut self");
        }
        Ok(json!({
            "qedo_flow": 1, "entry": "entry", "fields": fields, "functions": self.functions,
        }))
    }

    /// Paths of the numbers, truth values and enums stored in a type itself.
    /// Returns whether another object may share one of them.
    fn fields(&self, ty: &str, prefix: &str, found: &mut Vec<String>, depth: u32) -> bool {
        let mut shared = false;
        for field in self.source.structs.get(base(ty)).into_iter().flatten() {
            let path = format!("{prefix}{}", field.name);
            let ty = unwrapped(&field.ty);
            let before = found.len();
            if self.source.structs.contains_key(base(ty)) && depth < 8 {
                shared |= self.fields(ty, &format!("{path}."), found, depth + 1);
            } else if matches!(class(ty), Class::Scalar(_))
                || self.source.enums.contains_key(base(ty))
            {
                found.push(path);
            }
            let counted = words(&field.ty).any(|w| w == "Arc" || w == "Rc");
            shared |= counted && found.len() > before;
        }
        shared
    }

    /// Find the function or constant of the crate that a path names.
    pub fn resolve(&self, kind: &str, path: &str) -> Res<Option<&'a Function>> {
        let wanted = segments(path);
        if ["std", "core", "alloc"].contains(&wanted[0]) {
            return Ok(None);
        }
        // `<A as B>::c`
        let (mut ty, mut of, mut from) = (None, None, None);
        let mut rest = &wanted[..];
        for (i, part) in wanted.iter().enumerate() {
            if let Some((own, wants)) = qualified(part) {
                (ty, of) = (Some(base(own)), wants.map(base));
                from = wants.and_then(|w| arguments(w).first().map(|a| (*a).to_owned()));
                rest = &wanted[i + 1..];
                break;
            }
        }
        if ty == Some("") {
            return Ok(None);
        }
        let mut found = vec![];
        for (key, function) in &self.program.functions {
            let Some(name) = key.strip_prefix(kind).and_then(|k| k.strip_prefix(' ')) else {
                continue;
            };
            let names = segments(name);
            let place = names.iter().position(|n| n.starts_with("<impl at "));
            let matches = match place {
                Some(i) => {
                    let Some(owner) = self.source.implementor(self.root, names[i]) else {
                        continue;
                    };
                    let after = &names[i + 1..];
                    match ty {
                        Some(ty) => {
                            owner.ty == ty
                                && after == rest
                                // A derived method has no trait in the source.
                                && (owner.of.is_none() || of == owner.of.as_deref())
                        }
                        None => {
                            let split = wanted.len().checked_sub(after.len() + 1);
                            split.is_some_and(|at| {
                                wanted[at] == owner.ty && &wanted[at + 1..] == after
                            })
                        }
                    }
                }
                None if ty.is_some() => false,
                None => {
                    let outer = wanted.len().saturating_sub(names.len());
                    let local = |part: &&str| self.source.modules.contains(*part);
                    names.ends_with(&wanted)
                        || (wanted.ends_with(&names) && wanted[..outer].iter().all(local))
                }
            };
            if matches {
                found.push(function);
            }
        }
        // `<A as From<B>>::from`
        if let (true, Some(from)) = (found.len() > 1, from) {
            found.retain(|f| {
                let mut owners = segments(f.name())
                    .into_iter()
                    .filter_map(|n| self.source.implementor(self.root, n));
                owners.any(|o| o.from.as_deref().map(base) == Some(base(&from)))
            });
        }
        // Derived code is next to an `impl` that has a trait.
        let exact = |f: &&Function| {
            let owners = segments(f.name()).into_iter();
            let mut owners = owners.filter_map(|n| self.source.implementor(self.root, n));
            owners.any(|o| of.is_some() && o.of.as_deref() == of)
        };
        if found.len() > 1 && found.iter().any(exact) {
            found.retain(exact);
        }
        // `A::c` means the method of the type if a trait has one as well.
        if found.len() > 1 && ty.is_none() {
            let own: Vec<_> = found
                .iter()
                .copied()
                .filter(|f| {
                    segments(f.name())
                        .iter()
                        .filter_map(|n| self.source.implementor(self.root, n))
                        .any(|owner| owner.of.is_none())
                })
                .collect();
            if !own.is_empty() {
                found = own;
            }
        }
        let ty = ty.or_else(|| wanted.len().checked_sub(2).map(|i| wanted[i]));
        if let Some(ty) = ty.filter(|ty| self.source.unclear.contains(*ty)) {
            return Err(unclear(ty));
        }
        if found
            .iter()
            .any(|f| self.program.repeated.contains(&f.path))
        {
            return Err(format!("{path} has more than one meaning"));
        }
        match found[..] {
            [] => Ok(None),
            [one] => Ok(Some(one)),
            _ => Err(format!("{path} has more than one meaning")),
        }
    }

    /// The function a closure runs.
    fn closure(&self, ty: &str) -> Option<&'a Function> {
        self.program.functions.values().find(|f| {
            let own = f.locals.get(&1).map(String::as_str).unwrap_or("");
            f.params > 0 && f.path.contains("{closure#") && target(own).unwrap_or(own) == ty
        })
    }
}

/// The parts of `<A as B>` or `<A>`.
pub fn qualified(segment: &str) -> Option<(&str, Option<&str>)> {
    let inner = segment.strip_prefix('<')?.strip_suffix('>')?;
    if inner.starts_with("impl ") {
        return None;
    }
    Some(match find(inner, " as ") {
        Some(at) => (&inner[..at], Some(&inner[at + 4..])),
        None => (inner, None),
    })
}

pub fn words(ty: &str) -> impl Iterator<Item = &str> {
    ty.split(|c: char| !c.is_alphanumeric() && c != '_')
}

/// The entry function. It turns the result into accepted or refused.
fn wrapper(f: &Function, method: &str) -> Value {
    let params: Vec<Value> = (1..=f.params)
        .map(|i| {
            let ty = match class(&f.locals[&i]) {
                Class::Scalar(name) => name,
                _ => "ref",
            };
            let name = f.names.get(&i).cloned();
            json!({"name": name.unwrap_or_else(|| format!("_{i}")), "type": ty})
        })
        .collect();
    let args: Vec<&Value> = params.iter().map(|p| &p["name"]).collect();
    let call = json!({"op": "call", "to": "result", "function": f.path, "args": args});
    let accepted = match base(&f.result) {
        "Result" => Some(0),
        "Option" => Some(1),
        _ => None,
    };
    let (kind, blocks) = match accepted {
        Some(tag) => (
            "error",
            json!([
                [call,
                 {"op": "get", "to": "tag", "of": "result", "field": "*", "type": "i64"},
                 {"op": "eq", "to": "accepted", "args": ["tag", {"int": tag}]},
                 {"op": "branch", "if": "accepted", "then": 1, "else": 2}],
                [{"op": "return", "value": {"null": true}}],
                [{"op": "object", "to": "refused"}, {"op": "return", "value": "refused"}],
            ]),
        ),
        None if f.result == "bool" => {
            ("bool", json!([[call, {"op": "return", "value": "result"}]]))
        }
        None => ("other", json!([[call, {"op": "return"}]])),
    };
    let (file, line) = f.site.clone().unwrap_or_default();
    json!({
        "name": method, "file": file, "line": line, "params": params,
        "result": kind, "blocks": blocks,
    })
}

/// Where a value is stored.
#[derive(Clone, Debug)]
pub struct Access {
    /// A register with an address.
    pub of: String,
    pub path: String,
    pub ty: String,
    /// The value is the pointer inside a `Box`.
    owned: bool,
}

impl Access {
    pub fn new(of: &str, path: &str, ty: &str) -> Self {
        Access {
            of: of.into(),
            path: path.into(),
            ty: ty.into(),
            owned: false,
        }
    }

    pub fn field(&self, name: &str, ty: &str) -> Self {
        let path = match (self.path.as_str(), name) {
            ("", _) => name.to_owned(),
            (_, "*") => self.path.clone(),
            (path, _) => format!("{path}.{name}"),
        };
        Access::new(&self.of, &path, ty)
    }

    fn name(&self) -> &str {
        match self.path.as_str() {
            "" => "*",
            path => path,
        }
    }
}

/// A register or a constant, with its type.
#[derive(Clone, Debug)]
pub struct Operand {
    pub value: Value,
    pub ty: String,
}

impl Operand {
    pub fn new(value: impl Into<Value>, ty: &str) -> Self {
        Operand {
            value: value.into(),
            ty: ty.into(),
        }
    }
}

pub fn int(n: i128) -> Value {
    match i64::try_from(n) {
        Ok(n) => json!({"int": n}),
        Err(_) => json!({"int": n.to_string()}),
    }
}

/// The smallest and largest value of a number type.
pub fn limits(ty: &str) -> Option<(i128, i128)> {
    let Class::Scalar(name) = class(ty) else {
        return None;
    };
    let bits: u32 = name[1..].parse().ok()?;
    Some(if name.starts_with('i') {
        (-(1 << (bits - 1)), (1 << (bits - 1)) - 1)
    } else {
        (0, (1 << bits) - 1)
    })
}

pub struct Body<'l, 'a> {
    pub low: &'l mut Lowering<'a>,
    f: &'a Function,
    blocks: Vec<Vec<Value>>,
    at: usize,
    registers: usize,
    line: Option<u32>,
    /// The block that runs if the current operation fails.
    catch: Option<usize>,
}

impl<'l, 'a> Body<'l, 'a> {
    fn translate(low: &'l mut Lowering<'a>, f: &'a Function) -> Res<Value> {
        let (file, line) = f.site.clone().unwrap_or_default();
        let mut body = Body {
            low,
            f,
            blocks: vec![vec![]; f.blocks.len()],
            at: 0,
            registers: 0,
            line: None,
            catch: None,
        };
        let mut params = vec![];
        for (i, ty) in &f.locals {
            body.op("new", json!({"to": format!("_{i}")}));
            if (1..=f.params).contains(i) {
                let kind = match class(ty) {
                    Class::Scalar(name) => name,
                    _ => "ref",
                };
                let name = format!("p{i}");
                params.push(json!({"name": name, "type": kind}));
                body.store(
                    &Access::new(&format!("_{i}"), "", ty),
                    &Operand::new(name, ty),
                )?;
            }
        }
        for (label, statements) in &f.blocks {
            body.at = *label;
            for statement in statements {
                // Code of a macro from another file belongs to the line before.
                if let Some((at, line)) = &statement.site {
                    if *at == file {
                        body.line = Some(*line);
                    }
                }
                body.catch = None;
                if let Err(why) = body.statement(&statement.kind) {
                    body.op("unsupported", json!({"why": why}));
                    break;
                }
            }
        }
        for block in &mut body.blocks {
            let end = block.iter().position(|op| {
                let name = op["op"].as_str().unwrap_or("");
                [
                    "jump",
                    "branch",
                    "return",
                    "fail",
                    "unsupported",
                    "unreachable",
                ]
                .contains(&name)
            });
            match end {
                Some(end) => block.truncate(end + 1),
                None => block.push(json!({"op": "unsupported", "why": "a block has no end"})),
            }
        }
        let name = segments(f.name()).last().copied().unwrap_or("");
        Ok(json!({
            "name": name, "file": file, "line": line, "params": params,
            "result": "other", "blocks": body.blocks,
        }))
    }

    pub fn op(&mut self, name: &str, mut fields: Value) {
        fields["op"] = json!(name);
        if let Some(line) = self.line {
            fields["line"] = json!(line);
        }
        if let Some(catch) = self.catch {
            fields["catch"] = json!(catch);
        }
        self.blocks[self.at].push(fields);
    }

    /// An operation with a result in a new register.
    pub fn value(&mut self, name: &str, mut fields: Value) -> String {
        self.registers += 1;
        let to = format!("r{}", self.registers);
        fields["to"] = json!(to);
        self.op(name, fields);
        to
    }

    pub fn math(&mut self, name: &str, ty: &str, a: &Value, b: &Value) -> String {
        self.value(name, json!({"type": ty, "args": [a, b]}))
    }

    pub fn test(&mut self, name: &str, a: &Value, b: &Value) -> String {
        self.value(name, json!({"args": [a, b]}))
    }

    pub fn assume(&mut self, why: &str) {
        self.op("assume", json!({"why": why}));
    }

    pub fn block(&mut self) -> usize {
        self.blocks.push(vec![]);
        self.blocks.len() - 1
    }

    pub fn jump(&mut self, to: usize) {
        self.op("jump", json!({"to-block": to}));
    }

    pub fn branch(&mut self, test: &Value, then: usize, other: usize) {
        self.op("branch", json!({"if": test, "then": then, "else": other}));
    }

    /// Run two alternatives and continue after both.
    pub fn either(
        &mut self,
        test: &Value,
        then: impl FnOnce(&mut Self) -> Res<()>,
        other: impl FnOnce(&mut Self) -> Res<()>,
    ) -> Res<()> {
        let (a, b, end) = (self.block(), self.block(), self.block());
        self.branch(test, a, b);
        self.at = a;
        then(self)?;
        self.jump(end);
        self.at = b;
        other(self)?;
        self.jump(end);
        self.at = end;
        Ok(())
    }

    /// One of two numbers or truth values.
    pub fn select(&mut self, test: &Value, a: &Value, b: &Value) -> Res<Value> {
        let to = self.value("let", json!({"value": b}));
        let set = json!({"to": to, "value": a});
        self.either(
            test,
            |body| {
                body.op("let", set);
                Ok(())
            },
            |_| Ok(()),
        )?;
        Ok(json!(to))
    }

    pub fn fail(&mut self, why: &str) {
        self.op("fail", json!({"why": why}));
    }

    /// Fail in a branch of its own.
    pub fn fail_if(&mut self, test: &Value, why: &str) {
        let (bad, good) = (self.block(), self.block());
        self.branch(test, bad, good);
        self.at = bad;
        self.fail(why);
        self.at = good;
    }

    /// Builds with overflow checks panic, and others keep the low bits.
    pub fn overflow_if(&mut self, test: &Value) {
        let (bad, good) = (self.block(), self.block());
        self.branch(test, bad, good);
        self.at = bad;
        let checked = self.value("either", json!({}));
        let panics = self.block();
        self.branch(&json!(checked), panics, good);
        self.at = panics;
        self.fail("overflow");
        self.at = good;
    }

    /// The object behind a reference that nothing else can reach. If the
    /// proof does not know the object, a new one with unknown contents is as
    /// good.
    pub fn unique(&mut self, of: &Value) -> String {
        self.value("unique", json!({"value": of}))
    }

    /// A place of the given type with unknown contents.
    pub fn fresh(&mut self, ty: &str) -> Access {
        let any = self.value("unknown", json!({"type": "ref"}));
        let of = self.unique(&json!(any));
        Access::new(&of, "", ty)
    }

    pub fn place(&mut self, place: &Place) -> Res<Access> {
        let ty = self
            .f
            .locals
            .get(&place.local)
            .ok_or_else(|| format!("_{} has no type", place.local))?;
        let mut access = Access::new(&format!("_{}", place.local), "", ty);
        let mut variant: Option<&str> = None;
        for step in &place.steps {
            match step {
                Step::Deref => {
                    let pointer = self.load(&access);
                    access = self.behind(&pointer)?;
                }
                Step::Variant(name) => {
                    variant = Some(name);
                }
                Step::Element => access = self.fresh(element(&access.ty)),
                Step::Field(index, ty) => {
                    // A `Box` starts with its pointer, which has more types
                    // inside. Its other field is the allocator.
                    if access.owned {
                        continue;
                    }
                    let pointer = *index == 0 && is_pointer(ty);
                    if pointer && base(&access.ty) == "Box" {
                        let inner = arguments(&access.ty).first().copied().unwrap_or("");
                        access.ty = format!("*mut {inner}");
                        access.owned = true;
                        continue;
                    }
                    // Both count as references, which have no fields.
                    let name = base(&access.ty);
                    if name == "Box" || name == "NonNull" {
                        return Err(format!("cannot look into this {name}"));
                    }
                    let name = match variant.take() {
                        Some(variant) => format!("{variant}.{index}"),
                        None => self.low.source.field(&access.ty, *index)?,
                    };
                    access = access.field(&name, ty);
                }
            }
        }
        Ok(access)
    }

    /// The place a reference points to.
    pub fn behind(&mut self, pointer: &Operand) -> Res<Access> {
        let ty = target(&pointer.ty)
            .ok_or_else(|| format!("{} is not a reference", pointer.ty))?
            .to_owned();
        let of = if is_exclusive(&pointer.ty) {
            self.unique(&pointer.value)
        } else {
            self.value("let", json!({"value": pointer.value}))
        };
        Ok(Access::new(&of, "", &ty))
    }

    pub fn address(&mut self, access: &Access) -> Value {
        if access.path.is_empty() {
            return json!(access.of);
        }
        json!(self.value("at", json!({"of": access.of, "field": access.path})))
    }

    /// Read a number, a truth value or a reference. Anything else stays where
    /// it is, and its value is its address.
    pub fn load(&mut self, access: &Access) -> Operand {
        let ty = match class(&access.ty) {
            Class::Scalar(name) => name,
            Class::Reference => "ref",
            Class::Compound => {
                let address = self.address(access);
                return Operand::new(address, &access.ty);
            }
        };
        let mut value = self.value(
            "get",
            json!({"of": access.of, "field": access.name(), "type": ty}),
        );
        if access.owned {
            value = self.unique(&json!(value));
        }
        Operand::new(value, &access.ty)
    }

    pub fn store(&mut self, to: &Access, from: &Operand) -> Res<()> {
        let source = self.low.source;
        // The place may be a stand-in for one the proof does not know.
        if !to.of.starts_with('_') && source.mentions(&from.ty, has_exclusive) {
            return Err(format!("a value of type {} is stored", from.ty));
        }
        let ty = match class(&to.ty) {
            Class::Scalar(name) => name,
            Class::Reference => "ref",
            Class::Compound if is_empty(&to.ty) => return Ok(()),
            Class::Compound => {
                let address = self.address(to);
                self.op("copy", json!({"from": from.value, "of": address}));
                return Ok(());
            }
        };
        if class(&from.ty) != class(&to.ty) {
            return Err(format!("a value of type {} is not known", to.ty));
        }
        self.put(to, ty, &from.value);
        Ok(())
    }

    pub fn put(&mut self, to: &Access, ty: &str, value: &Value) {
        let field = to.name();
        self.op(
            "put",
            json!({"of": to.of, "field": field, "type": ty, "value": value}),
        );
    }

    /// The number of the variant of an enum.
    pub fn tag(&mut self, of: &Access) -> Value {
        json!(self.value(
            "get",
            json!({"of": of.of, "field": of.name(), "type": "i64"})
        ))
    }

    pub fn set_tag(&mut self, of: &Access, tag: &Value) {
        self.put(of, "i64", tag);
    }

    /// Copy a value of any type between two places.
    pub fn transfer(&mut self, from: &Access, to: &Access) {
        let (from, to) = (self.address(from), self.address(to));
        self.op("copy", json!({"from": from, "of": to}));
    }

    /// Any value of the type of the place.
    pub fn forget(&mut self, to: &Access) -> Res<()> {
        let ty = match class(&to.ty) {
            Class::Scalar(name) => name,
            _ => "ref",
        };
        let any = self.value("unknown", json!({"type": ty}));
        self.store(to, &Operand::new(any, &to.ty))
    }

    /// A value goes to code or a place the proof does not follow. What it can
    /// change through the value is unknown from here on.
    pub fn escape(&mut self, value: &Operand) -> Res<()> {
        let source = self.low.source;
        let hidden = |ty: &str| source.mentions(ty, has_exclusive);
        if is_exclusive(&value.ty) {
            let mut to = self.behind(value)?;
            if !hidden(&to.ty) {
                // References inside stay valid.
                to.ty = String::new();
                return self.forget(&to);
            }
        } else if !hidden(&value.ty) {
            return Ok(());
        }
        Err(format!("cannot follow the references in {}", value.ty))
    }

    /// Whether code that gets a value of this type can change more than what
    /// a `&mut` in the type itself points to.
    pub fn can_change(&self, ty: &str) -> bool {
        let mut ty = ty.to_owned();
        for closure in &self.low.harmless {
            ty = ty.replace(closure.as_str(), "()");
        }
        self.low.source.mentions(&ty, is_open) || self.is_generic(&ty)
    }

    /// Whether a type contains a type parameter. The compiler prints other
    /// types with their path, except those of the crate and a few more.
    fn is_generic(&self, ty: &str) -> bool {
        const COMMON: [&str; 9] = [
            "Vec", "String", "Option", "Result", "HashMap", "HashSet", "BTreeMap", "BTreeSet",
            "VecDeque",
        ];
        let contents = &self.low.source.contents;
        ty.contains("impl ")
            || words(ty).any(|word| {
                let at = word.as_ptr() as usize - ty.as_ptr() as usize;
                word.starts_with(|c: char| c.is_ascii_uppercase())
                    && !ty[..at].ends_with(':')
                    && !COMMON.contains(&word)
                    && !contents.contains_key(word)
            })
    }

    pub fn operand(&mut self, text: &str) -> Res<Operand> {
        let text = text.trim().trim_start_matches("no_retag ");
        let place = text
            .strip_prefix("copy ")
            .or_else(|| text.strip_prefix("move "));
        if let Some(place) = place {
            let access = self.place(&Place::parse(place)?)?;
            return Ok(self.load(&access));
        }
        // The compiler prints the name of a function without `const`.
        self.constant(text.trim_start_matches("const "))
    }

    fn constant(&mut self, text: &str) -> Res<Operand> {
        if text == "true" || text == "false" {
            return Ok(Operand::new(text == "true", "bool"));
        }
        if text == "()" {
            return Ok(Operand::new(json!({"null": true}), "()"));
        }
        if text.starts_with('"') || text.starts_with("b\"") {
            let any = self.value("unknown", json!({"type": "ref"}));
            return Ok(Operand::new(any, "&str"));
        }
        if let Some(c) = text.strip_prefix('\'').and_then(|t| t.strip_suffix('\'')) {
            let c = character(c).ok_or_else(|| format!("cannot read the character {c}"))?;
            return Ok(Operand::new(int(c), "char"));
        }
        if let Some((digits, ty)) = text.rsplit_once('_') {
            if let (Ok(n), Some(_)) = (digits.replace('_', "").parse(), limits(ty)) {
                return Ok(Operand::new(int(n), ty));
            }
        }
        if text.starts_with(|c: char| c.is_ascii_digit() || c == '-') {
            let ty = text.rsplit('_').next().unwrap_or("f64");
            let any = self.value("unknown", json!({"type": "ref"}));
            return Ok(Operand::new(any, ty));
        }
        if let Some((ty, limit)) = text.rsplit_once("::") {
            if let (Some((low, high)), true) = (limits(ty), ["MIN", "MAX"].contains(&limit)) {
                return Ok(Operand::new(
                    int(if limit == "MIN" { low } else { high }),
                    ty,
                ));
            }
        }
        if let Some(ty) = text.strip_prefix("ZeroSized: ") {
            if ty.starts_with("{closure") {
                self.low.harmless.insert(ty.into());
            }
            let empty = self.value("new", json!({}));
            return Ok(Operand::new(empty, ty));
        }
        if let Some((name, ty)) = text
            .strip_prefix('{')
            .and_then(|t| t.strip_suffix('}'))
            .and_then(|t| t.split_once(": "))
        {
            let known = self.low.program.statics.get(name);
            let known =
                known.and_then(|path| self.low.program.functions.get(&format!("static {path}")));
            if let (Some(f), false) = (known, ty.starts_with('*')) {
                // A static that can change has a type with a cell inside.
                if matches!(class(&f.result), Class::Scalar(_)) {
                    let value = self.enter(f, vec![])?;
                    let of = self.value("new", json!({}));
                    self.store(&Access::new(&of, "", &f.result), &value)?;
                    return Ok(Operand::new(of, ty));
                }
            }
            let any = self.value("unknown", json!({"type": "ref"}));
            return Ok(Operand::new(any, ty));
        }
        if let Some(f) = self.low.resolve("const", text)? {
            return self.enter(f, vec![]);
        }
        // `Option::<i32>::None` or `Result::<(), Low>::Err(Low)`
        let (path, parts) = constructor(text);
        if let Some((ty, name)) = path.rsplit_once("::") {
            let ty = ty.replace("::<", "<");
            let tag = self.low.source.variants(&ty).and_then(|v| v.get(name));
            if let Some(tag) = tag.copied() {
                let new = Access::new(&self.value("new", json!({})), "", &ty);
                self.set_tag(&new, &int(tag));
                for (i, part) in parts.into_iter().enumerate() {
                    let value = self.constant(part)?;
                    let field = new.field(&format!("{name}.{i}"), &value.ty);
                    self.store(&field, &value)?;
                }
                return Ok(Operand::new(new.of, &ty));
            }
        }
        let name = segments(text).last().copied().unwrap_or("");
        if self.low.source.structs.get(name).is_some_and(Vec::is_empty) {
            let empty = self.value("new", json!({}));
            return Ok(Operand::new(empty, name));
        }
        // A function, or a constant of another crate.
        let any = self.value("unknown", json!({"type": "ref"}));
        Ok(Operand::new(any, &format!("const {text}")))
    }

    /// Call a function of the crate.
    pub fn enter(&mut self, f: &'a Function, args: Vec<Operand>) -> Res<Operand> {
        if f.params != args.len() {
            return Err(format!("wrong number of arguments for {}", f.path));
        }
        for (i, arg) in args.iter().enumerate() {
            if class(&arg.ty) != class(&f.locals[&(i + 1)]) {
                return Err(format!("{} is generic", f.path));
            }
        }
        let args: Vec<Value> = args.into_iter().map(|a| a.value).collect();
        let value = self.value("call", json!({"function": f.path, "args": args}));
        self.low.queue.push(f);
        Ok(Operand::new(value, &f.result))
    }

    /// Call a closure, or a function that is passed as a value.
    pub fn invoke(&mut self, callee: &Operand, args: Vec<Operand>) -> Res<Operand> {
        let ty = target(&callee.ty).unwrap_or(&callee.ty);
        if let Some(path) = ty.strip_prefix("const ") {
            if let Some(f) = self.low.resolve("fn", path)? {
                return self.enter(f, args);
            }
        }
        let f = self
            .low
            .closure(ty)
            .ok_or_else(|| format!("cannot follow a call of {ty}"))?;
        let mut all = vec![Operand::new(callee.value.clone(), &f.locals[&1])];
        all.extend(args);
        self.enter(f, all)
    }

    fn statement(&mut self, kind: &Kind) -> Res<()> {
        if let (Kind::Assign(to, _) | Kind::Call { to, .. }, Some(_)) = (kind, self.line) {
            if to.local == 0 {
                // A return has the line of the closing bracket.
                self.op("mark", json!({}));
            }
        }
        match kind {
            Kind::Assign(to, value) => {
                if let Some(of) = value
                    .strip_prefix("discriminant(")
                    .and_then(|v| v.strip_suffix(')'))
                {
                    let of = self.place(&Place::parse(of)?)?;
                    let tag = self.tag(&of);
                    let to = self.place(to)?;
                    return self.store(&to, &Operand::new(tag, &to.ty));
                }
                let to = self.place(to)?;
                self.assign(&to, value)
            }
            Kind::Goto(to) => {
                self.jump(*to);
                Ok(())
            }
            Kind::Switch {
                value,
                cases,
                otherwise,
            } => {
                let value = self.operand(value)?;
                for (n, to) in cases {
                    let test = if value.ty == "bool" {
                        self.value("eq", json!({"args": [value.value, *n == 1]}))
                    } else {
                        // The compiler prints the bits of the number.
                        let (low, high) =
                            limits(&value.ty).ok_or_else(|| format!("a match on {}", value.ty))?;
                        let n = if *n > high { n + 2 * low } else { *n };
                        self.test("eq", &value.value, &int(n))
                    };
                    let next = self.block();
                    self.branch(&json!(test), *to, next);
                    self.at = next;
                }
                match otherwise {
                    Some(to) => self.jump(*to),
                    None => self.op("unreachable", json!({})),
                }
                Ok(())
            }
            Kind::Return => {
                let result = Access::new("_0", "", &self.f.result);
                let value = self.load(&result);
                self.op("return", json!({"value": value.value}));
                Ok(())
            }
            Kind::Resume => {
                self.op("fail", json!({}));
                Ok(())
            }
            Kind::Unreachable => {
                self.op("unreachable", json!({}));
                Ok(())
            }
            Kind::Assert {
                value,
                expected,
                message,
                args,
                exits,
            } => {
                self.catch = exits.unwind;
                self.check(value, *expected, message, args)?;
                self.next(exits)
            }
            Kind::Drop(place, exits) => {
                self.catch = exits.unwind;
                let place = self.place(place)?;
                self.release(&place)?;
                self.next(exits)
            }
            Kind::Call {
                to,
                function,
                args,
                exits,
            } => {
                self.catch = exits.unwind;
                let args = args
                    .iter()
                    .map(|a| self.operand(a))
                    .collect::<Res<Vec<_>>>()?;
                let to = self.place(to)?;
                if exits.next.is_none() {
                    return self.diverge(function);
                }
                match self.low.resolve("fn", function)? {
                    Some(f) => {
                        let value = self.enter(f, args)?;
                        if class(&value.ty) != class(&to.ty) {
                            return Err(format!("{function} is generic"));
                        }
                        self.store(&to, &value)?;
                    }
                    None => self.library(function, &args, &to)?,
                }
                self.next(exits)
            }
            Kind::Unknown(text) => Err(format!("cannot translate {text}")),
        }
    }

    fn next(&mut self, exits: &Exits) -> Res<()> {
        let next = exits.next.ok_or("a call has no next step")?;
        self.jump(next);
        Ok(())
    }

    /// A call that never returns.
    fn diverge(&mut self, function: &str) -> Res<()> {
        let name = segments(function).last().copied().unwrap_or("");
        if ["panic", "failed", "unreachable"]
            .iter()
            .any(|w| name.contains(w))
        {
            self.fail("panic");
            return Ok(());
        }
        Err(format!("{function} ends the program"))
    }

    fn check(&mut self, value: &str, expected: bool, message: &str, args: &[String]) -> Res<()> {
        let index = message.starts_with("index out of bounds");
        // The length of a slice is not known.
        if index && !args.first().is_some_and(|len| len.starts_with("const ")) {
            self.assume("indexes stay inside their slices");
            return Ok(());
        }
        let value = self.operand(value)?;
        let bad = if expected {
            json!(self.value("not", json!({"value": value.value})))
        } else {
            value.value
        };
        // Division fails in every build.
        let division =
            message.contains("` / `") || message.contains("} / {") || message.contains("} % {");
        if message.contains("which would overflow") && !division {
            self.overflow_if(&bad);
        } else {
            self.fail_if(&bad, if index { "index out of range" } else { message });
        }
        Ok(())
    }

    /// Drop a value.
    pub fn release(&mut self, place: &Access) -> Res<()> {
        let ty = place.ty.clone();
        if is_guard(&ty) {
            let lock = self.load(&place.field("lock", "&()"));
            self.op("unlock", json!({"of": lock.value}));
            return Ok(());
        }
        let inside = arguments(&ty);
        let held = match base(&ty) {
            "Result" => Some((0, "Ok.0")),
            "Option" => Some((1, "Some.0")),
            _ => None,
        };
        if let (Some((tag, field)), Some(inner)) = (held, inside.first()) {
            if is_guard(inner) {
                let now = self.tag(place);
                let test = self.test("eq", &now, &int(tag));
                let guard = place.field(field, inner);
                return self.either(&json!(test), |b| b.release(&guard), |_| Ok(()));
            }
        }
        let source = self.low.source;
        if source.mentions(&ty, |t| t.contains("Guard<")) {
            return Err(format!("cannot follow the lock inside {ty}"));
        }
        if source.mentions(&ty, |t| words(t).any(|w| source.drops.contains(w))) {
            return Err(format!("dropping {ty} runs code of the crate"));
        }
        if source.mentions(&ty, |t| t.contains("dyn ")) {
            self.assume("dropping a trait object does not change the state");
        }
        Ok(())
    }

    /// Assign the right side of a statement that is not a call.
    fn assign(&mut self, to: &Access, text: &str) -> Res<()> {
        let text = text.trim();
        if let Some(rest) = text.strip_prefix('&') {
            let place = rest
                .trim_start_matches("raw ")
                .trim_start_matches("fake ")
                .trim_start_matches("shallow ")
                .trim_start_matches("mut ")
                .trim_start_matches("const ")
                .trim_start_matches("(fake) ");
            let access = self.place(&Place::parse(place)?)?;
            let address = self.address(&access);
            return self.store(to, &Operand::new(address, &to.ty));
        }
        if let Some(at) = find(text, " as ") {
            if text.ends_with(')') && !text.starts_with('(') {
                let kind = text[..text.len() - 1].rsplit(" (").next().unwrap_or("");
                if kind.contains("FnPointer") {
                    return self.forget(to);
                }
                let from = self.operand(&text[..at])?;
                return self.cast(to, &from, kind);
            }
        }
        let first = text.split(' ').next().unwrap_or("");
        if ["copy", "move", "const", "no_retag"].contains(&first) {
            let from = self.operand(text)?;
            return self.store(to, &from);
        }
        if let Some(open) = text.find('(').filter(|_| text.ends_with(')')) {
            let name = &text[..open];
            if name.chars().all(|c| c.is_ascii_alphabetic()) && !name.is_empty() {
                let args = split(&text[open + 1..text.len() - 1]);
                let known = !args.is_empty()
                    && args.iter().all(|a| {
                        ["copy ", "move ", "const ", "no_retag "]
                            .iter()
                            .any(|p| a.starts_with(p))
                    });
                if known && base(&to.ty) != name && OPERATIONS.contains(&name) {
                    let args = args
                        .into_iter()
                        .map(|a| self.operand(a))
                        .collect::<Res<Vec<_>>>()?;
                    return self.operation(to, name, &args);
                }
            }
        }
        self.aggregate(to, text)
    }

    fn cast(&mut self, to: &Access, from: &Operand, kind: &str) -> Res<()> {
        let value = match (class(&from.ty), class(&to.ty)) {
            (Class::Scalar(_), Class::Scalar("bool")) => from.value.clone(),
            (Class::Scalar(_), Class::Scalar(ty)) if kind == "IntToInt" => {
                json!(self.value("cast", json!({"type": ty, "value": from.value})))
            }
            (Class::Reference, Class::Reference) => from.value.clone(),
            _ => {
                self.escape(from)?;
                return self.forget(to);
            }
        };
        self.store(to, &Operand::new(value, &to.ty))
    }

    fn operation(&mut self, to: &Access, name: &str, args: &[Operand]) -> Res<()> {
        let a = &args[0];
        let ty = a.ty.clone();
        let number = limits(&ty);
        if name == "Not" || name == "Neg" {
            let value = match (name, number) {
                ("Not", None) if ty == "bool" => self.value("not", json!({"value": a.value})),
                ("Not", Some((low, high))) => {
                    let ones = int(if low < 0 { -1 } else { high });
                    self.math("sub", kind(&ty), &ones, &a.value)
                }
                ("Neg", Some(_)) => self.math("sub", kind(&ty), &int(0), &a.value),
                _ => return self.forget(to),
            };
            return self.store(to, &Operand::new(value, &to.ty));
        }
        let Some(b) = args.get(1) else {
            return self.forget(to);
        };
        let (x, y) = (&a.value, &b.value);
        let test = match name {
            "Eq" => Some("eq"),
            "Ne" => Some("ne"),
            "Lt" => Some("lt"),
            "Le" => Some("le"),
            "Gt" => Some("gt"),
            "Ge" => Some("ge"),
            _ => None,
        };
        let comparable = class(&ty) != Class::Compound && class(&b.ty) != Class::Compound;
        if let (Some(test), true) = (test, comparable) {
            if number.is_some() || ty == "bool" || ["eq", "ne"].contains(&test) {
                let value = self.test(test, x, y);
                return self.store(to, &Operand::new(value, "bool"));
            }
        }
        if name == "Cmp" && number.is_some() {
            let order = self.test("compare", x, y);
            self.set_tag(to, &json!(order));
            return Ok(());
        }
        if ty == "bool" {
            let op = match name {
                "BitAnd" => "and",
                "BitOr" => "or",
                "BitXor" => "ne",
                _ => return self.forget(to),
            };
            let value = self.test(op, x, y);
            return self.store(to, &Operand::new(value, "bool"));
        }
        let math = ["Add", "Sub", "Mul"].iter().find(|m| name.starts_with(*m));
        let (Some(math), Some(_)) = (math, number) else {
            return self.forget(to);
        };
        let math = math.to_lowercase();
        let value = self.math(&math, kind(&ty), x, y);
        if name.ends_with("WithOverflow") {
            let over = self.math(&format!("{math}-overflows"), kind(&ty), x, y);
            self.store(&to.field("0", &ty), &Operand::new(value, &ty))?;
            return self.store(&to.field("1", "bool"), &Operand::new(over, "bool"));
        }
        self.store(to, &Operand::new(value, &ty))
    }

    /// A struct, an enum value, a tuple, an array or a closure.
    fn aggregate(&mut self, to: &Access, text: &str) -> Res<()> {
        let (name, parts) = constructor(text);
        let args = parts
            .into_iter()
            .map(|part| self.operand(part))
            .collect::<Res<Vec<_>>>()?;
        let own = base(&to.ty).to_owned();
        let last = segments(name).last().copied().unwrap_or("").to_owned();
        if text.starts_with("{closure") {
            let source = self.low.source;
            for arg in &args {
                if source.mentions(&arg.ty, |t| {
                    t.contains("Guard<") || words(t).any(|w| source.drops.contains(w))
                }) {
                    return Err(format!("a closure takes {}", arg.ty));
                }
            }
            let changes =
                |arg: &Operand| self.can_change(&arg.ty) || source.mentions(&arg.ty, has_exclusive);
            if !args.iter().any(changes) {
                self.low.harmless.insert(to.ty.clone());
            }
        }
        let prefix = if text.starts_with(['(', '{']) || last == own {
            None
        } else if let Some(variants) = self.low.source.variants(&to.ty) {
            let tag = variants
                .get(&last)
                .ok_or_else(|| format!("{own} has no variant {last}"))?;
            self.set_tag(to, &int(*tag));
            Some(last)
        } else {
            for arg in &args {
                self.escape(arg)?;
            }
            return self.forget(to);
        };
        for (i, arg) in args.iter().enumerate() {
            let field = match &prefix {
                Some(variant) => format!("{variant}.{i}"),
                None => self.low.source.field(&to.ty, i)?,
            };
            if arg.ty.starts_with("const ") {
                return Err(format!("the {} is not known", arg.ty));
            }
            self.store(&to.field(&field, &arg.ty), arg)?;
        }
        Ok(())
    }
}

/// The name and the values of `A { x: move _1 }`, `B(move _1)`, `(_1, _2)`
/// and `[_1; 4]`.
fn constructor(text: &str) -> (&str, Vec<&str>) {
    let last = |open: &str| {
        let mut places = text.match_indices(open).map(|(i, _)| i + open.len() - 1);
        places.find(|i| closing(&text[*i..]) == Some(text.len() - i - 1))
    };
    let open = if text.starts_with(['(', '[']) {
        Some(0)
    } else if text.ends_with('}') {
        last(" {")
    } else {
        last("(")
    };
    let Some(open) = open else {
        return (text, vec![]);
    };
    let mut parts = split(&text[open + 1..text.len() - 1]);
    for part in &mut parts {
        if let Some((field, value)) = part.split_once(": ") {
            if words(field).eq([field]) {
                *part = value;
            }
        }
        *part = find(part, "; ").map_or(*part, |end| &part[..end]);
    }
    (text[..open].trim(), parts)
}

const OPERATIONS: [&str; 30] = [
    "Add",
    "Sub",
    "Mul",
    "Div",
    "Rem",
    "AddUnchecked",
    "SubUnchecked",
    "MulUnchecked",
    "AddWithOverflow",
    "SubWithOverflow",
    "MulWithOverflow",
    "BitAnd",
    "BitOr",
    "BitXor",
    "Shl",
    "Shr",
    "ShlUnchecked",
    "ShrUnchecked",
    "Eq",
    "Ne",
    "Lt",
    "Le",
    "Gt",
    "Ge",
    "Cmp",
    "Offset",
    "Not",
    "Neg",
    "PtrMetadata",
    "Len",
];

/// The name of a number type in a flow program.
pub fn kind(ty: &str) -> &'static str {
    match class(ty) {
        Class::Scalar(name) => name,
        _ => "ref",
    }
}

/// The pointer in a `Box`, which is a `BoxRaw` since Rust 1.101.
fn is_pointer(ty: &str) -> bool {
    ["Unique", "BoxRaw"].contains(&base(ty)) && !arguments(ty).is_empty()
}

/// Types with one value.
fn is_empty(ty: &str) -> bool {
    ty == "()" || ty == "!"
}

/// References that no other reference overlaps while they are used.
pub fn is_exclusive(ty: &str) -> bool {
    let ty = ty.trim();
    if base(ty) == "Box" {
        return true;
    }
    let Some(rest) = ty.strip_prefix('&') else {
        return false;
    };
    let rest = match rest.strip_prefix('\'') {
        Some(named) => named.split_once(' ').map_or("", |(_, rest)| rest),
        None => rest,
    };
    rest.starts_with("mut ")
}

fn has_exclusive(ty: &str) -> bool {
    words(ty).any(|w| w == "mut")
}

/// The type of the elements of `[T; 4]` or `[T]`.
fn element(ty: &str) -> &str {
    let inner = ty.trim_start_matches('[').trim_end_matches(']');
    find(inner, "; ").map_or(inner, |end| &inner[..end])
}

fn character(text: &str) -> Option<i128> {
    let mut chars = text.chars();
    let first = chars.next()?;
    if first != '\\' {
        return chars.next().is_none().then_some(first as i128);
    }
    Some(match chars.next()? {
        'n' => 10,
        'r' => 13,
        't' => 9,
        '0' => 0,
        'u' => i128::from_str_radix(text.get(3..text.len() - 1)?, 16).ok()?,
        c => c as i128,
    })
}
