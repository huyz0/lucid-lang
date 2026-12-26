//! A readable, span-free text rendering of a whole [`Model`], one line per
//! declaration or statement, with expressions as S-expressions (see
//! [`sexpr`]). Used for golden tests and for debugging the parser.
//!
//! ```text
//! action Deposit(amount: 1..5) (unfair):
//!   when (< balance 100)
//!   balance += amount
//! ```

use crate::ast::*;

/// Renders `model` as an indented outline.
pub fn outline(model: &Model) -> String {
    let mut out = Outline::default();
    for item in &model.items {
        out.item(item);
    }
    out.text
}

/// Renders a type expression: `map (1..N) to (Phil or none)`.
pub fn type_str(t: &TypeExpr) -> String {
    match &t.kind {
        TypeKind::Named(n) => n.name.clone(),
        TypeKind::Range { lo, hi } => format!("{}..{}", sexpr(lo), sexpr(hi)),
        TypeKind::Tuple(ts) => {
            let parts: Vec<String> = ts.iter().map(type_str).collect();
            format!("({})", parts.join(", "))
        }
        TypeKind::Set(e) => format!("set of ({})", type_str(e)),
        TypeKind::List { elem, max } => format!("list of ({}) max {}", type_str(elem), sexpr(max)),
        TypeKind::Map { key, value } => format!("map ({}) to ({})", type_str(key), type_str(value)),
        TypeKind::Optional(e) => format!("{} or none", type_str(e)),
    }
}

