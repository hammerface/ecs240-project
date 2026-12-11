# Messy

A small message-passing language for ECS240: processes that share nothing and
communicate only by sending integer messages. Programs can be run with an
interpreter or translated to Rust.

## Building and testing

Requires Rust 1.86 or newer (`rustup update` if Cargo says your toolchain is
too old). From the repository root:

```
cargo build          # builds both crates; the program is target/debug/messy
```

## Using `messy`

After building, run the program directly, or through Cargo (which rebuilds
first if anything changed; everything after `--` goes to `messy`):

```
./target/debug/messy check examples/ping_pong.messy
cargo run -q -- check examples/ping_pong.messy
```

- `messy run <file>` runs the program with the interpreter.
- `messy compile <file>` translates the program to Rust.
- `messy check <file>` parses and checks the program without running it.

### `run` options

- `--scheduler round-robin` (the default): each process takes one step in turn.
- `--scheduler random`: random order. Prints the seed it picked.
- `--seed <N>`: seed for the random scheduler; the same seed replays the same run.
- `-i NAME=VALUE`: start every process with variable `NAME` set to `VALUE`.
- `-i PROCESS.NAME=VALUE`: the same, for one process only. `-i` can be repeated.
- `--max-steps <N>`: stop after `N` steps, in case of an infinite loop
  (default 1,000,000).

### Other options

- `messy compile <file> -o <out.rs>` chooses where the Rust code is written
  (default: the input path with `.rs`).
- `messy check --ast <file>` prints the parsed syntax tree.

### Building a compiled program

`scripts/build.sh` compiles a program to an executable in one step: it builds
the runtime, runs `messy compile`, and builds the Rust file with `rustc`.

```
scripts/build.sh examples/proposal.messy -o /tmp/proposal
/tmp/proposal -i input=5
```

Without `-o`, the executable goes next to the source file, without `.messy`.
Compiled programs take the same `-i` inputs as `messy run`.

## Working on the code

Every program goes through the same pipeline:

```
source --parse--> AST --check--> valid AST --+--interp::run--------> output
                                             +--codegen::generate--> Rust source
```

Done:

- `messy/src/ast.rs`: the syntax tree.
- `messy/src/grammar.lalrpop`: the grammar; `build.rs` generates the parser
  from it.
- `messy/src/parse.rs`: `parse(src) -> Result<Program, Diagnostic>`.
- `messy/src/check.rs`: unique process names; every `send` names a defined
  process.
- `messy/src/diagnostic.rs`: the error type every stage returns.
- `messy/src/main.rs`: the command line.

To be written (the entry points exist, so the command line already calls them):

- `messy/src/interp.rs`: `run(&Program, &RunConfig) -> Result<(), Diagnostic>`.
- `messy/src/codegen.rs`: `generate(&Program) -> Result<String, Diagnostic>`.
- `messy-runtime/src/lib.rs`: the runtime for compiled programs (empty so far).

### Reporting errors

Return a `Diagnostic` and the command line prints it with the source line:

```rust
use messy::diagnostic::Diagnostic;

Err(Diagnostic::new(format!("unbound variable `{x}`"), stmt.span))   // points at a statement
Err(Diagnostic::without_span("deadlock: every process is waiting"))  // no location
```

### Tests

Unit tests sit at the bottom of each file; `messy/tests/` has tests that run
every example and the `messy` program itself. Adding a valid program to
`examples/` gets it checked automatically. Adding one to `examples/errors/`
requires listing its expected message in `messy/tests/examples.rs` and
`examples/README.md`.

### Decisions so far

- `let x = e;` assigns: each process has one table of variables, with no
  block scoping, so `let i = i + 1;` inside a loop updates `i`.
- Integers are `i64`. A literal that doesn't fit is a parse error.
- Inputs (`-i`) are applied by the interpreter, which should reject inputs
  for processes that don't exist. Compiled programs will need to take their
  own inputs.

### Still open

- **Overflow at run time:** an error, or wrap around? The interpreter and the
  runtime must agree.
- **Unbound variables:** reject before running, or report at run time?
- **What `compile` produces:** a single `.rs` file, or a Cargo project that
  depends on `messy-runtime`.
- **Names that aren't valid Rust** (`match`, `main`, a lone `_`) need
  renaming in generated code.
- **Seeded randomness:** `rand`'s `StdRng` may change between `rand`
  versions; a named algorithm (e.g. `ChaCha8Rng`) replays the same on every
  version.

## Proposal

**Proposal PDF (latest build):**
https://github.com/hammerface/ecs240-project/blob/pdf/proposal.pdf

The PDF is rebuilt automatically by GitHub Actions on pushes to `main` that
touch `proposal/`, and stored on the `pdf` branch (which only ever holds that
one file). To build it locally: `cd proposal && latexmk -pdf proposal.tex`
