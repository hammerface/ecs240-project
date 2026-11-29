//! The interpreter. This file defines the interface the CLI
//! calls; the body of `run` is a placeholder until the interpreter is written.
//!
//! The CLI parses and checks the program before calling `run`, so `program`
//! has unique process names and every `send` names a defined process.

use crate::ast::Program;
use crate::diagnostic::Diagnostic;

/// Which scheduler picks the process that takes the next step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scheduler {
    RoundRobin,
    /// Random, but reproducible: the same seed gives the same run.
    Random { seed: u64 },
}

/// An initial variable value from `--input`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    /// `None` sets the variable in every process; `Some(p)` only in process `p`.
    pub process: Option<String>,
    pub name: String,
    pub value: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunConfig {
    pub scheduler: Scheduler,
    pub inputs: Vec<Input>,
    /// Stop with an error after this many steps (guards against infinite loops).
    pub max_steps: usize,
}

/// Runs `program`, printing its output to stdout. Errors (an unbound
/// variable, overflow, deadlock, too many steps) are returned as diagnostics.
pub fn run(program: &Program, config: &RunConfig) -> Result<(), Diagnostic> {
    let _ = (program, config);
    Err(Diagnostic::without_span("the interpreter is not implemented yet"))
}
