//! What functions of the standard library do.
//!
//! A function that is not described here may change what its `&mut` arguments
//! point to, and its result is unknown.
use crate::{
    lower::{int, is_exclusive, kind, limits, qualified, words, Access, Body, Operand, Res},
    types::{arguments, base, class, is_guard, is_open, segments, target, Class},
};
use serde_json::{json, Value};

/// The variant that holds the value of a `Result` or an `Option`.
struct Good {
    tag: i128,
    field: &'static str,
    /// The error of a `Result`.
    error: Option<&'static str>,
}

fn good(ty: &str) -> Option<Good> {
    match base(ty) {
        "Result" => Some(Good {
            tag: 0,
            field: "Ok.0",
            error: Some("Err.0"),
        }),
        "Option" => Some(Good {
            tag: 1,
            field: "Some.0",
            error: None,
        }),
        _ => None,
    }
}

/// The type without references around it.
fn peeled(mut ty: &str) -> &str {
    while let (true, Some(inner)) = (ty.starts_with('&'), target(ty)) {
        ty = inner;
    }
    ty
}

/// Functions that only read their arguments and build text.
fn is_text(function: &str) -> bool {
    const PARTS: [&str; 9] = [
        "fmt",
        "Arguments",
        "Argument",
        "format",
        "_print",
        "_eprint",
        "to_string",
        "must_use",
        "String",
    ];
    words(function).any(|w| PARTS.contains(&w))
}

impl Body<'_, '_> {
    /// Call a function that is not part of the crate.
    pub fn library(&mut self, function: &str, args: &[Operand], to: &Access) -> Res<()> {
        let parts = segments(function);
        let method = parts.last().copied().unwrap_or("");
        let owner = parts.len().checked_sub(2).map_or("", |i| parts[i]);
        let done = match qualified(owner) {
            Some((own, Some(of))) => self.of_trait(own, base(of), method, args, to)?,
            _ => {
                let owner = owner
                    .strip_prefix("<impl ")
                    .and_then(|o| o.strip_suffix('>'))
                    .unwrap_or(owner);
                self.of_type(owner, method, args, to)?
            }
        };
        if done {
            return Ok(());
        }
        let source = self.low.source;
        match qualified(owner) {
            Some((own, of)) => {
                let of = of.map_or("", base);
                if source.traits.contains(of) || base(own) == "Self" {
                    return Err(format!("{function} is chosen at run time"));
                }
            }
            None if parts.iter().any(|p| source.contents.contains_key(*p)) => {
                return Err(format!("cannot find the code of {function}"));
            }
            None => {}
        }
        if function.starts_with("copy ") || function.starts_with("move ") {
            return Err("a function pointer is called".into());
        }
        for arg in args {
            if self.can_change(&arg.ty) {
                return Err(format!("{function} gets a value of type {}", arg.ty));
            }
            self.escape(arg)?;
        }
        self.assume(&if is_text(function) {
            "formatting and printing text does not fail".to_owned()
        } else {
            let name = match qualified(owner) {
                Some((own, of)) => format!("{} of {own}", of.map_or("", base)) + "::" + method,
                None => parts.join("::"),
            };
            format!("{name} does not panic and changes only what it gets as &mut")
        });
        self.forget(to)
    }

