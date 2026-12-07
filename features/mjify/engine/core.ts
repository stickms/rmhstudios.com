/**
 * One instance of the MJify WASM core with typed-memory helpers. No DOM and no asset import: the worker and Node
 * tests load it too. Views are made from `memory.buffer` on every call because any call that allocates may grow
 * (and so replace) the buffer.
 */
import { ABI_VERSION, type MjifyCoreExports } from './abi';
import type { Core } from './types';

export async function instantiateCore(module: WebAssembly.Module): Promise<Core> {
  const instance = await WebAssembly.instantiate(module, {});
  const exports = instance.exports as unknown as MjifyCoreExports;
  const version = exports.mj_abi_version();
  if (version !== ABI_VERSION) {
    throw new Error(`mjify core ABI ${version} does not match ${ABI_VERSION}`);
  }
  return {
    exports,
    alloc(size) {
      return size > 0 ? exports.mj_alloc(size) : 0;
    },
    free(ptr, size) {
      if (ptr !== 0 && size > 0) exports.mj_free(ptr, size);
    },
    copyIn(bytes) {
      const length = bytes.byteLength;
      if (length === 0) return 0;
      const ptr = exports.mj_alloc(length);
      // Read the buffer only after the allocation: it may have grown.
      new Uint8Array(exports.memory.buffer, ptr, length).set(new Uint8Array(bytes.buffer, bytes.byteOffset, length));
      return ptr;
    },
    u8: (ptr, length) => new Uint8Array(exports.memory.buffer, ptr, length),
    u32: (ptr, length) => new Uint32Array(exports.memory.buffer, ptr, length),
    f32: (ptr, length) => new Float32Array(exports.memory.buffer, ptr, length),
  };
}
