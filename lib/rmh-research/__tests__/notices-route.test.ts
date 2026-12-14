/**
 * GET /api/research/work/notices: a Crossref failure answers 503 and is never cached as "no notice", a DOI Crossref
 * does not hold answers 200 with `inCrossref: false`, and a malformed DOI is refused before anything is asked. The
 * Crossref client is a stand-in; the handler, schema, cache and mapping are the real ones.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const cr = vi.hoisted(() => ({ record: vi.fn() }));
// The route is public and never reads a session or the database; the wrapper's imports only need to load.
vi.mock('@/lib/auth', () => ({ auth: { api: { getSession: vi.fn(async () => null) } } }));
vi.mock('@/lib/prisma.server', () => ({ prisma: {}, prismaRead: {} }));
vi.mock('@/lib/rmh-research/scholar/clients/crossref.server', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/lib/rmh-research/scholar/clients/crossref.server')>()),
  crossrefNoticeRecord: cr.record,
}));

const { route } = await import('@/lib/rmh-research/api/research.work.notices.server');
const { SourceError } = await import('@/lib/rmh-research/scholar/net/http.server');

let ip = 10;
const call = (doi: string) =>
  route.handlers.GET!({
    request: new Request(`https://rmhstudios.com/api/research/work/notices?doi=${encodeURIComponent(doi)}`, {
      headers: { 'x-forwarded-for': `203.0.113.${ip++}` },
    }),
    params: {},
  });

beforeEach(() => cr.record.mockReset());

describe('GET /api/research/work/notices', () => {
  it('answers 503 when Crossref does not answer, and asks again next time', async () => {
    cr.record.mockRejectedValueOnce(new SourceError('crossref', 503, 'down'));
    const res = await call('10.1000/notices-down');
    expect(res.status).toBe(503);
    expect(res.headers.get('cache-control')).toBe('no-store');
    cr.record.mockResolvedValueOnce({ 'updated-by': [] });
    const again = await call('10.1000/notices-down');
    expect(again.status).toBe(200);
    expect(cr.record).toHaveBeenCalledTimes(2);
  });

  it('answers 200 with inCrossref false for a DOI Crossref does not hold', async () => {
    cr.record.mockResolvedValueOnce(null);
    const res = await call('10.5061/dryad.notheld');
    expect(res.status).toBe(200);
    const body = (await res.json()) as { inCrossref: boolean; notices: unknown[] };
    expect(body.inCrossref).toBe(false);
    expect(body.notices).toEqual([]);
  });

  it('keeps a good answer, so the next read does not ask Crossref', async () => {
    cr.record.mockResolvedValueOnce({ 'updated-by': [{ DOI: '10.1/r', type: 'retraction', source: 'retraction-watch', updated: { 'date-parts': [[2010, 2, 6]] } }] });
    const first = (await (await call('10.1000/kept')).json()) as { notices: { kind: string }[] };
    const second = (await (await call('10.1000/kept')).json()) as { notices: { kind: string }[] };
    expect(first.notices[0]!.kind).toBe('retraction');
    expect(second).toEqual(first);
    expect(cr.record).toHaveBeenCalledTimes(1);
  });

  it('refuses a malformed DOI with 400 and asks nothing', async () => {
    for (const bad of ['x', 'not-a-doi', '10.1/../../works?rows=1000']) {
      const res = await call(bad);
      expect(res.status, bad).toBe(400);
    }
    expect(cr.record).not.toHaveBeenCalled();
  });
});
