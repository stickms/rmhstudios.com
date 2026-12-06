// Records the hashes of the mjify-core source and of the binary just built, next to the binary
// (design: docs/superpowers/specs/2026-12-06-mjify-design.md, 4.1). Run by scripts/mjify/build-wasm.sh.
/* eslint-disable no-console -- CLI script: the path it wrote is its output */
import { execFileSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { CORE_MANIFEST_PATH, hashCoreSource, hashCoreWasm } from './core-hash.mjs';

const manifest = {
  sourceSha256: hashCoreSource(),
  wasmSha256: hashCoreWasm(),
  rustc: execFileSync('rustc', ['--version'], { encoding: 'utf8' }).trim(),
  builtAt: new Date().toISOString(),
};

writeFileSync(CORE_MANIFEST_PATH, `${JSON.stringify(manifest, null, 2)}\n`);
console.log(`mjify core manifest written: ${CORE_MANIFEST_PATH}`);
