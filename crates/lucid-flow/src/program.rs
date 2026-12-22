//! The language-neutral program format, version 1. `design/flow-format.md`
//! describes it for authors of translators.
use serde_json::Value as Json;
use std::collections::BTreeMap;

pub const VERSION: u64 = 1;

/// A whole-number type of the host language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Width {
    pub lo: i128,
    pub hi: i128,
    /// A JavaScript number: whole numbers are exact up to 2^53 - 1 and
    /// arithmetic does not wrap.
    pub float: bool,
}

impl Width {
    pub fn parse(name: &str) -> Option<Self> {
        if name == "num" {
            let hi = (1 << 53) - 1;
            return Some(Self {
                lo: -hi,
                hi,
                float: true,
            });
        }
        let bits: u32 = match name.get(1..)? {
            "8" => 8,
            "16" => 16,
            "32" => 32,
            "64" => 64,
            _ => return None,
        };
        let (lo, hi) = match &name[..1] {
            "i" => (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1),
            "u" => (0, (1i128 << bits) - 1),
            _ => return None,
        };
        Some(Self {
            lo,
            hi,
            float: false,
        })
    }

    pub fn contains(&self, term: &str) -> String {
        format!("(<= {} {term} {})", number(self.lo), number(self.hi))
    }
}

pub fn number(n: i128) -> String {
    if n < 0 {
        format!("(- {})", n.unsigned_abs())
    } else {
        n.to_string()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Int(Width),
    Bool,
    Ref,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Operand {
    Reg(String),
    Int(i128),
    Bool(bool),
    Null,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Math {
    Add,
    Sub,
    Mul,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Test {
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    /// Copy an operand.
    Let(Operand),
    Math(Math, Width, Operand, Operand),
    /// Whether the exact result of the operation leaves the type.
    Overflows(Math, Width, Operand, Operand),
    /// Convert to another whole-number type, keeping the low bits.
    Cast(Width, Operand),
    /// Whether two operands are equal, or the opposite.
    Same(bool, Operand, Operand),
    Test(Test, Operand, Operand),
    /// -1, 0 or 1.
    Compare(Operand, Operand),
    Not(Operand),
    And(Operand, Operand),
    Or(Operand, Operand),
    Get(Operand, String, Type),
    /// The address of a struct stored inside another object.
    At(Operand, String),
    /// A new object with zeroed fields that nothing else refers to.
    New,
    /// Some object that is not null.
    Object,
    /// Any value of the type.
    Unknown(Type),
    /// The same address, or a new object with unknown contents if the address
    /// is unknown.
    Unique(Operand),
    /// The same value after other code got it. What that code can reach of a
    /// new object is unknown from then on.
    Escape(Operand),
    /// True in some builds of the program and false in others.
    Either,
    Call(String, Vec<Operand>),
    /// Copy every field of the struct at one address to another address.
    Copy {
        from: Operand,
        to: Operand,
    },
    Put(Operand, String, Type, Operand),
    Lock(Operand),
    Unlock(Operand),
    /// An assumption the translator made, shown with the result.
    Assume(String),
    Jump(usize),
    Branch(Operand, usize, usize),
    Return(Operand),
    /// Without a reason, the caught failure is raised again.
    Fail(Option<String>),
    Unsupported(String),
    /// The line to report if the function returns next.
    Mark,
    /// The compiler proved that this cannot run.
    Unreachable,
}

#[derive(Clone, Debug)]
pub struct Instr {
    pub to: Option<String>,
    pub op: Op,
    pub line: Option<u32>,
    /// The block that runs if the operation, or a call it makes, fails.
    pub catch: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct Function {
    pub name: String,
    pub file: String,
    pub line: u32,
    /// The first parameter of the entry method is the receiver.
    pub params: Vec<(String, Type)>,
    pub result: String,
    /// Why calls of this method cannot interleave with other code.
    pub atomic: Option<String>,
    pub blocks: Vec<Vec<Instr>>,
}

#[derive(Clone, Debug)]
pub struct Program {
    pub entry: String,
    /// The fields of the receiver, if the translator lists them.
    pub fields: Option<Vec<String>>,
    pub functions: BTreeMap<String, Function>,
}

fn text<'a>(v: &'a Json, key: &str) -> Result<&'a str, String> {
    v[key]
        .as_str()
        .ok_or_else(|| format!("expected a string in {key:?}"))
}

fn list<'a>(v: &'a Json, key: &str) -> Result<&'a [Json], String> {
    v[key]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| format!("expected a list in {key:?}"))
}

