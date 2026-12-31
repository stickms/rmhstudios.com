#!/usr/bin/env bash
# Records a trace from the TypeScript: web-rs/crates/cs-client/traces/run.sh <name>. Needs `pnpm install`.
# OUT=<file> writes somewhere else than tests/fixtures.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../../.." && pwd)
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
NODE_PATH="$root/node_modules" "$root/node_modules/.bin/esbuild" "$here/$1.ts" --bundle --platform=node --format=esm --alias:@="$root" --log-level=warning --outfile="$out/$1.mjs"
node "$out/$1.mjs" "${OUT:-$here/../tests/fixtures/$1.json}"
