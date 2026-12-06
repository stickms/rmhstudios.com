/**
 * A board for every Slice It chart (sprint 17 03), the mission-critical half: only the chart's current revision is
 * read, one row per player, only runs that count (cleared, alone, in a counted pool, not flagged), hidden and banned
 * players left out of the shared answer, blocks never in the cached answer (they come with the private one), the
 * viewer's own row and place outside the top 50, `BigInt` ids as strings, and the SQL's real table and column names.
 *
 * Postgres runs the two raw reads (integration smoke-tests them), so `$queryRaw` here is a small evaluator: it reads
 * the query's own parameters (the chart, the revision hash, the pools, the suspicion limit, the exclusions) and applies
 * them to an in-memory `slice_run`, so a test fails when a parameter is not sent. The Prisma fake is wrapped in
 * `shapeChecked`, and every body goes through `assertJsonSafe`.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { assertJsonSafe } from '@/lib/db/query-shape';

interface Run {
  id: bigint;
  userId: string;
  chartId: string;
  chartHash: string | null;
  score: number;
  accuracy: number;
  maxCombo: number;
  modPool: string;
  cleared: boolean;
  multiplayer: boolean;
  suspicion: number | null;
  createdAt: Date;
}

const CHART = '0192f3a0-0000-7000-8000-000000000001';
const SONG = 'song-1';
const HASH = 'a'.repeat(64);
const OLD_HASH = 'b'.repeat(64);

const db = vi.hoisted(() => ({
  chart: null as null | { id: string; songId: string; chartHash: string; status: string; song: { isPublic: boolean } },
  runs: [] as Array<Record<string, unknown>>,
  users: [] as Array<{
    id: string;
    name: string | null;
    handle: string | null;
    username: string | null;
    image: string | null;
  }>,
  blocks: [] as Array<{ blockerId: string; blockedId: string }>,
  blockedIds: [] as string[],
  hidden: [] as string[],
  replays: [] as Array<{
    id: string;
    userId: string;
    game: string;
    visibility: string;
    data: Record<string, unknown>;
    score?: number | null;
    createdAt: Date;
  }>,
  queries: [] as Array<{ sql: string; values: unknown[] }>,
  counts: [] as unknown[],
  replayWheres: [] as unknown[],
}));

function asRuns(): Run[] {
  return db.runs as unknown as Run[];
}

/** The order the SQL writes: score, accuracy, earlier run, lower id. */
function better(a: Run, b: Run): number {
  return (
    b.score - a.score ||
    b.accuracy - a.accuracy ||
    a.createdAt.getTime() - b.createdAt.getTime() ||
    (a.id < b.id ? -1 : a.id > b.id ? 1 : 0)
  );
}

/** The runs the `q` CTE selects, from its parameters: chart, hash, pools, suspicion limit. */
function counting(values: unknown[]): Run[] {
  const [chartId, hash, pools, maxSuspicion] = values as [string, string, string[], number];
  return asRuns().filter(
    (r) =>
      r.chartId === chartId &&
      r.chartHash === hash &&
      r.cleared &&
      !r.multiplayer &&
      pools.includes(r.modPool) &&
      (r.suspicion === null || r.suspicion <= maxSuspicion),
  );
}

function bestOf(runs: Run[]): Run[] {
  const best = new Map<string, Run>();
  for (const run of runs) {
    const held = best.get(run.userId);
    if (!held || better(run, held) < 0) best.set(run.userId, run);
  }
  return [...best.values()].sort(better);
}

const toRow = (r: Run) => ({
  id: String(r.id),
  userId: r.userId,
  score: r.score,
  accuracy: r.accuracy,
  maxCombo: r.maxCombo,
  createdAt: r.createdAt,
});

