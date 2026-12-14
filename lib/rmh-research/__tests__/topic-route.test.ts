/**
 * GET /api/research/topic: members only and private; words or picks are required; words cost nothing; picks are named
 * from single records and listed in one paid call, kept a day for everyone; the overlay (saved, cites your saved
 * papers) is worked out per member and never kept; a refusal is never kept. The OpenAlex door is a stand-in fed with
 * real answers (fixtures/cosci: the "medieval trade" and "judicial review" autocompletes, the keywords
 * `short-sleep-duration` and `appetite`, and the first's 25 most cited works); the handler, schema, caches and counts are real.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { TopicResponse } from '@/lib/rmh-research/topics.contract';

const m = vi.hoisted(() => ({ session: vi.fn(), findMany: vi.fn(), oaFree: vi.fn(), oaPaid: vi.fn() }));

vi.mock('@/lib/auth', () => ({ auth: { api: { getSession: m.session } } }));
vi.mock('@/lib/prisma.server', () => ({ prisma: { researchSavedWork: { findMany: m.findMany } }, prismaRead: {} }));
vi.mock('@/lib/rmh-research/cosci/openalex.server', async (orig) => ({
  ...(await orig<typeof import('@/lib/rmh-research/cosci/openalex.server')>()),
  oaFree: m.oaFree,
  oaPaid: m.oaPaid,
}));

const { route } = await import('@/lib/rmh-research/api/research.topic.server');
const { invalidateCachedPrefix } = await import('@/lib/cached.server');

const fixture = (name: string) => JSON.parse(readFileSync(join(__dirname, 'fixtures', 'cosci', name), 'utf8'));
const LIST = fixture('oa-keyword-short-sleep-list.json');
const SEEDS = (fixture('oa-foundations-seeds.json').results as { id: string }[]).map((r) => r.id.replace('https://openalex.org/', ''));

let ip = 10;
const call = async (qs: string) => {
  const res = await route.handlers.GET!({
    request: new Request(`https://rmhstudios.com/api/research/topic${qs}`, {
      headers: { cookie: 'better-auth.session_token=t', 'x-forwarded-for': `203.0.113.${ip++}` },
    }),
    params: {},
  });
  return { res, body: (await res.json()) as TopicResponse };
};

beforeEach(async () => {
  await invalidateCachedPrefix('rr:oa:');
  await invalidateCachedPrefix('rr:cs:topic:');
  m.session.mockReset().mockResolvedValue({ user: { id: 'u1' }, session: { id: 's1', userId: 'u1' } });
  m.findMany.mockReset().mockResolvedValue(SEEDS.map((workId) => ({ workId })));
  m.oaFree.mockReset().mockImplementation(async (path: string) => {
    if (path === '/autocomplete/keywords') return fixture('oa-ac-keywords-medtrade.json');
    if (path === '/autocomplete/topics') return fixture('oa-ac-topics-judicialreview.json');
    if (path === '/keywords/short-sleep-duration') return fixture('oa-keyword-short-sleep.json');
    return null;
  });
  m.oaPaid.mockReset().mockResolvedValue({ ok: true, value: LIST });
});

describe('GET /api/research/topic', () => {
  it('answers 401 signed out', async () => {
    m.session.mockResolvedValue(null);
    expect((await call('?q=medieval%20trade')).res.status).toBe(401);
  });

  it('needs words or picks, and refuses picks that are neither ids nor slugs', async () => {
    expect((await call('')).res.status).toBe(400);
    expect((await call('?pick=..%2Fworks')).res.status).toBe(400);
    expect((await call('?pick=T1,T2,T3,T4')).res.status).toBe(400);
    expect(m.oaFree).not.toHaveBeenCalled();
  });

  it('judges words for free, privately, and asks each autocomplete once a day', async () => {
    const { res, body } = await call('?q=medieval%20trade');
    expect(res.headers.get('cache-control')).toBe('private, no-store');
    expect(body.matches!.exact[0]).toMatchObject({ id: 'medieval-trade', name: 'medieval commerce', alias: 'medieval trade' });
    expect(body.list).toBeNull();
    expect(m.oaPaid).not.toHaveBeenCalled();
    await call('?q=Medieval%20%20Trade');
    expect(m.oaFree).toHaveBeenCalledTimes(2);
  });

  it('lists the papers carrying a pick, marking what the member saved and cites of theirs', async () => {
    const { body } = await call('?pick=short-sleep-duration');
    expect(body.picks).toEqual([{ kind: 'keyword', id: 'short-sleep-duration', name: 'short sleep duration', works: 4034 }]);
    const list = body.list!;
    expect(list).toMatchObject({ status: 'ok', total: 3856, order: 'cited', page: 1, narrow: null });
    expect(list.rows).toHaveLength(25);
    expect(list.rows[0]).toMatchObject({ work: { id: 'W2130357926' }, saved: false, citesSaved: 16 });
    expect(list.rows.find((r) => r.work.id === 'W2028026454')).toMatchObject({ saved: true });
    const [, params] = m.oaPaid.mock.calls[0]!;
    expect(params).toMatchObject({ filter: 'keywords.id:short-sleep-duration,is_paratext:false', sort: 'cited_by_count:desc', 'per-page': 25, page: 1 });
    expect(m.findMany).toHaveBeenCalledWith(expect.objectContaining({ take: expect.any(Number) }));
  });

  it('keeps the list for everyone and the overlay for no one', async () => {
    await call('?pick=short-sleep-duration');
    m.session.mockResolvedValue({ user: { id: 'u2' }, session: { id: 's2', userId: 'u2' } });
    m.findMany.mockResolvedValue([]);
    const { body } = await call('?pick=short-sleep-duration');
    expect(m.oaPaid).toHaveBeenCalledTimes(1);
    expect(body.list!.rows[0]).toMatchObject({ saved: false, citesSaved: 0 });
  });

  it('says why when the member or the gate refuses, keeps nothing, and asks again next time', async () => {
    m.oaPaid.mockResolvedValue({ ok: false, reason: 'member-spent', until: '2026-12-15T00:00:00.000Z' });
    const { body } = await call('?pick=short-sleep-duration');
    expect(body.list).toMatchObject({ status: 'member-spent', until: '2026-12-15T00:00:00.000Z', rows: [], total: null });
    await call('?pick=short-sleep-duration');
    expect(m.oaPaid).toHaveBeenCalledTimes(2);
  });

  it('offers to drop the broadest pick when two leave fewer than five papers', async () => {
    m.oaFree.mockImplementation(async (path: string) =>
      path === '/keywords/short-sleep-duration'
        ? fixture('oa-keyword-short-sleep.json')
        : path === '/keywords/appetite'
          ? fixture('oa-keyword-appetite.json')
          : null,
    );
    m.oaPaid.mockResolvedValue({ ok: true, value: { meta: { count: 3 }, results: LIST.results.slice(0, 3) } });
    const { body } = await call('?pick=short-sleep-duration,appetite');
    expect(body.list!.narrow).toEqual({ drop: { kind: 'keyword', id: 'appetite', name: 'appetite', works: 19300 } });
  });

  it('names a pick OpenAlex does not hold and lists nothing', async () => {
    const { body } = await call('?pick=no-such-keyword');
    expect(body).toMatchObject({ picks: [], missing: ['no-such-keyword'], list: null });
    expect(m.oaPaid).not.toHaveBeenCalled();
  });
});
