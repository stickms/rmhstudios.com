/**
 * `POST /api/daily-puzzles/score` for the nonogram, over an in-memory `DailyPuzzleScore` table wrapped in
 * `shapeChecked`: the server regenerates the day's puzzle and accepts the run only when the submitted grid solves
 * it, so a forged grid is refused; a day that has not started in New York is refused; `dnf` ("Check was used") is
 * stored and ranks after a clean solve, never replacing a row that exists; the points are the server's, not the
 * client's. The board orders by time with `dnf` first-to-last, and the statistics count a checked solve as a solve.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { assertJsonSafe } from '@/lib/db/query-shape';
import { encodeGrid, generateNonogramWithSolution } from '@/lib/daily-puzzles/nonogram';
import { computeDailyStats } from '@/lib/daily-puzzles/stats';
import { buildLocalRows } from '@/lib/daily-puzzles/local-rows';
import { compareForMode } from '@/lib/daily-puzzles/following-schema';

type Row = {
  id: string;
  userId: string;
  gameMode: string;
  dateKey: string;
  score: number;
  dnf: boolean | null;
  timeSeconds: number | null;
  resultJson: unknown;
};

const NOW = new Date('2026-12-10T15:00:00Z'); // 10:00 in New York: the puzzle day is 2026-12-10
const TODAY = '2026-12-10';

const h = vi.hoisted(() => ({
  session: null as { user: { id: string; isAdmin: boolean } } | null,
  rows: [] as Row[],
  creates: [] as unknown[],
  updates: [] as unknown[],
  plays: [] as string[],
  findManyArgs: [] as unknown[],
  nextId: 1,
  /** A row another submit inserts just before this one's create (the race). */
  rival: null as Partial<Row> | null,
}));

vi.mock('@/lib/auth', () => ({ auth: { api: { getSession: vi.fn(async () => h.session) } } }));
vi.mock('@/lib/quests/engine.server', () => ({
  recordGamePlay: vi.fn(async (userId: string) => {
    h.plays.push(userId);
  }),
}));
vi.mock('@/lib/cached.server', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/lib/cached.server')>()),
  invalidateCached: vi.fn(async () => undefined),
}));

vi.mock('@/lib/prisma.server', async () => {
  const { shapeChecked } = await import('@/lib/db/query-shape');
  type Key = { userId: string; gameMode: string; dateKey: string };
  const dailyPuzzleScore = {
    findUnique: vi.fn(async (a: { where: { userId_gameMode_dateKey: Key } }) => {
      const k = a.where.userId_gameMode_dateKey;
      return h.rows.find((r) => r.userId === k.userId && r.gameMode === k.gameMode && r.dateKey === k.dateKey) ?? null;
    }),
    create: vi.fn(async (a: { data: Omit<Row, 'id'> }) => {
      // Another submit won the insert between this one's read and its write.
      if (h.rival) {
        h.rows.push({ id: `s${h.nextId++}`, ...a.data, ...h.rival });
        h.rival = null;
      }
      const d = a.data;
      if (h.rows.some((r) => r.userId === d.userId && r.gameMode === d.gameMode && r.dateKey === d.dateKey)) {
        throw Object.assign(new Error('Unique constraint failed'), { code: 'P2002' });
      }
      h.creates.push(a.data);
      const row = { id: `s${h.nextId++}`, ...a.data };
      h.rows.push(row);
      return row;
    }),
    update: vi.fn(async (a: { where: { id: string }; data: Partial<Row> }) => {
      h.updates.push(a.data);
      const row = h.rows.find((r) => r.id === a.where.id)!;
      return Object.assign(row, a.data);
    }),
    updateMany: vi.fn(
      async (a: {
        where: { id: string; OR: [{ dnf: true }, { timeSeconds: null }, { timeSeconds: { gt: number } }] };
        data: Partial<Row>;
      }) => {
        const limit = a.where.OR[2].timeSeconds.gt;
        const row = h.rows.find(
          (r) => r.id === a.where.id && (r.dnf === true || r.timeSeconds === null || r.timeSeconds > limit),
        );
        if (!row) return { count: 0 };
        h.updates.push(a.data);
        Object.assign(row, a.data);
        return { count: 1 };
      },
    ),
    findMany: vi.fn(async (a: { where: { gameMode: string; dateKey: string }; orderBy: unknown[]; take: number }) => {
      h.findManyArgs.push(a);
      return h.rows
        .filter((r) => r.gameMode === a.where.gameMode && r.dateKey === a.where.dateKey)
        .sort((x, y) => Number(!!x.dnf) - Number(!!y.dnf) || (x.timeSeconds ?? 1e9) - (y.timeSeconds ?? 1e9))
        .slice(0, a.take)
        .map((r) => ({
          score: r.score,
          moves: null,
          hintUsed: false,
          dnf: r.dnf,
          timeSeconds: r.timeSeconds,
          createdAt: new Date(NOW),
          user: { username: `user-${r.userId}`, name: null, image: null },
        }));
    }),
  };
  // The board leaves out members hidden from boards (opted out, banned): nobody is, here.
  const userProfile = { findMany: vi.fn(async () => []) };
  const user = { findMany: vi.fn(async () => []) };
  return { prisma: shapeChecked({ dailyPuzzleScore, userProfile, user }) };
});