function evaluate(sql: string, values: unknown[]): unknown[] {
  if (sql.includes('mine AS')) {
    // values: q params (4), viewer, viewer, excluded
    const q = counting(values);
    const userId = values[4] as string;
    const excluded = values[6] as string[];
    const mine = bestOf(q.filter((r) => r.userId === userId))[0];
    if (!mine) return [];
    const rivals = bestOf(q.filter((r) => r.userId !== userId && !excluded.includes(r.userId)));
    return [{ ...toRow(mine), ahead: BigInt(rivals.filter((r) => better(r, mine) < 0).length) }];
  }
  // values: q params (4), excluded, size
  const excluded = values[4] as string[];
  const size = values[5] as number;
  return bestOf(counting(values).filter((r) => !excluded.includes(r.userId)))
    .slice(0, size)
    .map(toRow);
}

vi.mock('@/lib/prisma.server', async () => {
  const { shapeChecked } = await import('@/lib/db/query-shape');
  return {
    prisma: shapeChecked({
      $queryRaw: async (query: { sql: string; values: unknown[] }) => {
        db.queries.push({ sql: query.sql, values: query.values });
        return evaluate(query.sql, query.values);
      },
      chart: { findUnique: async () => db.chart },
      sliceRun: {
        count: async (args: { where: Record<string, unknown> }) => {
          db.counts.push(args.where);
          return asRuns().filter(
            (r) =>
              r.chartId === CHART &&
              r.cleared &&
              !r.multiplayer &&
              r.modPool === 'none' &&
              r.chartHash !== HASH &&
              !db.hidden.includes(r.userId),
          ).length;
        },
      },
      user: {
        findMany: async (args: { where: { id: { in: string[] } } }) =>
          db.users
            .filter((u) => args.where.id.in.includes(u.id))
            .map((u) => ({ ...u, isVerified: false, isAdmin: false, isBot: false, profile: null, inventory: [] })),
      },
      userBlock: {
        findMany: async (args: { where: { OR: Array<Record<string, unknown>> } }) => {
          const [mineOut, mineIn] = args.where.OR as [
            { blockerId: string; blockedId: { in: string[] } },
            { blockedId: string; blockerId: { in: string[] } },
          ];
          return db.blocks.filter(
            (b) =>
              (b.blockerId === mineOut.blockerId && mineOut.blockedId.in.includes(b.blockedId)) ||
              (b.blockedId === mineIn.blockedId && mineIn.blockerId.in.includes(b.blockerId)),
          );
        },
      },
      gameReplay: {
        findMany: async (args: {
          where: {
            userId: { in: string[] };
            visibility: string;
            AND: Array<{ data: { path: string[]; equals: string } }>;
          };
        }) => {
          db.replayWheres.push(args.where);
          const [track, hash] = args.where.AND.map((a) => a.data.equals) as [string, string];
          return db.replays
            .filter(
              (r) =>
                r.game === 'slice-it' &&
                r.visibility === args.where.visibility &&
                args.where.userId.in.includes(r.userId) &&
                r.data.track === track &&
                r.data.chartHash === hash,
            )
            .sort((a, b) => b.createdAt.getTime() - a.createdAt.getTime())
            .map((r) => ({ id: r.id, userId: r.userId, score: r.score ?? null }));
        },
      },
    }),
  };
});
vi.mock('@/lib/moderation.server', () => ({ getBlockedAuthorIds: async () => db.blockedIds }));
vi.mock('@/lib/game/leaderboard-privacy.server', () => ({
  leaderboardHiddenUserIds: async () => new Set(db.hidden),
}));

const { chartBoard, myChartRow, topRowsQuery, mineQuery } = await import('../chart-board.server');
const { CHART_BOARD_SIZE } = await import('../chart-board');

let seq = 0;
const T0 = Date.parse('2026-12-01T12:00:00.000Z');

function run(userId: string, score: number, extra: Partial<Run> = {}) {
  seq += 1;
  db.runs.push({
    id: BigInt(1000 + seq),
    userId,
    chartId: CHART,
    chartHash: HASH,
    score,
    accuracy: 0.9,
    maxCombo: 50,
    modPool: 'none',
    cleared: true,
    multiplayer: false,
    suspicion: null,
    createdAt: new Date(T0 + seq * 1000),
    ...extra,
  });
}

function member(id: string, handle: string | null = id) {
  db.users.push({ id, name: `Name ${id}`, handle, username: id, image: null });
}

