//! Transfers over runtime keys. Capture identity before suspension, then
//! resolve both keys under the commit lock. No money is read before the cut.
use super::super::{differs, Context, Obligations, Site, State};
use super::{compact, owner, statements, Body};
use crate::conform::project::{parse, Project};

struct Transfer {
    checks: [bool; 2],
    guard: Vec<&'static str>,
    debit: char,
    credit: char,
}

fn lower(lang: &str, b: &mut Body, file: usize, sites: &mut Vec<Site>) -> Result<Transfer, String> {
    let mut mark = |role, b: &Body| -> Result<(), String> {
        let mut site = Site::new(
            role,
            b.0.first()
                .ok_or("missing dynamic transfer statement")?
                .range
                .clone(),
        );
        site.file = file;
        sites.push(site);
        Ok(())
    };
    let (capture, checkpoint, commit): (&[&str], &str, &[&str]) = match lang {
        "rs" => (
            &[
                "let b=self.b.lock().unwrap()",
                "let old_source=b.accounts.get(&from).map(|a|a.token.clone())",
                "let old_target=b.accounts.get(&to).map(|a|a.token.clone())",
                "drop(b)",
            ],
            "self.tracer.checkpoint(teller)",
            &["let b=self.b.lock().unwrap()"],
        ),
        "go" => (
            &[
                "b.mu.Lock()",
                "oldSource:=b.book.accounts[from]",
                "oldTarget:=b.book.accounts[to]",
                "b.mu.Unlock()",
            ],
            "b.Tracer.Checkpoint(teller)",
            &["b.mu.Lock()", "defer b.mu.Unlock()"],
        ),
        "kt" => (
            &[
                "val oldSource:Account?",
                "val oldTarget:Account?",
                "lock",
                "oldSource=book.accounts[from]",
                "oldTarget=book.accounts[to]",
                "unlock",
            ],
            "tracer.checkpoint(teller)",
            &["lock"],
        ),
        "ts" => (
            &[
                "const oldSource=this.book.accounts.get(from)",
                "const oldTarget=this.book.accounts.get(to)",
            ],
            "await this.tracer.checkpoint(teller)",
            &[],
        ),
        _ => (
            &[
                "JavaBook.Account oldSource",
                "JavaBook.Account oldTarget",
                "lock",
                "oldSource=book.accounts.get(from)",
                "oldTarget=book.accounts.get(to)",
                "unlock",
            ],
            "tracer.checkpoint(teller)",
            &["lock"],
        ),
    };
    for s in capture {
        if s.contains("old") && s.contains('=') {
            mark("capture", b)?
        }
        b.expect(s)?;
    }
    mark("suspend", b)?;
    b.expect(checkpoint)?;
    for s in commit {
        b.expect(s)?
    }
    for (name, key) in [("source", "from"), ("target", "to")] {
        mark(
            if name == "source" {
                "source-lookup"
            } else {
                "target-lookup"
            },
            b,
        )?;
        let read = match lang {
            "rs" => format!("let Some({name})=b.accounts.get(&{key})else{{return false;}}"),
            "go" => format!("{name}:=b.book.accounts[{key}]"),
            "kt" => format!("val {name}=book.accounts[{key}]?:return false"),
            "ts" => format!("const {name}=this.book.accounts.get({key})"),
            _ => format!("var {name}=book.accounts.get({key})"),
        };
        b.expect(&read)?;
    }
    match lang {
        "go" => b.expect("if source==nil||target==nil{return false}")?,
        "ts" => b.expect("if(!source||!target)return false")?,
        "java" => b.expect("if(source==null||target==null)return false")?,
        _ => {}
    }
    let (prefix, end) = match lang {
        "rs" => ("if ", "{return false;}"),
        "go" => ("if ", "{return false}"),
        _ => ("if(", ")return false"),
    };
    let mut checks = [false; 2];
    let mut guard = vec![];
    for (i, (old, name)) in [("oldSource", "source"), ("oldTarget", "target")]
        .into_iter()
        .enumerate()
    {
        let test = match lang {
            "rs" => format!("!old_{name}.is_some_and(|old|Arc::ptr_eq(&old,&{name}.token))"),
            "kt" | "ts" => format!("{old}!=={name}"),
            _ => format!("{old}!={name}"),
        };
        let start = if lang == "rs" { "if" } else { prefix };
        let absent = match lang {
            "rs" => format!("old_{name}.is_none()"),
            "go" => format!("{old}==nil"),
            "ts" => format!("{old}===undefined"),
            _ => format!("{old}==null"),
        };
        if b.0
            .first()
            .is_some_and(|s| s.text == format!("{prefix}{absent}{end}"))
        {
            mark("presence-only", b)?;
            guard.push(if i == 0 {
                "(> pre_sourceGen 0)"
            } else {
                "(> pre_targetGen 0)"
            });
            b.pop()?;
        } else if b
            .0
            .first()
            .is_some_and(|s| s.text == format!("{start}{test}{end}"))
        {
            mark("identity", b)?;
            checks[i] = true;
            b.pop()?;
        }
    }
    mark("transfer-guard", b)?;
    let predicates = b
        .pop()?
        .strip_prefix(prefix)
        .and_then(|s| s.strip_suffix(end))
        .ok_or("missing transfer guard")?;
    let mut integer = lang != "ts";
    let mut positive = false;
    for test in predicates.split("||") {
        let term = match test {
            "!Number.isSafeInteger(amount)" if lang == "ts" => {
                integer = true;
                "true"
            }
            "from==to" | "from===to" => "(distinct pre_from pre_to)",
            "amount<=0" => {
                positive = true;
                "(> pre_amount 0)"
            }
            "amount<0" => {
                positive = true;
                "(>= pre_amount 0)"
            }
            "source.balance<amount" | "source.balance.get()<amount" => {
                "(>= peer_source pre_amount)"
            }
            "source.balance<=amount" | "source.balance.get()<=amount" => {
                "(> peer_source pre_amount)"
            }
            "target.balance>2147483647-amount" | "target.balance.get()>2147483647-amount"
                if positive =>
            {
                "(<= (+ peer_target pre_amount) 2147483647)"
            }
            _ => return Err(format!("unsupported transfer guard {test}")),
        };
        guard.push(term);
    }
    if !integer {
        return Err("missing safe amount check".into());
    }
    let mut write = |name: &str, role| -> Result<char, String> {
        mark(role, b)?;
        let line = b.pop()?;
        for sign in ['+', '-'] {
            let expected = if lang == "rs" {
                format!("{name}.balance.set({name}.balance.get(){sign}amount)")
            } else {
                format!("{name}.balance{sign}=amount")
            };
            if line == expected {
                return Ok(sign);
            }
        }
        Err(format!("unsupported transfer write {line}"))
    };
    let debit = write("source", "dynamic-debit")?;
    let credit = write("target", "dynamic-credit")?;
    b.expect(if lang == "rs" { "true" } else { "return true" })?;
    if matches!(lang, "kt" | "java") {
        b.expect("unlock")?
    }
    if !b.0.is_empty() {
        return Err("unexpected transfer effects".into());
    }
    Ok(Transfer {
        checks,
        guard,
        debit,
        credit,
    })
}