    fn of_trait(
        &mut self,
        own: &str,
        of: &str,
        method: &str,
        args: &[Operand],
        to: &Access,
    ) -> Res<bool> {
        let Some(first) = args.first() else {
            if method == "default" {
                return self.default(to);
            }
            return Ok(false);
        };
        match (of, method) {
            ("Deref" | "DerefMut", "deref" | "deref_mut") => return self.deref(own, first, to),
            ("Try", "branch") => {
                let from = self.at(first);
                let Some(good) = good(own) else {
                    return Ok(false);
                };
                let tag = self.tag(&from);
                let test = self.test("eq", &tag, &int(good.tag));
                let stopped = self.value("not", json!({"value": test}));
                self.set_tag(to, &json!(stopped));
                self.transfer(&from.field(good.field, ""), &to.field("Continue.0", ""));
                let rest = to.field("Break.0", "");
                self.set_tag(&rest, &int(1 - good.tag));
                if let Some(error) = good.error {
                    self.transfer(&from.field(error, ""), &rest.field(error, ""));
                }
                return Ok(true);
            }
            ("FromResidual", "from_residual") => {
                let (Some(good), Some(from)) = (good(own), good(&first.ty)) else {
                    return Ok(false);
                };
                self.set_tag(to, &int(1 - good.tag));
                if let (Some(error), Some(_)) = (good.error, from.error) {
                    let (old, new) = (arguments(&first.ty), arguments(&to.ty));
                    let to = to.field(error, "");
                    if old.last() == new.last() {
                        let from = self.at(first);
                        self.transfer(&from.field(error, ""), &to);
                    } else {
                        self.assume("the conversion of an error for ? does not change the state");
                        self.forget(&to)?;
                    }
                }
                return Ok(true);
            }
            ("Clone", "clone") if plain(own) => {
                let from = self.behind(first)?;
                let value = self.load(&from);
                self.store(to, &value)?;
                return Ok(true);
            }
            ("Clone", _) if ["Arc", "Rc"].contains(&base(own)) => {
                return Err(format!("{own} is cloned"));
            }
            ("PartialEq", "ne") if self.low.source.contents.contains_key(base(own)) => {
                let path = format!("<{own} as PartialEq>::eq");
                let Some(f) = self.low.resolve("fn", &path)? else {
                    return Ok(false);
                };
                let same = self.enter(f, args.to_vec())?;
                let value = self.value("not", json!({"value": same.value}));
                self.store(to, &Operand::new(value, "bool"))?;
                return Ok(true);
            }
            ("PartialEq", "eq" | "ne") if args.len() == 2 => {
                let (a, b) = (self.peel(first)?, self.peel(&args[1])?);
                let Some(same) = self.same(&a, &b)? else {
                    return Ok(false);
                };
                let value = if method == "eq" {
                    same
                } else {
                    json!(self.value("not", json!({"value": same})))
                };
                self.store(to, &Operand::new(value, "bool"))?;
                return Ok(true);
            }
            ("PartialOrd" | "Ord", _) if limits(peeled(&first.ty)).is_some() => {
                return self.order(method, args, to);
            }
            ("Add" | "Sub" | "Mul" | "AddAssign" | "SubAssign" | "MulAssign", _)
                if limits(peeled(own)).is_some() =>
            {
                let assigns = of.ends_with("Assign");
                let name = of.trim_end_matches("Assign").to_lowercase();
                let ty = kind(peeled(own));
                let (a, b) = (self.scalar(first)?, self.scalar(&args[1])?);
                let over = self.math(&format!("{name}-overflows"), ty, &a, &b);
                self.overflow_if(&json!(over));
                let value = Operand::new(self.math(&name, ty, &a, &b), peeled(own));
                let place = if assigns {
                    self.behind(first)?
                } else {
                    to.clone()
                };
                self.store(&place, &value)?;
                return Ok(true);
            }
            ("From" | "Into", _) if limits(&to.ty).is_some() => {
                if let Class::Scalar(_) = class(&first.ty) {
                    let value = json!({"type": kind(&to.ty), "value": first.value});
                    let value = self.value("cast", value);
                    self.store(to, &Operand::new(value, &to.ty))?;
                    return Ok(true);
                }
            }
            ("From" | "Into" | "IntoIterator", _) if first.ty == to.ty => {
                self.store(to, first)?;
                return Ok(true);
            }
            ("TryFrom" | "TryInto", _) => {
                let wanted = arguments(&to.ty).first().copied().unwrap_or("").to_owned();
                if limits(&wanted).is_some() && limits(&first.ty).is_some() {
                    let value = json!({"type": kind(&wanted), "value": first.value});
                    let value = json!(self.value("cast", value));
                    let bad = self.test("ne", &value, &first.value);
                    self.set_tag(to, &json!(bad));
                    self.store(&to.field("Ok.0", &wanted), &Operand::new(value, &wanted))?;
                    return Ok(true);
                }
            }
            ("Iterator", "next") if base(own) == "Range" => {
                let inner = arguments(own).first().copied().unwrap_or("").to_owned();
                if limits(&inner).is_some() {
                    return self.next_in_range(&inner, first, to);
                }
            }
            ("Fn" | "FnMut" | "FnOnce", _) => {
                let tuple = arguments(&format!("<{}>", args[1].ty.trim_matches(['(', ')'])))
                    .into_iter()
                    .map(str::to_owned)
                    .collect::<Vec<_>>();
                let mut all = vec![];
                for (i, ty) in tuple.iter().enumerate() {
                    let field = self.at(&args[1]).field(&i.to_string(), ty);
                    all.push(self.load(&field));
                }
                let value = self.invoke(first, all)?;
                self.store(to, &value)?;
                return Ok(true);
            }
            _ => {}
        }
        Ok(false)
    }

