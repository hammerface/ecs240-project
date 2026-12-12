# Messy

A small message-passing language: processes share nothing and communicate
only by sending integer messages to each other's mailboxes. A Messy program
can be run with an interpreter, or compiled to Rust and run as a native
program with one thread per process.

```
process Ping {
    let n = 0;
    while (n < 3) {
        send(Pong, n);
        receive(n);
        print(n);
    }
    send(Pong, 0 - 1);
}

process Pong {
    receive(m);
    while (m != 0 - 1) {
        send(Ping, m + 1);
        receive(m);
    }
}
```

```
$ cargo run -q -- run examples/ping_pong.messy
1
2
3
```

## Requirements

Rust 1.86 or newer, with `cargo` and `rustc` on your `PATH`
(`rustup update` if Cargo says your toolchain is too old).

## Building

From the repository root:

```
cargo build
```

This builds the `messy` command (`target/debug/messy`) and the runtime library
used by compiled programs. The examples below use `cargo run -q --`, which
rebuilds first if needed; `./target/debug/messy` works the same way.

## Running a program with the interpreter

```
cargo run -q -- run examples/ping_pong.messy
cargo run -q -- run examples/proposal.messy -i input=5
cargo run -q -- run examples/dining_ordered.messy --scheduler random --seed 1
```

Options for `messy run`:

- `--scheduler round-robin` (the default): each process takes one step in turn.
- `--scheduler random`: processes run in a random order. Without `--seed`, it
  prints the seed it picked.
- `--seed <N>`: seed for the random scheduler; the same seed replays the same
  run.
- `-i NAME=VALUE`: start every process with variable `NAME` set to `VALUE`.
- `-i PROCESS.NAME=VALUE`: the same, for one process only. `-i` can be
  repeated.
- `--max-steps <N>`: stop after `N` steps, in case of an infinite loop
  (default 1,000,000).

Each `print` writes one integer per line. If every unfinished process is
waiting on an empty mailbox, the program stops with a deadlock error. Errors
(syntax errors, unknown processes, unbound variables, overflow, deadlock) go to
standard error, quoting the offending source line when there is one, and the
exit code is 1.

## Compiling a program

`scripts/build.sh` compiles a program to an executable in one step: it builds
the runtime, runs `messy compile`, and builds the generated Rust file with
`rustc`.

```
scripts/build.sh examples/proposal.messy -o /tmp/proposal
/tmp/proposal -i input=5
```

Without `-o`, the executable goes next to the source file, without `.messy`.
Compiled programs take the same `-i` inputs as `messy run`. Each process runs
on its own thread, so programs whose output depends on scheduling (such as
`examples/dining_ordered.messy`) may print lines in a different order from run
to run. Run-time errors in compiled programs are reported without a source
line.

## Other commands

- `messy check <file>` parses and checks a program without running it.
- `messy check --ast <file>` also prints the parsed syntax tree.
- `messy compile <file> [-o <out.rs>]` writes the generated Rust code only
  (default: the input path with `.rs`).

## Examples

`examples/` has ten programs, each starting with a comment that explains what
it shows; `examples/README.md` lists their expected output.
`examples/errors/` has programs that should be rejected.

## Tests

```
cargo test
```

This runs the unit tests, checks that every example is accepted and every
program in `examples/errors/` is rejected with the documented message, and
compiles every example to an executable, comparing its output with the
interpreter's and with the expected output.

## Repository layout

- `messy/`: the `messy` command: grammar (`src/grammar.lalrpop`), syntax tree,
  checker, interpreter (`src/interp.rs`) and code generator (`src/codegen.rs`).
- `messy-runtime/`: the library compiled programs link against (threads,
  mailboxes, deadlock detection).
- `examples/`: example programs.
- `scripts/build.sh`: compiles a Messy program to an executable.
- `report/`, `proposal/`: the project report and proposal (LaTeX).
