import { gunzipSync } from 'fflate';
import * as ort from 'onnxruntime-web/wasm';
import runtimeURL from 'onnxruntime-web/ort-wasm-simd-threaded.wasm?url';
import tesseractURL from 'tesseract.js-core/tesseract-core-simd-lstm.wasm?url';
import { DownloadError, download } from '@/lib/toolbox/convert/download';
import type { OcrModel } from '@/lib/toolbox/ocr';
import { loadTesseract } from '@/lib/toolbox/ocr-core';
import { networkReader, readText, type LineReader, type Network, type OcrResult, type Pixels } from '@/lib/toolbox/ocr-engine';
import { arabicReader } from '@/lib/toolbox/ocr-tesseract';
import { ARABIC, FINDER, NETWORKS } from './model-data';

export interface ToReader {
  pixels: Pixels;
  model: OcrModel;
}
export type FromReader =
  /** Bytes fetched so far, of what this picture needs and was not here yet. */
  { downloaded: number } | { progress: number } | OcrResult | { failed: 'connection' | 'missing' | 'memory' | 'start'; detail: string };

const post = (message: FromReader) => (self as unknown as Worker).postMessage(message);

/** Kept between pictures. */
let find: Network | null = null;
const readers = new Map<OcrModel, LineReader>();

function joined(chunks: readonly Uint8Array[]): Uint8Array<ArrayBuffer> {
  const out = new Uint8Array(chunks.reduce((n, c) => n + c.length, 0));
  let at = 0;
  for (const chunk of chunks) {
    out.set(chunk, at);
    at += chunk.length;
  }
  return out;
}

async function start(model: Uint8Array): Promise<Network> {
  const session = await ort.InferenceSession.create(model, { executionProviders: ['wasm'], logSeverityLevel: 3 });
  const [input, output] = [session.inputNames[0]!, session.outputNames[0]!];
  return async (data, shape) => {
    const { [output]: out } = await session.run({ [input]: new ort.Tensor('float32', data, shape) });
    return { data: out!.data as Float32Array, dims: out!.dims };
  };
}

async function prepare(model: OcrModel): Promise<{ find: Network; read: LineReader }> {
  const loaded = new Map<string, number>();
  const get = async (url: string) =>
    joined(
      await download(url, {
        onProgress: (p) => {
          loaded.set(url, p.loaded);
          post({ downloaded: [...loaded.values()].reduce((a, b) => a + b, 0) });
        },
      }),
    );
  // A server may send a .gz as a compressed response, which the browser has then unpacked.
  const unpacked = async (url: string) => {
    const file = await get(url);
    return file[0] === 0x1f && file[1] === 0x8b ? gunzipSync(file) : file;
  };
  const files = async () => {
    if (readers.has(model)) return null;
    if (model === 'arabic') {
      const [wasmBinary, ara, eng] = await Promise.all([get(tesseractURL), unpacked(ARABIC.ara), unpacked(ARABIC.eng)]);
      return async () => arabicReader(await loadTesseract({ wasmBinary }), { ara, eng });
    }
    const [network, alphabet] = await Promise.all([get(NETWORKS[model].network), get(NETWORKS[model].alphabet)]);
    return async () => networkReader(await start(network), JSON.parse(new TextDecoder().decode(alphabet)) as string[]);
  };
  const [runtime, finder, reader] = await Promise.all([find ? null : get(runtimeURL), find ? null : get(FINDER), files()]);
  if (runtime && finder) {
    ort.env.wasm.wasmBinary = runtime;
    // Threads need cross-origin isolation, which the site does not set.
    ort.env.wasm.numThreads = 1;
    find = await start(finder);
  }
  if (reader) readers.set(model, await reader());
  return { find: find!, read: readers.get(model)! };
}

self.onmessage = async ({ data }: MessageEvent<ToReader>) => {
  try {
    const ready = await prepare(data.model);
    post({ progress: 0 });
    post(await readText(ready.find, ready.read, data.pixels, (progress) => post({ progress })));
  } catch (e) {
    const detail = String(e);
    if (e instanceof DownloadError) post({ failed: e.reason === 'missing' ? 'missing' : 'connection', detail });
    else post({ failed: /memory|allocat|OOM/i.test(detail) ? 'memory' : 'start', detail });
  }
};