type Handler = (a: { request: Request; params: Record<string, string> }) => Promise<Response>;

async function post(body: unknown) {
  const { route } = await import('@/lib/daily-puzzles/api/daily-puzzles.score.server');
  const handlers = route.handlers as Record<string, Handler>;
  const res = await handlers.POST!({
    request: new Request('https://rmhstudios.com/api/daily-puzzles/score', {
      method: 'POST',
      headers: {
        'content-type': 'application/json',
        'cf-connecting-ip': `${Math.random()}`,
        cookie: 'better-auth.session_token=abc',
      },
      body: JSON.stringify(body),
    }),
    params: {},
  });
  const text = await res.text();
  const json = (JSON.parse(text || 'null') ?? null) as Record<string, unknown> | null;
  if (json) assertJsonSafe(json);
  return { status: res.status, json };
}

const member = (id = 'u1') => {
  h.session = { user: { id, isAdmin: false } };
};

/** A correct submit for a day, with whatever the test overrides. */
const solved = (dateKey = TODAY, over: Record<string, unknown> = {}) => ({
  gameMode: 'nonogram',
  dateKey,
  timeSeconds: 90,
  score: 999, // a client's claim; the server ignores it
  resultJson: { rows: encodeGrid(generateNonogramWithSolution(dateKey).solution), checked: false },
  ...over,
});

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'] });
  vi.setSystemTime(NOW);
  h.session = null;
  h.rows = [];
  h.creates = [];
  h.updates = [];
  h.plays = [];
  h.findManyArgs = [];
  h.nextId = 1;
  h.rival = null;
});

describe('who may submit', () => {
  it('refuses a signed-out caller and writes nothing', async () => {
    expect((await post(solved())).status).toBe(401);
    expect(h.rows).toEqual([]);
  });
});