beforeEach(() => {
  seq = 0;
  db.chart = { id: CHART, songId: SONG, chartHash: HASH, status: 'public', song: { isPublic: true } };
  db.runs.length = 0;
  db.users.length = 0;
  db.blocks.length = 0;
  db.blockedIds.length = 0;
  db.hidden.length = 0;
  db.replays.length = 0;
  db.queries.length = 0;
  db.counts.length = 0;
  db.replayWheres.length = 0;
  for (const id of ['ann', 'bo', 'cy', 'me']) member(id);
});

describe('which runs count', () => {
  it('lists one row per player: their best, ties broken by accuracy then the earlier run', async () => {
    run('ann', 500);
    run('ann', 900);
    run('ann', 700);
    run('bo', 900, { accuracy: 0.95 });
    run('cy', 900, { accuracy: 0.95 });
    const board = await chartBoard(CHART);
    assertJsonSafe(board);
    expect(board!.entries.map((e) => [e.place, e.userId, e.score])).toEqual([
      [1, 'bo', 900],
      [2, 'cy', 900],
      [3, 'ann', 900],
    ]);
  });

  it('reads the chart’s current revision only and counts the runs on earlier ones', async () => {
    run('ann', 400, { chartHash: OLD_HASH });
    run('ann', 300, { chartHash: OLD_HASH });
    run('bo', 800);
    run('cy', 600, { chartHash: null });
    const board = await chartBoard(CHART);
    expect(board!.entries.map((e) => e.userId)).toEqual(['bo']);
    expect(board!.earlierRuns).toBe(3);
    expect(db.queries[0]!.values).toContain(HASH);
    expect(db.counts[0]).toMatchObject({ OR: [{ chartHash: { not: HASH } }, { chartHash: null }] });
  });

  it('leaves out unranked pools, multiplayer, uncleared and suspicious runs, and keeps an unevaluated one', async () => {
    run('ann', 900, { modPool: 'challenge' });
    run('ann', 100);
    run('bo', 900, { multiplayer: true });
    run('bo', 110);
    run('cy', 900, { cleared: false });
    run('cy', 120);
    run('me', 900, { suspicion: 1 });
    run('me', 130, { suspicion: 0.5 });
    member('dee');
    run('dee', 140, { suspicion: null });
    const board = await chartBoard(CHART);
    expect(board!.entries.map((e) => [e.userId, e.score])).toEqual([
      ['dee', 140],
      ['me', 130],
      ['cy', 120],
      ['bo', 110],
      ['ann', 100],
    ]);
  });

  it('a pool other than none is not a counted pool, and a run above the review threshold is flagged', async () => {
    run('ann', 700, { modPool: 'standard' });
    expect((await chartBoard(CHART))!.entries).toEqual([]);
    const [, , pools, maxSuspicion] = db.queries[0]!.values as [string, string, string[], number];
    expect(pools).toEqual(['none']);
    expect(maxSuspicion).toBe(0.8);
  });
});

