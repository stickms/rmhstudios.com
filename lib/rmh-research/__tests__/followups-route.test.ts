/**
 * POST /api/research/work/followups: members only, private, the citers are read once and kept as stems (never their
 * text), a refusal is never kept, and the member's sentences are not stored. The OpenAlex door is a stand-in fed with
 * 20 real citing records of Taheri 2004 (titles and keywords; fixtures/cosci/oa-citers-taheri-rows.json); the handler,
 * schema, cache and matcher are real.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const m = vi.hoisted(() => ({ session: vi.fn(), oaPaid: vi.fn() }));

vi.mock('@/lib/auth', () => ({ auth: { api: { getSession: m.session } } }));
vi.mock('@/lib/prisma.server', () => ({ prisma: {}, prismaRead: {} }));
vi.mock('@/lib/rmh-research/cosci/openalex.server', async (orig) => ({
  ...(await orig<typeof import('@/lib/rmh-research/cosci/openalex.server')>()),
  oaPaid: m.oaPaid,
}));

const { route } = await import('@/lib/rmh-research/api/research.work.followups.server');
const { invalidateCachedPrefix, peekL1 } = await import('@/lib/cached.server');

const rows = JSON.parse(readFileSync(join(__dirname, 'fixtures', 'cosci', 'oa-citers-taheri-rows.json'), 'utf8'));
/** Taheri et al. 2004's own stated limitation. */
const APPETITE = 'Future studies need to examine the effect of regular short sleeping hours on appetite, food intake, and obesity.';

let ip = 10;
const call = (body: unknown) =>
  route.handlers.POST!({
    request: new Request('https://rmhstudios.com/api/research/work/followups', {
      method: 'POST',
      headers: {
        'content-type': 'application/json',
        cookie: 'better-auth.session_token=t',
        'x-forwarded-for': `203.0.113.${ip++}`,
      },
      body: JSON.stringify(body),
    }),
    params: {},
  });

beforeEach(async () => {
  await invalidateCachedPrefix('rr:cs:');
  m.session.mockReset().mockResolvedValue({ user: { id: 'u1' }, session: { id: 's1', userId: 'u1' } });
  m.oaPaid.mockReset().mockResolvedValue({ ok: true, value: rows });
});

describe('POST /api/research/work/followups', () => {
  it('answers 401 signed out and asks nothing', async () => {
    m.session.mockResolvedValue(null);
    expect((await call({ id: 'W2130357926', sentences: [APPETITE] })).status).toBe(401);
    expect(m.oaPaid).not.toHaveBeenCalled();
  });

  it('refuses a bad id, too many sentences and a sentence too short', async () => {
    expect((await call({ id: 'pmid:15602591', sentences: [APPETITE] })).status).toBe(400);
    expect((await call({ id: 'W2130357926', sentences: Array(7).fill(APPETITE) })).status).toBe(400);
    expect((await call({ id: 'W2130357926', sentences: ['too short'] })).status).toBe(400);
    expect(m.oaPaid).not.toHaveBeenCalled();
  });

  it('matches each sentence privately and reads the citers with one list call', async () => {
    const res = await call({ id: 'w2130357926', sentences: [APPETITE] });
    expect(res.status).toBe(200);
    expect(res.headers.get('cache-control')).toBe('private, no-store');
    const body = (await res.json()) as {
      among: number;
      matches: { work: { id: string }; words: string[]; from: string }[][];
      status: { openalex: string };
    };
    expect(body.among).toBe(20);
    expect(body.status.openalex).toBe('ok');
    expect(body.matches).toHaveLength(1);
    expect(body.matches[0]![0]).toMatchObject({ work: { id: 'W1978111787' }, words: ['appetite', 'food', 'intake'], from: 'title-keywords' });
    const [path, params] = m.oaPaid.mock.calls[0]!;
    expect(path).toBe('/works');
    expect(params).toMatchObject({ filter: 'cites:W2130357926,type:article|review|book-chapter|preprint', 'per-page': 100 });
  });

  it('keeps the citers as stems only, and never the sentences', async () => {
    await call({ id: 'W2130357926', sentences: [APPETITE] });
    const kept = peekL1('rr:cs:citers-text:v1:W2130357926') as { ok: true; citers: Record<string, unknown>[] };
    expect(Object.keys(kept.citers[0]!).sort()).toEqual(['citedBy', 'from', 'id', 'stems', 'title', 'year']);
    expect(JSON.stringify(kept)).not.toContain('Future studies need');
    await call({ id: 'W2130357926', sentences: [APPETITE] });
    expect(m.oaPaid).toHaveBeenCalledTimes(1);
  });

  it('says why when the gate refuses, and asks again next time', async () => {
    m.oaPaid.mockResolvedValueOnce({ ok: false, reason: 'member-spent', until: '2026-12-15T00:00:00.000Z' });
    const res = await call({ id: 'W2130357926', sentences: [APPETITE, APPETITE] });
    const body = (await res.json()) as { among: null; matches: unknown[][]; status: { openalex: string; until: string } };
    expect(body).toMatchObject({ among: null, matches: [[], []], status: { openalex: 'member-spent', until: '2026-12-15T00:00:00.000Z' } });
    await call({ id: 'W2130357926', sentences: [APPETITE] });
    expect(m.oaPaid).toHaveBeenCalledTimes(2);
  });
});
