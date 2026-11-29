//! The code generator. This file defines the interface the
//! CLI calls; the body of `generate` is a placeholder until it's written.
//!
//! The CLI parses and checks the program before calling `generate`, so
//! `program` has unique process names and every `send` names a defined process.

use crate::ast::Program;
use crate::diagnostic::Diagnostic;

/// Translates `program` to Rust source code that uses `messy-runtime`.
pub fn generate(program: &Program) -> Result<String, Diagnostic> {
    let _ = program;
    Err(Diagnostic::without_span("the code generator is not implemented yet"))
}
