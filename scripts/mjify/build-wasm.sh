#!/usr/bin/env bash
# Rebuild features/mjify/engine/wasm/mjify_core.wasm and its manifest from features/mjify/core (design 4.1).
# The tests run first so a broken core never lands as a binary.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
CRATE="$ROOT/features/mjify/core"
OUT="$ROOT/features/mjify/engine/wasm"

# Panic locations and dependency paths are embedded in the binary; remap them so a rebuild on another machine
# produces the same bytes.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$ROOT=. --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"

cd "$CRATE"
cargo test --release --locked
cargo build --release --locked --target wasm32-unknown-unknown

mkdir -p "$OUT"
cp target/wasm32-unknown-unknown/release/mjify_core.wasm "$OUT/mjify_core.wasm"

cd "$ROOT"
node scripts/mjify/write-manifest.mjs
