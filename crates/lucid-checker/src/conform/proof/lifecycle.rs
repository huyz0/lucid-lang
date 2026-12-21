//! Verify map operations as induction steps over an arbitrary account ID.
//! The two transfer roots are permanent. A fresh allocation gets an identity
//! newer than every live or retired object, even when its key is reused.
use super::super::{Context, Obligations, Site, State};
use super::{compact, statements, Statement};
use crate::conform::project::{parse, Project};
use tree_sitter::Node;

struct Operation {
    open: bool,
    lines: Vec<Statement>,
}

fn methods(
    lang: &str,
    src: &str,
    root: Node,
) -> Result<Vec<(std::ops::Range<usize>, Operation)>, String> {
    let mut result = vec![];
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        stack.extend(n.named_children(&mut n.walk()));
        if !matches!(
            n.kind(),
            "function_item" | "method_declaration" | "function_declaration" | "method_definition"
        ) {
            continue;
        }
        let Some(id) = n.child_by_field_name("name") else {
            continue;
        };
        let name = &src[id.byte_range()];
        let open = match name {
            "openAccount" | "open_account" => true,
            "closeAccount" | "close_account" => false,
            _ => continue,
        };
        let body = n
            .child_by_field_name("body")
            .or_else(|| {
                n.named_children(&mut n.walk())
                    .find(|x| x.kind() == "function_body")
            })
            .ok_or("missing account method body")?;
        let expected = match lang {
            "rs" => format!("pub(super)fn {name}(&mut self,id:u32)->bool"),
            "go" => format!("func(b*Book){name}(id int)bool"),
            "kt" => format!("fun {name}(id:Int):Boolean"),
            "ts" => format!("{name}(id:number):boolean"),
            _ => format!("boolean {name}(int id)"),
        };
        if compact(&src[n.start_byte()..body.start_byte()]) != expected
            || body.end_byte() != n.end_byte()
        {
            return Err(format!("unsupported account method {name}"));
        }
        let mut lines = vec![];
        statements(body, src, &mut lines)?;
        result.push((n.byte_range(), Operation { open, lines }));
    }
    result.sort_by_key(|(range, _)| range.start);
    Ok(result)
}

// Remove only syntax-checked methods. The remaining declarations must still
// match the complete constructor and plain-field layout.
pub(super) fn constructor(
    lang: &str,
    src: &str,
    root: Node,
    range: std::ops::Range<usize>,
) -> Result<String, String> {
    let ops = methods(lang, src, root)?;
    let mut code = src[range.clone()].to_string();
    if !ops.is_empty() {
        if ops.len() != 2 || ops[0].1.open == ops[1].1.open {
            return Err("expected one open and one close method".into());
        }
        let mutable = match lang {
            "java" => "accounts=new HashMap<>(",
            "kt" => "accounts=mutableMapOf(",
            "ts" => "accounts:Map<number,Account>",
            _ => "",
        };
        if !compact(&code).contains(mutable) {
            return Err("account operations require a mutable map".into());
        }
        for (span, _) in ops.into_iter().rev() {
            if span.start < range.start || span.end > range.end {
                return Err("unbound account operation".into());
            }
            code.replace_range(span.start - range.start..span.end - range.start, "");
        }
    }
    Ok(compact(&code))
}

fn rejected<'a>(lang: &str, line: &'a str) -> Option<&'a str> {
    let (prefix, end) = match lang {
        "rs" => ("if ", "{return false;}"),
        "go" => ("if ", "{return false}"),
        _ => ("if(", ")return false"),
    };
    line.strip_prefix(prefix)?.strip_suffix(end)
}