// Project the heap onto two arbitrary keys. Generation zero means absent.
// Positive generation numbers are never reused. An arbitrary sequence of
// intervening atomic operations can change either balance, retire an object,
// or install a newer one. Other keys frame out of the transfer.
fn queries(t: Transfer) -> Vec<super::super::Query> {
    let symbols = [
        "pre_from",
        "pre_to",
        "pre_amount",
        "pre_source",
        "pre_target",
        "pre_sourceGen",
        "pre_targetGen",
        "peer_source",
        "peer_target",
        "peer_sourceGen",
        "peer_targetGen",
    ]
    .map(String::from)
    .to_vec();
    let mut declarations = String::from("(set-logic QF_LIA)\n(set-option :produce-models true)\n");
    for s in &symbols {
        declarations.push_str(&format!("(declare-const {s} Int)\n"))
    }
    declarations.push_str(
        "(declare-const epoch Int)
(assert (and (>= epoch 2) (<= (- 2147483648) pre_amount) (<= pre_amount 2147483647)))\n",
    );
    for (name, k) in [("source", "pre_from"), ("target", "pre_to")] {
        declarations.push_str(&format!("(assert (and
            (<= pre_{name}Gen epoch)
            (or (= peer_{name}Gen 0) (= peer_{name}Gen pre_{name}Gen) (> peer_{name}Gen epoch))))\n"));
        for time in ["pre", "peer"] {
            let v = format!("{time}_{name}");
            declarations.push_str(&format!(
                "(assert (and
                (<= 0 {v}) (<= {v} 2147483647) (>= {v}Gen 0)
                (=> (= {v}Gen 0) (= {v} 0))
                (=> (<= {k} 0) (= {v}Gen 0))
                (=> (or (= {k} 1) (= {k} 2)) (= {v}Gen {k}))
                (=> (and (> {k} 2) (> {v}Gen 0)) (> {v}Gen 2))))\n"
            ));
        }
    }
    for time in ["pre", "peer"] {
        declarations.push_str(&format!("(assert (and
            (=> (= pre_from pre_to) (and (= {time}_sourceGen {time}_targetGen) (= {time}_source {time}_target)))
            (=> (and (distinct pre_from pre_to) (> {time}_sourceGen 0)) (distinct {time}_sourceGen {time}_targetGen))))\n"));
    }
    let mut ctx = Context {
        symbols,
        declarations,
        queries: vec![],
    };
    let live = "(and (> peer_sourceGen 0) (> peer_targetGen 0))";
    let same = [
        "(= pre_sourceGen peer_sourceGen)",
        "(= pre_targetGen peer_targetGen)",
    ];
    let expected=format!("(and {live} {} {} (distinct pre_from pre_to) (> pre_amount 0) (>= peer_source pre_amount) (<= (+ peer_target pre_amount) 2147483647))",same[0],same[1]);
    let mut tests = t.guard;
    tests.push(live);
    for (check, expr) in t.checks.into_iter().zip(same) {
        if check {
            tests.push(expr)
        }
    }
    let actual = format!("(and {})", tests.join(" "));
    let post = |ok: &str, debit: char, credit: char| -> State {
        let src = format!("({debit} peer_source pre_amount)");
        let dst = format!("({credit} (ite (= pre_from pre_to) {src} peer_target) pre_amount)");
        State::from([
            ("accepted".into(), format!("(ite {ok} 1 0)")),
            (
                "source".into(),
                format!("(ite {ok} (ite (= pre_from pre_to) {dst} {src}) peer_source)"),
            ),
            ("target".into(), format!("(ite {ok} {dst} peer_target)")),
        ])
    };
    let wanted = post(&expected, '-', '+');
    let got = post(&actual, t.debit, t.credit);
    ctx.expose("expected", &wanted);
    ctx.expose("actual", &got);
    let bad = differs(&wanted, &got);
    let stable="(and (= pre_source peer_source) (= pre_target peer_target) (= pre_sourceGen peer_sourceGen) (= pre_targetGen peer_targetGen))";
    ctx.check("dynamic-transfer", format!("(and {stable} {bad})"));
    // Prefer a minimal close/reopen witness to an arbitrary interference.
    ctx.check("dynamic-reopen",format!("(and (= pre_sourceGen peer_sourceGen) (= pre_source peer_source) (> pre_targetGen 0) (> peer_targetGen epoch) (= pre_target 0) (= peer_target 0) {bad})"));
    ctx.check("dynamic-interference", bad);
    ctx.queries
}

