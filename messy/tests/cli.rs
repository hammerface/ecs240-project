//! Runs the built `messy` program and checks its output and exit codes.

use std::path::Path;
use std::process::{Command, Output};

/// Runs `messy` with `args` from the repository root, so paths like
/// `examples/ping_pong.messy` work.
fn messy(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_messy"))
        .args(args)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join(".."))
        .output()
        .expect("failed to run messy")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn check_is_silent_on_a_valid_program() {
    let out = messy(&["check", "examples/ping_pong.messy"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stdout.is_empty());
    assert!(out.stderr.is_empty());
}

#[test]
fn check_ast_prints_the_tree() {
    let out = messy(&["check", "--ast", "examples/proposal.messy"]);
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.starts_with("Program {"), "{stdout}");
}

#[test]
fn errors_are_rendered_with_location_and_exit_1() {
    let out = messy(&["check", "examples/errors/unknown_process.messy"]);
    assert_eq!(out.status.code(), Some(1));
    let err = stderr(&out);
    assert!(err.starts_with("error: send to unknown process `C`\n"), "{err}");
    assert!(err.contains("--> examples/errors/unknown_process.messy:4:5"), "{err}");
    assert!(out.stdout.is_empty());
}

#[test]
fn missing_file_is_an_error() {
    let out = messy(&["check", "examples/does_not_exist.messy"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).starts_with("error: couldn't read examples/does_not_exist.messy"));
}

#[test]
fn bad_input_flag_is_a_usage_error() {
    let out = messy(&["run", "examples/proposal.messy", "-i", "input=x"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("`x` is not an integer"));
}

#[test]
fn seed_without_random_scheduler_warns() {
    let out = messy(&["run", "examples/ping_pong.messy", "--seed", "3"]);
    assert!(stderr(&out).starts_with("warning: --seed only affects --scheduler random\n"));
}

#[test]
fn random_scheduler_without_seed_reports_the_seed() {
    let out = messy(&["run", "examples/ping_pong.messy", "--scheduler", "random"]);
    let err = stderr(&out);
    assert!(err.starts_with("note: using seed "), "{err}");
    assert!(err.contains("(rerun with --seed "), "{err}");
}