    fn of_type(&mut self, owner: &str, method: &str, args: &[Operand], to: &Access) -> Res<bool> {
        let Some(first) = args.first() else {
            return Ok(false);
        };
        match (owner, method) {
            ("Mutex" | "RwLock" | "Cell" | "RefCell" | "Arc" | "Rc" | "Atomic", "new") => {
                self.keep(first, &to.field("*", &first.ty))?;
                return Ok(true);
            }
            ("Box", "new") => {
                let new = self.value("new", json!({}));
                self.keep(first, &Access::new(&new, "", &first.ty))?;
                self.store(to, &Operand::new(new, &to.ty))?;
                return Ok(true);
            }
            ("Mutex", "lock") | ("RwLock", "read" | "write") => {
                let content =
                    target(&first.ty).map_or("", |t| arguments(t).last().copied().unwrap_or(""));
                if method == "read" && self.low.source.mentions(content, is_open) {
                    return Err(format!("{content} can change behind a read lock"));
                }
                self.op("lock", json!({"of": first.value}));
                let guard = if is_guard(&to.ty) {
                    to.clone()
                } else {
                    self.assume("no thread panicked while it held the lock");
                    self.set_tag(to, &int(0));
                    to.field("Ok.0", "")
                };
                self.put(&guard.field("lock", ""), "ref", &first.value);
                return Ok(true);
            }
            ("Mutex" | "RwLock", "get_mut") => {
                self.assume("no thread panicked while it held the lock");
                self.set_tag(to, &int(0));
                self.put(&to.field("Ok.0", ""), "ref", &first.value);
                return Ok(true);
            }
            ("RefCell" | "Cell" | "Atomic", "get_mut") => {
                self.store(to, &Operand::new(first.value.clone(), &to.ty))?;
                return Ok(true);
            }
            ("RefCell", "borrow" | "borrow_mut") => {
                self.assume("a RefCell is not borrowed twice");
                self.put(&to.field("lock", ""), "ref", &first.value);
                return Ok(true);
            }
            ("Cell", "get") => {
                let from = Access::new(&self.register(&first.value), "", &to.ty);
                let value = self.load(&from);
                self.store(to, &value)?;
                return Ok(true);
            }
            ("Cell", "set") => {
                let place = Access::new(&self.register(&first.value), "", &args[1].ty);
                self.store(&place, &args[1])?;
                return Ok(true);
            }
            ("Cell", "replace") => {
                let place = Access::new(&self.register(&first.value), "", &to.ty);
                let value = self.load(&place);
                self.store(to, &value)?;
                self.store(&place, &args[1])?;
                return Ok(true);
            }
            ("PoisonError", "into_inner") => return Err("a poisoned lock is used".into()),
            ("Atomic", _) => return self.atomic(method, args, to),
            ("mem", "drop") => {
                if class(&first.ty) != Class::Scalar("bool") && class(&first.ty) != Class::Reference
                {
                    let place = self.at(first);
                    self.release(&place)?;
                }
                return Ok(true);
            }
            ("mem", "replace" | "take") | ("Option", "take" | "replace") => {
                let place = self.behind(first)?;
                let result = to.field("*", &place.ty);
                let old = self.load(&place);
                self.store(&result, &old)?;
                match args.get(1) {
                    Some(new) if owner == "Option" => {
                        self.set_tag(&place, &int(1));
                        self.keep(new, &place.field("Some.0", &new.ty))?;
                    }
                    Some(new) => self.store(&place, new)?,
                    None => {
                        self.default(&place)?;
                    }
                }
                return Ok(true);
            }
            ("mem", "swap") => {
                let (a, b) = (self.behind(first)?, self.behind(&args[1])?);
                let new = Access::new(&self.value("new", json!({})), "", &a.ty);
                self.transfer(&a, &new);
                self.transfer(&b, &a);
                self.transfer(&new, &b);
                return Ok(true);
            }
            ("Option" | "Result", _) => return self.option(owner, method, args, to),
            _ => {}
        }
        if limits(owner).is_some() {
            return self.number(owner, method, args, to);
        }
        Ok(false)
    }

