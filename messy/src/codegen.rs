//! The code generator: translates a program to Rust source that uses
//! `messy-runtime`.
//!
//! The CLI parses and checks the program before calling `generate`, so
//! `program` has unique process names and every `send` names a defined process.

use crate::ast::{BinOp, CmpOp, Cond, Expr, Literal, Process, Program, Stmt, StmtKind};
use crate::diagnostic::Diagnostic;
use std::collections::{BTreeSet, HashMap};

/// Translates `program` to Rust source code that uses `messy-runtime`.
pub fn generate(program: &Program) -> Result<String, Diagnostic> {
    // mapping of process to index (id)
    let ids: HashMap<&str, usize> = program
        .processes
        .iter()
        .enumerate()
        .map(|(id, process)| (process.name.as_str(), id))
        .collect();

    let mut out: String = String::from("use messy_runtime as rt;\n"); // add runtime import
    for process in &program.processes {
        out.push('\n');
        generate_process(process, &ids, &mut out)?;
    }

    // quoted process names
    let names: Vec<String> = program
        .processes
        .iter()
        .map(|process| format!("{:?}", process.name))
        .collect();
    // process function names "_processName"
    let bodies: Vec<String> = program
        .processes
        .iter()
        .map(|process| format!("p_{}", process.name))
        .collect();
    out.push_str("\nfn main() -> std::process::ExitCode {\n");
    out.push_str(&format!(
        "    rt::run(&[{}], &[{}])\n",
        names.join(", "),
        bodies.join(", ")
    ));
    out.push_str("}\n");
    Ok(out)
}

/// Translate `process` into its Rust source code.
fn generate_process(
    process: &Process,
    ids: &HashMap<&str, usize>,
    out: &mut String,
) -> Result<(), Diagnostic> {
    let mut vars: BTreeSet<&str> = BTreeSet::new();
    collect_vars(&process.body, &mut vars);

    out.push_str("#[allow(non_snake_case, unused_mut, unused_assignments, unused_variables)]\n");
    // define runtime context function for each process
    out.push_str(&format!(
        "fn p_{}(ctx: &rt::ProcessContext) -> Result<(), rt::Error> {{\n",
        process.name
    ));
    // declare all vars in beginning, "let" in Messy becomes assignment
    for var in &vars {
        line(
            out,
            1,
            &format!("let mut v_{var}: Option<rt::Value> = ctx.input({var:?});"),
        );
    }
    generate_block(&process.body, 1, ids, out)?;
    line(out, 1, "Ok(())");
    out.push_str("}\n");
    Ok(())
}

/// Turn each statement type into Rust code, called recursively.
fn generate_block(
    block: &[Stmt],
    depth: usize,
    ids: &HashMap<&str, usize>,
    out: &mut String,
) -> Result<(), Diagnostic> {
    for stmt in block {
        match &stmt.kind {
            StmtKind::Let { var, value } => {
                line(out, depth, &format!("v_{var} = Some({});", expr(value)));
            }
            StmtKind::Send { to, value } => {
                // error diagnostic if the to process name doesn't exist
                let id: &usize = ids.get(to.as_str()).ok_or_else(|| {
                    Diagnostic::new(format!("send to unknown process `{to}`"), stmt.span)
                })?;
                line(out, depth, &format!("ctx.send({id}, {});", expr(value)));
            }
            StmtKind::Receive { var } => {
                line(out, depth, &format!("v_{var} = Some(ctx.receive()?);"));
            }
            StmtKind::Print(value) => {
                line(out, depth, &format!("println!(\"{{}}\", {});", expr(value)));
            }
            StmtKind::While { cond, body } => {
                line(out, depth, &format!("while {} {{", test(cond)));
                generate_block(body, depth + 1, ids, out)?;
                line(out, depth, "}");
            }
            StmtKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                line(out, depth, &format!("if {} {{", test(cond)));
                generate_block(then_branch, depth + 1, ids, out)?;
                // if an "else" branch also given
                if let Some(else_branch) = else_branch {
                    line(out, depth, "} else {");
                    generate_block(else_branch, depth + 1, ids, out)?;
                }
                line(out, depth, "}");
            }
        }
    }
    Ok(())
}

/// Convert base `Expr` to Rust code, that uses `messy-runtime`.
fn expr(e: &Expr) -> String {
    match e {
        Expr::Lit(Literal::Int(n)) => format!("{n}i64"),
        Expr::Var(name) => format!("rt::var(v_{name}, {name:?})?"),
        Expr::Binary { op, lhs, rhs } => {
            let function: &str = match op {
                BinOp::Add => "add",
                BinOp::Sub => "sub",
                BinOp::Mul => "mul",
            };
            format!("rt::{function}({}, {})?", expr(lhs), expr(rhs))
        }
    }
}

/// Convert base `Cond` to Rust code, that uses `messy-runtime`.
fn test(cond: &Cond) -> String {
    let op: &str = match cond.op {
        CmpOp::Lt => "<",
        CmpOp::Eq => "==",
        CmpOp::Ne => "!=",
    };
    format!("{} {op} {}", expr(&cond.lhs), expr(&cond.rhs))
}

