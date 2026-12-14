/**
 * /api/research/watches and /api/research/watches/item: members only and private; a watch is named by the server
 * from OpenAlex's free single records (a real one: the keyword `medieval-trade`, displayed as "medieval commerce");
 * the picks are stored in one canonical order; ten at most; watching a set again turns its email back on; a member
 * can switch or remove only their own. The watch table is an in-memory stand-in with the real unique rule.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { WatchList, WatchView } from '@/lib/rmh-research/watches.contract';
import { WATCH_LIMIT } from '@/lib/rmh-research/watch/watch';

interface Row {
  id: string;
  userId: string;
  picks: string;
  names: unknown;
  email: boolean;
  lastRunAt: Date | null;
  createdAt: Date;
}

const m = vi.hoisted(() => ({ rows: [] as Row[], session: vi.fn(), oaFree: vi.fn() }));

vi.mock('@/lib/auth', () => ({ auth: { api: { getSession: m.session } } }));
vi.mock('@/lib/prisma.server', () => {
  let seq = 0;
  const mine = (w: { userId?: string; id?: string }) => (r: Row) => (!w.userId || r.userId === w.userId) && (!w.id || r.id === w.id);
  const researchWatch = {
    findMany: vi.fn(async ({ where }: { where: { userId: string } }) =>
      m.rows.filter(mine(where)).sort((a, b) => b.createdAt.getTime() - a.createdAt.getTime()),
    ),
    findUnique: vi.fn(async ({ where }: { where: { userId_picks: { userId: string; picks: string } } }) =>
      m.rows.find((r) => r.userId === where.userId_picks.userId && r.picks === where.userId_picks.picks) ?? null,
    ),
    findFirst: vi.fn(async ({ where }: { where: { userId: string; id: string } }) => m.rows.find(mine(where)) ?? null),
    count: vi.fn(async ({ where }: { where: { userId: string } }) => m.rows.filter(mine(where)).length),
    update: vi.fn(async ({ where, data }: { where: { id: string }; data: Partial<Row> }) => Object.assign(m.rows.find((r) => r.id === where.id)!, data)),
    upsert: vi.fn(async ({ where, create }: { where: { userId_picks: { userId: string; picks: string } }; create: Partial<Row> }) => {
      const hit = m.rows.find((r) => r.userId === where.userId_picks.userId && r.picks === where.userId_picks.picks);
      if (hit) return Object.assign(hit, { email: true });
      const row = { id: `cw${++seq}aaaaaaaa`, email: true, lastRunAt: null, createdAt: new Date(Date.UTC(2026, 11, 14, 0, seq)), ...create } as Row;
      m.rows.push(row);
      return row;
    }),
    updateMany: vi.fn(async ({ where, data }: { where: { id: string; userId: string }; data: Partial<Row> }) => {
      const hit = m.rows.filter(mine(where));
      for (const r of hit) Object.assign(r, data);
      return { count: hit.length };
    }),
    deleteMany: vi.fn(async ({ where }: { where: { id: string; userId: string } }) => {
      const before = m.rows.length;
      m.rows = m.rows.filter((r) => !mine(where)(r));
      return { count: before - m.rows.length };
    }),
  };
  return { prisma: { researchWatch }, prismaRead: {} };
});
vi.mock('@/lib/rmh-research/cosci/openalex.server', async (orig) => ({
  ...(await orig<typeof import('@/lib/rmh-research/cosci/openalex.server')>()),
  oaFree: m.oaFree,
}));

const { route: list } = await import('@/lib/rmh-research/api/research.watches.server');
const { route: item } = await import('@/lib/rmh-research/api/research.watches.item.server');
const { invalidateCachedPrefix } = await import('@/lib/cached.server');

const fixture = (name: string) => JSON.parse(readFileSync(join(__dirname, 'fixtures', 'cosci', name), 'utf8'));

let ip = 10;
const send = async (r: typeof list | typeof item, method: 'GET' | 'POST' | 'PATCH' | 'DELETE', path: string, body?: unknown) => {
  const handler = (r.handlers as Record<string, (a: { request: Request; params: object }) => Promise<Response>>)[method]!;
  const res = await handler({
    request: new Request(`https://rmhstudios.com${path}`, {
      method,
      headers: {
        cookie: 'better-auth.session_token=t',
        'x-forwarded-for': `203.0.113.${ip++ % 250}`,
        origin: 'https://rmhstudios.com',
        ...(body ? { 'content-type': 'application/json' } : {}),
      },
      ...(body ? { body: JSON.stringify(body) } : {}),
    }),
    params: {},
  });
  return { res, body: (await res.json()) as Record<string, unknown> };
};
const add = (pick: string) => send(list, 'POST', '/api/research/watches', { pick });

beforeEach(async () => {
  await invalidateCachedPrefix('rr:oa:');
  m.rows = [];
  m.session.mockReset().mockResolvedValue({ user: { id: 'u1' }, session: { id: 's1', userId: 'u1' } });
  m.oaFree.mockReset().mockImplementation(async (path: string) => {
    if (path === '/keywords/medieval-trade') return fixture('oa-keyword-medieval-trade.json');
    if (path === '/keywords/short-sleep-duration') return fixture('oa-keyword-short-sleep.json');
    return null;
  });
});

describe('/api/research/watches', () => {
  it('answers 401 signed out', async () => {
    m.session.mockResolvedValue(null);
    expect((await send(list, 'GET', '/api/research/watches')).res.status).toBe(401);
    expect((await add('medieval-trade')).res.status).toBe(401);
  });

  it('names a watch from OpenAlex, stores its picks in one order, and lists it privately', async () => {
    const { res, body } = await add('short-sleep-duration,medieval-trade');
    expect(res.status).toBe(200);
    const watch = body.watch as WatchView;
    expect(watch).toMatchObject({
      picks: 'medieval-trade,short-sleep-duration',
      names: [
        { kind: 'keyword', id: 'medieval-trade', name: 'medieval commerce' },
        { kind: 'keyword', id: 'short-sleep-duration', name: 'short sleep duration' },
      ],
      email: true,
      lastRunAt: null,
    });
    const got = await send(list, 'GET', '/api/research/watches');
    expect(got.res.headers.get('cache-control')).toContain('no-store');
    expect((got.body as unknown as WatchList).watches.map((w) => w.picks)).toEqual(['medieval-trade,short-sleep-duration']);
    expect((got.body as unknown as WatchList).limit).toBe(WATCH_LIMIT);
  });

  it('refuses picks OpenAlex does not hold, malformed picks, and more than ten watches', async () => {
    expect((await add('no-such-keyword')).res.status).toBe(404);
    expect((await add('Not A Slug')).res.status).toBe(400);
    expect((await add('a,b,c,d')).res.status).toBe(400);
    // Ten watches already stored, so the eleventh is refused before OpenAlex is asked for its name.
    m.rows = Array.from({ length: WATCH_LIMIT }, (_, i) => ({
      id: `cs${i}aaaaaaaa`,
      userId: 'u1',
      picks: `T1000${i}`,
      names: [{ kind: 'topic', id: `T1000${i}`, name: `T1000${i}` }],
      email: true,
      lastRunAt: null,
      createdAt: new Date(Date.UTC(2026, 11, 1, i)),
    }));
    m.oaFree.mockClear();
    const over = await add('medieval-trade');
    expect(over.res.status).toBe(413);
    expect(over.body.code).toBe('QUOTA_EXCEEDED');
    expect(m.rows).toHaveLength(WATCH_LIMIT);
    expect(m.oaFree).not.toHaveBeenCalled();
  });

  it('turns the email back on when a set already watched is watched again, without a second row', async () => {
    const first = (await add('medieval-trade')).body.watch as WatchView;
    await send(item, 'PATCH', '/api/research/watches/item', { id: first.id, email: false });
    expect(m.rows[0]!.email).toBe(false);
    const again = (await add('medieval-trade')).body.watch as WatchView;
    expect(again.id).toBe(first.id);
    expect(again.email).toBe(true);
    expect(m.rows).toHaveLength(1);
  });
});

describe('/api/research/watches/item', () => {
  it("switches and removes only the member's own watch", async () => {
    const mine = (await add('medieval-trade')).body.watch as WatchView;
    m.session.mockResolvedValue({ user: { id: 'u2' }, session: { id: 's2', userId: 'u2' } });
    expect((await send(item, 'PATCH', '/api/research/watches/item', { id: mine.id, email: false })).res.status).toBe(404);
    expect((await send(item, 'DELETE', `/api/research/watches/item?id=${mine.id}`)).body).toEqual({ removed: false });
    expect(m.rows).toHaveLength(1);

    m.session.mockResolvedValue({ user: { id: 'u1' }, session: { id: 's1', userId: 'u1' } });
    const off = await send(item, 'PATCH', '/api/research/watches/item', { id: mine.id, email: false });
    expect((off.body.watch as WatchView).email).toBe(false);
    expect((await send(item, 'DELETE', `/api/research/watches/item?id=${mine.id}`)).body).toEqual({ removed: true });
    expect(m.rows).toHaveLength(0);
  });
});