fn names(ns: &[Ident]) -> String {
    ns.iter()
        .map(|n| n.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

fn modifiers(ms: &[Modifier]) -> String {
    if ms.is_empty() {
        return String::new();
    }
    let parts: Vec<String> = ms.iter().map(Modifier::text).collect();
    format!(" ({})", parts.join(", "))
}

fn params(ps: &[Param]) -> String {
    if ps.is_empty() {
        return String::new();
    }
    let parts: Vec<String> = ps
        .iter()
        .map(|p| format!("{}: {}", p.name.name, type_str(&p.ty)))
        .collect();
    format!("({})", parts.join(", "))
}

fn fields(fs: &[Field]) -> String {
    let parts: Vec<String> = fs
        .iter()
        .map(|f| format!("{}: {}", f.name.name, type_str(&f.ty)))
        .collect();
    parts.join(", ")
}

#[derive(Default)]
struct Outline {
    text: String,
    depth: usize,
}

impl Outline {
    fn line(&mut self, s: impl AsRef<str>) {
        for _ in 0..self.depth {
            self.text.push_str("  ");
        }
        self.text.push_str(s.as_ref());
        self.text.push('\n');
    }

    fn nested(&mut self, f: impl FnOnce(&mut Self)) {
        self.depth += 1;
        f(self);
        self.depth -= 1;
    }

    fn item(&mut self, item: &Item) {
        match &item.kind {
            ItemKind::Model(n) => self.line(format!("model {:?}", n.value)),
            ItemKind::Const { name, value } => {
                self.line(format!("const {} = {}", name.name, sexpr(value)))
            }
            ItemKind::Type { name, def } => {
                let rhs = match def {
                    TypeDef::Alias(t) => type_str(t),
                    TypeDef::Record(fs) => format!("{{ {} }}", fields(fs)),
                    TypeDef::Union(vs) => vs
                        .iter()
                        .map(|v| {
                            if v.fields.is_empty() {
                                v.name.name.clone()
                            } else {
                                format!("{}({})", v.name.name, fields(&v.fields))
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(" | "),
                };
                self.line(format!("type {} = {rhs}", name.name));
            }
            ItemKind::Var(v) => self.var(v),
            ItemKind::Def(d) => self.def(d),
            ItemKind::Action(a) => self.action(a),
            ItemKind::Actor(a) => {
                let mult = match &a.multiplicity {
                    Multiplicity::Single => String::new(),
                    Multiplicity::Count(e) => format!(" count {}", sexpr(e)),
                    Multiplicity::In(e) => format!(" in {}", sexpr(e)),
                    Multiplicity::Pool(e) => format!(" pool {}", sexpr(e)),
                };
                let is =
                    a.is.as_ref()
                        .map_or(String::new(), |e| format!(" is {}", sexpr(e)));
                self.line(format!(
                    "actor {}{mult}{is}{}:",
                    a.name.name,
                    modifiers(&a.modifiers)
                ));
                self.nested(|o| {
                    for i in &a.items {
                        o.actor_item(i);
                    }
                });
            }
            ItemKind::Channel(c) => {
                let per = c
                    .per
                    .as_ref()
                    .map_or(String::new(), |p| format!(" per {}", p.name));
                self.line(format!(
                    "channel {}{per}: {} max {}{}",
                    c.name.name,
                    type_str(&c.message),
                    sexpr(&c.capacity),
                    modifiers(&c.modifiers)
                ));
            }
            ItemKind::Monitor(m) => {
                self.line(format!("monitor {:?}:", m.name.value));
                self.nested(|o| {
                    for i in &m.items {
                        match i {
                            MonitorItem::Var(v) => o.var(v),
                            MonitorItem::Handler(h) => o.handler(h),
                            MonitorItem::Pending(e) => o.line(format!("pending when {}", sexpr(e))),
                            MonitorItem::Assert { cond, message, .. } => o.assert(cond, message),
                        }
                    }
                });
            }
            ItemKind::Expect { name, formula } => {
                self.line(format!("expect {:?}: {}", name.value, sexpr(formula)))
            }
            ItemKind::Scenario {
                name,
                modifiers: ms,
                pattern,
            } => self.line(format!(
                "scenario {:?}{}: {}",
                name.value,
                modifiers(ms),
                sexpr(pattern)
            )),
            ItemKind::DoneWhen(e) => self.line(format!("done when {}", sexpr(e))),
            ItemKind::Assume(e) => self.line(format!("assume {}", sexpr(e))),
            ItemKind::Fair { strongly, steps } => {
                let strongly = if *strongly { "strongly " } else { "" };
                self.line(format!("{strongly}fair {}", sexpr(steps)))
            }
            ItemKind::View(items) => {
                self.line("view:");
                self.nested(|o| {
                    for i in items {
                        match i {
                            ViewItem::Group { name, levels, .. } => o.line(format!(
                                "group {} = {}",
                                name.name,
                                levels.iter().map(sexpr).collect::<Vec<_>>().join(", ")
                            )),
                            ViewItem::Show { name, value, .. } => {
                                o.line(format!("show {} = {}", name.name, sexpr(value)))
                            }
                            ViewItem::StateColour {
                                condition, colour, ..
                            } => o.line(format!(
                                "state when {} as colour {:?}",
                                sexpr(condition),
                                colour.value
                            )),
                            ViewItem::Layout {
                                targets,
                                widget,
                                options,
                                ..
                            } => {
                                let t: Vec<String> = targets.iter().map(sexpr).collect();
                                let opts = options
                                    .as_ref()
                                    .map_or(String::new(), |e| format!(" {}", sexpr(e)));
                                let w: Vec<&str> = widget.iter().map(|w| w.name.as_str()).collect();
                                o.line(format!("{} as {}{opts}", t.join(", "), w.join(" ")));
                            }
                        }
                    }
                });
            }
            ItemKind::Check(items) => {
                self.line("check:");
                self.nested(|o| {
                    for i in items {
                        match i {
                            CheckItem::Sweep { name, domain, .. } => {
                                o.line(format!("{} in {}", name.name, sexpr(domain)))
                            }
                            CheckItem::Setting { words, value, .. } => {
                                let w: Vec<&str> = words.iter().map(|w| w.name.as_str()).collect();
                                let v = value
                                    .as_ref()
                                    .map_or(String::new(), |e| format!(" {}", sexpr(e)));
                                o.line(format!("{}{v}", w.join(" ")));
                            }
                        }
                    }
                });
            }
            ItemKind::Use { path, alias, with } => {
                let alias = alias
                    .as_ref()
                    .map_or(String::new(), |a| format!(" as {}", a.name));
                let with = if with.is_empty() {
                    String::new()
                } else {
                    let parts: Vec<String> = with
                        .iter()
                        .map(|(n, e)| format!("{} = {}", n.name, sexpr(e)))
                        .collect();
                    format!(" with {}", parts.join(", "))
                };
                self.line(format!("use {:?}{alias}{with}", path.value));
            }
            ItemKind::Refines {
                path,
                progress,
                means,
                ..
            } => {
                let progress = if *progress { " (progress)" } else { "" };
                self.line(format!("refines {:?}{progress}", path.value));
                self.nested(|o| {
                    for (name, e) in means {
                        o.line(format!("{} means {}", name.name, sexpr(e)));
                    }
                });
            }
        }
    }

    fn var(&mut self, v: &VarDecl) {
        let init = match &v.init {
            None => String::new(),
            Some(Init::Value(e)) => format!(" = {}", sexpr(e)),
            Some(Init::Any(_)) => " = any".into(),
            Some(Init::AnyOf(e)) => format!(" = any of {}", sexpr(e)),
        };
        self.line(format!("var {}: {}{init}", v.name.name, type_str(&v.ty)));
    }

    fn def(&mut self, d: &DefDecl) {
        self.line(format!(
            "def {}{} = {}",
            d.name.name,
            params(&d.params),
            sexpr(&d.body)
        ));
    }

    fn action(&mut self, a: &ActionDecl) {
        self.line(format!(
            "action {}{}{}:",
            a.name.name,
            params(&a.params),
            modifiers(&a.modifiers)
        ));
        self.block(&a.body);
    }

    fn handler(&mut self, h: &Handler) {
        let from = h
            .channel
            .as_ref()
            .map_or(String::new(), |c| format!(" from {}", sexpr(c)));
        self.line(format!("on {}{from}:", sexpr(&h.event)));
        self.block(&h.body);
    }

    fn actor_item(&mut self, i: &ActorItem) {
        match i {
            ActorItem::Var(v) => self.var(v),
            ActorItem::Def(d) => self.def(d),
            ActorItem::Action(a) => self.action(a),
            ActorItem::Process {
                modifiers: ms,
                body,
                ..
            } => {
                self.line(format!("process{}:", modifiers(ms)));
                self.block(body);
            }
            ActorItem::Handler(h) => self.handler(h),
            ActorItem::Timer { name, ty, .. } => {
                self.line(format!("timer {}: {}", name.name, type_str(ty)))
            }
            ActorItem::Ignore { messages, .. } => {
                let m: Vec<String> = messages.iter().map(sexpr).collect();
                self.line(format!("ignore {}", m.join(", ")));
            }
            ActorItem::Defer { messages, .. } => {
                let m: Vec<String> = messages.iter().map(sexpr).collect();
                self.line(format!("defer {}", m.join(", ")));
            }
        }
    }

    fn assert(&mut self, cond: &Expr, message: &Option<StrLit>) {
        let msg = message
            .as_ref()
            .map_or(String::new(), |m| format!(", {:?}", m.value));
        self.line(format!("assert {}{msg}", sexpr(cond)));
    }

    fn block(&mut self, b: &Block) {
        self.nested(|o| {
            for s in b {
                o.stmt(s);
            }
        });
    }

    fn stmt(&mut self, s: &Stmt) {
        match &s.kind {
            StmtKind::Assign { target, op, value } => {
                let op = match op {
                    AssignOp::Set => "=",
                    AssignOp::Add => "+=",
                    AssignOp::Sub => "-=",
                };
                self.line(format!("{} {op} {}", sexpr(target), sexpr(value)));
            }
            StmtKind::Let { names: ns, value } if ns.len() == 1 => {
                self.line(format!("let {} = {}", ns[0].name, sexpr(value)))
            }
            StmtKind::Let { names: ns, value } => {
                self.line(format!("let ({}) = {}", names(ns), sexpr(value)))
            }
            StmtKind::When(e) => self.line(format!("when {}", sexpr(e))),
            StmtKind::Pick {
                name,
                domain,
                weights,
            } => {
                let w = weights
                    .as_ref()
                    .map_or(String::new(), |w| format!(" weighted {}", sexpr(w)));
                self.line(format!("pick {} from {}{w}", name.name, sexpr(domain)));
            }
            StmtKind::If {
                branches,
                otherwise,
            } => {
                for (i, (cond, body)) in branches.iter().enumerate() {
                    let kw = if i == 0 { "if" } else { "elif" };
                    self.line(format!("{kw} {}:", sexpr(cond)));
                    self.block(body);
                }
                if let Some(body) = otherwise {
                    self.line("else:");
                    self.block(body);
                }
            }
            StmtKind::Match { scrutinee, cases } => {
                self.line(format!("match {}:", sexpr(scrutinee)));
                self.nested(|o| {
                    for c in cases {
                        o.line(format!("case {}:", sexpr(&c.pattern)));
                        o.block(&c.body);
                    }
                });
            }
            StmtKind::For {
                names: ns,
                domain,
                body,
            } => {
                self.line(format!("for {} in {}:", names(ns), sexpr(domain)));
                self.block(body);
            }
            StmtKind::Loop(body) => {
                self.line("loop:");
                self.block(body);
            }
            StmtKind::Then {
                label,
                modifiers: ms,
            } => {
                let l = label
                    .as_ref()
                    .map_or(String::new(), |l| format!(" {}", l.name));
                self.line(format!("then{l}{}", modifiers(ms)));
            }
            StmtKind::Stop => self.line("stop"),
            StmtKind::Fail(m) => self.line(format!("fail {:?}", m.value)),
            StmtKind::Assert { cond, message } => self.assert(cond, message),
            StmtKind::Send { message, channel } => {
                self.line(format!("send {} on {}", sexpr(message), sexpr(channel)))
            }
            StmtKind::Broadcast { message, channel } => self.line(format!(
                "broadcast {} on {}",
                sexpr(message),
                sexpr(channel)
            )),
            StmtKind::Receive { pattern, channel } => self.line(format!(
                "receive {} from {}",
                sexpr(pattern),
                sexpr(channel)
            )),
            StmtKind::Spawn(e) => self.line(format!("spawn {}", sexpr(e))),
            StmtKind::StartTimer { timer, duration } => {
                self.line(format!("start {} for {}", sexpr(timer), sexpr(duration)))
            }
        }
    }
}
