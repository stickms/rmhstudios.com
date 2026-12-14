/**
 * The weekly watch run: who is served, one list call per watched set shared by everyone who watches it, only papers
 * new to each watch, one email per member a day, and what a watch remembers afterwards. A run that the gate refuses,
 * that runs out of credits or that loses OpenAlex serves no one further and leaves them due. The OpenAlex job door
 * and `sendOnce` are stand-ins (the lists are real: fixtures/cosci, the newest works tagged `medieval-trade` and
 * `short-sleep-duration`); the run, the cache, the email and the watch table's rules are real.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { WATCH_RUN_CREDITS } from '@/lib/rmh-research/watch/watch';

interface Row {
  id: string;
  userId: string;
  picks: string;
  names: unknown;
  email: boolean;
  lastRunAt: Date | null;
  sentIds: string[];
  createdAt: Date;
  user: { email: string | null; bannedUntil: Date | null };
}

const m = vi.hoisted(() => ({ rows: [] as Row[], oaJob: vi.fn(), oaJobStart: vi.fn(), sendOnce: vi.fn() }));

vi.mock('@/lib/prisma.server', () => {
  const pick = (r: Row) => ({ ...r, user: { email: r.user.email } });
  const researchWatch = {
    findMany: vi.fn(async ({ where }: { where: { email: boolean } }) =>
      m.rows
        .filter((r) => r.email === where.email && (!r.user.bannedUntil || r.user.bannedUntil <= new Date('2026-12-14T15:17:00Z')))
        .sort((a, b) => (a.userId < b.userId ? -1 : a.userId > b.userId ? 1 : a.createdAt.getTime() - b.createdAt.getTime()))
        .map(pick),
    ),
    updateMany: vi.fn(async ({ where, data }: { where: { id: { in: string[] } }; data: Partial<Row> }) => {
      for (const r of m.rows) if (where.id.in.includes(r.id)) Object.assign(r, data);
      return { count: where.id.in.length };
    }),
    update: vi.fn(async ({ where, data }: { where: { id: string }; data: Partial<Row> }) => {
      const r = m.rows.find((x) => x.id === where.id)!;
      Object.assign(r, data);
      return r;
    }),
  };
  return { prisma: { researchWatch, $transaction: async (ops: Promise<unknown>[]) => Promise.all(ops) }, prismaRead: {} };
});
vi.mock('@/lib/rmh-research/cosci/openalex.server', async (orig) => ({
  ...(await orig<typeof import('@/lib/rmh-research/cosci/openalex.server')>()),
  oaJob: m.oaJob,
  oaJobStart: m.oaJobStart,
}));
vi.mock('@/lib/email/deliveries.server', () => ({ sendOnce: m.sendOnce }));

const { runWatches } = await import('@/lib/rmh-research/watch/run.server');
const { invalidateCachedPrefix } = await import('@/lib/cached.server');
const { SourceError } = await import('@/lib/rmh-research/scholar/net/http.server');

const fixture = (name: string) => JSON.parse(readFileSync(join(__dirname, 'fixtures', 'cosci', name), 'utf8'));
const MEDTRADE = fixture('oa-watch-medieval-trade.json');
const SLEEP = fixture('oa-watch-short-sleep.json');
const MED_IDS = (MEDTRADE.results as { id: string }[]).map((r) => r.id.replace('https://openalex.org/', ''));
const NOW = new Date('2026-12-14T15:17:00Z');
const WEEK_AGO = new Date('2026-12-07T15:17:00Z');

const MED_NAMES = [{ kind: 'keyword', id: 'medieval-trade', name: 'medieval commerce' }];
const SLEEP_NAMES = [{ kind: 'keyword', id: 'short-sleep-duration', name: 'short sleep duration' }];

let n = 0;
function watch(userId: string, picks: string, names: unknown, over: Partial<Row> = {}): Row {
  n++;
  return {
    id: `w${n}`,
    userId,
    picks,
    names,
    email: true,
    lastRunAt: WEEK_AGO,
    sentIds: [],
    createdAt: new Date(Date.UTC(2026, 10, n)),
    user: { email: `${userId}@example.test`, bannedUntil: null },
    ...over,
  };
}

beforeEach(async () => {
  vi.stubEnv('BETTER_AUTH_SECRET', 'test-secret-for-unsubscribe-tokens-0123456789');
  await invalidateCachedPrefix('rr:cs:watch:');
  m.rows = [];
  m.oaJobStart.mockReset().mockResolvedValue({ ok: true });
  m.oaJob.mockReset().mockImplementation(async (_path: string, params: { filter: string }) => {
    if (params.filter.startsWith('keywords.id:medieval-trade,')) return MEDTRADE;
    if (params.filter.startsWith('keywords.id:short-sleep-duration,')) return SLEEP;
    return { results: [] };
  });
  m.sendOnce.mockReset().mockResolvedValue('sent');
});

describe('the weekly watch run', () => {
  it('lists each watched set once for everyone watching it, and emails each member what is new to them', async () => {
    m.rows = [
      watch('ana', 'medieval-trade', MED_NAMES),
      watch('ana', 'short-sleep-duration', SLEEP_NAMES),
      watch('ben', 'medieval-trade', MED_NAMES, { sentIds: MED_IDS.slice(0, 20) }),
    ];
    const res = await runWatches(NOW);
    expect(res).toMatchObject({ members: 2, due: 2, sent: 2, empty: 0, failed: 0, sets: 2, stopped: null });
    expect(m.oaJob).toHaveBeenCalledTimes(2);
    expect(m.oaJobStart).toHaveBeenCalledWith(2);
    expect(m.oaJob.mock.calls[0]![1]).toMatchObject({
      filter: 'keywords.id:medieval-trade,is_paratext:false,to_publication_date:2026-12-14,from_publication_date:2026-11-23',
      sort: 'publication_date:desc',
      'per-page': 25,
    });

    const ana = m.sendOnce.mock.calls.find((c) => c[0].userId === 'ana')![0];
    expect(ana).toMatchObject({ kind: 'digest', dedupeKey: 'research:2026-12-14', to: 'ana@example.test', subject: '49 new papers on 2 topics you watch' });
    expect(ana.headers['List-Unsubscribe']).toMatch(/^<https:\/\/rmhstudios\.com\/api\/email\/unsubscribe\?token=.+&list=research>$/);
    const ben = m.sendOnce.mock.calls.find((c) => c[0].userId === 'ben')![0];
    expect(ben.subject).toBe('4 new papers on medieval commerce');
    expect(ben.html).not.toContain(MED_IDS[0]);
    expect(ben.html).toContain(MED_IDS[20]);

    // Each watch now remembers every new paper, newest first, and was served now.
    const benWatch = m.rows.find((r) => r.userId === 'ben')!;
    expect(benWatch.sentIds.slice(0, 4)).toEqual(MED_IDS.slice(20));
    expect(benWatch.sentIds).toHaveLength(24);
    expect(benWatch.lastRunAt).toEqual(NOW);
  });

  it('serves no one whose slot has not come round, and leaves out members without an address, or banned', async () => {
    m.rows = [
      watch('ana', 'medieval-trade', MED_NAMES, { lastRunAt: new Date('2026-12-12T15:17:00Z') }),
      watch('ben', 'medieval-trade', MED_NAMES, { user: { email: null, bannedUntil: null } }),
      watch('cy', 'medieval-trade', MED_NAMES, { user: { email: 'cy@example.test', bannedUntil: new Date('2027-01-01') } }),
      watch('dee', 'medieval-trade', MED_NAMES, { email: false }),
    ];
    const res = await runWatches(NOW);
    expect(res).toMatchObject({ members: 1, due: 0, sent: 0 });
    expect(m.oaJobStart).not.toHaveBeenCalled();
    expect(m.oaJob).not.toHaveBeenCalled();
  });

  it('sends nothing when nothing is new, and still counts the member served', async () => {
    m.rows = [watch('ana', 'medieval-trade', MED_NAMES, { sentIds: MED_IDS })];
    const res = await runWatches(NOW);
    expect(res).toMatchObject({ sent: 0, empty: 1 });
    expect(m.sendOnce).not.toHaveBeenCalled();
    expect(m.rows[0]!.lastRunAt).toEqual(NOW);
  });

  it('remembers nothing when the email failed, and records a send an earlier attempt made today', async () => {
    m.rows = [watch('ana', 'medieval-trade', MED_NAMES), watch('ben', 'medieval-trade', MED_NAMES)];
    m.sendOnce.mockImplementation(async (msg: { userId: string }) => (msg.userId === 'ana' ? 'failed' : 'duplicate'));
    const res = await runWatches(NOW);
    expect(res).toMatchObject({ sent: 0, failed: 1 });
    const [ana, ben] = m.rows;
    expect(ana!.sentIds).toEqual([]);
    expect(ana!.lastRunAt).toEqual(WEEK_AGO);
    expect(ben!.sentIds).toHaveLength(24);
    expect(ben!.lastRunAt).toEqual(NOW);
  });

  it('starts nothing when the gate says the job lane cannot afford it', async () => {
    m.rows = [watch('ana', 'medieval-trade', MED_NAMES)];
    m.oaJobStart.mockResolvedValue({ ok: false, until: '2026-12-15T00:00:00.000Z' });
    const res = await runWatches(NOW);
    expect(res.stopped).toBe('gate');
    expect(m.oaJob).not.toHaveBeenCalled();
    expect(m.rows[0]!.lastRunAt).toEqual(WEEK_AGO);
  });

  it('stops when OpenAlex fails, serving the rest the next day, longest-served first', async () => {
    m.rows = [
      watch('ana', 'medieval-trade', MED_NAMES, { lastRunAt: new Date('2026-12-06T15:17:00Z') }),
      watch('ben', 'short-sleep-duration', SLEEP_NAMES, { lastRunAt: new Date('2026-12-01T15:17:00Z') }),
    ];
    m.oaJob.mockImplementation(async (_p: string, params: { filter: string }) => {
      if (params.filter.startsWith('keywords.id:short-sleep-duration,')) return SLEEP;
      throw new SourceError('openalex', 0, 'budget', 'OpenAlex job lane closed (cap)', Date.parse('2026-12-15T00:00:00Z'));
    });
    const res = await runWatches(NOW);
    expect(res).toMatchObject({ sent: 1, stopped: 'source' });
    expect(m.sendOnce.mock.calls.map((c) => c[0].userId)).toEqual(['ben']);
    expect(m.rows.find((r) => r.userId === 'ana')!.lastRunAt).toEqual(new Date('2026-12-06T15:17:00Z'));
  });

  it(`spends at most ${WATCH_RUN_CREDITS} list calls a run`, async () => {
    m.rows = Array.from({ length: WATCH_RUN_CREDITS + 5 }, (_, i) =>
      watch(`u${String(i).padStart(3, '0')}`, `kw-${i}`, [{ kind: 'keyword', id: `kw-${i}`, name: `keyword ${i}` }]),
    );
    const res = await runWatches(NOW);
    expect(m.oaJobStart).toHaveBeenCalledWith(WATCH_RUN_CREDITS);
    expect(m.oaJob).toHaveBeenCalledTimes(WATCH_RUN_CREDITS);
    expect(res).toMatchObject({ empty: WATCH_RUN_CREDITS, stopped: 'credits' });
    expect(m.rows.filter((r) => r.lastRunAt === NOW)).toHaveLength(WATCH_RUN_CREDITS);
  });
});
