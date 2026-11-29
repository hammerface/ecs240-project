//! Semantic checks that run after parsing and before either back end.
//!
//! A context-free grammar can't express rules that depend on the whole
//! program, so these are checked here instead of in the parser:
//!
//! 1. Every process name is unique.
//! 2. Every `send(p, e)` names a process defined somewhere in the program
//!    (before or after the `send`).
//!
//! The checks run in two passes because of forward references: a `send` can
//! name a process that is defined later in the file, so all names are
//! collected first. Both passes always run, so every problem in the program is
//! reported at once.

use crate::ast::*;
use crate::diagnostic::Diagnostic;
use std::collections::HashMap;

/// Checks `program`, returning every error found. Every error has a span.
pub fn check(program: &Program) -> Result<(), Vec<Diagnostic>> {
    let mut errors = Vec::new();

    // Pass 1: collect process names, flagging duplicates.
    let mut defined: HashMap<&str, Span> = HashMap::new();
    for process in &program.processes {
        match defined.get(process.name.as_str()) {
            Some(&first) => errors.push(
                Diagnostic::new(
                    format!("process `{}` is defined more than once", process.name),
                    process.span,
                )
                .with_note(format!("`{}` first defined here", process.name), first),
            ),
            None => {
                defined.insert(&process.name, process.span);
            }
        }
    }

    // Pass 2: every send must name a defined process.
    for process in &program.processes {
        check_block(&process.body, &defined, &mut errors);
    }

    if errors.is_empty() { Ok(()) } else { Err(errors) }
}

/// Checks every statement in `block`, including those nested in `while`/`if`.
fn check_block(block: &[Stmt], defined: &HashMap<&str, Span>, errors: &mut Vec<Diagnostic>) {
    for stmt in block {
        match &stmt.kind {
            StmtKind::Send { to, .. } => {
                if !defined.contains_key(to.as_str()) {
                    errors.push(Diagnostic::new(
                        format!("send to unknown process `{to}`"),
                        stmt.span,
                    ));
                }
            }
            StmtKind::While { body, .. } => check_block(body, defined, errors),
            StmtKind::If { then_branch, else_branch, .. } => {
                check_block(then_branch, defined, errors);
                if let Some(else_branch) = else_branch {
                    check_block(else_branch, defined, errors);
                }
            }
            StmtKind::Let { .. } | StmtKind::Receive { .. } | StmtKind::Print(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grammar::ProgramParser;

    fn check_src(src: &str) -> Result<(), Vec<Diagnostic>> {
        check(&ProgramParser::new().parse(src).expect("test program should parse"))
    }

    fn messages(src: &str) -> Vec<String> {
        check_src(src).unwrap_err().into_iter().map(|e| e.message).collect()
    }

    #[test]
    fn proposal_example_is_valid() {
        let src = "process A { send(B, input); } process B { receive(msg); print(msg); }";
        assert_eq!(check_src(src), Ok(()));
    }

    #[test]
    fn forward_reference_is_valid() {
        // B is defined after the send that names it.
        assert_eq!(check_src("process A { send(B, 1); } process B { receive(x); }"), Ok(()));
    }

    #[test]
    fn send_to_self_is_valid() {
        assert_eq!(check_src("process A { send(A, 1); receive(x); }"), Ok(()));
    }

    #[test]
    fn duplicate_process_points_at_both_definitions() {
        let src = "process A { print(1); }\nprocess A { print(2); }";
        let errors = check_src(src).unwrap_err();
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].message, "process `A` is defined more than once");
        // The error is on the second definition, the note on the first.
        assert_eq!(errors[0].span.unwrap().start, src.rfind("process").unwrap());
        assert_eq!(errors[0].notes.len(), 1);
        assert_eq!(errors[0].notes[0].1.start, 0);
    }

    #[test]
    fn each_extra_duplicate_is_reported() {
        let src = "process A { print(1); } process A { print(2); } process A { print(3); }";
        assert_eq!(messages(src).len(), 2);
    }

    #[test]
    fn unknown_recipient() {
        let src = "process A {\n    send(C, 1);\n}";
        let errors = check_src(src).unwrap_err();
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].message, "send to unknown process `C`");
        assert_eq!(errors[0].span.unwrap().start, src.find("send").unwrap());
    }

    #[test]
    fn sends_nested_in_while_if_and_else_are_checked() {
        let src = "process A {
            let i = 0;
            while (i < 1) {
                send(W, 1);
                if (i == 0) {
                    send(T, 1);
                } else {
                    send(E, 1);
                }
                let i = i + 1;
            }
        }";
        assert_eq!(
            messages(src),
            [
                "send to unknown process `W`",
                "send to unknown process `T`",
                "send to unknown process `E`",
            ]
        );
    }

    #[test]
    fn all_errors_are_reported_together() {
        // A duplicate doesn't stop the send check, and a send to the
        // duplicated name counts as valid.
        let src = "process A { send(A, 1); } process A { send(Z, 1); }";
        assert_eq!(
            messages(src),
            ["process `A` is defined more than once", "send to unknown process `Z`"]
        );
    }
}
