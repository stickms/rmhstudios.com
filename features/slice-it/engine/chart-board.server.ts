/**
 * A board for one chart (sprint 17 03), server side: the best run per player on the chart's current revision, the top
 * 50 of them for everyone, and the viewer's own row and place for the viewer.
 *
 * `chart-board.ts` says which runs count and in what order. The two reads here are raw SQL because Prisma cannot say
 * "the best row per player" (`DISTINCT ON ("userId")`): `slice_run` rows are append-only history, one per attempt, and
 * the board is a view over them, so a player's several runs collapse to one without any table of its own. The table
 * and column names below are the real `@@map` and quoted camelCase names; `chart-board.test.ts` asserts the text. The
 * index `slice_run_chartId_score_idx` is what keeps the `chartId` read cheap.
 *
 * `leaderboardHiddenUserIds()` (the cached set of members who left the boards, bans included) is cut out in the query
 * itself, so the 50 are taken over people who may be shown and the next member moves up. The viewer's own row stays
 * theirs to see even when they are hidden. Blocks are viewer data and never enter the public answer (the cache would
 * serve one viewer's blocks to the next): the private answer names the rows to drop, and the viewer's place is counted
 * over the same exclusions.
 *
 * `slice_run."id"` is a `bigint` and travels as a string. `COUNT(*)` is a `bigint` too and goes through `Number()`.
 */
import { Prisma } from '@prisma/client';
import { prisma } from '@/lib/prisma.server';
import { getBlockedAuthorIds } from '@/lib/moderation.server';
import { userNotHiddenWhere } from '@/lib/game/leaderboard-privacy';
import { leaderboardHiddenUserIds } from '@/lib/game/leaderboard-privacy.server';
import { resolveUser, userDisplaySelect } from '@/lib/user-display';
import { CHART_BOARD_MAX_SUSPICION, CHART_BOARD_POOLS, CHART_BOARD_SIZE } from '@features/slice-it/engine/chart-board';
import type { ChartBoardDto, ChartBoardEntry, MyChartBoardDto } from '@features/slice-it/engine/chart-board.contract';

/** A row as the raw reads return it. */
interface RunRow {
  id: string;
  userId: string;
  score: number;
  accuracy: number;
  maxCombo: number;
  createdAt: Date;
}

interface MineRow extends RunRow {
  ahead: bigint | number;
}

interface ChartRef {
  id: string;
  songId: string;
  chartHash: string;
}

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

/** The chart a board is read for: a published chart of a public song, or null (drafts are the author's alone). */
async function boardChart(chartId: string): Promise<ChartRef | null> {
  // `Chart.id` is a `uuid` column: anything else would reach Postgres as a cast error rather than as "not found".
  if (!UUID.test(chartId)) return null;
  const chart = await prisma.chart.findUnique({
    where: { id: chartId },
    select: { id: true, songId: true, chartHash: true, status: true, song: { select: { isPublic: true } } },
  });
  if (!chart || chart.status === 'draft' || !chart.song.isPublic) return null;
  return { id: chart.id, songId: chart.songId, chartHash: chart.chartHash };
}

/** The runs that count on this chart: its current revision, cleared, alone, in a counted pool, not flagged. */
function counting(chart: ChartRef): Prisma.Sql {
  return Prisma.sql`
    SELECT r."id", r."userId", r."score", r."accuracy", r."maxCombo", r."createdAt"
    FROM "slice_run" r
    WHERE r."chartId" = ${chart.id}::uuid
      AND r."chartHash" = ${chart.chartHash}
      AND r."cleared" = true
      AND r."multiplayer" = false
      AND r."modPool" = ANY(${[...CHART_BOARD_POOLS]}::text[])
      AND (r."suspicion" IS NULL OR r."suspicion" <= ${CHART_BOARD_MAX_SUSPICION})`;
}

/** The public top rows: one per player (their best), best first, the excluded players left out before the cut. */
export function topRowsQuery(chart: ChartRef, excluded: readonly string[]): Prisma.Sql {
  return Prisma.sql`
    WITH q AS (${counting(chart)}),
    best AS (
      SELECT DISTINCT ON (q."userId") q."id", q."userId", q."score", q."accuracy", q."maxCombo", q."createdAt"
      FROM q
      WHERE q."userId" <> ALL(${[...excluded]}::text[])
      ORDER BY q."userId", q."score" DESC, q."accuracy" DESC, q."createdAt" ASC, q."id" ASC
    )
    SELECT b."id"::text AS "id", b."userId", b."score", b."accuracy", b."maxCombo", b."createdAt"
    FROM best b
    ORDER BY b."score" DESC, b."accuracy" DESC, b."createdAt" ASC, b."id" ASC
    LIMIT ${CHART_BOARD_SIZE}`;
}

