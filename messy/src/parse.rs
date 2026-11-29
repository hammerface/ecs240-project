//! Parsing entry point. Wraps the LALRPOP-generated parser so the rest of the
//! project gets a `Program` or a `Diagnostic`, never LALRPOP's own types.

use crate::ast::{Program, Span};
use crate::diagnostic::Diagnostic;
use crate::grammar::ProgramParser;
use lalrpop_util::ParseError;
use lalrpop_util::lexer::Token;

/// Parses a whole Messy program.
pub fn parse(src: &str) -> Result<Program, Diagnostic> {
    ProgramParser::new().parse(src).map_err(|e| to_diagnostic(src, e))
}

/// Converts a LALRPOP error. Errors raised by the grammar's own actions (e.g. an
/// integer literal that doesn't fit in `i64`) are already `Diagnostic`s.
fn to_diagnostic(src: &str, error: ParseError<usize, Token<'_>, Diagnostic>) -> Diagnostic {
    match error {
        ParseError::InvalidToken { location } => {
            let c = src[location..].chars().next().unwrap_or(' ');
            Diagnostic::new(
                format!("unexpected character `{c}`"),
                Span::new(location, location + c.len_utf8()),
            )
        }
        ParseError::UnrecognizedEof { location, expected } => Diagnostic::new(
            format!("unexpected end of file, expected {}", describe(&expected)),
            Span::new(location, location),
        ),
        ParseError::UnrecognizedToken { token: (l, token, r), expected } => Diagnostic::new(
            format!("unexpected `{token}`, expected {}", describe(&expected)),
            Span::new(l, r),
        ),
        ParseError::ExtraToken { token: (l, token, r) } => Diagnostic::new(
            format!("unexpected `{token}` after the end of the program"),
            Span::new(l, r),
        ),
        ParseError::User { error } => error,
    }
}

/// Turns LALRPOP's list of expected terminals into readable English. Regex
/// terminals are listed by their pattern, so those are given names instead.
fn describe(expected: &[String]) -> String {
    let mut names: Vec<String> = Vec::new();
    for terminal in expected {
        let name = if terminal.starts_with("r#") {
            if terminal.contains("a-z") { "a name".to_string() } else { "a number".to_string() }
        } else {
            format!("`{}`", terminal.trim_matches('"'))
        };
        if !names.contains(&name) {
            names.push(name);
        }
    }
    match names.as_slice() {
        [] => "nothing".to_string(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error(src: &str) -> Diagnostic {
        parse(src).unwrap_err()
    }

    #[test]
    fn missing_semicolon() {
        let d = error("process A { print(1) }");
        assert_eq!(d.message, "unexpected `}`, expected `;`");
        assert_eq!(d.span, Some(Span::new(21, 22)));
    }

    #[test]
    fn regex_terminals_get_names() {
        assert_eq!(
            error("process A { print(-5); }").message,
            "unexpected `-`, expected a number, a name or `(`"
        );
        assert_eq!(error("process A { let send = 1; }").message, "unexpected `send`, expected a name");
    }

    #[test]
    fn unexpected_character() {
        let d = error("process A { print(1 # 2); }");
        assert_eq!(d.message, "unexpected character `#`");
        assert_eq!(d.span, Some(Span::new(20, 21)));
    }

    #[test]
    fn end_of_file() {
        assert!(error("process A { print(1);").message.starts_with("unexpected end of file, expected"));
    }

    #[test]
    fn integer_too_large_has_a_location() {
        let src = "process A { print(99999999999999999999); }";
        let d = error(src);
        assert_eq!(d.message, "integer literal too large");
        let start = src.find('9').unwrap();
        assert_eq!(d.span, Some(Span::new(start, start + 20)));
    }
}