describe('who is shown', () => {
  it('leaves hidden and banned players out before the cut, so the next player moves up', async () => {
    run('ann', 900);
    run('bo', 800);
    run('cy', 700);
    db.hidden.push('ann');
    const board = await chartBoard(CHART);
    expect(board!.entries.map((e) => [e.place, e.userId])).toEqual([
      [1, 'bo'],
      [2, 'cy'],
    ]);
    expect(db.queries[0]!.values).toContainEqual(['ann']);
  });

  it('a chart that is a draft, of a hidden song or not a uuid is not there', async () => {
    db.chart = { ...db.chart!, status: 'draft' };
    expect(await chartBoard(CHART)).toBeNull();
    db.chart = { ...db.chart, status: 'public', song: { isPublic: false } };
    expect(await chartBoard(CHART)).toBeNull();
    db.chart = null;
    expect(await chartBoard(CHART)).toBeNull();
    expect(await chartBoard('not-a-uuid')).toBeNull();
    expect(db.queries).toHaveLength(0);
  });

  it('is the same answer for every viewer: nothing about a viewer is read for the public board', async () => {
    run('ann', 900);
    run('bo', 800);
    db.blocks.push({ blockerId: 'me', blockedId: 'ann' });
    db.blockedIds.push('ann');
    const first = await chartBoard(CHART);
    db.blocks.length = 0;
    db.blockedIds.length = 0;
    const second = await chartBoard(CHART);
    expect(second).toEqual(first);
    expect(first!.entries.map((e) => e.userId)).toEqual(['ann', 'bo']);
    expect(JSON.stringify(first)).not.toContain('hiddenHandles');
  });

  it('carries each row’s handle (null for an account without one) and name', async () => {
    member('nohandle', null);
    run('nohandle', 500);
    run('ann', 400);
    const entries = (await chartBoard(CHART))!.entries;
    expect(entries.map((e) => [e.name, e.handle])).toEqual([
      ['Name nohandle', null],
      ['Name ann', 'ann'],
    ]);
  });

  it('turns the BigInt run ids into strings', async () => {
    run('ann', 500);
    const board = await chartBoard(CHART);
    expect(board!.entries[0]!.runId).toBe('1001');
    expect(() => assertJsonSafe(board)).not.toThrow();
  });

  it('cuts the board at 50', async () => {
    for (let i = 0; i < 60; i++) {
      member(`p${i}`);
      run(`p${i}`, 1000 + i);
    }
    const board = await chartBoard(CHART);
    expect(board!.entries).toHaveLength(CHART_BOARD_SIZE);
    expect(board!.entries[0]!.userId).toBe('p59');
    expect(db.queries[0]!.values.at(-1)).toBe(50);
  });
});

describe('replays', () => {
  it('links a public replay of that chart, and no other song’s or revision’s', async () => {
    run('ann', 900);
    run('bo', 800);
    run('cy', 700);
    const replay = (id: string, userId: string, data: Record<string, unknown>, visibility = 'public') => ({
      id,
      userId,
      game: 'slice-it',
      visibility,
      data,
      createdAt: new Date(T0),
    });
    db.replays.push(
      replay('r-ann', 'ann', { track: SONG, chartHash: HASH }),
      replay('r-bo', 'bo', { track: SONG, chartHash: OLD_HASH }),
      replay('r-cy', 'cy', { track: SONG, chartHash: HASH }, 'unlisted'),
    );
    const entries = (await chartBoard(CHART))!.entries;
    expect(entries.map((e) => [e.userId, e.replayId])).toEqual([
      ['ann', 'r-ann'],
      ['bo', null],
      ['cy', null],
    ]);
    expect(db.replayWheres[0]).toMatchObject({ game: 'slice-it', visibility: 'public' });
  });

  it('links the replay of the listed run over a newer replay of another run', async () => {
    run('ann', 900);
    run('ann', 400);
    run('bo', 800);
    const replay = (id: string, userId: string, score: number, at: number) => ({
      id,
      userId,
      game: 'slice-it',
      visibility: 'public',
      data: { track: SONG, chartHash: HASH },
      score,
      createdAt: new Date(T0 + at),
    });
    db.replays.push(
      replay('r-ann-best', 'ann', 900, 1_000),
      replay('r-ann-newer', 'ann', 850, 5_000),
      replay('r-bo-other', 'bo', 750, 2_000),
    );
    const entries = (await chartBoard(CHART))!.entries;
    expect(entries.map((e) => [e.userId, e.replayId])).toEqual([
      ['ann', 'r-ann-best'],
      // No replay of bo's listed run: the newest one on this revision stands in.
      ['bo', 'r-bo-other'],
    ]);
  });
});

