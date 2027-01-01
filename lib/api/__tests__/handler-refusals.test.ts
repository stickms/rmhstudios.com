import { describe, expect, it, vi } from 'vitest';
import { z } from 'zod';

// The wrapper counts a refusal of one of the game's APIs, and answers exactly what the endpoint answered.

const names = vi.hoisted(() => [] as string[]);
vi.mock('@/lib/auth', () => ({ auth: { api: { getSession: vi.fn() } } }));
vi.mock('@/lib/auth/oauth-token.server', () => ({ userOfToken: vi.fn() }));
vi.mock('@/lib/perf/process-metrics', () => ({
  recordCounter: (name: string) => names.push(name),
  recordError: vi.fn(),
}));

const { defineHandler } = await import('@/lib/api/handler.server');
const { tagRefusal } = await import('@/lib/perf/refusals.server');

const refusal = () => tagRefusal(Response.json({ code: 'full' }, { status: 409 }), 'worlds', 'full');
const ask = (method: string) =>
  new Request('https://example.test/api/worlds/join?range=x', {
    method,
    headers: { 'user-agent': 'IndustrialMessiah/0.6.3' },
  });

describe('defineHandler and refusals', () => {
  it('counts what the handler refused and passes the answer on', async () => {
    names.length = 0;
    const res = await defineHandler({ auth: 'none' }, refusal)({ request: ask('POST'), params: {} });
    expect(res.status).toBe(409);
    expect(await res.json()).toEqual({ code: 'full' });
    expect(names).toEqual(['refused|worlds|full|0.6.3']);
  });

  it('counts a body and a query that do not pass', async () => {
    names.length = 0;
    const strict = z.object({ a: z.string() });
    await defineHandler(
      { auth: 'none', body: strict, invalid: refusal },
      () => new Response(),
    )({
      request: ask('POST'),
      params: {},
    });
    await defineHandler(
      { auth: 'none', query: strict, invalid: refusal },
      () => new Response(),
    )({
      request: ask('GET'),
      params: {},
    });
    expect(names).toEqual(['refused|worlds|full|0.6.3', 'refused|worlds|full|0.6.3']);
  });
});

describe("the game's three APIs", () => {
  it.each([
    ['worlds', () => import('@/lib/worlds/auth.server')],
    ['harbours', () => import('@/lib/harbours/caller.server')],
    ['cloud-saves', () => import('@/lib/cloud-saves/caller.server')],
  ])('%s counts a refusal of its own', async (api, load) => {
    names.length = 0;
    const { answered } = await load();
    const handler = defineHandler({ auth: 'none' }, async () => (await answered(null, async () => null)) as Response);
    const res = await handler({ request: ask('POST'), params: {} });
    expect(res.status).toBe(401);
    expect(names).toEqual([`refused|${api}|sign_in|0.6.3`]);
  });
});
