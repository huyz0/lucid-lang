//! Turns source text into tokens, including the `Newline`, `Indent` and `Dedent`
//! tokens that carry Lucid's Python-style block structure.
//!
//! Rules:
//! - `#` starts a comment that runs to the end of the line.
//! - Blank and comment-only lines do not affect indentation.
//! - Inside `()`, `[]` and `{}` line breaks and indentation are ignored, so long
//!   expressions can be wrapped in brackets.
//! - Tabs in indentation are rejected (spec §3.1).

use crate::diagnostic::Diagnostic;
use crate::span::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TokenKind {
    // Layout
    Newline,
    Indent,
    Dedent,
    Eof,

    // Literals and names
    Ident,
    Int,
    Str,

    // Punctuation
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Comma,
    Colon,
    Dot,
    DotDot,
    Assign,
    PlusAssign,
    MinusAssign,
    EqEq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    Plus,
    Minus,
    Star,
    Slash,
    Pipe,
    Amp,

    // Keywords. Keep `Model` first and `Until` last: `is_keyword` relies on it.
    Model,
    Const,
    Type,
    Var,
    Def,
    Action,
    Actor,
    Channel,
    Monitor,
    Expect,
    Scenario,
    View,
    Check,
    Use,
    Assume,
    Process,
    Then,
    When,
    Let,
    Pick,
    From,
    If,
    Elif,
    Else,
    Match,
    Case,
    For,
    In,
    Loop,
    Stop,
    Fail,
    Assert,
    Send,
    Broadcast,
    On,
    Receive,
    Spawn,
    And,
    Or,
    Not,
    Implies,
    Mod,
    True,
    False,
    KwNone,
    Any,
    Of,
    Set,
    List,
    Map,
    Is,
    As,
    Was,
    Where,
    All,
    KwSome,
    Enabled,
    Conserved,
    Always,
    Eventually,
    Never,
    Possible,
    Until,

    /// A character or sequence the lexer could not understand (already reported).
    Error,
}

impl TokenKind {
    pub fn is_keyword(self) -> bool {
        (self as u16) >= (TokenKind::Model as u16) && (self as u16) <= (TokenKind::Until as u16)
    }

    /// How the token is described in error messages.
    pub fn describe(self) -> &'static str {
        use TokenKind::*;
        match self {
            Newline => "end of line",
            Indent => "indented block",
            Dedent => "end of indented block",
            Eof => "end of file",
            Ident => "name",
            Int => "number",
            Str => "text in quotes",
            LParen => "'('",
            RParen => "')'",
            LBracket => "'['",
            RBracket => "']'",
            LBrace => "'{'",
            RBrace => "'}'",
            Comma => "','",
            Colon => "':'",
            Dot => "'.'",
            DotDot => "'..'",
            Assign => "'='",
            PlusAssign => "'+='",
            MinusAssign => "'-='",
            EqEq => "'=='",
            NotEq => "'!='",
            Lt => "'<'",
            Le => "'<='",
            Gt => "'>'",
            Ge => "'>='",
            Plus => "'+'",
            Minus => "'-'",
            Star => "'*'",
            Slash => "'/'",
            Pipe => "'|'",
            Amp => "'&'",
            Error => "invalid text",
            kw => keyword_text(kw).unwrap_or("keyword"),
        }
    }
}

const KEYWORDS: &[(&str, TokenKind)] = &[
    ("model", TokenKind::Model),
    ("const", TokenKind::Const),
    ("type", TokenKind::Type),
    ("var", TokenKind::Var),
    ("def", TokenKind::Def),
    ("action", TokenKind::Action),
    ("actor", TokenKind::Actor),
    ("channel", TokenKind::Channel),
    ("monitor", TokenKind::Monitor),
    ("expect", TokenKind::Expect),
    ("scenario", TokenKind::Scenario),
    ("view", TokenKind::View),
    ("check", TokenKind::Check),
    ("use", TokenKind::Use),
    ("assume", TokenKind::Assume),
    ("process", TokenKind::Process),
    ("then", TokenKind::Then),
    ("when", TokenKind::When),
    ("let", TokenKind::Let),
    ("pick", TokenKind::Pick),
    ("from", TokenKind::From),
    ("if", TokenKind::If),
    ("elif", TokenKind::Elif),
    ("else", TokenKind::Else),
    ("match", TokenKind::Match),
    ("case", TokenKind::Case),
    ("for", TokenKind::For),
    ("in", TokenKind::In),
    ("loop", TokenKind::Loop),
    ("stop", TokenKind::Stop),
    ("fail", TokenKind::Fail),
    ("assert", TokenKind::Assert),
    ("send", TokenKind::Send),
    ("broadcast", TokenKind::Broadcast),
    ("on", TokenKind::On),
    ("receive", TokenKind::Receive),
    ("spawn", TokenKind::Spawn),
    ("and", TokenKind::And),
    ("or", TokenKind::Or),
    ("not", TokenKind::Not),
    ("implies", TokenKind::Implies),
    ("mod", TokenKind::Mod),
    ("true", TokenKind::True),
    ("false", TokenKind::False),
    ("none", TokenKind::KwNone),
    ("any", TokenKind::Any),
    ("of", TokenKind::Of),
    ("set", TokenKind::Set),
    ("list", TokenKind::List),
    ("map", TokenKind::Map),
    ("is", TokenKind::Is),
    ("as", TokenKind::As),
    ("was", TokenKind::Was),
    ("where", TokenKind::Where),
    ("all", TokenKind::All),
    ("some", TokenKind::KwSome),
    ("enabled", TokenKind::Enabled),
    ("conserved", TokenKind::Conserved),
    ("always", TokenKind::Always),
    ("eventually", TokenKind::Eventually),
    ("never", TokenKind::Never),
    ("possible", TokenKind::Possible),
    ("until", TokenKind::Until),
];

