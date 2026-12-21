//! A finite heap for straight-line posting methods. Each allocation has a
//! stable slot. Passing a reference copies the slot, never its balance.
use super::super::Site;
use super::{accounts_map, compact, Body, Statement};
use crate::conform::{
    bind::ident,
    project::{parse, Project},
    symbols::Target,
};
use std::collections::BTreeMap;

pub(super) fn signature(lang: &str) -> &'static str {
    match lang {
        "rs" => "post(&self,source:&crate::accounts::Account,destination:&crate::accounts::Account,a:i64,b:i64)",
        "go" => "post(source,destination*Account,a,b int)",
        "kt" => "post(source:Account,destination:Account,a:Int,b:Int)",
        "ts" => "post(source:Account,destination:Account,a:number,b:number):void",
        _ => "post(JavaBook.Account source,JavaBook.Account destination,int a,int b)",
    }
}

// Only admit plain fields with fresh roots. A getter, constructor with side
// effects or shared initializer needs a different allocation summary.
fn layout(p: &Project, mapped: bool) -> Result<Site, String> {
    let lang = p.language();
    let (decl, prefix, suffix) = match lang {
        "rs" => (
            concat!("pub(super)struct Account{pub(super)balance:Cell<i64>,}",
                    "pub(super)struct Book{pub(super)alice:Box<Account>,pub(super)bob:Box<Account>,}"),
            "impl Book{pub(super)fn new()->Self{Self{", "}}}",
        ),
        "go" => ("type Account struct{balance int}type Book struct{alice,bob*Account}",
                 "func newBook()Book{return Book{", "}}"),
        "kt" => ("internal class Account(@Volatile var balance:Int)", "internal class Book{", "}"),
        "ts" => ("export class Account{constructor(public balance:number){}}", "export class Book{", "}"),
        _ => ("final class JavaBook{static final class Account{int balance;Account(int value){balance=value;}}", "", "}"),
    };
    let mut found = None;
    for file in 0..p.files.len() {
        let src = p.text(file);
        if !src.contains("Account") {
            continue;
        }
        let tree = parse(lang, src)?;
        let root = tree.root_node();
        let mut cursor = root.walk();
        let items: Vec<_> = root
            .named_children(&mut cursor)
            .filter(|n| {
                !matches!(
                    n.kind(),
                    "line_comment"
                        | "comment"
                        | "package_clause"
                        | "package_header"
                        | "package_declaration"
                        | "import_statement"
                        | "import_declaration"
                        | "use_declaration"
                )
            })
            .collect();
        let Some(first) = items.first() else { continue };
        let range = first.start_byte()..items.last().unwrap().end_byte();
        let code = compact(&src[range.clone()]);
        if mapped {
            if ![
                "pub(super)struct Account{",
                "type Account struct{",
                "internal class Account(",
                "export class Account{",
                "final class JavaBook{",
            ]
            .iter()
            .any(|start| code.starts_with(start))
            {
                continue;
            }
            let constructor = super::lifecycle::constructor(lang, src, root, range.clone())?;
            if !accounts_map::layout(lang, &constructor)? {
                continue;
            }
            if root.has_error() || found.is_some() {
                return Err("ambiguous account map".into());
            }
            let mut site = Site::new("allocation", range);
            site.file = file;
            found = Some(site);
            continue;
        }
        if !code.starts_with(decl) {
            continue;
        }
        let fields = code[decl.len()..]
            .strip_prefix(prefix)
            .and_then(|s| s.strip_suffix(suffix))
            .ok_or("unsupported account constructor")?;
        // Consume each initializer independently. The proof starts at any
        // invariant state, so literal/constant initial balances are immaterial.
        let mut rest = fields;
        for name in ["alice", "bob"] {
            let (start, end) = match lang {
                "rs" => (
                    format!("{name}:Box::new(Account{{balance:Cell::new("),
                    "),}),",
                ),
                "go" => (format!("{name}:&Account{{balance:"), "}"),
                "kt" => (format!("val {name}=Account("), ")"),
                "ts" => (format!("readonly {name}=new Account("), ");"),
                _ => (format!("final Account {name}=new Account("), ");"),
            };
            let (value, tail) = rest
                .strip_prefix(&start)
                .and_then(|s| s.split_once(end))
                .ok_or_else(|| format!("expected fresh allocation for {name}"))?;
            let sep = if lang == "rs" { "::" } else { "." };
            if value.parse::<i32>().is_err() && !value.split(sep).all(ident) {
                return Err("unsupported balance initializer".into());
            }
            rest = if lang == "go" && name == "alice" {
                tail.strip_prefix(',').ok_or("missing second account")?
            } else {
                tail
            };
        }
        if root.has_error() || found.is_some() || !rest.is_empty() {
            return Err("ambiguous or unsupported account allocations".into());
        }
        let mut site = Site::new("allocation", range);
        site.file = file;
        found = Some(site);
    }
    found.ok_or_else(|| "expected two fresh account allocations".into())
}