/**
 * The viewer's best counting run and how many other players' bests beat it. The viewer is never in the count, and
 * neither is anyone in `excluded`.
 */
export function mineQuery(chart: ChartRef, userId: string, excluded: readonly string[]): Prisma.Sql {
  return Prisma.sql`
    WITH q AS (${counting(chart)}),
    mine AS (
      SELECT q."id", q."userId", q."score", q."accuracy", q."maxCombo", q."createdAt"
      FROM q
      WHERE q."userId" = ${userId}
      ORDER BY q."score" DESC, q."accuracy" DESC, q."createdAt" ASC, q."id" ASC
      LIMIT 1
    ),
    rivals AS (
      SELECT DISTINCT ON (q."userId") q."id", q."userId", q."score", q."accuracy", q."createdAt"
      FROM q
      WHERE q."userId" <> ${userId} AND q."userId" <> ALL(${[...excluded]}::text[])
      ORDER BY q."userId", q."score" DESC, q."accuracy" DESC, q."createdAt" ASC, q."id" ASC
    )
    SELECT m."id"::text AS "id", m."userId", m."score", m."accuracy", m."maxCombo", m."createdAt",
      (SELECT COUNT(*) FROM rivals v
       WHERE v."score" > m."score"
          OR (v."score" = m."score" AND (v."accuracy" > m."accuracy"
          OR (v."accuracy" = m."accuracy" AND (v."createdAt" < m."createdAt"
          OR (v."createdAt" = m."createdAt" AND v."id" < m."id")))))) AS "ahead"
    FROM mine m`;
}

/** Name, handle and picture per account, one batched read; an account that is gone is simply absent. */
async function namesOf(ids: readonly string[]) {
  const names = new Map<string, { name: string; handle: string | null; image: string | null }>();
  if (ids.length === 0) return names;
  const users = await prisma.user.findMany({
    where: { id: { in: [...ids] } },
    select: userDisplaySelect,
    take: ids.length,
  });
  for (const user of users) {
    const display = resolveUser(user);
    names.set(user.id, {
      name: display.name || display.username || 'Unknown',
      handle: display.handle,
      image: display.image,
    });
  }
  return names;
}

/**
 * Public replays on this chart, one per player. A replay carries the song and the chart's hash in its payload
 * (`GameReplay` is cross-game and has no column for either); only public ones are linked, which is the replay's own
 * visibility rule, and the viewer's blocks are applied when the replay is opened (`canViewReplay`).
 *
 * `GameReplay` has no link to the `slice_run` it records, so the replay a row links to is the newest one whose stored
 * score is the row's score (the listed run itself), and the newest one on this chart and revision when none matches
 * (a replay is only uploaded for a new best, so that is the player's best surviving replay of this version).
 */
async function replaysOf(chart: ChartRef, rows: readonly RunRow[]): Promise<Map<string, string>> {
  const found = new Map<string, string>();
  if (rows.length === 0) return found;
  const scoreOf = new Map(rows.map((row) => [row.userId, row.score]));
  const userIds = [...scoreOf.keys()];
  const replays = await prisma.gameReplay.findMany({
    where: {
      game: 'slice-it',
      visibility: 'public',
      userId: { in: [...userIds] },
      AND: [
        { data: { path: ['track'], equals: chart.songId } },
        { data: { path: ['chartHash'], equals: chart.chartHash } },
      ],
    },
    orderBy: { createdAt: 'desc' },
    select: { id: true, userId: true, score: true },
    take: CHART_BOARD_SIZE * 2,
  });
  const exact = new Set<string>();
  // Newest first: the first replay seen for a player is kept unless a later one is the listed run itself.
  for (const replay of replays) {
    if (exact.has(replay.userId)) continue;
    if (replay.score === scoreOf.get(replay.userId)) {
      exact.add(replay.userId);
      found.set(replay.userId, replay.id);
    } else if (!found.has(replay.userId)) {
      found.set(replay.userId, replay.id);
    }
  }
  return found;
}