    /// A value that is stored at an address, by its address.
    fn at(&mut self, value: &Operand) -> Access {
        Access::new(&self.register(&value.value), "", &value.ty)
    }

    fn register(&mut self, value: &Value) -> String {
        match value.as_str() {
            Some(name) => name.into(),
            None => self.value("let", json!({"value": value})),
        }
    }

    /// Store a value in a place of the same type.
    fn keep(&mut self, value: &Operand, to: &Access) -> Res<()> {
        self.store(&to.field("*", &value.ty), value)
    }

    /// The number behind any number of references.
    fn scalar(&mut self, value: &Operand) -> Res<Value> {
        let place = self.peel(value)?;
        Ok(self.load(&place).value)
    }

    /// The place behind any number of references.
    fn peel(&mut self, value: &Operand) -> Res<Access> {
        if !value.ty.starts_with('&') {
            let new = Access::new(&self.value("new", json!({})), "", &value.ty);
            self.store(&new, value)?;
            return Ok(new);
        }
        let mut place = self.behind(value)?;
        while place.ty.starts_with('&') {
            let next = self.load(&place);
            place = self.behind(&next)?;
        }
        Ok(place)
    }

    /// Compare numbers, and options and results of them.
    fn same(&mut self, a: &Access, b: &Access) -> Res<Option<Value>> {
        if let (Class::Scalar(_), Class::Scalar(_)) = (class(&a.ty), class(&b.ty)) {
            let (a, b) = (self.load(a), self.load(b));
            return Ok(Some(json!(self.test("eq", &a.value, &b.value))));
        }
        if base(&a.ty) == "Ordering" {
            let (a, b) = (self.tag(a), self.tag(b));
            return Ok(Some(json!(self.test("eq", &a, &b))));
        }
        let (Some(good), true) = (good(&a.ty), a.ty == b.ty) else {
            return Ok(None);
        };
        let (x, y) = (self.tag(a), self.tag(b));
        let mut same = json!(self.test("eq", &x, &y));
        let types: Vec<String> = arguments(&a.ty).into_iter().map(str::to_owned).collect();
        let fields = [Some(good.field), good.error];
        for (i, (ty, field)) in types.iter().zip(fields.into_iter().flatten()).enumerate() {
            if ty == "()" {
                continue;
            }
            if !plain(ty) || class(ty) == Class::Reference {
                return Ok(None);
            }
            let tag = if i == 0 { good.tag } else { 1 - good.tag };
            let other = self.test("ne", &x, &int(tag));
            let Some(part) = self.same(&a.field(field, ty), &b.field(field, ty))? else {
                return Ok(None);
            };
            let part = self.test("or", &json!(other), &part);
            same = json!(self.test("and", &same, &json!(part)));
        }
        Ok(Some(same))
    }

    /// Returns true if the default of the type is known.
    fn default(&mut self, to: &Access) -> Res<bool> {
        let value = match class(&to.ty) {
            Class::Scalar("bool") => json!(false),
            Class::Scalar(_) => int(0),
            _ if base(&to.ty) == "Option" => {
                let empty = self.value("new", json!({}));
                self.transfer(&Access::new(&empty, "", ""), to);
                return Ok(true);
            }
            _ => {
                self.forget(to)?;
                return Ok(true);
            }
        };
        self.store(to, &Operand::new(value, &to.ty))?;
        Ok(true)
    }

    fn deref(&mut self, own: &str, of: &Operand, to: &Access) -> Res<bool> {
        let value = match base(own) {
            "Arc" | "Rc" => {
                self.assume(&format!(
                    "two {} fields of the object do not share their content",
                    base(own)
                ));
                of.value.clone()
            }
            "Box" => {
                let inner = self.behind(of)?;
                self.load(&inner).value
            }
            "Ref" | "RefMut" | "RwLockReadGuard" | "RwLockWriteGuard" | "MutexGuard" => {
                let place = Access::new(&self.register(&of.value), "", own);
                self.load(&place.field("lock", "&()")).value
            }
            _ => return Ok(false),
        };
        self.store(to, &Operand::new(value, &to.ty))?;
        Ok(true)
    }

