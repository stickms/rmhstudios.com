/**
 * Notices on saved papers (F7): DOIs go to Crossref in batches of 50, a DOI holding a comma goes singly, a batch
 * Crossref refuses with a 400 is asked again in tens, a failed batch is reported as partial and caches nothing for its
 * DOIs, and only papers with a notice are listed. The Crossref client and the database are stand-ins; the batch reader
 * is fed a real Crossref list response (fixtures/crossref/doi-batch-updated-by.json), and the cache, mapping and
 * route are real.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const m = vi.hoisted(() => ({ session: vi.fn(), findMany: vi.fn(), count: vi.fn(), batch: vi.fn(), single: vi.fn() }));

vi.mock('@/lib/auth', () => ({ auth: { api: { getSession: m.session } } }));
vi.mock('@/lib/prisma.server', () => ({
  prisma: { researchSavedWork: { findMany: m.findMany, count: m.count } },
  prismaRead: {},
}));
vi.mock('@/lib/rmh-research/scholar/clients/crossref.server', async (orig) => ({
  ...(await orig<typeof import('@/lib/rmh-research/scholar/clients/crossref.server')>()),
  crossrefNoticeBatch: m.batch,
  crossrefNoticeRecord: m.single,
}));

const { route } = await import('@/lib/rmh-research/api/research.library.notices.server');
const { NOTICE_SEEDS } = await import('@/lib/rmh-research/library/notices.server');
const { invalidateCachedPrefix } = await import('@/lib/cached.server');
const { SourceError } = await import('@/lib/rmh-research/scholar/net/http.server');

const body = JSON.parse(readFileSync(join(__dirname, 'fixtures', 'crossref', 'doi-batch-updated-by.json'), 'utf8')) as {
  message: { items: { DOI: string }[] };
};
const real = new Map(body.message.items.map((i) => [i.DOI.toLowerCase(), i]));
const WAKEFIELD = '10.1016/s0140-6736(97)11096-0';
const LECUN = '10.1038/nature14539';

const saved = (dois: string[]) => dois.map((doi, i) => ({ workId: `W${100 + i}`, doi, title: `Paper ${i}` }));
const many = (n: number) => Array.from({ length: n }, (_, i) => `10.1000/lib-notices-${i}`);

let ip = 10;
const call = async () => {
  const res = await route.handlers.GET!({
    request: new Request('https://rmhstudios.com/api/research/library/notices', {
      headers: { cookie: 'better-auth.session_token=t', 'x-forwarded-for': `203.0.113.${ip++}` },
    }),
    params: {},
  });
  return { res, body: (await res.json()) as Record<string, unknown> & { items: { workId: string; doi: string; group: string; notices: unknown[] }[] } };
};

beforeEach(async () => {
  await invalidateCachedPrefix('rr:cr:notice:');
  m.session.mockReset().mockResolvedValue({ user: { id: 'u1' }, session: { id: 's1', userId: 'u1' } });
  m.findMany.mockReset();
  m.count.mockReset();
  m.batch.mockReset().mockImplementation(async (dois: string[]) => new Map(dois.flatMap((d) => (real.has(d) ? [[d, real.get(d)]] : []))));
  m.single.mockReset().mockResolvedValue(null);
});

function library(dois: string[], total = dois.length) {
  m.findMany.mockResolvedValue(saved(dois));
  m.count.mockResolvedValue(total);
}

describe('GET /api/research/library/notices', () => {
  it('answers 401 signed out and asks nothing', async () => {
    m.session.mockResolvedValue(null);
    expect((await call()).res.status).toBe(401);
    expect(m.batch).not.toHaveBeenCalled();
  });

  it('reads the 200 most recently touched papers with a DOI, privately', async () => {
    library([WAKEFIELD, LECUN]);
    const { res } = await call();
    expect(res.headers.get('cache-control')).toBe('private, no-store');
    expect(m.findMany).toHaveBeenCalledWith(
      expect.objectContaining({ where: { userId: 'u1', doi: { not: null } }, orderBy: { updatedAt: 'desc' }, take: NOTICE_SEEDS }),
    );
  });

  it('lists only the papers with a notice, with the real retraction', async () => {
    library([WAKEFIELD, LECUN, '10.3390/arts8010026']);
    const { body } = await call();
    expect(body.items).toHaveLength(1);
    expect(body.items[0]).toMatchObject({ workId: 'W100', doi: WAKEFIELD, group: 'withdrawn' });
    expect(body.items[0]!.notices).toHaveLength(2);
    expect(body).toMatchObject({ withDoi: 3, asked: 3, resolved: 3, capped: false, status: 'ok' });
  });

  it('asks in batches of 50 and keeps the answers for a day', async () => {
    library(many(120));
    await call();
    expect(m.batch.mock.calls.map(([d]) => (d as string[]).length)).toEqual([50, 50, 20]);
    await call();
    expect(m.batch).toHaveBeenCalledTimes(3);
  });

  it('asks a DOI holding a comma singly', async () => {
    library([LECUN, '10.1002/(sici)1097-4636(199706)35:3<351::aid-jbm9>3.0.co;2-c,x']);
    await call();
    expect(m.batch).toHaveBeenCalledWith([LECUN]);
    expect(m.single).toHaveBeenCalledTimes(1);
  });

  it('asks again in tens when Crossref refuses a batch with a 400', async () => {
    library(many(50));
    m.batch.mockRejectedValueOnce(new SourceError('crossref', 400, 'bad-request'));
    const { body } = await call();
    expect(m.batch.mock.calls.map(([d]) => (d as string[]).length)).toEqual([50, 10, 10, 10, 10, 10]);
    expect(body.status).toBe('ok');
  });

  it('reports a failed batch as partial and caches nothing for its DOIs', async () => {
    library(many(100));
    m.batch.mockImplementationOnce(async () => new Map()).mockRejectedValueOnce(new SourceError('crossref', 503, 'down'));
    const { body } = await call();
    expect(body).toMatchObject({ asked: 100, resolved: 50, status: 'partial' });
    m.batch.mockClear();
    await call();
    expect(m.batch.mock.calls.map(([d]) => (d as string[]).length)).toEqual([50]);
  });

  it('says down when Crossref answered for none', async () => {
    library([WAKEFIELD]);
    m.batch.mockRejectedValue(new SourceError('crossref', 0, 'timeout'));
    const { res, body } = await call();
    expect(res.status).toBe(200);
    expect(body).toMatchObject({ items: [], resolved: 0, status: 'down' });
  });

  it('says when the library holds more papers with a DOI than were read', async () => {
    library([LECUN], 340);
    expect((await call()).body).toMatchObject({ withDoi: 340, capped: true });
  });
});
