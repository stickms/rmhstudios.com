/**
 * The research reader's PDF routes, end to end through the wrapper with storage and the sources replaced: the file
 * route's Range answers and headers, the 404 when there is nothing to serve, a copy the prune deleted fetched again,
 * and the prepare route's two answers.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('@/lib/auth', () => ({ auth: { api: { getSession: vi.fn(async () => null) } } }));

vi.mock('@/lib/ssrf-guard.server', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/lib/ssrf-guard.server')>();
  return { ...actual, safeFetch: vi.fn() };
});

const stored = vi.hoisted(() => new Map<string, Buffer>());

vi.mock('@/lib/storage/s3.server', () => ({
  getObject: vi.fn(async () => null),
  getObjectSize: vi.fn(async (key: string) => stored.get(key)?.length ?? null),
  putObject: vi.fn(async (key: string, body: Buffer) => {
    stored.set(key, body);
  }),
  getObjectStream: vi.fn(async (key: string, range?: { start: number; end?: number }) => {
    const bytes = stored.get(key);
    if (!bytes) return null;
    const start = range?.start ?? 0;
    const end = Math.min(range?.end ?? bytes.length - 1, bytes.length - 1);
    const part = bytes.subarray(start, end + 1);
    return {
      body: new Response(new Uint8Array(part)).body!,
      contentType: 'application/pdf',
      contentLength: part.length,
      ...(range ? { range: { start, end, total: bytes.length } } : {}),
    };
  }),
}));

vi.mock('@/lib/rmh-research/scholar/openalex.server', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/lib/rmh-research/scholar/openalex.server')>();
  return { ...actual, pdfCandidates: vi.fn() };
});

vi.mock('@/lib/rmh-research/scholar/service.server', () => ({ fullWork: vi.fn() }));

import { safeFetch } from '@/lib/ssrf-guard.server';
import { pdfCandidates } from '@/lib/rmh-research/scholar/openalex.server';
import { route as fileRoute } from '@/lib/rmh-research/api/research.pdf.server';
import { route as prepareRoute } from '@/lib/rmh-research/api/research.pdf.prepare.server';

const PDF = Buffer.from(`%PDF-1.7\n${'x'.repeat(990)}\n%%EOF`, 'latin1');
let ip = 0;

function get(id: string, headers: Record<string, string> = {}) {
  ip++;
  const request = new Request(`https://rmhstudios.com/api/research/pdf?id=${encodeURIComponent(id)}`, {
    headers: { 'cf-connecting-ip': `203.0.113.${ip}`, ...headers },
  });
  return fileRoute.handlers.GET!({ request, params: {} });
}

function prepare(id: string, address = `203.0.113.${++ip}`) {
  const request = new Request('https://rmhstudios.com/api/research/pdf/prepare', {
    method: 'POST',
    headers: { 'content-type': 'application/json', 'cf-connecting-ip': address },
    body: JSON.stringify({ id }),
  });
  return prepareRoute.handlers.POST!({ request, params: {} });
}

beforeEach(() => {
  vi.mocked(safeFetch).mockReset();
  vi.mocked(pdfCandidates).mockReset();
});

describe('GET /api/research/pdf', () => {
  stored.set('rmh-research/pdf/W3001.pdf', PDF);

  it('serves the whole stored file with its headers', async () => {
    const res = await get('W3001');
    expect(res.status).toBe(200);
    expect(res.headers.get('content-type')).toBe('application/pdf');
    expect(res.headers.get('content-length')).toBe(String(PDF.length));
    expect(res.headers.get('accept-ranges')).toBe('bytes');
    expect(res.headers.get('content-disposition')).toBe('inline; filename="W3001.pdf"');
    expect(res.headers.get('x-content-type-options')).toBe('nosniff');
    expect(res.headers.get('cache-control')).toBe('public, max-age=86400');
    expect(Buffer.from(await res.arrayBuffer()).equals(PDF)).toBe(true);
  });

  it('answers a single range with 206 and its Content-Range', async () => {
    const res = await get('W3001', { range: 'bytes=0-4' });
    expect(res.status).toBe(206);
    expect(res.headers.get('content-range')).toBe(`bytes 0-4/${PDF.length}`);
    expect(res.headers.get('content-length')).toBe('5');
    expect(await res.text()).toBe('%PDF-');
  });

  it('answers a range past the end with 416', async () => {
    const res = await get('W3001', { range: `bytes=${PDF.length}-` });
    expect(res.status).toBe(416);
    expect(res.headers.get('content-range')).toBe(`bytes */${PDF.length}`);
  });

  it('answers a list of ranges with the whole file', async () => {
    const res = await get('W3001', { range: 'bytes=0-1,4-5' });
    expect(res.status).toBe(200);
    expect(res.headers.get('content-length')).toBe(String(PDF.length));
  });

  it('refuses an id that is not a paper', async () => {
    const res = await get('https://evil.example/file.pdf');
    expect(res.status).toBe(400);
    expect(safeFetch).not.toHaveBeenCalled();
  });

  it('is a 404 that is never cached when there is no PDF', async () => {
    vi.mocked(pdfCandidates).mockResolvedValue({ urls: [], landingUrl: 'https://publisher.example.com/a', hostUrl: null });
    const res = await get('W3002');
    expect(res.status).toBe(404);
    expect(res.headers.get('cache-control')).toBe('no-store');
    expect(await res.json()).toMatchObject({
      code: 'NOT_FOUND',
      reason: 'none',
      landingUrl: 'https://publisher.example.com/a',
      hostUrl: null,
    });
  });

  it('fetches a paper again when the copy this process knew of was deleted', async () => {
    stored.set('rmh-research/pdf/W3004.pdf', PDF);
    expect((await get('W3004')).status).toBe(200);
    // The daily prune deletes it in another process; this one still remembers its size.
    stored.delete('rmh-research/pdf/W3004.pdf');
    vi.mocked(pdfCandidates).mockResolvedValue({ urls: ['https://arxiv.org/pdf/2101.00004'], landingUrl: null, hostUrl: null });
    vi.mocked(safeFetch).mockResolvedValueOnce(
      new Response(new Uint8Array(PDF), { status: 200, headers: { 'content-type': 'application/pdf' } }),
    );
    const res = await get('W3004', { range: 'bytes=0-1' });
    expect(res.status).toBe(206);
    expect(await res.text()).toBe('%P');
    expect(safeFetch).toHaveBeenCalledTimes(1);
    expect(stored.has('rmh-research/pdf/W3004.pdf')).toBe(true);
  });

  it('fetches a paper that is not stored yet, then serves it', async () => {
    vi.mocked(pdfCandidates).mockResolvedValue({ urls: ['https://arxiv.org/pdf/2101.00001'], landingUrl: null, hostUrl: null });
    vi.mocked(safeFetch).mockResolvedValueOnce(
      new Response(new Uint8Array(PDF), { status: 200, headers: { 'content-type': 'application/pdf' } }),
    );
    const res = await get('W3003', { range: 'bytes=0-1' });
    expect(res.status).toBe(206);
    expect(await res.text()).toBe('%P');
    expect(stored.has('rmh-research/pdf/W3003.pdf')).toBe(true);
  });
});

describe('POST /api/research/pdf/prepare', () => {
  it('does not charge the fetch budget for a paper with no copy the site may keep', async () => {
    vi.mocked(pdfCandidates).mockResolvedValue({ urls: [], landingUrl: null, hostUrl: 'https://repo.example.org/nc.pdf' });
    // More than the per-address fetch budget allows in an hour, from one address.
    for (let i = 0; i < 25; i++) {
      const res = await prepare('W3150', '198.51.100.7');
      expect(res.status).toBe(200);
      expect(await res.json()).toEqual({ ready: false, reason: 'licence', landingUrl: null, hostUrl: 'https://repo.example.org/nc.pdf' });
    }
    expect(safeFetch).not.toHaveBeenCalled();
  });

  it('says ready with the size of a stored copy', async () => {
    stored.set('rmh-research/pdf/W3101.pdf', PDF);
    const res = await prepare('W3101');
    expect(res.status).toBe(200);
    expect(res.headers.get('cache-control')).toBe('no-store');
    expect(await res.json()).toEqual({ ready: true, bytes: PDF.length, host: null });
    expect(safeFetch).not.toHaveBeenCalled();
  });

  it('says why not, with the landing page to offer', async () => {
    vi.mocked(pdfCandidates).mockResolvedValue({
      urls: ['https://a.example.org/1'],
      landingUrl: 'https://doi.org/10.1/x',
      hostUrl: 'https://a.example.org/1',
    });
    vi.mocked(safeFetch).mockResolvedValueOnce(
      new Response('<html></html>', { status: 200, headers: { 'content-type': 'text/html' } }),
    );
    const res = await prepare('W3102');
    expect(await res.json()).toEqual({
      ready: false,
      reason: 'not-pdf',
      landingUrl: 'https://doi.org/10.1/x',
      hostUrl: 'https://a.example.org/1',
    });
  });

  it('refuses a URL in place of a paper id', async () => {
    const res = await prepare('https://evil.example/file.pdf');
    expect(res.status).toBe(400);
    expect(pdfCandidates).not.toHaveBeenCalled();
  });
});
