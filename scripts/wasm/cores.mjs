// The Rust cores the site ships as WebAssembly, and the one definition of "a core's source" for the freshness gate.
// `scripts/wasm/build.sh <name>` builds one and records these hashes in the manifest beside its binary; the core's own
// test recomputes them, so a source edit without a rebuild fails. (docs/rust-wasm.md)
import { createHash } from 'node:crypto';
import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.join(path.dirname(fileURLToPath(import.meta.url)), '../..');

/** @param {string} crate @param {string} out @param {string} file */
const core = (crate, out, file) => ({
  crateDir: path.join(ROOT, crate),
  wasmPath: path.join(ROOT, out, `${file}.wasm`),
  manifestPath: path.join(ROOT, out, `${file}.manifest.json`),
});

export const CORES = {
  mjify: core('features/mjify/core', 'features/mjify/engine/wasm', 'mjify_core'),
  fly: core('lib/adaptive-intelligence/fly/core', 'lib/adaptive-intelligence/fly/wasm', 'fly_core'),
  paint: core('lib/tf2-loadout/paint-core', 'lib/tf2-loadout/wasm', 'paint_core'),
};

/** Cargo.toml, Cargo.lock and every file under src/, as POSIX paths relative to the crate, sorted by code unit. */
function sourceFiles(crateDir) {
  const files = ['Cargo.toml', 'Cargo.lock'];
  const walk = (relative) => {
    for (const entry of readdirSync(path.join(crateDir, relative), { withFileTypes: true })) {
      const child = `${relative}/${entry.name}`;
      if (entry.isDirectory()) walk(child);
      else files.push(child);
    }
  };
  walk('src');
  return files.sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
}

/** sha256 over, for each source file in order: its path, a NUL, its bytes, a NUL. */
export function hashSource({ crateDir }) {
  const hash = createHash('sha256');
  for (const file of sourceFiles(crateDir)) {
    hash.update(file);
    hash.update('\0');
    hash.update(readFileSync(path.join(crateDir, file)));
    hash.update('\0');
  }
  return hash.digest('hex');
}

export function hashWasm({ wasmPath }) {
  return createHash('sha256').update(readFileSync(wasmPath)).digest('hex');
}
