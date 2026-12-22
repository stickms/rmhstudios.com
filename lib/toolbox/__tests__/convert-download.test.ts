import { afterEach, describe, expect, it, vi } from 'vitest';
import { DownloadError, download, type LoadProgress } from '@/lib/toolbox/convert/download';

const bytes = (...n: number[]) => new Uint8Array(n);

/** A body that gives `parts`, then ends, breaks off, or never sends anything again. */
function body(parts: Uint8Array[], end: 'close' | 'drop' | 'stall', signal?: AbortSignal | null) {
  return new ReadableStream<Uint8Array>({
    start(controller) {
      signal?.addEventListener('abort', () => controller.error(new DOMException('aborted', 'AbortError')));
      for (const part of parts) controller.enqueue(part);
      if (end === 'close') controller.close();
    },
    pull(controller) {
      if (end === 'drop') controller.error(new TypeError('network error'));
    },
  });
}

function stubFetch(...replies: ((init: RequestInit) => Response | Promise<Response>)[]) {
  const mock = vi.fn((_url: string, init: RequestInit) => Promise.resolve().then(() => replies[Math.min(mock.mock.calls.length, replies.length) - 1]!(init)));
  vi.stubGlobal('fetch', mock);
  return mock;
}

const good = () => new Response(body([bytes(1, 2), bytes(3)], 'close'), { headers: { 'content-length': '3' } });
const offline = () => Promise.reject(new TypeError('Failed to fetch'));
const flat = (chunks: Uint8Array[]) => chunks.flatMap((c) => [...c]);
const quick = { retryDelays: [0, 0] };

afterEach(() => vi.unstubAllGlobals());

describe("downloading the converter's files", () => {
  it('starts again after a refused connection and after one that drops partway', async () => {
    const mock = stubFetch(offline, () => new Response(body([bytes(1)], 'drop')), good);
    expect(flat(await download('/core.wasm', quick))).toEqual([1, 2, 3]);
    expect(mock.mock.calls.map(([, init]) => init.cache)).toEqual(['default', 'reload', 'reload']);
  });

  it('starts again when nothing arrives for a while', async () => {
    const mock = stubFetch((init) => new Response(body([bytes(1)], 'stall', init.signal)), good);
    expect(flat(await download('/core.wasm', { ...quick, stallMs: 20 }))).toEqual([1, 2, 3]);
    expect(mock).toHaveBeenCalledTimes(2);
  });

  it('tries again after a server error, and gives up after the last try', async () => {
    const mock = stubFetch(() => new Response('busy', { status: 503 }));
    await expect(download('/core.wasm', quick)).rejects.toMatchObject({ reason: 'connection' });
    expect(mock).toHaveBeenCalledTimes(3);
  });

  it('does not ask again for a file the server no longer has', async () => {
    const mock = stubFetch(() => new Response('gone', { status: 404 }));
    await expect(download('/core.wasm', quick)).rejects.toMatchObject({ reason: 'missing' });
    expect(mock).toHaveBeenCalledTimes(1);
  });

  it('stops at once when cancelled, while downloading and while waiting to try again', async () => {
    for (const reply of [(init: RequestInit) => new Response(body([bytes(1)], 'stall', init.signal)), offline]) {
      const mock = stubFetch(reply);
      const cancel = new AbortController();
      const result = download('/core.wasm', { retryDelays: [60_000], signal: cancel.signal });
      setTimeout(() => cancel.abort(), 10);
      await expect(result).rejects.toEqual(new DownloadError('cancelled'));
      expect(mock).toHaveBeenCalledTimes(1);
    }
  });

  it('gives no total for a compressed response, whose length counts other bytes than the ones read', async () => {
    const last = async (headers: Record<string, string>) => {
      stubFetch(() => new Response(body([bytes(1, 2, 3)], 'close'), { headers }));
      let seen: LoadProgress | null = null;
      await download('/core.wasm', { onProgress: (p) => (seen = p) });
      return seen;
    };
    expect(await last({ 'content-length': '3' })).toEqual({ loaded: 3, total: 3 });
    expect(await last({ 'content-length': '1', 'content-encoding': 'gzip' })).toEqual({ loaded: 3, total: 0 });
  });
});
