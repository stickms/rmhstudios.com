import { readFileSync } from 'node:fs';
import path from 'node:path';
import { brotliCompressSync, constants as zlib } from 'node:zlib';
import { describe, expect, it } from 'vitest';
import {
  CORE_CRATE_DIR,
  CORE_MANIFEST_PATH,
  CORE_WASM_PATH,
  hashCoreSource,
  hashCoreWasm,
} from '../../../../scripts/mjify/core-hash.mjs';
import { ABI_VERSION, CORE_EXPORT_NAMES, type MjifyCoreExports } from '../abi';
import * as constants from '../constants';

const REBUILD = 'run pnpm mjify:wasm';
const MAX_RAW_BYTES = 150_000;
const MAX_BROTLI_BYTES = 60_000;

const bytes = readFileSync(CORE_WASM_PATH);
const manifest = JSON.parse(readFileSync(CORE_MANIFEST_PATH, 'utf8')) as {
  sourceSha256: string;
  wasmSha256: string;
  rustc: string;
  builtAt: string;
};
const module = new WebAssembly.Module(bytes);

describe('mjify core binary', () => {
  it('was built from the current source', () => {
    expect(manifest.sourceSha256, `core source changed: ${REBUILD}`).toBe(hashCoreSource());
  });

  it('is the binary the manifest describes', () => {
    expect(manifest.wasmSha256, `core binary changed: ${REBUILD}`).toBe(hashCoreWasm());
  });

  it('exports exactly the ABI and imports nothing', () => {
    const exported = WebAssembly.Module.exports(module)
      .map((entry) => entry.name)
      .sort();
    expect(exported, REBUILD).toEqual([...CORE_EXPORT_NAMES].sort());
    expect(WebAssembly.Module.imports(module)).toEqual([]);
  });

  it('reports the ABI version it was built for', () => {
    const exports = new WebAssembly.Instance(module, {}).exports as unknown as MjifyCoreExports;
    expect(exports.mj_abi_version(), REBUILD).toBe(ABI_VERSION);
  });

  it('stays within the size budget', () => {
    const brotli = brotliCompressSync(bytes, { params: { [zlib.BROTLI_PARAM_QUALITY]: zlib.BROTLI_MAX_QUALITY } });
    expect(bytes.length).toBeLessThanOrEqual(MAX_RAW_BYTES);
    expect(brotli.length).toBeLessThanOrEqual(MAX_BROTLI_BYTES);
  });

  it('repeats the shared constants of constants.ts', () => {
    const rust = readFileSync(path.join(CORE_CRATE_DIR, 'src/consts.rs'), 'utf8');
    const shared = constants as Record<string, unknown>;
    const evaluate = (expression: string) =>
      expression
        .split('*')
        .map((product) => product.split('/').map((term) => Number(term.replaceAll('_', '').trim())))
        .reduce((total, [first, ...divisors]) => total * divisors.reduce((acc, d) => acc / d, first!), 1);
    let compared = 0;
    for (const [, name, expression] of rust.matchAll(/^pub const (\w+): [\w:]+ = ([^;]+);/gm)) {
      const expected = shared[name!];
      if (typeof expected !== 'number') continue;
      expect(evaluate(expression!), `${name} in consts.rs`).toBeCloseTo(expected, 4);
      compared++;
    }
    expect(compared).toBeGreaterThan(20);
  });
});