fn line(v: &Json) -> Result<Option<u32>, String> {
    match &v["line"] {
        Json::Null => Ok(None),
        n => n
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .map(Some)
            .ok_or_else(|| "invalid line".into()),
    }
}

fn ty(name: &str) -> Result<Type, String> {
    match name {
        "bool" => Ok(Type::Bool),
        "ref" => Ok(Type::Ref),
        _ => width(name).map(Type::Int),
    }
}

fn width(name: &str) -> Result<Width, String> {
    Width::parse(name).ok_or_else(|| format!("unknown type {name:?}"))
}

fn operand(v: &Json) -> Result<Operand, String> {
    let int = |s: &Json| match s {
        Json::String(s) => s.parse().ok(),
        n => n.as_i64().map(i128::from),
    };
    match v {
        Json::String(s) => Ok(Operand::Reg(s.clone())),
        Json::Bool(b) => Ok(Operand::Bool(*b)),
        Json::Object(o) if o.len() == 1 && o.contains_key("null") => Ok(Operand::Null),
        Json::Object(o) if o.len() == 1 => o
            .get("int")
            .and_then(int)
            .map(Operand::Int)
            .ok_or_else(|| format!("invalid operand {v}")),
        _ => Err(format!("invalid operand {v}")),
    }
}

impl Instr {
    fn parse(v: &Json, blocks: usize) -> Result<Self, String> {
        let get = |key: &str| operand(&v[key]);
        let own = |key: &str| text(v, key).map(str::to_owned);
        let block = |key: &str| match v[key].as_u64().and_then(|n| usize::try_from(n).ok()) {
            Some(n) if n < blocks => Ok(n),
            _ => Err(format!("invalid block in {key:?}")),
        };
        let two = || match list(v, "args")? {
            [a, b] => Ok((operand(a)?, operand(b)?)),
            _ => Err("expected two arguments".to_owned()),
        };
        let name = text(v, "op")?;
        let math = |name: &str| match name {
            "add" => Some(Math::Add),
            "sub" => Some(Math::Sub),
            "mul" => Some(Math::Mul),
            _ => None,
        };
        let test = match name {
            "lt" => Some(Test::Lt),
            "le" => Some(Test::Le),
            "gt" => Some(Test::Gt),
            "ge" => Some(Test::Ge),
            _ => None,
        };
        let mut result = true;
        let op = if let Some(math) = math(name) {
            let (a, b) = two()?;
            Op::Math(math, width(text(v, "type")?)?, a, b)
        } else if let Some(math) = name.strip_suffix("-overflows").and_then(math) {
            let (a, b) = two()?;
            Op::Overflows(math, width(text(v, "type")?)?, a, b)
        } else if let Some(test) = test {
            let (a, b) = two()?;
            Op::Test(test, a, b)
        } else {
            match name {
                "let" => Op::Let(get("value")?),
                "cast" => Op::Cast(width(text(v, "type")?)?, get("value")?),
                "eq" => two().map(|(a, b)| Op::Same(true, a, b))?,
                "ne" => two().map(|(a, b)| Op::Same(false, a, b))?,
                "compare" => two().map(|(a, b)| Op::Compare(a, b))?,
                "not" => Op::Not(get("value")?),
                "and" => two().map(|(a, b)| Op::And(a, b))?,
                "or" => two().map(|(a, b)| Op::Or(a, b))?,
                "get" => Op::Get(get("of")?, own("field")?, ty(text(v, "type")?)?),
                "at" => Op::At(get("of")?, own("field")?),
                "new" => Op::New,
                "object" => Op::Object,
                "unknown" => Op::Unknown(ty(text(v, "type")?)?),
                "either" => Op::Either,
                "unique" => Op::Unique(get("value")?),
                "escape" => Op::Escape(get("value")?),
                _ => {
                    result = false;
                    match name {
                        "call" => Op::Call(
                            own("function")?,
                            list(v, "args")?
                                .iter()
                                .map(operand)
                                .collect::<Result<_, _>>()?,
                        ),
                        "put" => Op::Put(
                            get("of")?,
                            own("field")?,
                            ty(text(v, "type")?)?,
                            get("value")?,
                        ),
                        "copy" => Op::Copy {
                            from: get("from")?,
                            to: get("of")?,
                        },
                        "unreachable" => Op::Unreachable,
                        "mark" => Op::Mark,
                        "lock" => Op::Lock(get("of")?),
                        "unlock" => Op::Unlock(get("of")?),
                        "assume" => Op::Assume(own("why")?),
                        "jump" => Op::Jump(block("to-block")?),
                        "branch" => Op::Branch(get("if")?, block("then")?, block("else")?),
                        "return" if v["value"].is_null() => Op::Return(Operand::Null),
                        "return" => Op::Return(get("value")?),
                        "fail" if v["why"].is_null() => Op::Fail(None),
                        "fail" => Op::Fail(Some(own("why")?)),
                        "unsupported" => Op::Unsupported(own("why")?),
                        _ => return Err(format!("unknown operation {name:?}")),
                    }
                }
            }
        };
        let to = match &v["to"] {
            Json::Null => None,
            Json::String(s) => Some(s.clone()),
            _ => return Err("invalid register in \"to\"".into()),
        };
        if to.is_none() && result {
            return Err(format!("{name:?} needs a register in \"to\""));
        }
        let catch = match &v["catch"] {
            Json::Null => None,
            _ => Some(block("catch")?),
        };
        Ok(Self {
            to,
            op,
            line: line(v)?,
            catch,
        })
    }