#[derive(Clone, Default)]
pub(super) struct Refs {
    map: Option<(&'static str, usize)>,
    mutable: std::collections::BTreeSet<String>,
    slots: BTreeMap<String, usize>,
    bindings: BTreeMap<String, usize>,
}
impl Refs {
    fn slot(&self, name: &str) -> Result<usize, String> {
        self.slots
            .get(name)
            .copied()
            .ok_or_else(|| format!("unresolved account reference {name}"))
    }
    pub(super) fn bind(
        &mut self,
        lang: &str,
        t: &Target,
        line: &Statement,
        sites: &mut Vec<Site>,
    ) -> Result<(), String> {
        let (lhs, from) = line
            .text
            .split_once('=')
            .ok_or("expected account binding")?;
        let decl = match lang {
            "rs" => lhs
                .strip_prefix("let mut ")
                .map(|n| (n, true))
                .or_else(|| lhs.strip_prefix("let ").map(|n| (n, false))),
            "go" => lhs.strip_suffix(':').map(|n| (n, true)),
            "kt" => lhs
                .strip_prefix("val ")
                .map(|n| (n, false))
                .or_else(|| lhs.strip_prefix("var ").map(|n| (n, true))),
            "ts" => lhs
                .strip_prefix("const ")
                .map(|n| (n, false))
                .or_else(|| lhs.strip_prefix("let ").map(|n| (n, true))),
            _ => lhs.strip_prefix("var ").map(|n| (n, true)),
        };
        let (name, mutable) = decl.unwrap_or((lhs, true));
        let (slot, lookup) = if let Some(&slot) = self.slots.get(from) {
            (slot, false)
        } else if let Some((map, id)) = self.map {
            (accounts_map::lookup(lang, map, from, id)?, true)
        } else {
            return Err(format!("unknown account reference {from}"));
        };
        if !ident(name)
            || matches!(
                name,
                "a" | "b" | "c" | "book" | "writer" | "before" | "alice" | "bob" | "teller"
            )
            || (decl.is_some() && self.slots.contains_key(name))
            || (decl.is_none() && !self.mutable.contains(name))
        {
            return Err(format!("invalid or rebound account reference {name}"));
        }
        if mutable {
            self.mutable.insert(name.into());
        }
        self.slots.insert(name.into(), slot);
        let role = if decl.is_none() {
            "reassign"
        } else if lookup {
            "lookup"
        } else {
            "alias"
        };
        let mut site = Site::new(role, line.range.clone());
        site.field = Some(slot);
        site.file = t.file;
        let at = if self.map.is_some() && role == "alias" {
            self.origin(from).unwrap_or(sites.len())
        } else {
            sites.len()
        };
        self.bindings.insert(name.into(), at);
        sites.push(site);
        Ok(())
    }
    pub(super) fn origin(&self, name: &str) -> Option<usize> {
        self.bindings.get(name).copied()
    }
    pub(super) fn store<'a>(
        &self,
        lang: &str,
        s: &'a str,
    ) -> Result<(&'a str, usize, &'a str), String> {
        let (name, value) = if lang == "rs" {
            s.strip_suffix(')')
                .and_then(|s| s.split_once(".balance.set("))
        } else {
            s.split_once(".balance=")
        }
        .ok_or("expected account balance write")?;
        Ok((name, self.slot(name)?, value))
    }
}

