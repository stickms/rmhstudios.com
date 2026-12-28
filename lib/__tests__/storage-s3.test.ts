/**
 * The storage wrapper and its S3 client against a small bucket over real HTTP: what goes on the wire, and what comes
 * back for the replies a store gives.
 */
import { createHash } from 'node:crypto';
import http from 'node:http';
import type { AddressInfo } from 'node:net';
import { brotliCompressSync } from 'node:zlib';
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { signV4 } from '@/lib/storage/s3-client.server';

type Stored = { body: Buffer; headers: http.IncomingHttpHeaders };
type Seen = { method: string; url: string; headers: http.IncomingHttpHeaders; body: Buffer };

const stored = new Map<string, Stored>();
let seen: Seen[] = [];
/** Statuses to answer the next requests with, before the bucket is asked. */
let failures: number[] = [];
let storage: typeof import('@/lib/storage/s3.server');

const xmlText = (text: string) => text.replace(/[&<>]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' })[c]!);
const md5 = (body: Buffer) => createHash('md5').update(body).digest('hex');

const server = http.createServer(async (req, res) => {
  const chunks: Buffer[] = [];
  for await (const chunk of req) chunks.push(chunk as Buffer);
  const body = Buffer.concat(chunks);
  seen.push({ method: req.method!, url: req.url!, headers: req.headers, body });
  const refuse = (status: number, code: string) =>
    res.writeHead(status).end(`<?xml version="1.0"?><Error><Code>${code}</Code><Message>no</Message></Error>`);
  const failure = failures.shift();
  if (failure) return refuse(failure, 'SlowDown');

  const url = new URL(req.url!, 'http://store');
  const key = decodeURIComponent(url.pathname).replace(/^\/rmh-media\//, '');
  if (url.searchParams.get('list-type')) {
    const after = url.searchParams.get('continuation-token') ?? '';
    const keys = [...stored.keys()].sort().filter((k) => k.startsWith(url.searchParams.get('prefix')!) && k > after);
    const page = keys.slice(0, Math.min(2, Number(url.searchParams.get('max-keys'))));
    const entries = page.map((k) => {
      const object = stored.get(k)!;
      return `<Contents><Key>${xmlText(k)}</Key><LastModified>2026-01-02T03:04:05.000Z</LastModified><ETag>&quot;${md5(object.body)}&quot;</ETag><Size>${object.body.length}</Size></Contents>`;
    });
    const more = page.length < keys.length;
    const next = more ? `<NextContinuationToken>${xmlText(page.at(-1)!)}</NextContinuationToken>` : '';
    return res.end(
      `<ListBucketResult><IsTruncated>${more}</IsTruncated>${entries.join('')}${next}</ListBucketResult>`,
    );
  }
  if (req.method === 'PUT') {
    stored.set(key, { body, headers: req.headers });
    return res.end();
  }
  if (req.method === 'DELETE') {
    stored.delete(key);
    return res.writeHead(204).end();
  }
  const object = stored.get(key);
  if (!object) return req.method === 'HEAD' ? res.writeHead(404).end() : refuse(404, 'NoSuchKey');
  const headers: http.OutgoingHttpHeaders = {
    'content-type': object.headers['content-type'] ?? 'text/plain',
    etag: `"${md5(object.body)}"`,
    ...(object.headers['content-encoding'] ? { 'content-encoding': object.headers['content-encoding'] } : {}),
  };
  const total = object.body.length;
  const range = /^bytes=(\d*)-(\d*)$/.exec(req.headers.range ?? '');
  if (!range) {
    res.writeHead(200, { ...headers, 'content-length': total });
    return res.end(req.method === 'HEAD' ? undefined : object.body);
  }
  const start = range[1] ? Number(range[1]) : Math.max(0, total - Number(range[2]));
  const end = range[1] && range[2] ? Math.min(Number(range[2]), total - 1) : total - 1;
  if (start >= total) return refuse(416, 'InvalidRange');
  res.writeHead(206, {
    ...headers,
    'content-length': end - start + 1,
    'content-range': `bytes ${start}-${end}/${total}`,
  });
  return res.end(object.body.subarray(start, end + 1));
});

beforeAll(async () => {
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  vi.stubEnv('S3_ENDPOINT', `http://127.0.0.1:${(server.address() as AddressInfo).port}/rmh-media`);
  vi.stubEnv('S3_REGION', 'us-east-1');
  vi.stubEnv('S3_ACCESS_KEY_ID', 'key');
  vi.stubEnv('S3_SECRET_ACCESS_KEY', 'secret');
  vi.stubEnv('S3_BUCKET', 'rmh-media');
  vi.stubEnv('S3_FORCE_PATH_STYLE', 'true');
  storage = await import('@/lib/storage/s3.server');
});
afterAll(() => {
  vi.unstubAllEnvs();
  server.closeAllConnections();
  server.close();
});
beforeEach(() => {
  stored.clear();
  seen = [];
  failures = [];
});

const put = (key: string, body: string | Buffer, headers: http.IncomingHttpHeaders = {}) =>
  stored.set(key, { body: Buffer.from(body), headers });
const read = async (stream: ReadableStream<Uint8Array>) => Buffer.from(await new Response(stream).arrayBuffer());

describe('the signature', () => {
  // "Example: GET Object" of the Signature Version 4 documentation for Amazon S3.
  it('is the one AWS publishes for its own example', () => {
    const headers = signV4(
      {
        method: 'GET',
        path: '/test.txt',
        query: '',
        headers: { host: 'examplebucket.s3.amazonaws.com', range: 'bytes=0-9' },
      },
      {
        region: 'us-east-1',
        accessKeyId: 'AKIAIOSFODNN7EXAMPLE',
        secretAccessKey: 'wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY',
      },
      new Date('2013-05-24T00:00:00Z'),
    );
    expect(headers.authorization).toBe(
      'AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request, ' +
        'SignedHeaders=host;range;x-amz-content-sha256;x-amz-date, ' +
        'Signature=f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41',
    );
  });
});

describe('s3 wrapper', () => {
  it('writes the body with its type, signed, under the bucket', async () => {
    await storage.putObject('rmharks/a.png', Buffer.from('x'), 'image/png');
    expect(storage.getBucket()).toBe('rmh-media');
    expect(seen[0]).toMatchObject({ method: 'PUT', url: '/rmh-media/rmharks/a.png' });
    expect(seen[0]!.headers).toMatchObject({ 'content-type': 'image/png', 'content-length': '1' });
    expect(seen[0]!.headers['x-amz-content-sha256']).toBe(createHash('sha256').update('x').digest('hex'));
    expect(seen[0]!.headers.authorization).toContain('Credential=key/');
    expect(seen[0]!.headers).not.toHaveProperty('content-encoding');
  });

  it('forwards a Content-Encoding when given', async () => {
    await storage.putObject('library/a.pdf', Buffer.from('x'), 'application/pdf', 'gzip');
    expect(seen[0]!.headers['content-encoding']).toBe('gzip');
  });

  it('stores and finds keys with spaces, symbols and other scripts', async () => {
    for (const key of ["a b/c+d&e=(f)*'!.png", 'música/日本語 100%.mp3']) {
      await storage.putObject(key, Buffer.from(key), 'image/png');
      expect((await storage.getObject(key))!.body.toString()).toBe(key);
      expect(await storage.listObjects(key.slice(0, 3))).toEqual([key]);
    }
  });

  it('returns the body and type of an object', async () => {
    put('library/a.pdf', Buffer.from([1, 2, 3]), { 'content-type': 'application/pdf', 'content-encoding': 'gzip' });
    const result = await storage.getObject('library/a.pdf');
    expect(result?.contentType).toBe('application/pdf');
    // Only `br` is the storage layer's own encoding; anything else the caller
    // put there (the library's gzip) passes through as bytes untouched.
    expect([...result!.body]).toEqual([1, 2, 3]);
  });

  it("inflates a Brotli'd object, so callers never see stored bytes", async () => {
    // The failure this prevents is silent: an SVG stored Brotli'd and served
    // raw renders as nothing, and feeding those bytes to sharp throws.
    const original = '<svg xmlns="http://www.w3.org/2000/svg"/>';
    put('albums/a/logo.svg', brotliCompressSync(original), { 'content-encoding': 'br' });
    expect((await storage.getObject('albums/a/logo.svg'))!.body.toString()).toBe(original);
  });

  it('getObjectEncoded hands back the stored bytes and the encoding', async () => {
    const compressed = brotliCompressSync('{}');
    put('x/a.json', compressed, { 'content-encoding': 'br' });
    const result = await storage.getObjectEncoded('x/a.json');
    expect(result?.contentEncoding).toBe('br');
    expect(result!.body.equals(compressed)).toBe(true);
  });

  it('survives an object mislabelled as Brotli', async () => {
    put('x/a.json', Buffer.from([1, 2, 3]), { 'content-encoding': 'br' });
    expect([...(await storage.getObject('x/a.json'))!.body]).toEqual([1, 2, 3]);
  });

  it('reads and streams ranges, and says what it got', async () => {
    put('a.mp3', '0123456789', { 'content-type': 'audio/mpeg' });
    const range = await storage.getObjectRange('a.mp3', 2, 99);
    expect(range).toMatchObject({ start: 2, end: 9, total: 10, contentType: 'audio/mpeg' });
    expect(range!.body.toString()).toBe('23456789');

    const tail = await storage.getObjectStream('a.mp3', { suffix: 3 });
    expect(tail).toMatchObject({ contentLength: 3, range: { start: 7, end: 9, total: 10 } });
    expect((await read(tail!.body)).toString()).toBe('789');

    const open = await storage.getObjectStream('a.mp3', { start: 8 });
    expect((await read(open!.body)).toString()).toBe('89');

    const whole = await storage.getObjectStream('a.mp3');
    expect(whole).not.toHaveProperty('range');
    expect((await read(whole!.body)).toString()).toBe('0123456789');
  });

  it('answers null for a missing object, a range past the end and a range of compressed bytes', async () => {
    put('a.txt', '0123456789');
    put('b.svg', brotliCompressSync('<svg/>'), { 'content-encoding': 'br' });
    expect(await storage.getObject('missing.png')).toBeNull();
    expect(await storage.getObjectSize('missing.png')).toBeNull();
    expect(await storage.objectExists('missing.png')).toBe(false);
    expect(await storage.getObjectRange('a.txt', 10, 20)).toBeNull();
    expect(await storage.getObjectStream('a.txt', { start: 10 })).toBeNull();
    expect(await storage.getObjectRange('b.svg', 0, 3)).toBeNull();
    expect(await storage.getObjectStream('b.svg')).toBeNull();
  });

  it('lists every page, and stops at the limit', async () => {
    for (const name of ['a', 'b', 'c&d', 'e', 'f']) put(`p/${name}`, name);
    expect(await storage.listObjects('p/')).toEqual(['p/a', 'p/b', 'p/c&d', 'p/e', 'p/f']);
    expect(await storage.listObjects('p/', 3)).toEqual(['p/a', 'p/b', 'p/c&d']);
    expect((await storage.listObjectEntries('p/', 1))[0]).toEqual({
      key: 'p/a',
      lastModified: new Date('2026-01-02T03:04:05Z'),
    });
  });

  it('proves a verified write by its size and checksum', async () => {
    const body = Buffer.from('archive');
    expect(await storage.putObjectVerified('r/a', body, 'text/plain', md5(body))).toBe(true);
    expect(seen[0]!.headers['content-md5']).toBe(Buffer.from(md5(body), 'hex').toString('base64'));
    expect(await storage.putObjectVerified('r/a', body, 'text/plain', md5(Buffer.from('other')))).toBe(false);
  });

  it('deletes', async () => {
    put('a.txt', 'x');
    await storage.deleteObject('a.txt');
    expect(stored.has('a.txt')).toBe(false);
  });

  it('tries again when the store is busy, and gives up after the third time', async () => {
    failures = [503, 500];
    await storage.putObject('a.png', Buffer.from('x'), 'image/png');
    expect(seen).toHaveLength(3);
    expect(stored.get('a.png')!.body.toString()).toBe('x');

    failures = [503, 503, 503];
    await expect(storage.getObject('a.png')).rejects.toMatchObject({ name: 'SlowDown', status: 503 });
  });

  it('does not retry or hide a refusal', async () => {
    failures = [403];
    await expect(storage.getObject('a.png')).rejects.toMatchObject({ status: 403 });
    expect(seen).toHaveLength(1);
  });
});
