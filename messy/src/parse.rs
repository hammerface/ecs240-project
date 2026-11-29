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
    use crate::ast::*;

    fn error(src: &str) -> Diagnostic {
        parse(src).unwrap_err()
    }

    /// Body of the only process in `src`.
    fn body(src: &str) -> Vec<Stmt> {
        let mut program = parse(src).expect("test program should parse");
        assert_eq!(program.processes.len(), 1);
        program.processes.remove(0).body
    }

    /// Fully parenthesized form of an expression, so tests compare shape only.
    fn show(e: &Expr) -> String {
        match e {
            Expr::Lit(Literal::Int(n)) => n.to_string(),
            Expr::Var(x) => x.clone(),
            Expr::Binary { op, lhs, rhs } => {
                let op = match op {
                    BinOp::Add => "+",
                    BinOp::Sub => "-",
                    BinOp::Mul => "*",
                };
                format!("({} {op} {})", show(lhs), show(rhs))
            }
        }
    }

    /// How `print(<expr>);` groups `expr`.
    fn grouping(expr: &str) -> String {
        match &body(&format!("process A {{ print({expr}); }}"))[0].kind {
            StmtKind::Print(e) => show(e),
            other => panic!("expected print, got {other:?}"),
        }
    }

    #[test]
    fn multiplication_binds_tighter() {
        assert_eq!(grouping("1 + 2 * 3"), "(1 + (2 * 3))");
        assert_eq!(grouping("2 * 3 + 4"), "((2 * 3) + 4)");
        assert_eq!(grouping("a - b * c"), "(a - (b * c))");
    }

    #[test]
    fn operators_are_left_associative() {
        assert_eq!(grouping("1 - 2 - 3"), "((1 - 2) - 3)");
        assert_eq!(grouping("1 + 2 - 3"), "((1 + 2) - 3)");
        assert_eq!(grouping("a * b * c"), "((a * b) * c)");
    }

    #[test]
    fn parentheses_override_precedence() {
        assert_eq!(grouping("(1 + 2) * 3"), "((1 + 2) * 3)");
        assert_eq!(grouping("1 - (2 - 3)"), "(1 - (2 - 3))");
        assert_eq!(grouping("((x))"), "x");
    }

    #[test]
    fn processes_and_statements_keep_source_order() {
        let program = parse(
            "process A { print(1); print(2); print(3); } process B { print(4); } process C { print(5); }",
        )
        .unwrap();
        let names: Vec<_> = program.processes.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["A", "B", "C"]);
        let printed: Vec<_> = program.processes[0]
            .body
            .iter()
            .map(|s| match &s.kind {
                StmtKind::Print(e) => show(e),
                other => panic!("expected print, got {other:?}"),
            })
            .collect();
        assert_eq!(printed, ["1", "2", "3"]);
    }

    #[test]
    fn every_statement_kind() {
        let stmts = body(
            "process A {
                let x = 1;
                send(B, x);
                receive(y);
                print(y);
                while (x < 3) { let x = x + 1; }
                if (x == 3) { print(1); }
                if (x != 3) { print(2); } else { print(3); }
            }",
        );
        assert!(matches!(&stmts[0].kind, StmtKind::Let { var, .. } if var == "x"));
        assert!(matches!(&stmts[1].kind, StmtKind::Send { to, .. } if to == "B"));
        assert!(matches!(&stmts[2].kind, StmtKind::Receive { var } if var == "y"));
        assert!(matches!(&stmts[3].kind, StmtKind::Print(Expr::Var(v)) if v == "y"));
        assert!(matches!(&stmts[4].kind, StmtKind::While { cond, body }
            if cond.op == CmpOp::Lt && body.len() == 1));
        assert!(matches!(&stmts[5].kind, StmtKind::If { cond, else_branch: None, .. }
            if cond.op == CmpOp::Eq));
        assert!(matches!(&stmts[6].kind, StmtKind::If { cond, else_branch: Some(e), .. }
            if cond.op == CmpOp::Ne && e.len() == 1));
    }

    #[test]
    fn if_else_nests() {
        let stmts = body("process A { if (1 < 2) { if (3 < 4) { print(1); } else { print(2); } } }");
        let StmtKind::If { then_branch, else_branch: None, .. } = &stmts[0].kind else {
            panic!("expected an outer if without else");
        };
        assert!(matches!(&then_branch[0].kind, StmtKind::If { else_branch: Some(_), .. }));
    }

    #[test]
    fn comments_are_skipped() {
        let stmts = body("// top\nprocess A { // after a token\n  print(1 // inside\n  + 2); }\n// end");
        assert!(matches!(&stmts[0].kind, StmtKind::Print(e) if show(e) == "(1 + 2)"));
    }

    #[test]
    fn statement_spans_cover_the_statement() {
        let src = "process A {\n    print(1);\n}";
        let stmts = body(src);
        let start = src.find("print").unwrap();
        assert_eq!(stmts[0].span, Span::new(start, start + "print(1);".len()));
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