pub(crate) fn verify(
    p: &Project,
    ty: &str,
    file: usize,
    plan: &mut Obligations,
) -> Result<(), String> {
    let lang = p.language();
    let src = p.text(file);
    let tree = parse(lang, src)?;
    let mut stack = vec![tree.root_node()];
    let mut found = false;
    while let Some(n) = stack.pop() {
        stack.extend(n.named_children(&mut n.walk()));
        if !matches!(
            n.kind(),
            "method_declaration" | "method_definition" | "function_declaration" | "function_item"
        ) || !owner(n, src, lang, ty)
        {
            continue;
        }
        let Some(id) = n.child_by_field_name("name") else {
            continue;
        };
        let name = &src[id.byte_range()];
        if !matches!(
            name,
            "transfer_between" | "TransferBetween" | "transferBetween"
        ) {
            continue;
        }
        if found {
            return Err("ambiguous runtime transfer".into());
        }
        found = true;
        let body = n
            .child_by_field_name("body")
            .or_else(|| {
                n.named_children(&mut n.walk())
                    .find(|c| c.kind() == "function_body")
            })
            .ok_or("missing transfer body")?;
        let header = compact(&src[n.start_byte()..body.start_byte()]);
        let expected =
            match lang {
                "rs" => "fn transfer_between(&self,teller:u32,from:u32,to:u32,amount:i64)->bool"
                    .to_string(),
                "go" => format!("func(b*{ty})TransferBetween(teller,from,to,amount int)bool"),
                "kt" => "fun transferBetween(teller:Int,from:Int,to:Int,amount:Int):Boolean".into(),
                "ts" => "async transferBetween(teller:number,from:number,to:number,amount:number)"
                    .into(),
                _ => "public boolean transferBetween(int teller,int from,int to,int amount)".into(),
            };
        if header != expected {
            return Err(format!("unsupported transfer signature {header}"));
        }
        let mut lines = vec![];
        statements(body, src, &mut lines)?;
        let transfer = lower(lang, &mut Body(&lines), file, &mut plan.sites)?;
        plan.queries.extend(queries(transfer));
        plan.scope="Fixed transfer and atomic account lifecycle, plus runtime transfers across one checkpoint with concurrent map and balance changes.";
    }
    Ok(())
}
