import { gzipSync } from 'node:zlib';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const store = vi.hoisted(() => ({
  objects: new Map<string, Buffer>(),
  getObject: vi.fn(),
  getObjectRange: vi.fn(),
  getObjectStream: vi.fn(),
  row: { format: 'pdf', pdfKey: 'library/x.pdf', sizeBytes: 1000, hidden: false } as {
    format: string;
    pdfKey: string;
    sizeBytes?: number;
    hidden: boolean;
  } | null,
}));

vi.mock('@/lib/db.server', () => ({
  db: { libraryDocument: { findUnique: async () => store.row } },
}));
vi.mock('@/lib/storage/s3.server', () => ({
  getObject: store.getObject,
  getObjectRange: store.getObjectRange,
  getObjectStream: store.getObjectStream,
}));

import { Route } from '../../app/routes/api/library/file/$id';

type Handler = (ctx: { params: { id: string }; request: Request }) => Promise<Response>;
const GET = (Route.options as unknown as { server: { handlers: { GET: Handler } } }).server.handlers.GET;
const ask = (id: string, range?: string) =>
  GET({ params: { id }, request: new Request('http://x/api/library/file/' + id, { headers: range ? { range } : {} }) });

const plain = Buffer.from('%PDF-' + 'a'.repeat(995));

beforeEach(() => {
  store.row = { format: 'pdf', pdfKey: 'library/x.pdf', sizeBytes: 1000, hidden: false };
  store.objects.clear();
  store.getObject.mockReset();
  store.getObjectRange.mockReset();
  store.getObjectStream.mockReset();
  store.getObjectStream.mockImplementation(async (key: string) => {
    const body = store.objects.get(key);
    if (!body) return null;
    return {
      body: new Response(new Uint8Array(body)).body,
      contentType: 'application/pdf',
      contentLength: body.length,
    };
  });
  store.getObject.mockImplementation(async (key: string) => {
    const body = store.objects.get(key);
    return body ? { body, contentType: 'application/pdf' } : null;
  });
  store.getObjectRange.mockImplementation(async (key: string, start: number, end: number) => {
    const body = store.objects.get(key);
    if (!body || start >= body.length) return null;
    const last = Math.min(end, body.length - 1);
    return {
      body: body.subarray(start, last + 1),
      contentType: 'application/pdf',
      start,
      end: last,
      total: body.length,
    };
  });
});

describe('/api/library/file/$id ranges', () => {
  it('asks the store for only the requested bytes of a plain book', async () => {
    store.objects.set('library/x.pdf', plain);
    const res = await ask('plain1', 'bytes=10-19');
    expect(res.status).toBe(206);
    expect(res.headers.get('content-range')).toBe('bytes 10-19/1000');
    expect(Buffer.from(await res.arrayBuffer()).equals(plain.subarray(10, 20))).toBe(true);
    expect(store.getObject).not.toHaveBeenCalled();
  });

  it('answers a suffix range from the end of the book', async () => {
    store.objects.set('library/x.pdf', plain);
    const res = await ask('plain2', 'bytes=-8');
    expect(res.status).toBe(206);
    expect(res.headers.get('content-range')).toBe('bytes 992-999/1000');
  });

  it('refuses a range past the end', async () => {
    store.objects.set('library/x.pdf', plain);
    const res = await ask('plain3', 'bytes=5000-5100');
    expect(res.status).toBe(416);
  });

  it('inflates a gzipped book once and slices later ranges from memory', async () => {
    store.objects.set('library/x.pdf', gzipSync(plain));
    const first = await ask('gz1', 'bytes=0-9');
    expect(first.status).toBe(206);
    expect(first.headers.get('content-range')).toBe('bytes 0-9/1000');
    const second = await ask('gz1', 'bytes=500-509');
    expect(Buffer.from(await second.arrayBuffer()).equals(plain.subarray(500, 510))).toBe(true);
    expect(store.getObject).toHaveBeenCalledTimes(1);
  });

  it('is a 404 when the book is missing', async () => {
    expect((await ask('gone', 'bytes=0-9')).status).toBe(404);
    expect((await ask('gone2')).status).toBe(404);
  });

  it('is a 404 for a hidden book, though its bytes are still stored', async () => {
    store.objects.set('library/x.pdf', plain);
    store.row = { format: 'pdf', pdfKey: 'library/x.pdf', hidden: true };
    expect((await ask('hidden1')).status).toBe(404);
    expect((await ask('hidden1', 'bytes=0-9')).status).toBe(404);
    expect(store.getObject).not.toHaveBeenCalled();
    expect(store.getObjectRange).not.toHaveBeenCalled();
  });

  it('is a 404 for a book whose row is gone, though its bytes are still stored', async () => {
    store.objects.set('library/x.pdf', plain);
    store.row = null;
    expect((await ask('deleted1')).status).toBe(404);
    expect(store.getObject).not.toHaveBeenCalled();
  });

  it('does not let a hidden book be served from the in-memory copy', async () => {
    store.objects.set('library/x.pdf', gzipSync(plain));
    expect((await ask('gz-hide', 'bytes=0-9')).status).toBe(206);
    store.row = { format: 'pdf', pdfKey: 'library/x.pdf', hidden: true };
    expect((await ask('gz-hide', 'bytes=0-9')).status).toBe(404);
  });

  it('is not cached as immutable, so a takedown reaches caches', async () => {
    store.objects.set('library/x.pdf', plain);
    const res = await ask('cc1');
    expect(res.headers.get('cache-control')).not.toContain('immutable');
  });
});

describe('/api/library/file/$id whole-file reads', () => {
  it('streams a plain book on a plain GET instead of buffering the whole object', async () => {
    store.objects.set('library/x.pdf', plain);
    const res = await ask('stream1');
    expect(res.status).toBe(200);
    expect(res.headers.get('content-length')).toBe('1000');
    expect(Buffer.from(await res.arrayBuffer()).equals(plain)).toBe(true);
    expect(store.getObjectStream).toHaveBeenCalledWith('library/x.pdf');
    expect(store.getObject).not.toHaveBeenCalled();
  });

  it('refuses a stored gzip that inflates past every legitimate size, and never serves its raw bytes', async () => {
    // Inflates to 80 MB: past the row's sizeBytes (1000) and the 64 MB admin ceiling.
    store.objects.set('library/x.pdf', gzipSync(Buffer.alloc(80 * 1024 * 1024)));
    const res = await ask('bomb1');
    expect(res.status).toBe(500);
    expect(res.headers.get('cache-control')).toBeNull();
    const again = await ask('bomb1', 'bytes=0-9');
    expect(again.status).toBe(500);
  });
});