    pub fn ends_block(&self) -> bool {
        matches!(
            self.op,
            Op::Jump(_)
                | Op::Branch(..)
                | Op::Return(_)
                | Op::Fail(_)
                | Op::Unsupported(_)
                | Op::Unreachable
        )
    }
}

impl Function {
    fn parse(v: &Json) -> Result<Self, String> {
        let blocks = list(v, "blocks")?;
        if blocks.is_empty() {
            return Err("a function needs a block".into());
        }
        let count = blocks.len();
        let blocks = blocks
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let b = b.as_array().ok_or("expected a list of operations")?;
                let b = b
                    .iter()
                    .map(|x| Instr::parse(x, count))
                    .collect::<Result<Vec<_>, _>>()?;
                let ends = b.iter().filter(|x| x.ends_block()).count();
                if ends != 1 || !b.last().is_some_and(Instr::ends_block) {
                    return Err(format!("block {i} must have one end"));
                }
                Ok(b)
            })
            .collect::<Result<_, String>>()?;
        let params = list(v, "params")?
            .iter()
            .map(|p| Ok((text(p, "name")?.to_owned(), ty(text(p, "type")?)?)))
            .collect::<Result<_, String>>()?;
        Ok(Self {
            name: text(v, "name")?.into(),
            file: text(v, "file")?.into(),
            line: line(v)?.ok_or("a function needs a line")?,
            result: text(v, "result")?.into(),
            atomic: v["atomic"].as_str().map(str::to_owned),
            params,
            blocks,
        })
    }
}

impl Program {
    pub fn parse(json: &str) -> Result<Self, String> {
        let v: Json = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if v["lucid_flow"].as_u64() != Some(VERSION) {
            return Err(format!("expected \"lucid_flow\": {VERSION}"));
        }
        let mut functions = BTreeMap::new();
        for (id, f) in v["functions"].as_object().ok_or("missing functions")? {
            let f = Function::parse(f).map_err(|e| format!("{id}: {e}"))?;
            functions.insert(id.clone(), f);
        }
        let entry = text(&v, "entry")?.to_owned();
        match functions.get(&entry).map(|f| f.params.first()) {
            Some(Some((_, Type::Ref))) => {}
            Some(_) => return Err("the entry method needs a receiver".into()),
            None => return Err(format!("missing entry function {entry:?}")),
        }
        let fields = match &v["fields"] {
            Json::Null => None,
            _ => Some(
                list(&v, "fields")?
                    .iter()
                    .map(|f| f.as_str().map(str::to_owned))
                    .collect::<Option<_>>()
                    .ok_or("expected names in \"fields\"")?,
            ),
        };
        Ok(Self {
            entry,
            fields,
            functions,
        })
    }
}
