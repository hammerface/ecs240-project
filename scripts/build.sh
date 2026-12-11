#!/usr/bin/env bash
# Compiles a Messy program to a native executable in one step:
# builds `messy` and `messy-runtime`, translates the program to Rust with
# `messy compile`, then builds the Rust file against the runtime with rustc.
#
# Usage: scripts/build.sh <file.messy> [-o <executable>]
#
# The executable defaults to the input path without `.messy`, and the
# generated Rust is kept next to it with a `.rs` extension. Run the result
# like any program, passing inputs with `-i`:
#
#   scripts/build.sh examples/proposal.messy
#   ./examples/proposal -i input=5

set -euo pipefail

usage() {
    echo "usage: $0 <file.messy> [-o <executable>]" >&2
    exit 2
}

[[ $# -ge 1 ]] || usage
src=$1
shift
exe=${src%.messy}
if [[ $# -gt 0 ]]; then
    [[ $# -eq 2 && $1 == "-o" ]] || usage
    exe=$2
fi
[[ -f $src ]] || { echo "error: no such file: $src" >&2; exit 1; }
[[ $exe != "$src" ]] || { echo "error: output would overwrite $src" >&2; exit 1; }

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
target=${CARGO_TARGET_DIR:-$root/target}/debug

cargo build --quiet --manifest-path "$root/Cargo.toml" -p messy -p messy-runtime
"$target/messy" compile "$src" -o "$exe.rs"
rustc --edition 2024 "$exe.rs" -o "$exe" \
    --extern "messy_runtime=$target/libmessy_runtime.rlib" \
    -L "dependency=$target/deps"
echo "built $exe" >&2