fn accept(lang: &str, op: &Operation, guards: &[Statement]) -> Result<String, String> {
    let (has, missing, funded) = match lang {
        "rs" => (
            "self.accounts.contains_key(&id)",
            "!self.accounts.contains_key(&id)",
            "self.accounts[&id].balance.get()!=0",
        ),
        "go" => (
            "b.accounts[id]!=nil",
            "b.accounts[id]==nil",
            "b.accounts[id].balance!=0",
        ),
        "kt" => (
            "accounts.containsKey(id)",
            "!accounts.containsKey(id)",
            "accounts.getValue(id).balance!=0",
        ),
        "ts" => (
            "this.accounts.has(id)",
            "!this.accounts.has(id)",
            "this.accounts.get(id)!.balance!==0",
        ),
        _ => (
            "accounts.containsKey(id)",
            "!accounts.containsKey(id)",
            "accounts.get(id).balance!=0",
        ),
    };
    let mut terms = vec!["true"];
    let mut present = false;
    let mut integer = lang != "ts";
    for g in guards {
        let expr = rejected(lang, &g.text).ok_or("unsupported lifecycle guard")?;
        for test in expr.split("||") {
            terms.push(match test {
                "id<=2" => "(> pre_id 2)",
                "id<2" => "(>= pre_id 2)",
                "!Number.isSafeInteger(id)" if lang == "ts" => {
                    integer = true;
                    "true"
                }
                s if s == has => "(= pre_present 0)",
                s if s == missing => {
                    present = true;
                    "(= pre_present 1)"
                }
                s if s == funded && present && !op.open => "(= pre_balance 0)",
                _ => return Err(format!("unsupported or unsafe lifecycle guard {test}")),
            })
        }
    }
    if !integer {
        return Err("expected safe integer check".into());
    }
    Ok(format!("(and {})", terms.join(" ")))
}

// Decode the key and value from the actual map update, independently of
// the guard and postcondition. None means that no mutation was performed.
struct Effect<'a> {
    key: &'a str,
    balance: &'a str,
    identity: &'static str,
}
fn effect<'a>(lang: &str, open: bool, line: &'a str) -> Result<Effect<'a>, String> {
    // Reference-valued maps can accidentally insert an existing account.
    // Its balance can be zero, so comparing balances alone is insufficient.
    if open {
        for identity in ["1", "2"] {
            let alias = match lang {
                "go" => format!("b.accounts[id]=b.accounts[{identity}]"),
                "java" => format!("accounts.put(id,accounts.get({identity}))"),
                "kt" => format!("accounts[id]=accounts.getValue({identity})"),
                "ts" => format!("this.accounts.set(id,this.accounts.get({identity})!)"),
                _ => break,
            };
            if line == alias {
                return Ok(Effect {
                    key: "pre_id",
                    balance: "root_balance",
                    identity,
                });
            }
        }
    }
    let (prefix, sep, end) = match (lang, open) {
        ("rs", true) if line.contains("token:") => (
            "self.accounts.insert(",
            ",Account{token:Arc::new(()),balance:Cell::new(",
            "),},)",
        ),
        ("rs", true) => (
            "self.accounts.insert(",
            ",Account{balance:Cell::new(",
            "),},)",
        ),
        ("go", true) => ("b.accounts[", "]=&Account{balance:", "}"),
        ("kt", true) => ("accounts[", "]=Account(", ")"),
        ("ts", true) => ("this.accounts.set(", ",new Account(", "))"),
        (_, true) => ("accounts.put(", ",new Account(", "))"),
        ("rs", false) => ("self.accounts.remove(&", "", ")"),
        ("go", false) => ("delete(b.accounts,", "", ")"),
        ("ts", false) => ("this.accounts.delete(", "", ")"),
        (_, false) => ("accounts.remove(", "", ")"),
    };
    let inner = line
        .strip_prefix(prefix)
        .and_then(|s| s.strip_suffix(end))
        .ok_or_else(|| format!("unsupported map mutation {line}"))?;
    let (key, value) = if open {
        inner
            .split_once(sep)
            .ok_or("expected fresh account allocation")?
    } else {
        (inner, "0")
    };
    let literal = |s: &str| s.parse::<i32>().is_ok_and(|n| n >= 0 && n.to_string() == s);
    let key = if key == "id" {
        "pre_id"
    } else if literal(key) {
        key
    } else {
        return Err("unsupported map key".into());
    };
    if !literal(value) {
        return Err("unsupported opening balance".into());
    }
    Ok(Effect {
        key,
        balance: value,
        identity: if open { "(+ pre_epoch 1)" } else { "0" },
    })
}