describe('the grid is verified on the server', () => {
  it('stores a correct grid with the time, the server points and only the replay data', async () => {
    member();
    const res = await post(
      solved(TODAY, { resultJson: { rows: solved().resultJson.rows, checked: false, extra: 'x' } }),
    );
    expect(res.status).toBe(200);
    expect(res.json).toEqual({ success: true, created: true });
    expect(h.rows).toHaveLength(1);
    expect(h.rows[0]).toMatchObject({
      userId: 'u1',
      gameMode: 'nonogram',
      dateKey: TODAY,
      timeSeconds: 90,
      score: 100,
      dnf: false,
      resultJson: { rows: solved().resultJson.rows, checked: false },
    });
    expect(h.plays).toEqual(['u1']);
  });

  it('refuses a forged grid: one wrong cell, an all-ink grid, a blank grid', async () => {
    member();
    const { solution } = generateNonogramWithSolution(TODAY);
    const flipped = solution.map((row) => [...row]);
    flipped[3]![4] = !flipped[3]![4];
    for (const grid of [
      flipped,
      solution.map((row) => row.map(() => true)),
      solution.map((row) => row.map(() => false)),
    ]) {
      const res = await post(solved(TODAY, { resultJson: { rows: encodeGrid(grid), checked: false } }));
      expect(res.status).toBe(400);
      expect(res.json).toMatchObject({ code: 'INVALID_INPUT' });
    }
    expect(h.rows).toEqual([]);
    expect(h.plays).toEqual([]);
  });

  it("refuses another day's solution, a wrong shape and a missing grid", async () => {
    member();
    const other = generateNonogramWithSolution('2026-12-09').solution;
    expect((await post(solved(TODAY, { resultJson: { rows: encodeGrid(other), checked: false } }))).status).toBe(400);
    expect((await post(solved(TODAY, { resultJson: { rows: ['1111'], checked: false } }))).status).toBe(400);
    expect((await post(solved(TODAY, { resultJson: { rows: 'not rows' } }))).status).toBe(400);
    expect((await post(solved(TODAY, { resultJson: undefined }))).status).toBe(400);
    expect(h.rows).toEqual([]);
  });

  it('refuses a missing, zero, fractional or absurd time', async () => {
    member();
    for (const timeSeconds of [undefined, 0, -5, 12.5, 10_801, '90']) {
      expect((await post(solved(TODAY, { timeSeconds }))).status).toBe(400);
    }
    expect(h.rows).toEqual([]);
  });

  it('refuses a day that has not started in New York', async () => {
    member();
    const res = await post(solved('2026-12-11'));
    expect(res.status).toBe(400);
    expect(h.rows).toEqual([]);
    expect(h.plays).toEqual([]);
  });

  it('accepts a past day (the desk keeps its recent days open)', async () => {
    member();
    expect((await post(solved('2026-12-05'))).status).toBe(200);
    expect(h.rows[0]).toMatchObject({ dateKey: '2026-12-05', score: 100 });
  });
});

describe('dnf means Check was used', () => {
  it('stores a checked solve as a dnf row worth fewer points', async () => {
    member();
    const body = solved(TODAY, { dnf: true, resultJson: { rows: solved().resultJson.rows, checked: true } });
    expect((await post(body)).json).toEqual({ success: true, created: true });
    expect(h.rows[0]).toMatchObject({ dnf: true, score: 50, timeSeconds: 90, resultJson: { checked: true } });
  });

  it('never lets a checked run replace a row that exists', async () => {
    member();
    await post(solved());
    const res = await post(solved(TODAY, { dnf: true, timeSeconds: 10 }));
    expect(res.json).toEqual({ success: true, improved: false });
    expect(h.rows).toHaveLength(1);
    expect(h.rows[0]).toMatchObject({ dnf: false, timeSeconds: 90 });
  });

  it('lets a clean solve replace a checked one, then only a faster one improve it', async () => {
    member();
    await post(solved(TODAY, { dnf: true, timeSeconds: 40 }));
    expect((await post(solved(TODAY, { timeSeconds: 120 }))).json).toEqual({ success: true, improved: true });
    expect(h.rows[0]).toMatchObject({ dnf: false, timeSeconds: 120, score: 100 });
    expect((await post(solved(TODAY, { timeSeconds: 120 }))).json).toEqual({ success: true, improved: false });
    expect((await post(solved(TODAY, { timeSeconds: 100 }))).json).toEqual({ success: true, improved: true });
    expect(h.rows[0]).toMatchObject({ timeSeconds: 100 });
    expect(h.rows).toHaveLength(1);
  });

  it('survives two submits racing for the insert: the loser becomes an update, and the faster clean run stays', async () => {
    member();
    // A checked run won the insert; this clean one then replaces it.
    h.rival = { dnf: true, timeSeconds: 30, score: 50 };
    expect((await post(solved(TODAY, { timeSeconds: 80 }))).json).toEqual({ success: true, improved: true });
    expect(h.rows).toHaveLength(1);
    expect(h.rows[0]).toMatchObject({ dnf: false, timeSeconds: 80, score: 100 });

    // A faster clean run won the insert; this slower one changes nothing.
    h.rows = [];
    h.rival = { dnf: false, timeSeconds: 50, score: 100 };
    expect((await post(solved(TODAY, { timeSeconds: 70 }))).json).toEqual({ success: true, improved: false });
    expect(h.rows).toHaveLength(1);
    expect(h.rows[0]).toMatchObject({ dnf: false, timeSeconds: 50 });
  });

  it('runs two submits at once and keeps exactly one row, the faster', async () => {
    member();
    const [a, b] = await Promise.all([
      post(solved(TODAY, { timeSeconds: 90 })),
      post(solved(TODAY, { timeSeconds: 60 })),
    ]);
    expect([a.status, b.status]).toEqual([200, 200]);
    expect(h.rows).toHaveLength(1);
    expect(h.rows[0]).toMatchObject({ timeSeconds: 60, dnf: false });
  });

  it('keeps one row per member and day, and another member gets their own', async () => {
    member('u1');
    await post(solved());
    member('u2');
    await post(solved(TODAY, { timeSeconds: 60 }));
    expect(h.rows.map((r) => r.userId).sort()).toEqual(['u1', 'u2']);
  });
});

