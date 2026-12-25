use super::{PResult, Parser};
use crate::{ast::Annotation, lexer::TokenKind as T};

impl Parser<'_> {
    pub(super) fn annotations(&mut self) -> PResult<()> {
        let mut group = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        while self.at(T::AtSign) {
            let start = self.start();
            self.bump();
            let name = self.name_like("an annotation name")?;
            let mut args = Vec::new();
            let mut keys = Vec::new();
            if self.eat(T::LParen) {
                if !self.at(T::RParen) {
                    loop {
                        let key = if self.at_name_like() {
                            let k = self.name_like("an argument name")?;
                            self.expect(T::Assign, "after annotation argument name")?;
                            Some(k)
                        } else {
                            None
                        };
                        let value = self.string("in annotation")?;
                        if value.value.trim().is_empty() {
                            self.error(value.span, "empty annotation argument");
                        }
                        keys.push(key.as_ref().map(|k| k.name.clone()).unwrap_or_default());
                        args.push((key, value));
                        if !self.eat(T::Comma) {
                            break;
                        }
                    }
                }
                self.expect(T::RParen, "after annotation arguments")?;
            }
            let span = self.since(start);
            self.end_line()?;
            let tag = name.name.as_str();
            if !matches!(tag, "location" | "action") && !seen.insert(name.name.clone()) {
                self.error(span, format!("duplicate @{tag}"));
            }
            let keys = keys.iter().map(String::as_str).collect::<Vec<_>>();
            let valid = match tag {
                "location" => matches!(
                    keys.as_slice(),
                    [""] | ["package"] | ["", "package"] | ["url"]
                ),
                "bind" => matches!(keys.as_slice(), [""] | ["", ""]),
                "action" => keys == ["", ""],
                "ignore" => args.is_empty(),
                _ => keys == [""],
            };
            if !valid {
                self.error(span, format!("invalid arguments for @{tag}"));
            }
            group.push(Annotation { name, args, span });
        }
        if group.is_empty() {
            return Ok(());
        }
        for a in &group {
            let tag = a.name.name.as_str();
            let allowed = match tag {
                "location" | "bind" => matches!(self.kind(), T::Model | T::Actor | T::Action),
                "reset" | "observe" => matches!(self.kind(), T::Model | T::Actor),
                "action" => matches!(self.kind(), T::Use | T::Actor),
                "field" => self.at(T::Var),
                "commit" => self.at(T::Action),
                "ignore" => matches!(self.kind(), T::Var | T::Action | T::Actor | T::Use),
                _ => {
                    self.error(a.name.span, format!("unknown annotation @{tag}"));
                    continue;
                }
            };
            if !allowed {
                self.error(a.span, format!("@{tag} cannot annotate {}", self.found()));
            }
            if tag == "ignore" && group.len() > 1 {
                self.error(a.span, "@ignore must stand alone");
            }
        }
        self.annotations.insert(self.span().start, group);
        Ok(())
    }
}
