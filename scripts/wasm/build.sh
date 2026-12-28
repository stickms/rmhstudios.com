#!/usr/bin/env bash
# build.sh <name>: rebuild one of the cores in scripts/wasm/cores.mjs, its .wasm and its manifest. Needs a Rust
# toolchain and `rustup target add wasm32-unknown-unknown`. The tests run first so a broken core never lands as a binary.
set -euo pipefail

NAME="${1:?usage: scripts/wasm/build.sh <name>}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
{ read -r CRATE; read -r OUT; } < <(node -e '
  import("./scripts/wasm/cores.mjs").then(({ CORES }) => {
    const core = CORES[process.argv[1]];
    if (!core) throw new Error(`no core named ${process.argv[1]}: ${Object.keys(CORES).join(", ")}`);
    process.stdout.write(`${core.crateDir}\n${core.wasmPath}\n`);
  });' "$NAME")

# Panic locations and dependency paths are embedded in the binary; remap them so a rebuild on another machine
# produces the same bytes.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$ROOT=. --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"

cd "$CRATE"
cargo test --release --locked
# A crate that wants more than the baseline instruction set says so in its Cargo.toml.
FEATURE="$(sed -n 's/^target-feature = "\(.*\)"$/\1/p' Cargo.toml)"
[ -z "$FEATURE" ] || RUSTFLAGS+=" -C target-feature=$FEATURE"
cargo build --release --locked --target wasm32-unknown-unknown

mkdir -p "$(dirname "$OUT")"
cp "target/wasm32-unknown-unknown/release/$(basename "$OUT")" "$OUT"

cd "$ROOT"
node scripts/wasm/write-manifest.mjs "$NAME"