impl Operation {
    fn check(
        &self,
        lang: &str,
        file: usize,
        ctx: &mut Context,
        sites: &mut Vec<Site>,
    ) -> Result<(), String> {
        let (ret, lines) = self.lines.split_last().ok_or("empty account operation")?;
        let returned = if lang == "rs" {
            ret.text.as_str()
        } else {
            ret.text
                .strip_prefix("return ")
                .ok_or("missing account result")?
        };
        if !matches!(returned, "true" | "false") {
            return Err("unsupported account result".into());
        }
        let count = lines
            .iter()
            .take_while(|l| rejected(lang, &l.text).is_some())
            .count();
        let (guards, writes) = lines.split_at(count);
        let allow = accept(lang, self, guards)?;
        let expected = if self.open {
            "(and (> pre_id 2) (= pre_present 0))"
        } else {
            "(and (> pre_id 2) (= pre_present 1) (= pre_balance 0))"
        };
        let mut mark = |role, line: &Statement| {
            let mut site = Site::new(role, line.range.clone());
            site.file = file;
            sites.push(site);
        };
        for guard in guards {
            mark(
                if self.open {
                    "open-guard"
                } else {
                    "close-guard"
                },
                guard,
            )
        }
        let write = match writes {
            [] => None,
            [line] => {
                mark(if self.open { "insert" } else { "delete" }, line);
                Some(effect(lang, self.open, &line.text)?)
            }
            _ => return Err("expected one account mutation".into()),
        };
        mark(
            if self.open {
                "open-return"
            } else {
                "close-return"
            },
            ret,
        );
        let actual = write
            .as_ref()
            .map(|e| format!("(and {allow} (= {} pre_id))", e.key))
            .unwrap_or("false".into());
        let other = write
            .as_ref()
            .map(|e| format!("(and {allow} (distinct {} pre_id))", e.key))
            .unwrap_or("false".into());
        let state = |changed: &str, success: &str, balance: &str, identity: &str| -> State {
            let live = usize::from(identity != "0");
            State::from([
                ("id".into(), "pre_id".into()),
                (
                    "present".into(),
                    format!("(ite {changed} {live} pre_present)"),
                ),
                (
                    "balance".into(),
                    format!("(ite {changed} {balance} pre_balance)"),
                ),
                (
                    "identity".into(),
                    format!("(ite {changed} {identity} pre_identity)"),
                ),
                ("accepted".into(), format!("(ite {success} 1 0)")),
            ])
        };
        let wanted = state(
            expected,
            expected,
            "0",
            if self.open { "(+ pre_epoch 1)" } else { "0" },
        );
        let got = state(
            &actual,
            &format!("(and {allow} {returned})"),
            write.as_ref().map_or("0", |e| e.balance),
            write.as_ref().map_or("0", |e| e.identity),
        );
        ctx.expose("expected", &wanted);
        ctx.expose("actual", &got);
        ctx.check(
            if self.open {
                "account-open-guard"
            } else {
                "account-close-guard"
            },
            format!("(distinct {allow} {expected})"),
        );
        ctx.check(
            if self.open {
                "account-open"
            } else {
                "account-close"
            },
            format!("(or {other} {})", super::super::differs(&wanted, &got)),
        );
        Ok(())
    }
}

