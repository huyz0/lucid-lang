//! Errors and warnings, written in plain language.

use crate::span::{LineIndex, Span};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// A problem found in the source, with where it is and, when we can, how to fix it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    pub message: String,
    pub span: Span,
    /// A suggestion, shown after the message ("put parentheses around it").
    pub help: Option<String>,
}

impl Diagnostic {
    pub fn error(span: Span, message: impl Into<String>) -> Self {
        Diagnostic {
            severity: Severity::Error,
            message: message.into(),
            span,
            help: None,
        }
    }

    pub fn warning(span: Span, message: impl Into<String>) -> Self {
        Diagnostic {
            severity: Severity::Warning,
            ..Diagnostic::error(span, message)
        }
    }

    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// Renders the diagnostic with its line and a caret, for terminals and tests:
    ///
    /// ```text
    /// error: expected ':' after the action name
    ///  --> 3:12
    ///   |
    /// 3 | action Go
    ///   |          ^
    /// ```
    pub fn render(&self, src: &str) -> String {
        let index = LineIndex::new(src);
        let (line, col) = index.line_col(src, self.span.start);
        let text = index.line_text(src, line);
        let kind = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        let gutter = line.to_string().len();
        let width = if self.span.is_empty() {
            1
        } else {
            let (end_line, end_col) = index.line_col(src, self.span.end);
            if end_line == line {
                (end_col - col).max(1)
            } else {
                text.chars().count().saturating_sub(col - 1).max(1)
            }
        };
        let mut out = format!(
            "{kind}: {}\n{:gutter$}--> {line}:{col}\n{:gutter$} |\n{line} | {text}\n{:gutter$} | {}{}",
            self.message,
            "",
            "",
            "",
            " ".repeat(col - 1),
            "^".repeat(width),
        );
        if let Some(help) = &self.help {
            out.push_str(&format!("\n{:gutter$} = help: {help}", ""));
        }
        out
    }
}
