/**
 * The Demucs network in the browser: fetch the 180 MB htdemucs ONNX file from our own origin (the VPS keeps it:
 * `deploy/ensure-demucs-model.sh`, served at `/vendor/demucs/`), keep it in Cache Storage so it downloads once,
 * check its sha256, and run it with onnxruntime-web (WebGPU when the browser has it, else WASM). Client only.
 * `separate.ts` does everything around the network; this file only feeds it a `SegmentRunner`.
 */
import { orFallback } from '@/lib/errors/settle';
import { DEMUCS, type SegmentRunner } from './separate';

/** Pinned with `deploy/ensure-demucs-model.sh`: the file name carries the first 12 hex digits of the checksum. */
export const DEMUCS_MODEL = {
  sha256: 'e5e425c17683f163a472462eb5f5a4ffcd11c31858d57fbd0833b012d8b88077',
  bytes: 180534758,
  url: '/vendor/demucs/htdemucs.e5e425c17683.onnx',
} as const;

const CACHE = 'rmhmusic-demucs-1';

/** Whether this device can plausibly run it: a modern browser, WebAssembly, and enough memory for a 180 MB model. */
export function demucsSupported(): boolean {
  if (typeof WebAssembly === 'undefined' || typeof caches === 'undefined') return false;
  const memory = (navigator as Navigator & { deviceMemory?: number }).deviceMemory;
  return memory === undefined || memory >= 4;
}

/** Whether the server has the model file right now (the VPS download may not have happened or been served yet). */
export async function demucsAvailable(signal?: AbortSignal): Promise<boolean> {
  try {
    const res = await fetch(DEMUCS_MODEL.url, { method: 'HEAD', signal });
    // The length is not compared: a proxy may compress it. The download is checked against the pinned sha256.
    return res.ok && !(res.headers.get('content-type') ?? '').includes('text/html');
  } catch {
    return false;
  }
}

function hex(buffer: ArrayBuffer): string {
  return Array.from(new Uint8Array(buffer), (b) => b.toString(16).padStart(2, '0')).join('');
}

/** The model bytes, from Cache Storage or the network (with progress), verified against the pinned checksum. */
export async function fetchModel(opts: { onProgress?: (fraction: number) => void; signal?: AbortSignal } = {}) {
  const cache = await caches.open(CACHE);
  const hit = await cache.match(DEMUCS_MODEL.url);
  if (hit) {
    const bytes = await hit.arrayBuffer();
    if (bytes.byteLength === DEMUCS_MODEL.bytes) return new Uint8Array(bytes);
    await cache.delete(DEMUCS_MODEL.url);
  }
  const res = await fetch(DEMUCS_MODEL.url, { signal: opts.signal });
  if (!res.ok || !res.body) throw new Error('model-unavailable');
  const reader = res.body.getReader();
  const chunks: Uint8Array[] = [];
  let got = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    chunks.push(value);
    got += value.length;
    opts.onProgress?.(Math.min(1, got / DEMUCS_MODEL.bytes));
  }
  const blob = new Blob(chunks as BlobPart[]);
  const bytes = await blob.arrayBuffer();
  if (
    bytes.byteLength !== DEMUCS_MODEL.bytes ||
    hex(await crypto.subtle.digest('SHA-256', bytes)) !== DEMUCS_MODEL.sha256
  ) {
    throw new Error('model-corrupt');
  }
  // A full quota only means it downloads again next time.
  await orFallback(
    cache.put(DEMUCS_MODEL.url, new Response(blob, { headers: { 'content-type': 'application/octet-stream' } })),
    undefined,
    { source: 'rmhmusic:demucs-cache' },
  );
  return new Uint8Array(bytes);
}

/** Load the model and return the runner `separate()` takes. */
export async function loadDemucs(
  opts: { onDownload?: (fraction: number) => void; signal?: AbortSignal } = {},
): Promise<{ run: SegmentRunner; backend: 'webgpu' | 'wasm'; dispose: () => Promise<void> }> {
  const bytes = await fetchModel({ onProgress: opts.onDownload, signal: opts.signal });
  const gpu = typeof navigator !== 'undefined' && 'gpu' in navigator;
  // Two builds, each resolving its own wasm through Vite (a hashed build asset, nothing heavy in git): the WebGPU
  // one for browsers that have it, the plain WASM one otherwise. Forcing another build's wasm file breaks it.
  const ort = gpu ? await import('onnxruntime-web/webgpu') : await import('onnxruntime-web/wasm');
  // Threads need cross-origin isolation, which the site does not set.
  ort.env.wasm.numThreads = typeof crossOriginIsolated !== 'undefined' && crossOriginIsolated ? 4 : 1;

  let session: Awaited<ReturnType<typeof ort.InferenceSession.create>>;
  let backend: 'webgpu' | 'wasm' = gpu ? 'webgpu' : 'wasm';
  try {
    session = await ort.InferenceSession.create(bytes, { executionProviders: gpu ? ['webgpu', 'wasm'] : ['wasm'] });
  } catch (err) {
    if (!gpu) throw err;
    backend = 'wasm';
    session = await ort.InferenceSession.create(bytes, { executionProviders: ['wasm'] });
  }

  const run: SegmentRunner = async ({ waveform, spec }) => {
    const inputs = {
      [session.inputNames[0]!]: new ort.Tensor('float32', waveform, [1, 2, DEMUCS.segment]),
      [session.inputNames[1]!]: new ort.Tensor('float32', spec, [1, 4, DEMUCS.bins, DEMUCS.frames]),
    };
    const out = await session.run(inputs);
    let freq: Float32Array | null = null;
    let time: Float32Array | null = null;
    for (const name of session.outputNames) {
      const tensor = out[name]!;
      if (tensor.dims.length === 5) freq = tensor.data as Float32Array;
      else if (tensor.dims.length === 4) time = tensor.data as Float32Array;
    }
    if (!freq || !time) throw new Error('model-shape');
    // The data is copied out before the tensors are released.
    const result = { freq: Float32Array.from(freq), time: Float32Array.from(time) };
    for (const name of session.outputNames) out[name]?.dispose();
    return result;
  };
  return { run, backend, dispose: () => session.release() };
}