pub(crate) fn verify(p: &Project, plan: &mut Obligations) -> Result<(), String> {
    let Some(file) = plan
        .sites
        .iter()
        .find(|s| s.role == "allocation")
        .map(|s| s.file)
    else {
        return Ok(());
    };
    let src = p.text(file);
    let tree = parse(p.language(), src)?;
    let ops = methods(p.language(), src, tree.root_node())?;
    if ops.is_empty() {
        return Ok(());
    }
    plan.scope = concat!(
        "One transfer with at most one successful peer at the checkpoint. ",
        "Separate atomic book operations on arbitrary account IDs, with keys 1 and 2 reserved."
    );
    let mut queries = vec![];
    for (_, op) in ops {
        let symbols = [
            "pre_id",
            "pre_present",
            "pre_balance",
            "pre_identity",
            "pre_epoch",
        ]
        .map(String::from)
        .to_vec();
        let mut declarations =
            String::from("(set-logic QF_LIA)\n(set-option :produce-models true)\n");
        for name in &symbols {
            declarations.push_str(&format!("(declare-const {name} Int)\n"))
        }
        declarations.push_str(
            "(assert (and (>= pre_epoch 2) (>= pre_balance 0)
            (=> (<= pre_id 0) (= pre_present 0))
            (=> (or (= pre_id 1) (= pre_id 2))
                (and (= pre_present 1) (= pre_identity pre_id)))
            (=> (and (> pre_id 2) (= pre_present 1)) (> pre_identity 2))
            (or (and (= pre_present 0) (= pre_balance 0) (= pre_identity 0))
                (and (= pre_present 1) (> pre_identity 0) (<= pre_identity pre_epoch)))))\n",
        );
        if p.language() == "rs" {
            declarations.push_str("(assert (>= pre_id 0))\n");
        }
        declarations.push_str("(declare-const root_balance Int)\n(assert (and (>= root_balance 0) (<= root_balance 30)))\n");
        let mut ctx = Context {
            declarations,
            symbols,
            queries: vec![],
        };
        op.check(p.language(), file, &mut ctx, &mut plan.sites)?;
        queries.extend(ctx.queries);
    }
    queries.append(&mut plan.queries);
    plan.queries = queries;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::{accept, effect, Operation, Statement};

    #[test]
    fn guards_require_presence_before_dereference() {
        let check = |lang, open, expr: &str| {
            let op = Operation {
                open,
                lines: vec![],
            };
            accept(
                lang,
                &op,
                &[Statement {
                    text: format!("if({expr})return false"),
                    range: 0..0,
                }],
            )
        };
        let close = "!accounts.containsKey(id)||accounts.get(id).balance!=0";
        assert_eq!(
            check("java", false, &format!("id<2||{close}")).unwrap(),
            "(and true (>= pre_id 2) (= pre_present 1) (= pre_balance 0))"
        );
        assert_eq!(
            check("java", true, "id<=2||accounts.containsKey(id)").unwrap(),
            "(and true (> pre_id 2) (= pre_present 0))"
        );
        assert!(check("java", true, close).is_err());
        assert!(check("java", false, "accounts.get(id).balance!=0").is_err());
        assert!(check("java", true, "!Number.isSafeInteger(id)").is_err());
        assert!(check("ts", true, "id<=2").is_err());
    }

    #[test]
    fn insertion_tracks_identity_separately_from_balance() {
        for (lang, alias) in [
            ("java", "accounts.put(id,accounts.get(2))"),
            ("kt", "accounts[id]=accounts.getValue(2)"),
            ("go", "b.accounts[id]=b.accounts[2]"),
            ("ts", "this.accounts.set(id,this.accounts.get(2)!)"),
        ] {
            let e = effect(lang, true, alias).unwrap();
            assert_eq!(
                (e.key, e.balance, e.identity),
                ("pre_id", "root_balance", "2")
            );
            assert!(effect(lang, true, &alias.replace('2', "3")).is_err());
        }
        let fresh = effect(
            "rs",
            true,
            "self.accounts.insert(id,Account{balance:Cell::new(0),},)",
        )
        .unwrap();
        assert_eq!(fresh.balance, "0");
        for id in ["-1", "00", "x"] {
            assert!(effect("go", false, &format!("delete(b.accounts,{id})")).is_err());
        }
        assert_eq!(
            effect("go", false, "delete(b.accounts,0)").unwrap().key,
            "0"
        );
    }
}
#[cfg(test)]
mod constructor_tests {
    use super::*;
    #[test]
    fn methods_belong_to_the_mutable_book() {
        for (lang,src) in [
            ("java","class Book { boolean openAccount(int id){return true;} boolean closeAccount(int id){return true;} }"),
            ("kt","class Book {\n fun openAccount(id:Int):Boolean { return true }\n fun closeAccount(id:Int):Boolean { return true }\n}"),
            ("ts","class Book { openAccount(id:number):boolean{return true;} closeAccount(id:number):boolean{return true;} }")
        ] {
            let tree=parse(lang,src).unwrap();
            let err=constructor(lang,src,tree.root_node(),0..src.len()).unwrap_err();
            assert!(err.contains("mutable map"),"{lang}: {err}");
        }
        let src="package bank\nfunc(b *Book) openAccount(id int)bool{return true}\nfunc(b *Book) closeAccount(id int)bool{return true}\n";
        let tree = parse("go", src).unwrap();
        let root = tree.root_node();
        let ops = methods("go", src, root).unwrap();
        let start = ops[0].0.start;
        let end = ops[1].0.end;
        assert_eq!(constructor("go", src, root, start..end).unwrap(), "");
        assert!(constructor("go", src, root, start + 1..end).is_err());
        assert!(constructor("go", src, root, start..end - 1).is_err());
    }
}
