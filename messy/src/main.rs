//! The `messy` command line: run a program with the interpreter, compile it to
//! Rust, or just check it.
//!
//! Every command parses and checks the program first, so the interpreter and
//! code generator only ever see valid programs. Exit codes: 0 on success, 1 if
//! the program has an error, 2 for bad command-line usage (clap's default).

use clap::{Parser, Subcommand, ValueEnum};
use messy::ast::Program;
use messy::diagnostic::Diagnostic;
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
                        eprintln!("messy: warning: --seed only affects --scheduler random");
                    }
                    Scheduler::RoundRobin
                }
                SchedulerArg::Random => {
                    let seed = seed.unwrap_or_else(|| {
                        let seed: u64 = rand::random();
                        eprintln!("messy: using seed {seed} (rerun with --seed {seed} to replay)");
                        seed
                    });
                    Scheduler::Random { seed }
                }
            };
            let config = RunConfig { scheduler, inputs, max_steps };
            report(&file, &src, messy::interp::run(&program, &config))
        }
        Command::Compile { file, output } => {
            // `load` prints any parse or check errors and returns None, so only a
            // valid program reaches the code generator below.
            let Some((src, program)) = load(&file) else { return ExitCode::FAILURE };
            let rust = match messy::codegen::generate(&program) {
                Ok(rust) => rust,
                Err(d) => return report::<()>(&file, &src, Err(d)),
            };
            let output = output.unwrap_or_else(|| file.with_extension("rs"));
            match std::fs::write(&output, rust) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("error: couldn't write {}: {e}", output.display());
                    ExitCode::FAILURE
                }
            }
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
            eprintln!("error: couldn't read {}: {e}", file.display());
            return None;
        }
    };
    let path = file.display().to_string();
    let program = match messy::parse::parse(&src) {
        Ok(program) => program,
        Err(d) => {
            eprint!("{}", d.render(&path, &src));
            return None;
        }
    };
    if let Err(errors) = messy::check::check(&program) {
        for d in errors {
            eprint!("{}", d.render(&path, &src));
        }
        return None;
    }
    Some((src, program))
}

/// Prints the error from a later stage, if any, and picks the exit code.
fn report<T>(file: &Path, src: &str, result: Result<T, Diagnostic>) -> ExitCode {
    match result {
        Ok(_) => ExitCode::SUCCESS,
        Err(d) => {
            eprint!("{}", d.render(&file.display().to_string(), src));
            ExitCode::FAILURE
        }
    }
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
