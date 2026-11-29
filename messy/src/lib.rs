//! The Messy language: front end, interpreter and code generator.
//!
//! Every program goes through the same pipeline:
//!
//! ```text
//! source --parse--> AST --check--> valid AST --+--interp::run--------> output
//!                                              +--codegen::generate--> Rust source
//! ```
//!
//! Modules:
//!
//! - `ast`: the syntax tree, following the grammar in the proposal.
//! - `parse`: source text to `ast::Program` (wraps the LALRPOP-generated parser).
//! - `check`: semantic checks (unique process names, sends to known processes).
//! - `interp`: runs a program (the interpreter's entry point).
//! - `codegen`: translates a program to Rust (the code generator's entry point).
//! - `diagnostic`: the error type every stage returns, and its terminal rendering.
//!
//! The `messy` command line (`src/main.rs`) runs `parse` and `check` first,
//! so `interp` and `codegen` only ever receive valid programs.

pub mod ast;
pub mod check;
pub mod codegen;
pub mod diagnostic;
pub mod interp;
pub mod parse;

// The parser generated from `grammar.lalrpop` by `build.rs`. Private: use
// `parse::parse`, which converts its errors to `Diagnostic`s.
lalrpop_util::lalrpop_mod!(grammar);
