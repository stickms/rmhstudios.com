/**
 * Fetching the converter's own files (the ffmpeg.wasm core is about 10 MB over the wire). A phone on a weak connection
 * drops a request that long often enough that one try is not enough, and the server answers no range requests, so a
 * dropped or stalled download is started again, a few times, before the visitor is told about it.
 */

export type DownloadFailure =
  /** The connection failed every time. */
  | 'connection'
  /** The server no longer has the file: the page is older than the site's current build. */
  | 'missing'
  | 'cancelled';

export class DownloadError extends Error {
  constructor(
    readonly reason: DownloadFailure,
    detail = '',
  ) {
    super(detail ? `${reason}: ${detail}` : reason);
  }
}

export interface LoadProgress {
  loaded: number;
  /** 0 when the size is not known. */
  total: number;
}

export interface DownloadOptions {
  onProgress?: (p: LoadProgress) => void;
  signal?: AbortSignal;
  /** The wait before each further try, in ms; its length is the number of further tries. */
  retryDelays?: readonly number[];
  /** Give up on a try when nothing has arrived for this long, in ms. */
  stallMs?: number;
}

export const RETRY_DELAYS_MS = [500, 2000, 5000];
export const STALL_MS = 30_000;

/** Resolves after `ms`, or as soon as `signal` aborts. */
function pause(ms: number, signal?: AbortSignal): Promise<void> {
  return new Promise((resolve) => {
    if (signal?.aborted) return resolve();
    const done = () => {
      clearTimeout(timer);
      signal?.removeEventListener('abort', done);
      resolve();
    };
    const timer = setTimeout(done, ms);
    signal?.addEventListener('abort', done);
  });
}

async function attemptDownload(url: string, again: boolean, opts: DownloadOptions): Promise<Uint8Array[]> {
  const { onProgress, signal, stallMs = STALL_MS } = opts;
  const attempt = new AbortController();
  const abort = () => attempt.abort();
  signal?.addEventListener('abort', abort);
  let timer = setTimeout(abort, stallMs);
  try {
    // A further try skips the browser's cache, in case what it kept is the problem.
    const res = await fetch(url, { signal: attempt.signal, cache: again ? 'reload' : 'default' });
    if (res.status === 404 || res.status === 410) throw new DownloadError('missing', String(res.status));
    if (!res.ok || !res.body) throw new Error(`HTTP ${res.status}`);
    // The length of a compressed response counts compressed bytes, and the reader below counts the unpacked ones.
    const total = res.headers.get('content-encoding') ? 0 : Number(res.headers.get('content-length')) || 0;
    const reader = res.body.getReader();
    const chunks: Uint8Array[] = [];
    let loaded = 0;
    for (;;) {
      const { done, value } = await reader.read();
      if (done) return chunks;
      clearTimeout(timer);
      timer = setTimeout(abort, stallMs);
      chunks.push(value);
      loaded += value.length;
      onProgress?.({ loaded, total });
    }
  } finally {
    clearTimeout(timer);
    signal?.removeEventListener('abort', abort);
  }
}

/** The file at `url` in pieces, or a {@link DownloadError}. */
export async function download(url: string, opts: DownloadOptions = {}): Promise<Uint8Array[]> {
  const { signal, retryDelays = RETRY_DELAYS_MS } = opts;
  for (let attempt = 0; ; attempt++) {
    if (signal?.aborted) throw new DownloadError('cancelled');
    try {
      return await attemptDownload(url, attempt > 0, opts);
    } catch (err) {
      if (signal?.aborted) throw new DownloadError('cancelled');
      if (err instanceof DownloadError) throw err;
      const delay = retryDelays[attempt];
      if (delay === undefined) throw new DownloadError('connection', String(err));
      await pause(delay, signal);
    }
  }
}
