#!/usr/bin/env bash
# Records a trace from the TypeScript: web-rs/crates/source-bots/traces/run.sh <name> [file]. Needs `pnpm install`.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../../.." && pwd)
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
NODE_PATH="$root/node_modules" node "$here/build.mjs" "$here/$1.ts" "$out/$1.mjs"
mkdir -p "$here/../tests/fixtures"
node "$out/$1.mjs" "${2:-$here/../tests/fixtures/$1.json}"
