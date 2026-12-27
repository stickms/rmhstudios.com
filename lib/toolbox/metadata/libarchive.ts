/** Starts the libarchive that libarchive.js ships, without that package's own worker and wrapper. */
import make from 'libarchive.js/src/webworker/wasm-gen/libarchive.js';
import type { Libarchive } from './unpack';

export const loadLibarchive = async (wasmBinary: ArrayBuffer | Uint8Array): Promise<Libarchive> => (await make({ wasmBinary })) as Libarchive;