pub(super) fn invoke(
    p: &Project,
    t: &Target,
    b: &mut Body,
    fields: (&str, &str),
    inputs: (&str, &str),
    sites: &mut Vec<Site>,
) -> Result<[Refs; 2], String> {
    let lang = p.language();
    let mapped = fields.0.contains(".accounts");
    sites.push(layout(p, mapped)?);
    let root = match lang {
        "rs" => "b",
        "go" => "b.book",
        "ts" if fields.0.starts_with("this.racyBook.") => "this.racyBook",
        "ts" => "this.book",
        _ => "book",
    };
    let mut caller = Refs::default();
    if !mapped {
        for (slot, (name, path)) in [("alice", fields.0), ("bob", fields.1)]
            .into_iter()
            .enumerate()
        {
            let base = format!("{root}.{name}");
            let (read, reference) = if lang == "rs" {
                (".balance.get()", ".as_ref()")
            } else {
                (".balance", "")
            };
            if path != format!("{base}{read}") {
                return Err("invalid account balance projection".into());
            }
            caller.slots.insert(format!("{base}{reference}"), slot);
        }
    }
    let mut callers = [caller.clone(), caller];
    if mapped {
        let snapshot = fields.0.starts_with("this.racyBook.");
        let expected = accounts_map::balances(lang, snapshot);
        if fields != (expected.0.as_str(), expected.1.as_str()) {
            return Err("wrong account projections".into());
        }
        for (i, env) in callers.iter_mut().enumerate() {
            env.map = Some((accounts_map::root(lang, snapshot), i + 1));
        }
    }
    while let Some(line) = b.0.first() {
        if line.text.starts_with("writer.post(") {
            break;
        }
        if line.text.starts_with("if ") || line.text.starts_with("if(") {
            let (id, lines) = accounts_map::conditional(lang, p.text(t.file), line)?;
            for assignment in lines {
                let lhs = assignment
                    .text
                    .split_once('=')
                    .ok_or("expected reference assignment")?
                    .0;
                if !ident(lhs) {
                    return Err("expected local reassignment".into());
                }
                callers[id - 1].bind(lang, t, &assignment, sites)?;
                sites.last_mut().unwrap().branch = Some(id);
            }
        } else {
            for (i, env) in callers.iter_mut().enumerate() {
                env.bind(lang, t, line, sites)?;
                sites.last_mut().unwrap().branch = Some(i + 1);
            }
        }
        b.pop()?;
    }
    let mut site = Site::new(
        "dispatch",
        b.0.first().ok_or("missing dispatch")?.range.clone(),
    );
    site.file = t.file;
    sites.push(site);
    let call = b.pop()?;
    let args = call
        .strip_prefix("writer.post(")
        .and_then(|s| s.strip_suffix(')'))
        .ok_or("expected posting call")?;
    let args = if lang == "rs" {
        args.strip_suffix(',').unwrap_or(args)
    } else {
        args
    };
    let mut parts = args.splitn(3, ',');
    let mut callee = [Refs::default(), Refs::default()];
    for (field, name) in ["source", "destination"].into_iter().enumerate() {
        let arg = parts.next().ok_or("missing account argument")?;
        for (i, caller) in callers.iter().enumerate() {
            let slot = caller.slot(arg)?;
            if slot != field {
                if let Some(at) = caller.origin(arg) {
                    sites[at].role = "route";
                }
            }
            callee[i].slots.insert(name.into(), slot);
        }
    }
    if parts.next() != Some(&format!("{},{}", inputs.0, inputs.1)) {
        return Err("wrong posting balance arguments".into());
    }
    Ok(callee)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aliases_keep_the_lookup_origin_until_reassigned() {
        let target = Target {
            file: 0,
            line: 1,
            range: 0..0,
            graph: None,
        };
        let mut sites = vec![];
        let mut refs = Refs {
            map: Some(("m", 1)),
            ..Default::default()
        };
        let mut bind = |line: &str| {
            refs.bind(
                "ts",
                &target,
                &Statement {
                    text: line.into(),
                    range: 0..line.len(),
                },
                &mut sites,
            )
        };
        bind("let first=m.get(1)!").unwrap();
        bind("const copy=first").unwrap();
        for bad in [
            "const first=copy",
            "copy=first",
            "unknown=copy",
            "let book=copy",
            "let a.b=copy",
        ] {
            assert!(bind(bad).is_err(), "{bad}");
        }
        bind("first=m.get(2)!").unwrap();
        assert_eq!(refs.origin("copy"), Some(0));
        assert_eq!(refs.origin("first"), Some(2));
        assert_eq!(refs.slot("copy").unwrap(), 0);
        assert_eq!(refs.slot("first").unwrap(), 1);
        let mut plain = Refs::default();
        plain.slots.insert("source".into(), 0);
        let mut sites = vec![];
        for line in ["let payer=source", "let alias=payer"] {
            plain
                .bind(
                    "ts",
                    &target,
                    &Statement {
                        text: line.into(),
                        range: 0..line.len(),
                    },
                    &mut sites,
                )
                .unwrap();
        }
        assert_eq!(plain.origin("alias"), Some(1));
    }

    #[test]
    fn plain_accounts_must_have_distinct_fresh_allocations() {
        let dir = std::env::temp_dir().join(format!("lucid-plain-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let contract="// @lucid.model A\n// @lucid.var n: 0..1 = 0\n// @lucid.action tick\n// @lucid.enabled true\n// @lucid.ensures n == 1\n";
        for (lang,src) in [
            ("go","package bank\ntype Account struct{balance int}\ntype Book struct{alice,bob *Account}\nfunc newBook() Book{return Book{alice:&Account{balance:30},bob:&Account{balance:0}}}"),
            ("kt","internal class Account(@Volatile var balance:Int)\ninternal class Book {\nval alice=Account(30)\nval bob=Account(0)\n}"),
            ("ts","export class Account{constructor(public balance:number){}}\nexport class Book{readonly alice=new Account(30);readonly bob=new Account(0);}"),
            ("rs","pub(super) struct Account{pub(super) balance:Cell<i64>,}\npub(super) struct Book{pub(super) alice:Box<Account>,pub(super) bob:Box<Account>,}\nimpl Book{pub(super) fn new()->Self{Self{alice:Box::new(Account{balance:Cell::new(30),}),bob:Box::new(Account{balance:Cell::new(0),}),}}}"),
            ("java","final class JavaBook{static final class Account{int balance;Account(int value){balance=value;}}final Account alice=new Account(30);final Account bob=new Account(0);}")
        ]{
            let path=dir.join(format!("book.{lang}"));
            let check=|code:&str|{
                std::fs::write(&path,format!("{contract}{code}\n")).unwrap();
                let project=crate::conform::project::load(&path,None).unwrap();
                layout(&project,false)
            };
            assert!(check(src).is_ok(),"{lang}: {:?}",check(src));
            let project=crate::conform::project::load(&path,None).unwrap();
            let target=Target{file:0,line:1,range:0..src.len(),graph:None};
            let root=match lang {"rs"=>"b","go"=>"b.book","ts"=>"this.book",_=>"book"};
            let (access,read)=if lang=="rs"{(".as_ref()",".balance.get()")}else{("",".balance")};
            let left=format!("{root}.alice{read}");
            let right=format!("{root}.bob{read}");
            let args=format!("writer.post({root}.alice{access},{root}.bob{access},a,b)");
            let dispatch=|first:&str,second:&str,args:&str|{
                let lines=[Statement{text:args.to_owned(),range:0..args.len()}];
                invoke(&project,&target,&mut Body(&lines),(first,second),("a","b"),&mut vec![])
            };
            for refs in dispatch(&left,&right,&args).unwrap(){
                assert_eq!(refs.slot("source").unwrap(),0);
                assert_eq!(refs.slot("destination").unwrap(),1);
            }
            assert!(dispatch(&right,&left,&args).is_err());
            if lang=="ts"{
                let racy=|s:&str|s.replace("this.book","this.racyBook");
                assert!(dispatch(&racy(&left),&racy(&right),&racy(&args)).is_ok());
            }
            let constant=if lang=="rs"{"initial::ALICE"}else{"initial.ALICE"};
            assert!(check(&src.replace("30",constant)).is_ok(),"{lang}");
            assert!(check(&src.replace("30","load()")).is_err());
            assert!(check(&src.replace("bob","alice")).is_err());
            if lang == "ts" {
                let extra = src.replace("Account(0);", "Account(0);readonly spare=new Account(10);");
                assert!(check(&extra).unwrap_err().contains("ambiguous or unsupported"));
                std::fs::write(dir.join("duplicate.ts"),format!("// @lucid.part A\n{src}\n")).unwrap();
                let duplicate=format!("// @lucid.include duplicate.ts\n{src}");
                assert!(check(&duplicate).unwrap_err().contains("ambiguous or unsupported"));
            }
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
