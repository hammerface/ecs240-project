//! The `messy` command line: run a program with the interpreter, compile it to
//! Rust, or just check it.
//!
//! Every command parses and checks the program first, so the interpreter and
//! code generator only ever see valid programs. Exit codes: 0 on success, 1 if
//! the program has an error, 2 for bad command-line usage (clap's default).

use clap::{Parser, Subcommand, ValueEnum};
use messy::ast::Program;
use messy::diagnostic::{Diagnostic, Severity};
use messy::interp::{Input, RunConfig, Scheduler};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "messy", version, about = "A small message-passing language")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run a program with the interpreter
    Run {
        /// The Messy source file
        file: PathBuf,
        /// Which scheduler picks the next process to step
        #[arg(long, value_enum, default_value_t = SchedulerArg::RoundRobin)]
        scheduler: SchedulerArg,
        /// Seed for the random scheduler; the same seed replays the same run.
        /// If omitted, one is picked and printed.
        #[arg(long)]
        seed: Option<u64>,
        /// Initial variable value, `NAME=VALUE` for every process or
        /// `PROCESS.NAME=VALUE` for one. Can be repeated.
        #[arg(long = "input", short = 'i', value_name = "[PROCESS.]NAME=VALUE", value_parser = parse_input)]
        inputs: Vec<Input>,
        /// Stop after this many steps (guards against infinite loops)
        #[arg(long, default_value_t = 1_000_000)]
        max_steps: usize,
    },
    /// Translate a program to Rust
    Compile {
        /// The Messy source file
        file: PathBuf,
        /// Where to write the generated Rust (default: the input path with `.rs`)
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Parse and check a program without running it
    Check {
        /// The Messy source file
        file: PathBuf,
        /// Print the parsed AST
        #[arg(long)]
        ast: bool,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum SchedulerArg {
    RoundRobin,
    Random,
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Run { file, scheduler, seed, inputs, max_steps } => {
            // `load` prints any parse or check errors and returns None, so only a
            // valid program reaches the interpreter below.
            let Some((src, program)) = load(&file) else { return ExitCode::FAILURE };
            let scheduler = match scheduler {
                SchedulerArg::RoundRobin => {
                    if seed.is_some() {
                        let d = Diagnostic::without_span("--seed only affects --scheduler random");
                        emit(&file, &src, &d.with_severity(Severity::Warning));
                    }
                    Scheduler::RoundRobin
                }
                SchedulerArg::Random => {
                    let seed = seed.unwrap_or_else(|| {
                        let seed: u64 = rand::random();
                        let d = Diagnostic::without_span(format!(
                            "using seed {seed} (rerun with --seed {seed} to replay)"
                        ));
                        emit(&file, &src, &d.with_severity(Severity::Note));
                        seed
                    });
                    Scheduler::Random { seed }
                }
            };
            let config = RunConfig { scheduler, inputs, max_steps };
            match messy::interp::run(&program, &config) {
                Ok(()) => ExitCode::SUCCESS,
                Err(d) => fail(&file, &src, &d),
            }
        }
        Command::Compile { file, output } => {
            // `load` prints any parse or check errors and returns None, so only a
            // valid program reaches the code generator below.
            let Some((src, program)) = load(&file) else { return ExitCode::FAILURE };
            let rust = match messy::codegen::generate(&program) {
                Ok(rust) => rust,
                Err(d) => return fail(&file, &src, &d),
            };
            let output = output.unwrap_or_else(|| file.with_extension("rs"));
            if let Err(e) = std::fs::write(&output, rust) {
                let d = Diagnostic::without_span(format!("couldn't write {}: {e}", output.display()));
                return fail(&file, &src, &d);
            }
            ExitCode::SUCCESS
        }
        Command::Check { file, ast } => {
            // `load` prints any parse or check errors and returns None, so this
            // only succeeds for a valid program.
            let Some((_, program)) = load(&file) else { return ExitCode::FAILURE };
            if ast {
                println!("{program:#?}");
            }
            ExitCode::SUCCESS
        }
    }
}

/// Reads, parses and checks `file`, printing any errors. Returns the source
/// (for later error messages) and the program if it's valid.
fn load(file: &Path) -> Option<(String, Program)> {
    let src = match std::fs::read_to_string(file) {
        Ok(src) => src,
        Err(e) => {
            // No source to quote, so an empty one: the message has no span anyway.
            emit(file, "", &Diagnostic::without_span(format!("couldn't read {}: {e}", file.display())));
            return None;
        }
    };
    let program = match messy::parse::parse(&src) {
        Ok(program) => program,
        Err(d) => {
            emit(file, &src, &d);
            return None;
        }
    };
    if let Err(errors) = messy::check::check(&program) {
        for d in &errors {
            emit(file, &src, d);
        }
        return None;
    }
    Some((src, program))
}

/// Prints a diagnostic to stderr. Every message from `messy` itself goes through
/// here, so they all look the same; stdout is left for the program's own output.
fn emit(file: &Path, src: &str, d: &Diagnostic) {
    eprint!("{}", d.render(&file.display().to_string(), src));
}

/// Prints an error and returns the failure exit code.
fn fail(file: &Path, src: &str, d: &Diagnostic) -> ExitCode {
    emit(file, src, d);
    ExitCode::FAILURE
}

/// Parses `--input` values: `NAME=VALUE` or `PROCESS.NAME=VALUE`.
fn parse_input(arg: &str) -> Result<Input, String> {
    let (target, value) = arg
        .split_once('=')
        .ok_or_else(|| "expected NAME=VALUE or PROCESS.NAME=VALUE".to_string())?;
    let value: i64 = value
        .parse()
        .map_err(|_| format!("`{value}` is not an integer"))?;
    let (process, name) = match target.split_once('.') {
        Some((p, n)) => (Some(p.to_string()), n.to_string()),
        None => (None, target.to_string()),
    };
    if name.is_empty() || process.as_deref() == Some("") {
        return Err("expected NAME=VALUE or PROCESS.NAME=VALUE".to_string());
    }
    Ok(Input { process, name, value })
}
