#!/usr/bin/env bash
# Records a trace from the TypeScript: web-rs/crates/source-sim/traces/run.sh <name>. Needs `pnpm install`
# (or ESBUILD=/path/to/esbuild).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../../.." && pwd)
esbuild=${ESBUILD:-$root/node_modules/.bin/esbuild}
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
NODE_PATH=${NODE_PATH:-$root/node_modules} "$esbuild" "$here/$1.ts" --bundle --platform=node --format=esm --alias:@="$root" --log-level=warning --outfile="$out/$1.mjs"
mkdir -p "$here/../tests/fixtures"
node "$out/$1.mjs" "$here/../tests/fixtures/$1.json" "$here/../src/net/schema_tables.rs"
