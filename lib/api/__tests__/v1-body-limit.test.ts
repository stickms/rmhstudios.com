/**
 * `withDeveloperApi` bounds every request body before the handler runs: v1 route files read their own body with
 * `request.json()`, which would buffer a chunked upload of any size. The wrapper reads a clone as a stream and stops
 * at the cap (1 MB by default, `maxBodyBytes` to raise it), so the handler still reads the request itself.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('@/lib/prisma.server', () => ({
  prisma: {
    developerApiKey: { findUnique: vi.fn(), update: vi.fn() },
    apiIdempotencyKey: {
      findUnique: vi.fn(async () => null),
      create: vi.fn(async () => ({})),
      deleteMany: vi.fn(async () => ({})),
    },
  },
}));
vi.mock('@/lib/api/developer-auth.server', async (orig) => ({
  ...(await orig<typeof import('@/lib/api/developer-auth.server')>()),
  authenticateApiKey: async () => ({
    ok: true,
    userId: 'owner',
    tier: 'pro',
    keyId: 'key_1',
    scopes: ['write:posts'],
    testMode: false,
    allowedCidrs: [],
    rateLimitPerMinute: null,
  }),
  touchApiKeyLastUsed: () => undefined,
}));
vi.mock('@/lib/redis.server', () => ({ redisRateLimit: async () => null, redisIncrBy: async () => null }));
vi.mock('@/lib/api/usage.server', () => ({ recordUsage: vi.fn() }));

import { withDeveloperApi } from '@/lib/api/with-developer-api.server';

/** A chunked body (no Content-Length) of about `totalBytes`, recording how much of it was pulled. */
function streamed(totalBytes: number) {
  const chunk = new TextEncoder().encode('x'.repeat(64 * 1024));
  let sent = 0;
  const body = new ReadableStream<Uint8Array>({
    start(controller) {
      controller.enqueue(new TextEncoder().encode('{"text":"'));
    },
    pull(controller) {
      if (sent >= totalBytes) {
        controller.enqueue(new TextEncoder().encode('"}'));
        controller.close();
        return;
      }
      sent += chunk.byteLength;
      controller.enqueue(chunk);
    },
  });
  return { body, pulled: () => sent };
}

const post = (body: BodyInit, headers: Record<string, string> = {}) =>
  new Request('https://rmhstudios.com/api/v1/posts', {
    method: 'POST',
    headers: { authorization: 'Bearer rmh_live_x', 'cf-connecting-ip': `${Math.random()}`, ...headers },
    body,
    duplex: 'half',
  } as RequestInit);

beforeEach(() => vi.clearAllMocks());

describe('withDeveloperApi request body cap', () => {
  it('refuses a chunked body past 1 MB with 413 payload_too_large before the handler reads it', async () => {
    const s = streamed(30 * 1024 * 1024);
    const handler = vi.fn(async ({ request, json }) => json(await request.json()));
    const res = await withDeveloperApi(post(s.body), handler);
    expect(res.status).toBe(413);
    expect((await res.json()).error.code).toBe('payload_too_large');
    expect(handler).not.toHaveBeenCalled();
    expect(s.pulled()).toBeLessThan(2 * 1024 * 1024);
  });

  it('refuses a declared Content-Length past the cap', async () => {
    const handler = vi.fn(async ({ json }) => json({ ok: true }));
    const res = await withDeveloperApi(post('{"text":"hi"}', { 'content-length': '5000000' }), handler);
    expect(res.status).toBe(413);
    expect(handler).not.toHaveBeenCalled();
  });

  it('leaves the body readable by the handler under the cap, and honours a raised cap', async () => {
    const small = await withDeveloperApi(post('{"text":"hi"}'), async ({ request, json }) =>
      json(await request.json()),
    );
    expect(small.status).toBe(200);
    await expect(small.json()).resolves.toEqual({ text: 'hi' });

    const s = streamed(2 * 1024 * 1024);
    const big = await withDeveloperApi(
      post(s.body),
      async ({ request, json }) => json({ length: ((await request.json()) as { text: string }).text.length }),
      { maxBodyBytes: 4 * 1024 * 1024 },
    );
    expect(big.status).toBe(200);
    expect((await big.json()).length).toBeGreaterThanOrEqual(2 * 1024 * 1024);
  });

  it('still hashes the same bytes for an Idempotency-Key and reads them in the handler', async () => {
    const handler = vi.fn(async ({ request, json }) => json(await request.json()));
    const res = await withDeveloperApi(post('{"text":"once"}', { 'idempotency-key': 'k1' }), handler, {
      idempotent: true,
    });
    expect(res.status).toBe(200);
    await expect(res.json()).resolves.toEqual({ text: 'once' });
    const { prisma } = await import('@/lib/prisma.server');
    const created = vi.mocked(prisma.apiIdempotencyKey.create).mock.calls[0]![0] as { data: { requestHash: string } };
    expect(created.data.requestHash).toMatch(/^[0-9a-f]{64}$/);
  });
});
