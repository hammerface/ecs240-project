//! Compares compiled programs with the interpreter.
//!
//! Each example in `examples/` is run with the interpreter (round-robin
//! scheduler), compiled to Rust with `messy compile`, built with `rustc`
//! against `messy-runtime`, and run several times. Programs whose output
//! doesn't depend on scheduling must match the interpreter exactly; the
//! others are checked for what the semantics guarantees.
//!
//! The interpreter's output is also checked against known values, so a bug
//! that affected both back ends the same way would still be caught.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;

/// How many times each compiled program is run.
const RUNS: usize = 10;

const DEADLOCK: &str = "error: deadlock: every unfinished process is waiting\n";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// A directory of our own under the target directory, so building the runtime
/// here never waits on the lock held by the `cargo test` that is running us.
fn work_dir() -> PathBuf {
    // The test binary lives in `<target>/<profile>/deps/`.
    let exe = std::env::current_exe().unwrap();
    let target = exe.parent().unwrap().parent().unwrap().parent().unwrap();
    target.join("compiled-tests")
}

/// Builds `messy-runtime` once and returns the directory holding its `.rlib`.
fn runtime_dir() -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let target = work_dir();
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
        let status = Command::new(cargo)
            .args(["build", "--quiet", "-p", "messy-runtime", "--target-dir"])
            .arg(&target)
            .current_dir(root())
            .status()
            .expect("failed to run cargo");
        assert!(status.success(), "building messy-runtime failed");
        target.join("debug")
    })
}

fn messy(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_messy"))
        .args(args)
        .current_dir(root())
        .output()
        .expect("failed to run messy")
}