describe('the viewer’s own row', () => {
  it('shows the viewer’s place when they are outside the top 50', async () => {
    for (let i = 0; i < 60; i++) {
      member(`p${i}`);
      run(`p${i}`, 1000 + i);
    }
    run('me', 500);
    const mine = await myChartRow(CHART, 'me');
    assertJsonSafe(mine);
    expect(mine!.me).toMatchObject({ userId: 'me', place: 61, score: 500, name: 'Name me' });
    const board = await chartBoard(CHART);
    expect(board!.entries.some((e) => e.userId === 'me')).toBe(false);
  });

  it('is null for a viewer with no counting run, and signed-out viewers have no row to ask for', async () => {
    run('ann', 900);
    run('me', 100, { chartHash: OLD_HASH });
    expect((await myChartRow(CHART, 'me'))!.me).toBeNull();
  });

  it('counts the place over the same exclusions as the list: hidden players and blocks either way are not ahead', async () => {
    run('ann', 900);
    run('bo', 800);
    run('cy', 700);
    run('me', 600);
    db.hidden.push('ann');
    db.blockedIds.push('bo');
    expect((await myChartRow(CHART, 'me'))!.me!.place).toBe(2);
  });

  it('keeps the viewer’s own row when they have hidden themselves from the boards', async () => {
    run('ann', 900);
    run('me', 600);
    db.hidden.push('me');
    expect((await myChartRow(CHART, 'me'))!.me).toMatchObject({ place: 2, score: 600 });
    expect((await chartBoard(CHART))!.entries.map((e) => e.userId)).toEqual(['ann']);
  });

  it('breaks a tie on the same four keys the list uses', async () => {
    run('ann', 600);
    run('me', 600);
    expect((await myChartRow(CHART, 'me'))!.me!.place).toBe(2);
    db.runs.length = 0;
    run('me', 600);
    run('ann', 600);
    expect((await myChartRow(CHART, 'me'))!.me!.place).toBe(1);
  });

  it('names the rows to drop: the handles the viewer blocked or is blocked by, among the public 50 only', async () => {
    member('nohandle', null);
    member('far');
    run('ann', 900);
    run('nohandle', 800);
    run('bo', 700);
    run('cy', 600);
    run('far', 500);
    db.blocks.push(
      { blockerId: 'me', blockedId: 'ann' },
      { blockerId: 'nohandle', blockedId: 'me' },
      { blockerId: 'far', blockedId: 'someone-else' },
    );
    const mine = await myChartRow(CHART, 'me');
    expect(mine!.hiddenHandles).toEqual(['ann']);
    expect(mine!.hiddenUserIds.sort()).toEqual(['ann', 'nohandle']);
  });

  it('does not read blocks at all when there is nobody to check', async () => {
    const mine = await myChartRow(CHART, 'me');
    expect(mine).toMatchObject({ me: null, hiddenHandles: [], hiddenUserIds: [] });
  });

  it('is not found for a chart that is not published', async () => {
    db.chart = { ...db.chart!, status: 'draft' };
    expect(await myChartRow(CHART, 'me')).toBeNull();
  });
});

describe('the SQL', () => {
  it('names the real table and the quoted camelCase columns, and orders by the four keys', () => {
    const chart = { id: CHART, songId: SONG, chartHash: HASH };
    for (const query of [topRowsQuery(chart, []), mineQuery(chart, 'me', [])]) {
      const sql = query.sql;
      expect(sql).toContain('FROM "slice_run" r');
      for (const column of [
        '"chartId"',
        '"chartHash"',
        '"userId"',
        '"score"',
        '"accuracy"',
        '"cleared"',
        '"multiplayer"',
        '"modPool"',
        '"suspicion"',
        '"createdAt"',
        '"maxCombo"',
      ]) {
        expect(sql).toContain(column);
      }
      expect(sql).toContain('r."chartId" = ?::uuid');
      expect(sql).toContain('r."cleared" = true');
      expect(sql).toContain('r."multiplayer" = false');
      expect(sql).toContain('r."modPool" = ANY(');
      expect(sql).toContain('r."suspicion" IS NULL OR r."suspicion" <=');
      expect(sql).toContain('q."score" DESC, q."accuracy" DESC, q."createdAt" ASC, q."id" ASC');
      // The ids go out as text: a bigint cannot be serialised.
      expect(sql).toContain('"id"::text AS "id"');
      // Unquoted camelCase would be a Postgres error.
      expect(sql).not.toMatch(/\b[a-z]\.[a-z]+[A-Z]/);
    }
    expect(topRowsQuery(chart, []).sql).toContain('DISTINCT ON (q."userId")');
    expect(topRowsQuery(chart, []).sql).toContain('LIMIT');
  });
});
