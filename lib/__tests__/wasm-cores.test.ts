// @vitest-environment node
/** The committed WebAssembly of each Rust core is what its source builds (docs/rust-wasm.md). */
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { CORES, hashSource, hashWasm } from '../../scripts/wasm/cores.mjs';

describe.each(Object.entries(CORES))('the %s core', (name, core) => {
  it('was built from the source beside it', () => {
    const { sourceSha256, wasmSha256 } = JSON.parse(readFileSync(core.manifestPath, 'utf8'));
    expect({ sourceSha256: hashSource(core), wasmSha256: hashWasm(core) }, `run pnpm ${name}:wasm`).toEqual({
      sourceSha256,
      wasmSha256,
    });
  });
});