    fn order(&mut self, method: &str, args: &[Operand], to: &Access) -> Res<bool> {
        if args.len() != 2 {
            return Ok(false);
        }
        let (a, b) = (self.scalar(&args[0])?, self.scalar(&args[1])?);
        match method {
            "lt" | "le" | "gt" | "ge" => {
                let value = self.test(method, &a, &b);
                self.store(to, &Operand::new(value, "bool"))?;
            }
            "min" | "max" => {
                let test = self.test(if method == "min" { "le" } else { "ge" }, &a, &b);
                let value = self.select(&json!(test), &a, &b)?;
                self.store(to, &Operand::new(value, &to.ty))?;
            }
            "cmp" => {
                let order = self.test("compare", &a, &b);
                self.set_tag(to, &json!(order));
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn next_in_range(&mut self, ty: &str, range: &Operand, to: &Access) -> Res<bool> {
        let range = self.behind(range)?;
        let (start, end) = (range.field("0", ty), range.field("1", ty));
        let (now, end) = (self.load(&start), self.load(&end));
        let more = self.test("lt", &now.value, &end.value);
        self.set_tag(to, &json!(more));
        self.store(&to.field("Some.0", ty), &now)?;
        let one = int(1);
        let next = self.math("add", kind(ty), &now.value, &one);
        let next = self.select(&json!(more), &json!(next), &now.value)?;
        self.store(&start, &Operand::new(next, ty))?;
        Ok(true)
    }

    fn atomic(&mut self, method: &str, args: &[Operand], to: &Access) -> Res<bool> {
        let cell = self.at(&args[0]);
        let inner = target(&args[0].ty).unwrap_or("");
        let ty = match arguments(inner).first() {
            Some(ty) => (*ty).to_owned(),
            None => return Ok(false),
        };
        if let Class::Scalar(_) = class(&ty) {
        } else {
            return Ok(false);
        }
        let place = Access::new(&cell.of, "", &ty);
        if method == "store" {
            self.store(&place, &args[1])?;
            return Ok(true);
        }
        let old = self.load(&place);
        match method {
            "load" => {}
            "swap" => self.store(&place, &args[1])?,
            "fetch_add" | "fetch_sub" => {
                let new = self.math(&method[6..], kind(&ty), &old.value, &args[1].value);
                self.store(&place, &Operand::new(new, &ty))?;
            }
            "fetch_min" | "fetch_max" => {
                let test = if method == "fetch_min" { "le" } else { "ge" };
                let test = self.test(test, &old.value, &args[1].value);
                let new = self.select(&json!(test), &old.value, &args[1].value)?;
                self.store(&place, &Operand::new(new, &ty))?;
            }
            "fetch_and" | "fetch_or" | "fetch_xor" if ty == "bool" => {
                let name = match method {
                    "fetch_and" => "and",
                    "fetch_or" => "or",
                    _ => "ne",
                };
                let new = self.test(name, &old.value, &args[1].value);
                self.store(&place, &Operand::new(new, &ty))?;
            }
            "compare_exchange" | "compare_exchange_weak" => {
                let test = json!(self.test("eq", &old.value, &args[1].value));
                let mut failed = json!(self.value("not", json!({"value": test})));
                if method.ends_with("weak") {
                    // It may fail for no reason.
                    let any = json!(self.value("either", json!({})));
                    failed = json!(self.test("or", &failed, &any));
                }
                self.set_tag(to, &failed);
                self.store(&to.field("Ok.0", &ty), &old)?;
                self.store(&to.field("Err.0", &ty), &old)?;
                let new = self.select(&failed, &old.value, &args[2].value)?;
                self.store(&place, &Operand::new(new, &ty))?;
                return Ok(true);
            }
            "fetch_update" | "try_update" => {
                let new = self.invoke(&args[3], vec![old.clone()])?;
                let new = self.at(&new);
                let tag = self.tag(&new);
                let some = json!(self.test("eq", &tag, &int(1)));
                let failed = self.value("not", json!({"value": some}));
                self.set_tag(to, &json!(failed));
                self.store(&to.field("Ok.0", &ty), &old)?;
                self.store(&to.field("Err.0", &ty), &old)?;
                let value = self.load(&new.field("Some.0", &ty));
                let value = self.select(&some, &value.value, &old.value)?;
                self.store(&place, &Operand::new(value, &ty))?;
                return Ok(true);
            }
            _ => return Ok(false),
        }
        self.store(to, &old)?;
        Ok(true)
    }

    fn number(&mut self, ty: &str, method: &str, args: &[Operand], to: &Access) -> Res<bool> {
        let Some((low, high)) = limits(ty) else {
            return Ok(false);
        };
        let kind = kind(ty);
        let a = args[0].value.clone();
        if method == "abs" {
            let least = self.test("eq", &a, &int(low));
            self.overflow_if(&json!(least));
            let test = self.test("lt", &a, &int(0));
            let other = self.math("sub", kind, &int(0), &a);
            let value = self.select(&json!(test), &json!(other), &a)?;
            self.store(to, &Operand::new(value, ty))?;
            return Ok(true);
        }
        let Some((how, name)) = method.split_once('_') else {
            return Ok(false);
        };
        let (name, a, b) = match (name, args.get(1)) {
            ("add" | "sub" | "mul", Some(b)) if b.ty == args[0].ty => (name, a, b.value.clone()),
            ("neg", None) => ("sub", int(0), a),
            _ => return Ok(false),
        };
        let value = json!(self.math(name, kind, &a, &b));
        if how == "wrapping" {
            self.store(to, &Operand::new(value, ty))?;
            return Ok(true);
        }
        let over = json!(self.math(&format!("{name}-overflows"), kind, &a, &b));
        match how {
            "checked" => {
                let fits = self.value("not", json!({"value": over}));
                self.set_tag(to, &json!(fits));
                self.store(&to.field("Some.0", ty), &Operand::new(value, ty))?;
            }
            "overflowing" => {
                self.store(&to.field("0", ty), &Operand::new(value, ty))?;
                self.store(&to.field("1", "bool"), &Operand::new(over, "bool"))?;
            }
            "saturating" => {
                let negative = json!(self.test("lt", &b, &int(0)));
                let least = match name {
                    // Subtracting a negative number reaches the largest.
                    "sub" => json!(self.value("not", json!({"value": negative}))),
                    "add" => negative,
                    _ => {
                        let other = self.test("lt", &a, &int(0));
                        json!(self.test("ne", &json!(other), &negative))
                    }
                };
                let limit = self.select(&least, &int(low), &int(high))?;
                let value = self.select(&over, &limit, &value)?;
                self.store(to, &Operand::new(value, ty))?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Methods of `Option` and `Result`.
    fn option(&mut self, owner: &str, method: &str, args: &[Operand], to: &Access) -> Res<bool> {
        let mut own = args[0].clone();
        let borrowed = own.ty.starts_with('&');
        if borrowed {
            let place = self.behind(&own)?;
            own = Operand::new(place.of, &place.ty);
        }
        let Some(good) = good(&own.ty).filter(|_| base(&own.ty) == owner) else {
            return Ok(false);
        };
        let from = self.at(&own);
        let types: Vec<String> = arguments(&own.ty).into_iter().map(str::to_owned).collect();
        let Some(inner) = types.first() else {
            return Ok(false);
        };
        let value = from.field(good.field, inner);
        let error = good
            .error
            .map(|field| from.field(field, types.get(1).map_or("", String::as_str)));
        let tag = self.tag(&from);
        let is_good = json!(self.test("eq", &tag, &int(good.tag)));
        let result = crate::library::good(&to.ty);
        match method {
            "is_some" | "is_ok" => self.store(to, &Operand::new(is_good, "bool"))?,
            "is_none" | "is_err" => {
                let bad = self.value("not", json!({"value": is_good}));
                self.store(to, &Operand::new(bad, "bool"))?;
            }
            "unwrap" | "expect" => {
                let bad = self.value("not", json!({"value": is_good}));
                self.fail_if(
                    &json!(bad),
                    &format!("{method} of a value that is not there"),
                );
                let value = self.load(&value);
                self.store(to, &value)?;
            }
            "unwrap_err" | "expect_err" => {
                self.fail_if(&is_good, &format!("{method} of a value that is not there"));
                let Some(error) = error else {
                    return Ok(false);
                };
                let value = self.load(&error);
                self.store(to, &value)?;
            }
            "unwrap_or" | "unwrap_or_default" | "unwrap_or_else" => self.either(
                &is_good,
                |b| {
                    let value = b.load(&value);
                    b.store(to, &value)
                },
                |b| match (method, &error) {
                    ("unwrap_or", _) => b.store(to, &args[1]),
                    ("unwrap_or_default", _) => b.default(to).map(|_| ()),
                    (_, error) => {
                        let given = error.iter().map(|e| b.load(e)).collect();
                        let value = b.invoke(&args[1], given)?;
                        b.store(to, &value)
                    }
                },
            )?,
            "ok" => {
                let tag = self.value("let", json!({"value": is_good}));
                self.set_tag(to, &json!(tag));
                self.transfer(&value, &to.field("Some.0", inner));
            }
            "err" => {
                self.set_tag(to, &tag);
                if let Some(error) = error {
                    self.transfer(&error, &to.field("Some.0", ""));
                }
            }
            "ok_or" | "ok_or_else" => {
                let bad = self.value("not", json!({"value": is_good}));
                self.set_tag(to, &json!(bad));
                self.transfer(&value, &to.field("Ok.0", inner));
                self.either(
                    &is_good,
                    |_| Ok(()),
                    |b| {
                        let error = match method {
                            "ok_or" => args[1].clone(),
                            _ => b.invoke(&args[1], vec![])?,
                        };
                        b.known(&error)?;
                        b.store(&to.field("Err.0", &error.ty), &error)
                    },
                )?;
            }
            "as_ref" | "as_mut" if borrowed => {
                self.set_tag(to, &tag);
                for place in [Some(value), error].into_iter().flatten() {
                    let field = &place.path;
                    let address = self.address(&place);
                    self.put(&to.field(field, ""), "ref", &address);
                }
            }
            "copied" | "cloned" if plain(peeled(inner)) => {
                self.set_tag(to, &tag);
                self.either(
                    &is_good,
                    |b| {
                        let value = b.load(&value);
                        let place = b.peel(&value)?;
                        let value = b.load(&place);
                        b.store(&to.field(good.field, &place.ty), &value)
                    },
                    |_| Ok(()),
                )?;
            }
            "map" | "and_then" | "is_some_and" | "is_ok_and" | "map_or" => {
                let callee = &args[args.len() - 1];
                if method == "map_or" {
                    self.known(&args[1])?;
                }
                self.either(
                    &is_good,
                    |b| {
                        let value = b.load(&value);
                        let value = b.invoke(callee, vec![value])?;
                        if method == "map" {
                            b.set_tag(to, &int(good.tag));
                            return b.store(&to.field(good.field, &value.ty), &value);
                        }
                        b.store(to, &value)
                    },
                    |b| match (method, &result) {
                        ("map_or", _) => b.store(to, &args[1]),
                        (_, Some(_)) => {
                            b.set_tag(to, &tag);
                            if let Some(error) = &error {
                                b.transfer(error, &to.field("Err.0", ""));
                            }
                            Ok(())
                        }
                        _ => b.store(to, &Operand::new(false, "bool")),
                    },
                )?;
            }
            "map_err" => {
                self.set_tag(to, &tag);
                self.transfer(&value, &to.field("Ok.0", inner));
                self.either(
                    &is_good,
                    |_| Ok(()),
                    |b| {
                        let given = error.iter().map(|e| b.load(e)).collect();
                        let value = b.invoke(&args[1], given)?;
                        b.store(&to.field("Err.0", &value.ty), &value)
                    },
                )?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Refuse the name of a function or of a constant of another crate.
    fn known(&mut self, value: &Operand) -> Res<()> {
        match value.ty.strip_prefix("const ") {
            Some(name) => Err(format!("the value of {name} is not known")),
            None => Ok(()),
        }
    }
}

/// Types whose copy is a copy of the memory.
fn plain(ty: &str) -> bool {
    match class(ty) {
        Class::Scalar(_) => true,
        Class::Reference => ty.starts_with('&') && !is_exclusive(ty),
        Class::Compound => {
            ty == "()" || (good(ty).is_some() && arguments(ty).into_iter().all(plain))
        }
    }
}