function toEntry(
  row: RunRow,
  place: number,
  names: Map<string, { name: string; handle: string | null; image: string | null }>,
  replays: Map<string, string>,
): ChartBoardEntry | null {
  const who = names.get(row.userId);
  if (!who) return null;
  return {
    place,
    userId: row.userId,
    name: who.name,
    handle: who.handle,
    image: who.image,
    runId: String(row.id),
    score: row.score,
    accuracy: row.accuracy,
    maxCombo: row.maxCombo,
    achievedAt: row.createdAt.toISOString(),
    replayId: replays.get(row.userId) ?? null,
  };
}

/**
 * The public board: the same for every viewer. Null when the chart is not there or is not published.
 * `hidden` is read here when the caller has not already read it.
 */
export async function chartBoard(chartId: string, hidden?: ReadonlySet<string>): Promise<ChartBoardDto | null> {
  const chart = await boardChart(chartId);
  if (!chart) return null;
  const hiddenIds = hidden ?? (await leaderboardHiddenUserIds());

  const [found, earlierRuns] = await Promise.all([
    prisma.$queryRaw<RunRow[]>(topRowsQuery(chart, [...hiddenIds])),
    // Runs on any other revision of this chart: a null hash is a run from before charts were hashed.
    prisma.sliceRun.count({
      where: {
        chartId: chart.id,
        cleared: true,
        multiplayer: false,
        modPool: { in: [...CHART_BOARD_POOLS] },
        OR: [{ chartHash: { not: chart.chartHash } }, { chartHash: null }],
        AND: [userNotHiddenWhere(hiddenIds)],
      },
    }),
  ]);
  const rows = Array.isArray(found) ? found : [];

  const ids = rows.map((row) => row.userId);
  const [names, replays] = await Promise.all([namesOf(ids), replaysOf(chart, rows)]);
  const entries: ChartBoardEntry[] = [];
  for (const row of rows) {
    const entry = toEntry(row, entries.length + 1, names, replays);
    if (entry) entries.push(entry);
  }
  return { chartId: chart.id, entries, earlierRuns };
}

/**
 * The viewer's own row and place, and the public rows they must not see (people they blocked or who blocked them).
 * The place is counted over the same exclusions as the list, so it matches what the client shows after dropping and
 * renumbering. Null when the chart is not there or is not published.
 */
export async function myChartRow(
  chartId: string,
  userId: string,
  hidden?: ReadonlySet<string>,
): Promise<MyChartBoardDto | null> {
  const chart = await boardChart(chartId);
  if (!chart) return null;
  const hiddenIds = hidden ?? (await leaderboardHiddenUserIds());

  const [blockedIds, board] = await Promise.all([getBlockedAuthorIds(userId), chartBoard(chartId, hiddenIds)]);
  const excluded = [...new Set([...hiddenIds, ...blockedIds])];

  // Who among the listed rows has a block with the viewer, either way: one read over at most 50 ids.
  const listed = (board?.entries ?? []).filter((entry) => entry.userId !== userId);
  const ids = listed.map((entry) => entry.userId);
  const blocks =
    ids.length === 0
      ? []
      : await prisma.userBlock.findMany({
          where: {
            OR: [
              { blockerId: userId, blockedId: { in: ids } },
              { blockedId: userId, blockerId: { in: ids } },
            ],
          },
          select: { blockerId: true, blockedId: true },
          take: ids.length * 2,
        });
  const blockedListed = new Set<string>();
  for (const block of blocks) blockedListed.add(block.blockerId === userId ? block.blockedId : block.blockerId);
  const hiddenRows = listed.filter((entry) => blockedListed.has(entry.userId));

  const found = await prisma.$queryRaw<MineRow[]>(mineQuery(chart, userId, excluded));
  const mine = Array.isArray(found) ? found[0] : undefined;
  let me: ChartBoardEntry | null = null;
  if (mine) {
    const [names, replays] = await Promise.all([namesOf([userId]), replaysOf(chart, [mine])]);
    me = toEntry(mine, Number(mine.ahead) + 1, names, replays);
  }

  return {
    chartId: chart.id,
    me,
    hiddenHandles: hiddenRows.flatMap((entry) => (entry.handle ? [entry.handle] : [])),
    hiddenUserIds: hiddenRows.map((entry) => entry.userId),
  };
}