describe('the board and the statistics', () => {
  it('lists the mode on the board, fastest clean solve first and a checked solve after every clean one', async () => {
    member('u1');
    await post(solved(TODAY, { timeSeconds: 200 }));
    member('u2');
    await post(solved(TODAY, { timeSeconds: 30, dnf: true }));
    member('u3');
    await post(solved(TODAY, { timeSeconds: 100 }));

    const { route } = await import('@/lib/daily-puzzles/api/daily-puzzles.leaderboard.server');
    const res = await (route.handlers as Record<string, Handler>).GET!({
      request: new Request(`https://rmhstudios.com/api/daily-puzzles/leaderboard?gameMode=nonogram&date=${TODAY}`, {
        headers: { 'cf-connecting-ip': `${Math.random()}` },
      }),
      params: {},
    });
    expect(res.status).toBe(200);
    const body = (await res.json()) as { leaderboard: { timeSeconds: number; dnf: boolean }[] };
    assertJsonSafe(body);
    // The query asks for `dnf` first, then the time: the same order GlobeSet's board uses.
    expect(h.findManyArgs[0]).toMatchObject({
      orderBy: [{ dnf: 'asc' }, { timeSeconds: 'asc' }, { createdAt: 'asc' }],
    });
    expect(body.leaderboard.map((e) => [e.timeSeconds, e.dnf])).toEqual([
      [100, false],
      [200, false],
      [30, true],
    ]);
  });

  it('ranks the friends board the same way', () => {
    const at = new Date('2026-12-10T12:00:00Z');
    const row = (timeSeconds: number, dnf: boolean) => ({ score: 0, moves: null, dnf, timeSeconds, createdAt: at });
    const order = [row(30, true), row(200, false), row(100, false)].sort((a, b) => compareForMode('nonogram', a, b));
    expect(order.map((r) => r.timeSeconds)).toEqual([100, 200, 30]);
  });

  it('counts a checked solve toward the streak and the solves, and ranks the statistics by time', () => {
    const stat = (dateKey: string, over: Partial<Row>) => ({
      gameMode: 'nonogram',
      dateKey,
      score: 100,
      moves: null,
      dnf: false as boolean | null,
      timeSeconds: 100 as number | null,
      ...over,
    });
    const stats = computeDailyStats(
      [stat('2026-12-08', { timeSeconds: 80 }), stat('2026-12-09', { dnf: true, timeSeconds: 55 }), stat(TODAY, {})],
      TODAY,
    );
    const mode = stats.modes.find((m) => m.mode === 'nonogram')!;
    expect(mode.metric).toBe('time');
    expect(mode.solved).toBe(3);
    expect(mode.currentStreak).toBe(3);
    expect(mode.best).toBe(55);
    expect(stats.totalSolves).toBe(3);
  });

  it('reads a local run into the same row the server stores (Check is the dnf)', () => {
    const rows = buildLocalRows(
      {
        nonogram: {
          [TODAY]: {
            puzzleDate: TODAY,
            score: 50,
            timeSeconds: 77,
            resultJson: { rows: [], checked: true },
            completedAt: NOW.toISOString(),
          },
        },
      },
      [],
    );
    expect(rows).toContainEqual({
      gameMode: 'nonogram',
      dateKey: TODAY,
      score: 50,
      moves: null,
      dnf: true,
      timeSeconds: 77,
    });
    expect(computeDailyStats(rows, TODAY).totalSolves).toBe(1);
  });
});
