//! Keeps `examples/` honest: every program there must parse and check, and
//! every program in `examples/errors/` must be rejected with the message that
//! `examples/README.md` promises.

use messy::diagnostic::Diagnostic;
use std::path::{Path, PathBuf};

fn examples_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples")
}

/// The `.messy` files directly inside `dir`, sorted so failures are stable.
fn messy_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("couldn't read {}: {e}", dir.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "messy"))
        .collect();
    files.sort();
    files
}

/// Parses and checks `path`, returning every error.
fn load(path: &Path) -> Result<(), Vec<Diagnostic>> {
    let src = std::fs::read_to_string(path).unwrap();
    let program = messy::parse::parse(&src).map_err(|d| vec![d])?;
    messy::check::check(&program)
}

#[test]
fn every_example_is_valid() {
    let files = messy_files(&examples_dir());
    assert!(!files.is_empty(), "no examples found");
    for path in files {
        if let Err(errors) = load(&path) {
            let messages: Vec<_> = errors.iter().map(|d| &d.message).collect();
            panic!("{} should be valid, but got {messages:?}", path.display());
        }
    }
}

#[test]
fn every_error_example_fails_as_documented() {
    let expected = [
        ("syntax_error.messy", "unexpected `)`, expected a number, a name or `(`"),
        ("unknown_process.messy", "send to unknown process `C`"),
    ];
    let files = messy_files(&examples_dir().join("errors"));
    let names: Vec<_> = files.iter().map(|p| p.file_name().unwrap().to_str().unwrap()).collect();
    assert_eq!(
        names,
        expected.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
        "examples/errors/ changed: update this test and examples/README.md"
    );
    for (path, (_, message)) in files.iter().zip(expected) {
        let errors = load(path).expect_err(&format!("{} should be rejected", path.display()));
        assert_eq!(errors.len(), 1, "{}", path.display());
        assert_eq!(errors[0].message, message, "{}", path.display());
    }
}