fn keyword(text: &str) -> Option<TokenKind> {
    KEYWORDS.iter().find(|(k, _)| *k == text).map(|&(_, t)| t)
}

pub fn keyword_text(kind: TokenKind) -> Option<&'static str> {
    KEYWORDS.iter().find(|(_, t)| *t == kind).map(|&(k, _)| k)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

/// Splits `src` into tokens. Always ends with `Eof`; problems are reported in the
/// returned diagnostics and lexing continues.
pub fn lex(src: &str) -> (Vec<Token>, Vec<Diagnostic>) {
    Lexer {
        src,
        bytes: src.as_bytes(),
        pos: 0,
        tokens: Vec::new(),
        diags: Vec::new(),
        indents: vec![0],
        depth: 0,
        line_has_tokens: false,
    }
    .run()
}

struct Lexer<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    tokens: Vec<Token>,
    diags: Vec<Diagnostic>,
    /// Stack of indentation widths of the open blocks.
    indents: Vec<usize>,
    /// Bracket nesting depth; line breaks inside brackets are ignored.
    depth: u32,
    /// Whether the current logical line has produced a token yet.
    line_has_tokens: bool,
}

impl<'a> Lexer<'a> {
    fn run(mut self) -> (Vec<Token>, Vec<Diagnostic>) {
        self.start_line();
        while self.pos < self.bytes.len() {
            let c = self.bytes[self.pos];
            match c {
                b' ' | b'\r' | b'\t' => self.pos += 1,
                b'#' => self.skip_comment(),
                b'\n' => {
                    if self.depth == 0 && self.line_has_tokens {
                        self.push(TokenKind::Newline, self.pos, self.pos + 1);
                        self.line_has_tokens = false;
                    }
                    self.pos += 1;
                    if self.depth == 0 {
                        self.start_line();
                    }
                }
                _ => self.token(),
            }
        }
        let end = self.bytes.len();
        if self.line_has_tokens {
            self.push(TokenKind::Newline, end, end);
        }
        while self.indents.len() > 1 {
            self.indents.pop();
            self.push(TokenKind::Dedent, end, end);
        }
        self.push(TokenKind::Eof, end, end);
        (self.tokens, self.diags)
    }

    fn push(&mut self, kind: TokenKind, start: usize, end: usize) {
        self.tokens.push(Token {
            kind,
            span: Span::new(start, end),
        });
    }