/// Compiles `examples/<name>.messy` to an executable and returns its path.
/// Fails if `rustc` prints any warning.
fn compile(name: &str) -> PathBuf {
    let runtime = runtime_dir();
    let out = work_dir().join("examples");
    std::fs::create_dir_all(&out).unwrap();
    let rs = out.join(format!("{name}.rs"));
    let exe = out.join(name);

    let source = format!("examples/{name}.messy");
    let generated = messy(&["compile", &source, "-o", rs.to_str().unwrap()]);
    assert!(generated.status.success(), "messy compile {name} failed: {}", text(&generated.stderr));

    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let build = Command::new(rustc)
        .args(["--edition", "2024", "-o"])
        .arg(&exe)
        .arg(&rs)
        .arg("--extern")
        .arg(format!("messy_runtime={}", runtime.join("libmessy_runtime.rlib").display()))
        .arg("-L")
        .arg(format!("dependency={}", runtime.join("deps").display()))
        .output()
        .expect("failed to run rustc");
    assert!(build.status.success(), "rustc {name} failed:\n{}", text(&build.stderr));
    assert!(build.stderr.is_empty(), "rustc {name} warned:\n{}", text(&build.stderr));
    exe
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// What a run produced: stdout, stderr and whether it succeeded.
#[derive(Debug, PartialEq, Eq)]
struct Run {
    stdout: String,
    stderr: String,
    success: bool,
}

impl From<Output> for Run {
    fn from(output: Output) -> Self {
        Run {
            stdout: text(&output.stdout),
            stderr: text(&output.stderr),
            success: output.status.success(),
        }
    }
}

fn interpret(name: &str, inputs: &[&str]) -> Run {
    let source = format!("examples/{name}.messy");
    let mut args = vec!["run", source.as_str()];
    args.extend(inputs);
    messy(&args).into()
}

fn run_compiled(exe: &Path, inputs: &[&str]) -> Run {
    Command::new(exe).args(inputs).output().expect("failed to run compiled program").into()
}

/// The interpreter prints `expected`, and the compiled program matches the
/// interpreter's output and exit status in every run.
fn check_deterministic(name: &str, inputs: &[&str], expected: &str) {
    let interpreted = interpret(name, inputs);
    assert_eq!(interpreted.stdout, expected, "interpreter output for {name}");
    assert!(interpreted.success, "interpreter failed on {name}: {}", interpreted.stderr);

    let exe = compile(name);
    for _ in 0..RUNS {
        let compiled = run_compiled(&exe, inputs);
        assert_eq!(compiled.stdout, interpreted.stdout, "compiled output for {name}");
        assert!(compiled.success, "compiled {name} failed: {}", compiled.stderr);
    }
}

#[test]
fn branches() {
    check_deterministic("branches", &[], "0\n1\n100\n");
}

#[test]
fn comments() {
    check_deterministic("comments", &[], "3\n");
}

#[test]
fn precedence() {
    check_deterministic("precedence", &[], "7\n-4\n9\n10\n");
}

#[test]
fn ping_pong() {
    check_deterministic("ping_pong", &[], "1\n2\n3\n");
}

#[test]
fn proposal_with_input() {
    check_deterministic("proposal", &["-i", "input=5"], "5\n");
}

#[test]
fn proposal_without_input_is_an_error_in_both() {
    let interpreted = interpret("proposal", &[]);
    assert!(!interpreted.success);
    assert!(interpreted.stderr.starts_with("error: unbound variable `input`"));

    let exe = compile("proposal");
    let compiled = run_compiled(&exe, &[]);
    assert!(!compiled.success);
    // Compiled programs carry no source positions, so only the first line matches.
    assert_eq!(compiled.stderr, "error: unbound variable `input`\n");
}

#[test]
fn producer_consumer_unbounded() {
    check_deterministic("producer_consumer_unbounded", &[], "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n");
}

#[test]
fn producer_consumer_bounded() {
    check_deterministic("producer_consumer_bounded", &[], "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n");
}

#[test]
fn deadlock_is_reported_by_both() {
    let interpreted = interpret("deadlock", &[]);
    assert!(!interpreted.success);
    assert_eq!(interpreted.stderr, DEADLOCK);

    let exe = compile("deadlock");
    for _ in 0..RUNS {
        let compiled = run_compiled(&exe, &[]);
        assert!(!compiled.success);
        assert_eq!(compiled.stderr, DEADLOCK);
    }
}

/// Several philosophers print, so the order of lines depends on scheduling,
/// but the set of lines doesn't.
#[test]
fn dining_ordered_prints_the_same_lines() {
    let sorted = |s: &str| {
        let mut lines: Vec<String> = s.lines().map(str::to_string).collect();
        lines.sort();
        lines
    };
    let interpreted = interpret("dining_ordered", &[]);
    assert!(interpreted.success);
    assert_eq!(sorted(&interpreted.stdout), ["1", "1", "1", "2", "2", "2"]);

    let exe = compile("dining_ordered");
    for _ in 0..RUNS {
        let compiled = run_compiled(&exe, &[]);
        assert!(compiled.success, "compiled dining_ordered failed: {}", compiled.stderr);
        assert_eq!(sorted(&compiled.stdout), sorted(&interpreted.stdout));
    }
}

/// Deadlocks under round-robin. Under the operating system's scheduling it
/// usually deadlocks too, but may finish, which the semantics also allows.
#[test]
fn dining_deadlock_deadlocks_or_finishes() {
    let interpreted = interpret("dining_deadlock", &[]);
    assert!(!interpreted.success);
    assert_eq!(interpreted.stderr, DEADLOCK);

    let exe = compile("dining_deadlock");
    for _ in 0..RUNS {
        let compiled = run_compiled(&exe, &[]);
        if !compiled.success {
            assert_eq!(compiled.stderr, DEADLOCK);
        }
    }
}

/// Every example has a test above; this fails when one is added without one.
#[test]
fn every_example_is_covered() {
    let mut names: Vec<String> = std::fs::read_dir(root().join("examples"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "messy"))
        .map(|path| path.file_stem().unwrap().to_str().unwrap().to_string())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "branches",
            "comments",
            "deadlock",
            "dining_deadlock",
            "dining_ordered",
            "ping_pong",
            "precedence",
            "producer_consumer_bounded",
            "producer_consumer_unbounded",
            "proposal",
        ],
        "examples/ changed: add a test for the new example in this file"
    );
}
