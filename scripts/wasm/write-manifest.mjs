// Records the hashes of a core's source and of the binary just built, next to the binary. Run by scripts/wasm/build.sh.
/* eslint-disable no-console -- CLI script: the path it wrote is its output */
import { execFileSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { CORES, hashSource, hashWasm } from './cores.mjs';

const core = CORES[process.argv[2]];
const manifest = {
  sourceSha256: hashSource(core),
  wasmSha256: hashWasm(core),
  rustc: execFileSync('rustc', ['--version'], { encoding: 'utf8' }).trim(),
  builtAt: new Date().toISOString(),
};

writeFileSync(core.manifestPath, `${JSON.stringify(manifest, null, 2)}\n`);
console.log(`manifest written: ${core.manifestPath}`);
