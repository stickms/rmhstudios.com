/**
 * GET /api/research/work/neighbours: members only, private, the library overlay is bounded and never cached, a
 * partial answer is kept an hour, and the cited-together strand spends nothing on a paper too few papers cite. The
 * OpenAlex door is a stand-in fed with the real Taheri 2004 records; the handler, schema, caches and graph are real.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const m = vi.hoisted(() => ({
  session: vi.fn(),
  findMany: vi.fn(),
  oaFree: vi.fn(),
  oaPaid: vi.fn(),
  cachedTtl: [] as { key: string; ttl: number }[],
}));

vi.mock('@/lib/auth', () => ({ auth: { api: { getSession: m.session } } }));
vi.mock('@/lib/prisma.server', () => ({
  prisma: { researchSavedWork: { findMany: m.findMany } },
  prismaRead: {},
}));
vi.mock('@/lib/rmh-research/cosci/openalex.server', async (orig) => ({
  ...(await orig<typeof import('@/lib/rmh-research/cosci/openalex.server')>()),
  oaFree: m.oaFree,
  oaPaid: m.oaPaid,
}));

const { route } = await import('@/lib/rmh-research/api/research.work.neighbours.server');
const { invalidateCachedPrefix } = await import('@/lib/cached.server');

const fixture = (name: string) => JSON.parse(readFileSync(join(__dirname, 'fixtures', 'cosci', name), 'utf8'));
const seedRaw = fixture('oa-work-taheri.json');
const relatedRaw = fixture('oa-related-rows.json').results as { id: string }[];
const rawById = new Map<string, unknown>([
  ['W2130357926', seedRaw],
  ...relatedRaw.map((r) => [r.id.replace('https://openalex.org/', ''), r] as [string, unknown]),
]);

let ip = 10;
const call = (qs: string) =>
  route.handlers.GET!({
    request: new Request(`https://rmhstudios.com/api/research/work/neighbours?${qs}`, {
      headers: { cookie: 'better-auth.session_token=t', 'x-forwarded-for': `203.0.113.${ip++}` },
    }),
    params: {},
  });

beforeEach(async () => {
  await invalidateCachedPrefix('rr:cs:');
  m.session.mockReset().mockResolvedValue({ user: { id: 'u1' }, session: { id: 's1', userId: 'u1' } });
  m.findMany.mockReset().mockResolvedValue([{ workId: 'W2044379606' }]);
  m.oaFree.mockReset().mockImplementation(async (path: string) => rawById.get(path.replace('/works/', '')) ?? null);
  m.oaPaid.mockReset().mockImplementation(async (_p: string, params: { filter: string }) => {
    const asked = params.filter.replace('openalex_id:', '').split('|');
    return { ok: true, value: { results: asked.map((id) => rawById.get(id)).filter(Boolean) } };
  });
});

describe('GET /api/research/work/neighbours', () => {
  it('answers 401 signed out and asks nothing', async () => {
    m.session.mockResolvedValue(null);
    const res = await call('id=W2130357926');
    expect(res.status).toBe(401);
    expect(m.oaFree).not.toHaveBeenCalled();
  });

  it('refuses an id that is not a W id', async () => {
    expect((await call('id=pmid:15602591')).status).toBe(400);
  });

  it('lists the related works with their signals, privately, and marks the ones in the library', async () => {
    const res = await call('id=w2130357926');
    expect(res.status).toBe(200);
    expect(res.headers.get('cache-control')).toBe('private, no-store');
    const body = (await res.json()) as {
      seed: { label: string; refs: number };
      rows: { work: { id: string }; label: string; saved: boolean }[];
      status: { openalex: string; asked: number; resolved: number };
    };
    expect(body.seed).toMatchObject({ id: 'W2130357926', refs: 39 });
    expect(body.rows.slice(0, 3).map((r) => r.work.id)).toEqual(['W1964615628', 'W2044379606', 'W1972925546']);
    expect(body.rows.find((r) => r.work.id === 'W2044379606')!.saved).toBe(true);
    // W6902518206 is not held by OpenAlex (404): nine of ten found, and nothing failed.
    expect(body.status).toMatchObject({ openalex: 'ok', asked: 10, resolved: 9 });
    // The overlay is one bounded query on the member's own rows.
    expect(m.findMany).toHaveBeenCalledWith(expect.objectContaining({ where: expect.objectContaining({ userId: 'u1' }), take: 50 }));
  });

  it('keeps a partial answer for an hour at most, and never keeps the library overlay', async () => {
    const { SourceError } = await import('@/lib/rmh-research/scholar/net/http.server');
    // The gate is shut, so the related works come one free record at a time, and OpenAlex fails part way.
    m.oaPaid.mockResolvedValue({ ok: false, reason: 'shut', until: '2026-12-15T00:00:00.000Z' });
    let reads = 0;
    m.oaFree.mockImplementation(async (path: string) => {
      const id = path.replace('/works/', '');
      if (id !== 'W2130357926' && ++reads === 4) throw new SourceError('openalex', 503, 'down');
      return rawById.get(id) ?? null;
    });
    const first = (await (await call('id=W2130357926')).json()) as { rows: unknown[]; status: { openalex: string } };
    expect(first.status.openalex).toBe('partial');
    expect(first.rows).toHaveLength(3);

    m.findMany.mockResolvedValue([]);
    m.oaFree.mockClear();
    const again = (await (await call('id=W2130357926')).json()) as { rows: { saved: boolean }[] };
    expect(m.oaFree).not.toHaveBeenCalled();
    expect(again.rows.every((r) => !r.saved)).toBe(true);

    vi.useFakeTimers({ toFake: ['Date'] });
    try {
      vi.setSystemTime(Date.now() + 61 * 60_000);
      await call('id=W2130357926');
      expect(m.oaFree).toHaveBeenCalled();
    } finally {
      vi.useRealTimers();
    }
  });

  it('spends nothing on cited together when fewer than 3 papers cite it', async () => {
    rawById.set('W123456', { ...seedRaw, id: 'https://openalex.org/W123456', cited_by_count: 2 });
    const body = (await (await call('id=W123456&strand=cocited')).json()) as { reason: string };
    expect(body.reason).toBe('too-few-citers');
    expect(m.oaPaid).not.toHaveBeenCalled();
  });

  it('answers 503 when OpenAlex cannot read the paper', async () => {
    const { SourceError } = await import('@/lib/rmh-research/scholar/net/http.server');
    m.oaFree.mockRejectedValue(new SourceError('openalex', 503, 'down'));
    expect((await call('id=W999999')).status).toBe(503);
  });
});
