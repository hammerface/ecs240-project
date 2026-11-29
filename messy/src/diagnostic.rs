//! Error messages shared by every stage (parser, checker, interpreter,
//! code generator), and their rendering for the terminal:
//!
//! ```text
//! error: send to unknown process `C`
//!  --> prog.messy:2:5
//!   |
//! 2 |     send(C, 1);
//!   |     ^^^^^^^^^^^
//! ```

use crate::ast::Span;
use std::fmt::Write;

/// How serious a diagnostic is. Only errors stop the program from running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
    /// Information for the user, e.g. which random seed was picked.
    Note,
}

/// An error (or warning, or note), optionally located in the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    pub message: String,
    pub span: Option<Span>,
    /// Related locations, e.g. where a duplicated process was first defined.
    pub notes: Vec<(String, Span)>,
}

impl Diagnostic {
    /// An error pointing at `span`.
    pub fn new(message: impl Into<String>, span: Span) -> Self {
        Diagnostic {
            severity: Severity::Error,
            message: message.into(),
            span: Some(span),
            notes: Vec::new(),
        }
    }

    /// An error with no source location.
    pub fn without_span(message: impl Into<String>) -> Self {
        Diagnostic { severity: Severity::Error, message: message.into(), span: None, notes: Vec::new() }
    }

    /// Changes the severity, e.g. `Diagnostic::without_span(..).with_severity(Severity::Warning)`.
    pub fn with_severity(mut self, severity: Severity) -> Self {
        self.severity = severity;
        self
    }

    pub fn with_note(mut self, message: impl Into<String>, span: Span) -> Self {
        self.notes.push((message.into(), span));
        self
    }

    /// Formats the diagnostic for the terminal, quoting the source line it points
    /// at. `path` is only used in the `--> path:line:col` header.
    pub fn render(&self, path: &str, src: &str) -> String {
        let label = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Note => "note",
        };
        let mut out = format!("{label}: {}\n", self.message);
        if let Some(span) = self.span {
            snippet(&mut out, path, src, span);
        }
        for (message, span) in &self.notes {
            let _ = writeln!(out, "note: {message}");
            snippet(&mut out, path, src, *span);
        }
        out
    }
}

/// 1-based line and column (in characters) of byte `offset` in `src`.
pub fn line_col(src: &str, offset: usize) -> (usize, usize) {
    let offset = offset.min(src.len());
    let before = &src[..offset];
    let line = before.matches('\n').count() + 1;
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    let col = src[line_start..offset].chars().count() + 1;
    (line, col)
}

/// Appends the `-->` header, the source line containing `span.start`, and a
/// caret line underlining the span (up to the end of that line).
fn snippet(out: &mut String, path: &str, src: &str, span: Span) {
    let start = span.start.min(src.len());
    let (line, col) = line_col(src, start);
    let line_start = src[..start].rfind('\n').map_or(0, |i| i + 1);
    let line_end = src[start..].find('\n').map_or(src.len(), |i| start + i);
    let text = &src[line_start..line_end];

    let end = span.end.clamp(start, line_end);
    let width = src[start..end].chars().count().max(1);
    let gutter = " ".repeat(line.to_string().len());

    let _ = writeln!(out, "{gutter}--> {path}:{line}:{col}");
    let _ = writeln!(out, "{gutter} |");
    let _ = writeln!(out, "{line} | {text}");
    let _ = writeln!(out, "{gutter} | {}{}", " ".repeat(col - 1), "^".repeat(width));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_col_counts_from_one() {
        let src = "ab\ncd\n";
        assert_eq!(line_col(src, 0), (1, 1));
        assert_eq!(line_col(src, 1), (1, 2));
        assert_eq!(line_col(src, 3), (2, 1));
        assert_eq!(line_col(src, 6), (3, 1));
    }

    #[test]
    fn render_underlines_the_span() {
        let src = "process A {\n    send(C, 1);\n}";
        let start = src.find("send").unwrap();
        let end = src.find(';').unwrap() + 1;
        let d = Diagnostic::new("send to unknown process `C`", Span::new(start, end));
        assert_eq!(
            d.render("prog.messy", src),
            "error: send to unknown process `C`\n \
             --> prog.messy:2:5\n  \
             |\n\
             2 |     send(C, 1);\n  \
             |     ^^^^^^^^^^^\n"
        );
    }

    #[test]
    fn severity_sets_the_label() {
        let d = Diagnostic::without_span("careful").with_severity(Severity::Warning);
        assert_eq!(d.render("p", ""), "warning: careful\n");
        let d = Diagnostic::without_span("fyi").with_severity(Severity::Note);
        assert_eq!(d.render("p", ""), "note: fyi\n");
    }

    #[test]
    fn multi_line_span_is_cut_at_end_of_line() {
        let src = "process A {\n}";
        let d = Diagnostic::new("x", Span::new(0, src.len()));
        assert!(d.render("p", src).ends_with("1 | process A {\n  | ^^^^^^^^^^^\n"));
    }
}
