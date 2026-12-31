#!/usr/bin/env bash
# Records a trace from the TypeScript: web-rs/crates/source-sp/traces/run.sh <name> [file]. `RUNS=40` in the
# environment records more than is kept, to a file outside the repository that the test reads through SP_FIXTURE_<NAME>.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../../.." && pwd)
esbuild=${ESBUILD:-$root/node_modules/.bin/esbuild}
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
NODE_PATH=${NODE_PATH:-$root/node_modules} "$esbuild" "$here/$1.ts" --bundle --platform=node --format=esm --alias:@="$root" --log-level=warning --outfile="$out/$1.mjs"
node "$out/$1.mjs" "${2:-$here/../tests/fixtures/$1.json}"
