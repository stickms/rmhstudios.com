#!/usr/bin/env bash
# Records the match host's trace from the TypeScript (tests/fixtures/host.json). Needs `pnpm install`
# (or ESBUILD=/path/to/esbuild and NODE_PATH).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../../.." && pwd)
esbuild=${ESBUILD:-$root/node_modules/.bin/esbuild}
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
NODE_PATH=${NODE_PATH:-$root/node_modules} "$esbuild" "$here/host.ts" --bundle --platform=node --format=esm --alias:@="$root" --log-level=warning --outfile="$out/host.mjs"
mkdir -p "$here/../tests/fixtures"
node "$out/host.mjs" "$here/../tests/fixtures/host.json"