    fn skip_comment(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos] != b'\n' {
            self.pos += 1;
        }
    }

    /// At the start of a physical line outside brackets: measure indentation and
    /// emit `Indent` / `Dedent` tokens if the line has content.
    fn start_line(&mut self) {
        loop {
            let line_start = self.pos;
            let mut width = 0;
            let mut tab = None;
            while self.pos < self.bytes.len() {
                match self.bytes[self.pos] {
                    b' ' => width += 1,
                    b'\t' => {
                        tab.get_or_insert(self.pos);
                        width += 4;
                    }
                    b'\r' => {}
                    _ => break,
                }
                self.pos += 1;
            }
            match self.bytes.get(self.pos) {
                // Blank line or end of file: indentation does not matter.
                None => return,
                Some(b'\n') => {
                    self.pos += 1;
                    continue;
                }
                Some(b'#') => {
                    self.skip_comment();
                    if self.pos < self.bytes.len() {
                        self.pos += 1;
                        continue;
                    }
                    return;
                }
                Some(_) => {}
            }
            if let Some(t) = tab {
                self.diags.push(
                    Diagnostic::error(Span::new(t, t + 1), "tabs are not allowed in indentation")
                        .with_help("indent with 4 spaces per level"),
                );
            }
            let here = self.pos;
            let current = *self.indents.last().unwrap();
            if width > current {
                self.indents.push(width);
                self.push(TokenKind::Indent, line_start, here);
            } else if width < current {
                while width < *self.indents.last().unwrap() {
                    self.indents.pop();
                    self.push(TokenKind::Dedent, here, here);
                }
                if width != *self.indents.last().unwrap() {
                    self.diags.push(
                        Diagnostic::error(
                            Span::new(line_start, here),
                            "this line's indentation does not match any enclosing block",
                        )
                        .with_help("line it up with the block it belongs to"),
                    );
                    // Carry on as if the line were lined up with the enclosing block.
                }
            }
            return;
        }
    }

    fn token(&mut self) {
        let start = self.pos;
        let c = self.bytes[start];
        self.line_has_tokens = true;
        use TokenKind::*;
        let two = |s: &Self, next: u8| s.bytes.get(start + 1) == Some(&next);
        let (kind, len) = match c {
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                let mut end = start + 1;
                while end < self.bytes.len()
                    && (self.bytes[end].is_ascii_alphanumeric() || self.bytes[end] == b'_')
                {
                    end += 1;
                }
                let text = &self.src[start..end];
                (keyword(text).unwrap_or(Ident), end - start)
            }
            b'0'..=b'9' => {
                let mut end = start + 1;
                while end < self.bytes.len() && self.bytes[end].is_ascii_digit() {
                    end += 1;
                }
                (Int, end - start)
            }
            b'"' => return self.string(),
            b'(' => (LParen, 1),
            b')' => (RParen, 1),
            b'[' => (LBracket, 1),
            b']' => (RBracket, 1),
            b'{' => (LBrace, 1),
            b'}' => (RBrace, 1),
            b',' => (Comma, 1),
            b':' => (Colon, 1),
            b'.' if two(self, b'.') => (DotDot, 2),
            b'.' => (Dot, 1),
            b'=' if two(self, b'=') => (EqEq, 2),
            b'=' => (Assign, 1),
            b'!' if two(self, b'=') => (NotEq, 2),
            b'<' if two(self, b'=') => (Le, 2),
            b'<' => (Lt, 1),
            b'>' if two(self, b'=') => (Ge, 2),
            b'>' => (Gt, 1),
            b'+' if two(self, b'=') => (PlusAssign, 2),
            b'+' => (Plus, 1),
            b'-' if two(self, b'=') => (MinusAssign, 2),
            b'-' => (Minus, 1),
            b'*' => (Star, 1),
            b'/' => (Slash, 1),
            b'|' => (Pipe, 1),
            b'&' => (Amp, 1),
            _ => {
                let ch = self.src[start..].chars().next().unwrap();
                let len = ch.len_utf8();
                let (msg, help) = match ch {
                    '!' => (
                        "'!' is not an operator in Lucid",
                        Some("write `not x`, or `!=` for not equal"),
                    ),
                    '\'' => ("text uses double quotes", Some("write \"like this\"")),
                    '~' | '^' | '\\' => (
                        "Lucid does not use math symbols",
                        Some("write `not`, `and`, `or`, `implies`, `always`, `eventually`"),
                    ),
                    '%' => ("'%' is not an operator in Lucid", Some("write `a mod b`")),
                    _ => ("unexpected character", None),
                };
                let mut d =
                    Diagnostic::error(Span::new(start, start + len), format!("{msg}: '{ch}'"));
                if let Some(h) = help {
                    d = d.with_help(h);
                }
                self.diags.push(d);
                (Error, len)
            }
        };
        match kind {
            LParen | LBracket | LBrace => self.depth += 1,
            RParen | RBracket | RBrace => self.depth = self.depth.saturating_sub(1),
            _ => {}
        }
        self.push(kind, start, start + len);
        self.pos = start + len;
    }

    fn string(&mut self) {
        let start = self.pos;
        let mut end = start + 1;
        loop {
            match self.bytes.get(end) {
                None | Some(b'\n') => {
                    self.diags.push(
                        Diagnostic::error(
                            Span::new(start, end),
                            "this text is missing its closing '\"'",
                        )
                        .with_help("text must start and end on the same line"),
                    );
                    break;
                }
                Some(b'\\') => end += 2,
                Some(b'"') => {
                    end += 1;
                    break;
                }
                Some(_) => end += 1,
            }
        }
        let end = end.min(self.bytes.len());
        self.push(TokenKind::Str, start, end);
        self.pos = end;
    }
}