/// Collect all variables a process mentions into an ordered set.
fn collect_vars<'a>(block: &'a [Stmt], vars: &mut BTreeSet<&'a str>) {
    for stmt in block {
        match &stmt.kind {
            StmtKind::Let { var, value } => {
                vars.insert(var);
                collect_expr_vars(value, vars);
            }
            StmtKind::Send { value, .. } | StmtKind::Print(value) => {
                collect_expr_vars(value, vars);
            }
            StmtKind::Receive { var } => {
                vars.insert(var);
            }
            StmtKind::While { cond, body } => {
                collect_expr_vars(&cond.lhs, vars);
                collect_expr_vars(&cond.rhs, vars);
                collect_vars(body, vars);
            }
            StmtKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                collect_expr_vars(&cond.lhs, vars);
                collect_expr_vars(&cond.rhs, vars);
                collect_vars(then_branch, vars);
                if let Some(else_branch) = else_branch {
                    collect_vars(else_branch, vars);
                }
            }
        }
    }
}

/// Collect variables names from a single expression.
fn collect_expr_vars<'a>(expr: &'a Expr, vars: &mut BTreeSet<&'a str>) {
    match expr {
        Expr::Lit(_) => {}
        Expr::Var(name) => {
            vars.insert(name);
        }
        Expr::Binary { lhs, rhs, .. } => {
            collect_expr_vars(lhs, vars);
            collect_expr_vars(rhs, vars);
        }
    }
}

/// Write a single line of Rust at a given indentation.
fn line(out: &mut String, depth: usize, text: &str) {
    out.push_str(&"    ".repeat(depth));
    out.push_str(text);
    out.push('\n');
}

// unit tests

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse;

    fn generate_src(src: &str) -> String {
        generate(&parse(src).unwrap()).unwrap()
    }

    #[test]
    fn proposal_example() {
        let src: &str = "process A { send(B, input); } process B { receive(msg); print(msg + 1); }";
        let expected: &str = r#"use messy_runtime as rt;

#[allow(non_snake_case, unused_mut, unused_assignments, unused_variables)]
fn p_A(ctx: &rt::ProcessContext) -> Result<(), rt::Error> {
    let mut v_input: Option<rt::Value> = ctx.input("input");
    ctx.send(1, rt::var(v_input, "input")?);
    Ok(())
}

#[allow(non_snake_case, unused_mut, unused_assignments, unused_variables)]
fn p_B(ctx: &rt::ProcessContext) -> Result<(), rt::Error> {
    let mut v_msg: Option<rt::Value> = ctx.input("msg");
    v_msg = Some(ctx.receive()?);
    println!("{}", rt::add(rt::var(v_msg, "msg")?, 1i64)?);
    Ok(())
}

fn main() -> std::process::ExitCode {
    rt::run(&["A", "B"], &[p_A, p_B])
}
"#;
        assert_eq!(generate_src(src), expected);
    }

    #[test]
    fn control_flow_and_precedence() {
        let out: String = generate_src(
            "process A { let i = 0; while (i < 3) { if (i != 1) { print(i); } else { print(1 + 2 * i); } let i = i + 1; } }",
        );
        assert!(out.contains("    v_i = Some(0i64);\n"), "{out}");
        assert!(
            out.contains("    while rt::var(v_i, \"i\")? < 3i64 {\n"),
            "{out}"
        );
        assert!(
            out.contains("        if rt::var(v_i, \"i\")? != 1i64 {\n"),
            "{out}"
        );
        assert!(out.contains("        } else {\n"), "{out}");
        assert!(
            out.contains("rt::add(1i64, rt::mul(2i64, rt::var(v_i, \"i\")?)?)?"),
            "{out}"
        );
    }

    #[test]
    fn send_correct_process_index() {
        let out: String = generate_src(
            "process A { send(C, 1); } process B { send(A, 2); } process C { send(B, 3); }",
        );
        assert!(out.contains("ctx.send(2, 1i64);"), "{out}");
        assert!(out.contains("ctx.send(0, 2i64);"), "{out}");
        assert!(out.contains("ctx.send(1, 3i64);"), "{out}");
    }

    #[test]
    fn rust_keywords_valid_name() {
        let out: String =
            generate_src("process match { let fn = 1; let _ = fn; let self = _; print(self); }");
        assert!(out.contains("fn p_match("), "{out}");
        assert!(out.contains("let mut v_fn"), "{out}");
        assert!(out.contains("let mut v_self"), "{out}");
        assert!(out.contains("let mut v__"), "{out}");
    }

    #[test]
    fn unknown_process_will_error() {
        let program: Program = parse("process A { send(B, 1); }").unwrap();
        let error: Diagnostic = generate(&program).unwrap_err();
        assert_eq!(error.message, "send to unknown process `B`");
    }
}
