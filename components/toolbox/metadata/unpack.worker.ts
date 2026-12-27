import wasmURL from 'libarchive.js/src/webworker/wasm-gen/libarchive.wasm?url';
import { loadLibarchive } from '@/lib/toolbox/metadata/libarchive';
import { MetadataError, type MetadataFailure } from '@/lib/toolbox/metadata/types';
import { unpack } from '@/lib/toolbox/metadata/unpack';

export type FromUnpacker = { path: string; data: ArrayBuffer } | { done: true } | { failed: MetadataFailure | 'unknown' };

const post = (message: FromUnpacker, transfer: Transferable[] = []) => (self as unknown as Worker).postMessage(message, transfer);

self.onmessage = async (event: MessageEvent<Blob>) => {
  try {
    const [wasm, archive] = await Promise.all([fetch(wasmURL), event.data.arrayBuffer()]);
    if (!wasm.ok) throw new Error(`libarchive: HTTP ${wasm.status}`);
    const lib = await loadLibarchive(await wasm.arrayBuffer());
    unpack(lib, new Uint8Array(archive), (path, data) => post({ path, data: data.buffer }, [data.buffer]));
    post({ done: true });
  } catch (e) {
    post({ failed: e instanceof MetadataError ? e.reason : 'unknown' });
  }
};
