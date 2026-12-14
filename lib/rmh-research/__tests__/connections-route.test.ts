/**
 * GET /api/research/library/connections: members only, private, reads at most 200 saved papers (every findMany has a
 * take), a tag narrows them, the kept value is found by a fingerprint of the papers and never by user, a peek asks
 * nothing, and a shut gate skips the citing list while the others are still worked out. The OpenAlex door is a
 * stand-in fed with real records (fixtures/cosci: the sleep library, the 100 most cited papers citing it with refs cut
 * to the papers asked about, and the 42 candidates as OpenAlex returned them); the handler, schema, caches and counts
 * are real.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { ConnectionsResponse } from '@/lib/rmh-research/cosci.contract';

const m = vi.hoisted(() => ({ session: vi.fn(), findMany: vi.fn(), count: vi.fn(), oaFree: vi.fn(), oaPaid: vi.fn() }));

vi.mock('@/lib/auth', () => ({ auth: { api: { getSession: m.session } } }));
vi.mock('@/lib/prisma.server', () => ({
  prisma: { researchSavedWork: { findMany: m.findMany, count: m.count } },
  prismaRead: {},
}));
vi.mock('@/lib/rmh-research/cosci/openalex.server', async (orig) => ({
  ...(await orig<typeof import('@/lib/rmh-research/cosci/openalex.server')>()),
  oaFree: m.oaFree,
  oaPaid: m.oaPaid,
}));

const { route } = await import('@/lib/rmh-research/api/research.library.connections.server');
const { fingerprint } = await import('@/lib/rmh-research/cosci/connections.server');
const { invalidateCachedPrefix } = await import('@/lib/cached.server');

const fixture = (name: string) => JSON.parse(readFileSync(join(__dirname, 'fixtures', 'cosci', name), 'utf8'));
const seedsRaw = fixture('oa-foundations-seeds.json').results as { id: string }[];
const citersRaw = fixture('oa-citers-of-seeds.json');
const short = (id: string) => id.replace('https://openalex.org/', '');
const SEEDS = seedsRaw.map((r) => short(r.id));
const candidatesRaw = fixture('oa-connection-candidates.json').results as { id: string }[];
const rawById = new Map([...seedsRaw, ...candidatesRaw].map((r) => [short(r.id), r]));

let ip = 10;
const call = async (qs = '') => {
  const res = await route.handlers.GET!({
    request: new Request(`https://rmhstudios.com/api/research/library/connections${qs}`, {
      headers: { cookie: 'better-auth.session_token=t', 'x-forwarded-for': `203.0.113.${ip++}` },
    }),
    params: {},
  });
  return { res, body: (await res.json()) as ConnectionsResponse };
};

function library(ids: string[], extra: string[] = [], pmids = 0) {
  m.findMany.mockImplementation(async (args: { where: { workId?: unknown }; take: number }) =>
    args.where.workId ? ids.slice(0, args.take).map((workId) => ({ workId })) : [...ids, ...extra].map((workId) => ({ workId })),
  );
  m.count.mockImplementation(async (args: { where: { workId: { startsWith: string } } }) =>
    args.where.workId.startsWith === 'W' ? ids.length : pmids,
  );
}

beforeEach(async () => {
  await invalidateCachedPrefix('rr:cs:');
  m.session.mockReset().mockResolvedValue({ user: { id: 'u1' }, session: { id: 's1', userId: 'u1' } });
  m.findMany.mockReset();
  m.count.mockReset();
  m.oaFree.mockReset().mockImplementation(async (path: string) => rawById.get(path.replace('/works/', '')) ?? null);
  m.oaPaid.mockReset().mockImplementation(async (_p: string, params: { filter: string }) => {
    if (params.filter.startsWith('cites:')) return { ok: true, value: citersRaw };
    const asked = params.filter.replace('openalex_id:', '').split('|');
    return { ok: true, value: { results: asked.map((id) => rawById.get(id)).filter(Boolean) } };
  });
});

describe('GET /api/research/library/connections', () => {
  it('answers 401 signed out', async () => {
    m.session.mockResolvedValue(null);
    expect((await call()).res.status).toBe(401);
  });

  it('needs two saved papers OpenAlex knows, and asks nothing otherwise', async () => {
    library([SEEDS[0]!], [], 3);
    const { body } = await call();
    expect(body.result).toMatchObject({ reason: 'need-two', basis: { seeds: 1, outside: 3 } });
    expect(m.oaPaid).not.toHaveBeenCalled();
  });

  it('reads at most 200, narrows by tag, and gives every findMany a take', async () => {
    library(SEEDS);
    await call('?tag=sleep');
    for (const [args] of m.findMany.mock.calls) expect((args as { take?: number }).take).toBeGreaterThan(0);
    expect(m.findMany).toHaveBeenCalledWith(
      expect.objectContaining({ where: { userId: 'u1', tags: { has: 'sleep' }, workId: { startsWith: 'W' } }, take: 200 }),
    );
  });

  it('lists the connections privately, leaving out what the member saved elsewhere', async () => {
    library(SEEDS, ['W802254']);
    const { res, body } = await call();
    expect(res.headers.get('cache-control')).toBe('private, no-store');
    const r = body.result!;
    expect(r.reason).toBeNull();
    expect(r.basis).toMatchObject({ seeds: 16, read: 16, capped: false });
    expect(r.foundations[0]).toMatchObject({ work: { id: 'W2139826323' }, n: 5 });
    expect(r.foundations.map((x: { work: { id: string } }) => x.work.id)).not.toContain('W802254');
    expect(r.citing.length).toBeGreaterThan(0);
    expect(r.citing.every((x: { n: number }) => x.n >= 2)).toBe(true);
    expect(r.pairs[0]).toMatchObject({ a: { id: 'W13109001' }, b: { id: 'W2084451542' }, shared: 13 });
    // The map: all 16 papers are the member's, then candidates; nothing saved elsewhere is on it.
    const map = r.map!;
    expect(map.nodes.filter((n) => n.mine)).toHaveLength(16);
    expect(map.nodes.filter((n) => !n.mine).length).toBeGreaterThan(0);
    expect(map.nodes.map((n) => n.id)).not.toContain('W802254');
    expect(map.edges.length).toBeGreaterThan(0);
    expect(map.groups.reduce((sum, g) => sum + g.size, 0)).toBe(map.nodes.length);
  });

  it('keeps the result under a fingerprint of the papers, and a peek asks nothing', async () => {
    library(SEEDS);
    expect((await call('?peek=1')).body.result).toBeNull();
    expect(m.oaPaid).not.toHaveBeenCalled();
    await call();
    const spent = m.oaPaid.mock.calls.length;
    const peek = await call('?peek=1');
    expect(peek.body.result).not.toBeNull();
    expect(m.oaPaid.mock.calls.length).toBe(spent);
    expect(fingerprint([...SEEDS].reverse())).toBe(fingerprint(SEEDS));
    expect(fingerprint(SEEDS)).toMatch(/^[0-9a-f]{32}$/);
  });

  it('skips the citing list when the gate refuses it, works out the rest, and keeps nothing', async () => {
    library(SEEDS);
    const real = m.oaPaid.getMockImplementation()!;
    m.oaPaid.mockImplementation(async (p: string, params: { filter: string }, who: unknown) =>
      params.filter.startsWith('cites:') ? { ok: false, reason: 'shut', until: '2026-12-15T00:00:00.000Z' } : real(p, params, who),
    );
    const { body } = await call();
    expect(body.result).toMatchObject({ citing: [], citingSkipped: 'shut' });
    expect(body.result!.foundations.length).toBeGreaterThan(0);
    expect((await call('?peek=1')).body.result).toBeNull();
  });
});