/// Decodes the contents of a string token (`"a\"b"` → `a"b`).
pub fn unescape(token_text: &str) -> String {
    let inner = token_text.strip_prefix('"').unwrap_or(token_text);
    let inner = inner.strip_suffix('"').unwrap_or(inner);
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use TokenKind::*;

    fn kinds(src: &str) -> Vec<TokenKind> {
        let (tokens, diags) = lex(src);
        assert!(diags.is_empty(), "{diags:?}");
        tokens.into_iter().map(|t| t.kind).collect()
    }

    #[test]
    fn indentation_blocks() {
        let src = "action Go:\n    when x\n\n    # comment\n    x = 1\ny = 2\n";
        assert_eq!(
            kinds(src),
            vec![
                Action, Ident, Colon, Newline, Indent, When, Ident, Newline, Ident, Assign, Int,
                Newline, Dedent, Ident, Assign, Int, Newline, Eof
            ]
        );
    }

    #[test]
    fn brackets_join_lines() {
        assert_eq!(
            kinds("x = (1 +\n        2)\n"),
            vec![Ident, Assign, LParen, Int, Plus, Int, RParen, Newline, Eof]
        );
    }

    #[test]
    fn dedents_at_end_of_file() {
        assert_eq!(
            kinds("a:\n    b:\n        c"),
            vec![
                Ident, Colon, Newline, Indent, Ident, Colon, Newline, Indent, Ident, Newline,
                Dedent, Dedent, Eof
            ]
        );
    }

    #[test]
    fn operators_and_keywords() {
        assert_eq!(
            kinds("a == b != c <= d .. e += 1 -= 2 always eventually"),
            vec![
                Ident,
                EqEq,
                Ident,
                NotEq,
                Ident,
                Le,
                Ident,
                DotDot,
                Ident,
                PlusAssign,
                Int,
                MinusAssign,
                Int,
                Always,
                Eventually,
                Newline,
                Eof
            ]
        );
    }

    #[test]
    fn tabs_are_rejected() {
        let (_, diags) = lex("a:\n\tb\n");
        assert_eq!(diags.len(), 1);
        assert!(diags[0].message.contains("tabs"));
    }

    #[test]
    fn bad_dedent_is_reported() {
        let (_, diags) = lex("a:\n        b\n    c\n");
        assert_eq!(diags.len(), 1);
        assert!(diags[0].message.contains("indentation"));
    }

    #[test]
    fn strings() {
        let src = r#"expect "say \"hi\"": x"#;
        let (tokens, diags) = lex(src);
        assert!(diags.is_empty());
        let s = tokens[1].span;
        assert_eq!(unescape(&src[s.range()]), "say \"hi\"");
    }

    #[test]
    fn every_token_has_a_description() {
        let src = "( ) [ ] { } , : . .. = += -= == != < <= > >= + - * / | & x 1 \"s\" model until";
        let (tokens, diags) = lex(src);
        assert!(diags.is_empty());
        for t in &tokens {
            let d = t.kind.describe();
            let text = &src[t.span.range()];
            match t.kind {
                Ident => assert_eq!(d, "name"),
                Int => assert_eq!(d, "number"),
                Str => assert_eq!(d, "text in quotes"),
                Newline => assert_eq!(d, "end of line"),
                Eof => assert_eq!(d, "end of file"),
                k if k.is_keyword() => assert_eq!(d, text),
                _ => assert_eq!(d, format!("'{text}'")),
            }
        }
        assert_eq!(Indent.describe(), "indented block");
        assert_eq!(Dedent.describe(), "end of indented block");
        assert_eq!(Error.describe(), "invalid text");
        assert!(!Ident.is_keyword() && !Error.is_keyword() && Model.is_keyword());
    }

    #[test]
    fn bad_characters_explain_themselves() {
        for (src, part) in [
            ("x = 'a'", "double quotes"),
            ("x ~ y", "math symbols"),
            ("x ^ y", "math symbols"),
            ("x @ y", "unexpected character"),
            ("x = é", "unexpected character"),
        ] {
            let (tokens, diags) = lex(src);
            assert!(diags[0].message.contains(part), "{src}: {diags:?}");
            assert!(tokens.iter().any(|t| t.kind == Error));
        }
    }

    #[test]
    fn windows_line_endings() {
        assert_eq!(
            kinds("a:\r\n    b\r\n"),
            vec![Ident, Colon, Newline, Indent, Ident, Newline, Dedent, Eof]
        );
    }

    #[test]
    fn escapes() {
        assert_eq!(unescape(r#""a\nb\tc\\""#), "a\nb\tc\\");
        assert_eq!(unescape(r#""trailing\"#), "trailing");
    }

    #[test]
    fn comment_at_end_of_file_without_newline() {
        assert_eq!(kinds("x\n# done"), vec![Ident, Newline, Eof]);
        assert_eq!(kinds("x # done"), vec![Ident, Newline, Eof]);
    }

    #[test]
    fn unterminated_string() {
        let (_, diags) = lex("model \"abc\n");
        assert_eq!(diags.len(), 1);
    }
}
