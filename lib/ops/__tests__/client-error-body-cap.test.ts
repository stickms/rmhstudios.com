/**
 * Two anonymous endpoints read a JSON body: the client error beacon (`/api/client-error`, a route file) and the CLI
 * token check (`/api/rmhcode/auth/validate`). Each reads it with a byte cap, so a caller cannot make a web worker
 * buffer and parse a body of any size (a ~100 MB JSON array is enough to exhaust a worker's heap).
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const recorded = vi.hoisted(() => vi.fn());
const findUnique = vi.hoisted(() => vi.fn(async () => null));

vi.mock('@tanstack/react-router', () => ({
  createFileRoute: () => (config: unknown) => ({ options: config }),
}));
vi.mock('@/lib/ops/error-inbox.server', () => ({ recordClientError: recorded }));
vi.mock('@/lib/prisma.server', () => ({ prisma: { rmhCodeToken: { findUnique } } }));

import { Route } from '@/app/routes/api/client-error';
import { route as validateRoute } from '@/lib/rmhcode/api/rmhcode.auth.validate.server';
import { handlersOf } from '@/lib/__tests__/api-handlers-of';

type H = (a: { request: Request; params: Record<string, string> }) => Promise<Response>;
const clientError = handlersOf<H>(Route).POST!;
const validate = handlersOf<H>(validateRoute).POST!;

let ip = 0;
/** A body with no Content-Length: the stream itself has to be stopped at the cap. */
function chunked(bytes: number): ReadableStream<Uint8Array> {
  const chunk = new TextEncoder().encode('['.padEnd(16_384, ' '));
  let sent = 0;
  return new ReadableStream({
    pull(controller) {
      if (sent >= bytes) return controller.close();
      sent += chunk.byteLength;
      controller.enqueue(chunk);
    },
  });
}
const post = (url: string, body: BodyInit, headers: Record<string, string> = {}) =>
  new Request(url, {
    method: 'POST',
    headers: { 'content-type': 'application/json', 'cf-connecting-ip': `203.0.113.${++ip % 250}`, ...headers },
    body,
    duplex: 'half',
  } as RequestInit);

beforeEach(() => {
  recorded.mockClear();
  findUnique.mockClear();
  vi.spyOn(console, 'error').mockImplementation(() => {});
});

describe('/api/client-error body cap', () => {
  it('still records an ordinary report', async () => {
    const res = await clientError({
      request: post('https://rmhstudios.com/api/client-error', JSON.stringify({ message: 'boom' })),
      params: {},
    });
    expect(res.status).toBe(204);
    expect(recorded).toHaveBeenCalledTimes(1);
  });

  it('refuses an oversized body with 413, declared or streamed, and records nothing', async () => {
    const declared = await clientError({
      request: post('https://rmhstudios.com/api/client-error', 'x', { 'content-length': String(10_000_000) }),
      params: {},
    });
    expect(declared.status).toBe(413);
    const streamed = await clientError({
      request: post('https://rmhstudios.com/api/client-error', chunked(2_000_000)),
      params: {},
    });
    expect(streamed.status).toBe(413);
    expect(recorded).not.toHaveBeenCalled();
  });

  it('answers 400 for a body that is not JSON', async () => {
    const res = await clientError({ request: post('https://rmhstudios.com/api/client-error', '{nope'), params: {} });
    expect(res.status).toBe(400);
  });
});

describe('/api/rmhcode/auth/validate body cap', () => {
  it('keeps the 400 for a malformed or missing token', async () => {
    for (const body of ['', '{nope', JSON.stringify({ token: 'short' })]) {
      const res = await validate({
        request: post('https://rmhstudios.com/api/rmhcode/auth/validate', body),
        params: {},
      });
      expect(res.status).toBe(400);
      expect(await res.json()).toEqual({ error: 'Invalid token format' });
    }
    expect(findUnique).not.toHaveBeenCalled();
  });

  it('looks a well-formed token up', async () => {
    const res = await validate({
      request: post('https://rmhstudios.com/api/rmhcode/auth/validate', JSON.stringify({ token: 'a'.repeat(64) })),
      params: {},
    });
    expect(res.status).toBe(401);
    expect(findUnique).toHaveBeenCalledTimes(1);
  });

  it('refuses a streamed oversized body with 413 before any lookup', async () => {
    const res = await validate({
      request: post('https://rmhstudios.com/api/rmhcode/auth/validate', chunked(2_000_000)),
      params: {},
    });
    expect(res.status).toBe(413);
    expect(findUnique).not.toHaveBeenCalled();
  });
});
