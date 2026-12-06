// The one definition of "the mjify-core source" for the freshness gate (design:
// docs/superpowers/specs/2026-12-06-mjify-design.md, 4.1). `scripts/mjify/build-wasm.sh` records these hashes in
// features/mjify/engine/wasm/mjify_core.manifest.json and features/mjify/engine/__tests__/core-freshness.test.ts recomputes
// them, so a source edit without a rebuild fails the test.
import { createHash } from 'node:crypto';
import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.join(path.dirname(fileURLToPath(import.meta.url)), '../..');
export const CORE_CRATE_DIR = path.join(ROOT, 'features/mjify/core');
export const CORE_WASM_PATH = path.join(ROOT, 'features/mjify/engine/wasm/mjify_core.wasm');
export const CORE_MANIFEST_PATH = path.join(ROOT, 'features/mjify/engine/wasm/mjify_core.manifest.json');

/** Cargo.toml, Cargo.lock and every file under src/, as POSIX paths relative to the crate, sorted by code unit. */
export function coreSourceFiles() {
  const files = ['Cargo.toml', 'Cargo.lock'];
  const walk = (relative) => {
    for (const entry of readdirSync(path.join(CORE_CRATE_DIR, relative), { withFileTypes: true })) {
      const child = `${relative}/${entry.name}`;
      if (entry.isDirectory()) walk(child);
      else files.push(child);
    }
  };
  walk('src');
  return files.sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
}

/** sha256 over, for each source file in order: its path, a NUL, its bytes, a NUL. */
export function hashCoreSource() {
  const hash = createHash('sha256');
  for (const file of coreSourceFiles()) {
    hash.update(file);
    hash.update('\0');
    hash.update(readFileSync(path.join(CORE_CRATE_DIR, file)));
    hash.update('\0');
  }
  return hash.digest('hex');
}

export function hashCoreWasm() {
  return createHash('sha256').update(readFileSync(CORE_WASM_PATH)).digest('hex');
}
