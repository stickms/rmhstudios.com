/**
 * RMHbox — Leaderboard Service
 *
 * Handles match result persistence (async, fire-and-forget) and
 * leaderboard data queries via WebSocket.
 *
 * Match persistence writes are wrapped in try-catch to prevent
 * any database failures from affecting the game flow.
 *
 * Reference: docs/rmhbox/design-spec/core.md §14
 * Implementation: docs/rmhbox/implementation/phase-4.md §2, §3.4
 */

import { Socket } from 'socket.io';
import { logger } from './logger';
import { C2S, S2C } from '../../lib/rmhbox/events';
import { isMinigameId } from '../../lib/rmhbox/minigame-registry';
import { isTransientDiscordIdentity } from '../../lib/rmhbox/utils';
import { validated, LeaderboardFetchSchema } from './schemas';
import { HIDDEN_ID_CAP, userNotHiddenWhere } from '../../lib/game/leaderboard-privacy';
import { getPrismaClient } from './prisma-client';
import type { RMHboxPlayer } from './types';
import type { MinigameResults } from './minigames/base-minigame';

// ─── Types ───────────────────────────────────────────────────────

export interface GameLog {
  [key: string]: unknown;
}

interface MinigameStatEntry {
  gamesPlayed: number;
  wins: number;
  bestScore: number;
  totalScore: number;
  totalRank: number;
  averageRank: number;
}

// ─── Who is left off the board ───────────────────────────────────

const HIDDEN_TTL_MS = 60_000;
let hiddenMemo: { at: number; ids: Set<string> } | null = null;

/**
 * The standalone hub's twin of `leaderboardHiddenUserIds` (`lib/game/leaderboard-privacy.server.ts`): this
 * process has its own Prisma client and no access to the web tier's cache, so it keeps the same set (members who
 * turned "Hide me from leaderboards" on, and members banned right now) in a 60 s in-process memo.
 */
async function leaderboardHiddenUserIds(prisma: ReturnType<typeof getPrismaClient>): Promise<ReadonlySet<string>> {
  const now = Date.now();
  if (hiddenMemo && now - hiddenMemo.at < HIDDEN_TTL_MS) return hiddenMemo.ids;
  const [optedOut, banned] = await Promise.all([
    prisma.userProfile.findMany({
      where: { hideFromLeaderboards: true },
      select: { userId: true },
      take: HIDDEN_ID_CAP,
    }),
    prisma.user.findMany({ where: { bannedUntil: { gt: new Date() } }, select: { id: true }, take: HIDDEN_ID_CAP }),
  ]);
  const ids = new Set<string>([...optedOut.map((r) => r.userId), ...banned.map((r) => r.id)]);
  hiddenMemo = { at: now, ids };
  return ids;
}

// ─── The boards ──────────────────────────────────────────────────

type BoardMetric = 'score' | 'wins' | 'games';

interface BoardEntry {
  rank: number;
  userId: string;
  userName: string;
  avatarUrl: string | null;
  value: number;
  gamesPlayed: number;
  wins: number;
}

/** How long one database read serves every fetch of that board. */
const BOARD_TTL_MS = 30_000;
/** Each board is read at the longest length a fetch may ask for and cut per request: one read per metric. */
const BOARD_READ_LIMIT = 50;
const BOARD_DEFAULT_LIMIT = 20;

/**
 * The last read of each board, kept as its promise so concurrent misses share one query (single-flight). Three
 * fixed keys, one per metric, so it cannot grow: before this every `rmhbox:leaderboard:fetch` packet ran its own
 * sorted query on the hub's small pool, which match persistence shares.
 */
const boardMemo: Partial<Record<BoardMetric, { at: number; rows: Promise<BoardEntry[]> }>> = {};

/** Forget the cached boards (after a match is recorded, and in tests). */
export function invalidateLeaderboardBoards(): void {
  delete boardMemo.score;
  delete boardMemo.wins;
  delete boardMemo.games;
}

async function queryBoard(metric: BoardMetric): Promise<BoardEntry[]> {
  const prisma = getPrismaClient();

  const orderBy =
    metric === 'wins'
      ? {
          totalWins: 'desc' as const,
        }
      : metric === 'games'
        ? {
            totalGamesPlayed: 'desc' as const,
          }
        : {
            totalScore: 'desc' as const,
          };

  // Hidden members are left out before the cut, so the next member moves up.
  const hidden = await leaderboardHiddenUserIds(prisma);
  const profiles = await prisma.rMHboxProfile.findMany({
    // A profile reset by account deletion (zero games) is never listed.
    where: { totalGamesPlayed: { gt: 0 }, ...userNotHiddenWhere(hidden) },
    orderBy,
    take: BOARD_READ_LIMIT,
    include: {
      user: {
        select: {
          name: true,
          image: true,
        },
      },
    },
  });

  return profiles.map((p, idx) => ({
    rank: idx + 1,
    userId: p.userId,
    userName: p.user?.name ?? 'Unknown',
    avatarUrl: p.user?.image ?? null,
    value: metric === 'wins' ? p.totalWins : metric === 'games' ? p.totalGamesPlayed : p.totalScore,
    gamesPlayed: p.totalGamesPlayed,
    wins: p.totalWins,
  }));
}

function readBoard(metric: BoardMetric): Promise<BoardEntry[]> {
  const now = Date.now();
  const memo = boardMemo[metric];
  if (memo && now - memo.at < BOARD_TTL_MS) return memo.rows;
  const rows = queryBoard(metric);
  boardMemo[metric] = { at: now, rows };
  // A failed read is not remembered (the caller logs it): the next fetch asks the database again.
  rows.catch(() => {
    if (boardMemo[metric]?.rows === rows) delete boardMemo[metric];
  });
  return rows;
}

// ─── LeaderboardService ──────────────────────────────────────────

export class LeaderboardService {
  /**
   * Register WebSocket listeners for leaderboard data fetching. Through `validated()`, so the
   * `rmhbox:leaderboard:fetch` rule in `config.ts` applies and the payload is checked.
   */
  handleConnection(socket: Socket): void {
    socket.on(
      C2S.LEADERBOARD_FETCH,
      validated(socket, C2S.LEADERBOARD_FETCH, LeaderboardFetchSchema, (s, p) => {
        void this.onFetch(s, p ?? {});
      }),
    );
  }

  /**
   * Handle a leaderboard fetch request via WebSocket.
   * Serves the board from the shared 30 s read and returns it to the requester.
   */
  private async onFetch(socket: Socket, payload: { metric?: BoardMetric; limit?: number }): Promise<void> {
    const metric = payload.metric ?? 'score';
    const limit = payload.limit ?? BOARD_DEFAULT_LIMIT;
    try {
      const entries = (await readBoard(metric)).slice(0, limit);

      socket.emit(S2C.LEADERBOARD_DATA, {
        entries,
        total: entries.length,
        period: 'all-time',
        metric,
      });
    } catch (err) {
      logger.error({
        event: 'leaderboard_fetch_error',
        error: String(err),
      });
      socket.emit(S2C.LEADERBOARD_DATA, {
        entries: [],
        total: 0,
        period: 'all-time',
        metric: 'score',
      });
    }
  }

  /**
   * Persist match results to the database after a game completes.
   *
   * This method is fire-and-forget: errors are logged but never thrown.
   * It creates an RMHboxMatch record, upserts RMHboxProfile for each player,
   * and creates RMHboxMatchPlayer join records.
   */
  async persistMatchResults(
    lobbyId: string,
    minigameId: string,
    results: MinigameResults,
    players: Map<string, RMHboxPlayer>,
    gameLog: GameLog | null,
  ): Promise<void> {
    // Only a registered minigame is recorded. The id is also a key into each profile's `minigameStats`, where an
    // inherited name ('__proto__', 'constructor') would read Object.prototype and write the stats onto it.
    if (!isMinigameId(minigameId)) {
      logger.warn({
        event: 'match_persist_unknown_minigame',
        lobbyId,
        minigameId: String(minigameId).slice(0, 64),
      });
      return;
    }
    try {
      const prisma = getPrismaClient();

      const startedAt = new Date();
      const endedAt = new Date();
      const durationMs = results.duration;
      const winnerRanking = results.rankings.find((r) => r.rank === 1);
      const winnerUserId = winnerRanking?.userId ?? null;

      // Discord Activity players whose Discord account isn't linked to a site
      // account get an in-memory `discord:<id>` identity with no `user` row, so
      // RMHboxProfile's foreign key rejects them. They still play, they just
      // have nowhere to store a profile.
      const persistable = results.rankings.filter(
        (r) => players.has(r.userId) && !isTransientDiscordIdentity(r.userId),
      );
      const skipped = results.rankings.length - persistable.length;

      // Step 1: Create RMHboxMatch record
      const match = await prisma.rMHboxMatch.create({
        data: {
          minigameId,
          lobbyId,
          startedAt,
          endedAt,
          durationMs,
          winnerUserId,
          playerCount: results.rankings.length,
          gameLog: (gameLog as object) ?? undefined,
          results: results.rankings as unknown as object,
        },
      });

      // Step 2: For each player ranking, upsert profile and create match player.
      // The profile reads are batched into one query and the per-player writes
      // run concurrently: previously this was findUnique + update/create +
      // matchPlayer create, all awaited in sequence, i.e. 3 serial round-trips
      // per player (24 for an 8-player lobby) before the match was recorded.
      // Every player touches only their own profile row, so there is no
      // cross-player ordering to preserve.
      const ranked = persistable;
      const existingProfiles = ranked.length
        ? await prisma.rMHboxProfile.findMany({
            where: {
              userId: {
                in: ranked.map((r) => r.userId),
              },
            },
          })
        : [];
      const profileByUser = new Map(existingProfiles.map((p) => [p.userId, p]));

      // allSettled, not all: one player's write failing (a deleted account, a
      // unique-constraint race) must not discard every other player's stats for
      // the match, which is what a rejected Promise.all did here.
      const settled = await Promise.allSettled(
        ranked.map(async (ranking) => {
          const player = players.get(ranking.userId);
          if (!player) return;

          const isWinner = ranking.rank === 1;

          const existingProfile = profileByUser.get(ranking.userId);

          let profileId: string;

          if (existingProfile) {
            // Read-modify-write for minigameStats JSON field
            // Read by own key only, so a name never resolves to Object.prototype (the id is checked above too).
            const currentStats: Record<string, MinigameStatEntry> = {
              ...((existingProfile.minigameStats as unknown as Record<string, MinigameStatEntry>) ?? {}),
            };
            const gameStat: MinigameStatEntry = (Object.hasOwn(currentStats, minigameId)
              ? currentStats[minigameId]
              : undefined) ?? {
              gamesPlayed: 0,
              wins: 0,
              bestScore: 0,
              totalScore: 0,
              totalRank: 0,
              averageRank: 0,
            };

            gameStat.gamesPlayed++;
            if (isWinner) gameStat.wins++;
            gameStat.bestScore = Math.max(gameStat.bestScore, ranking.score);
            gameStat.totalScore += ranking.score;
            gameStat.totalRank += ranking.rank;
            gameStat.averageRank = gameStat.totalRank / gameStat.gamesPlayed;

            currentStats[minigameId] = gameStat;

            // Update win streak
            const newCurrentStreak = isWinner ? existingProfile.currentWinStreak + 1 : 0;
            const newBestStreak = Math.max(existingProfile.bestWinStreak, newCurrentStreak);

            await prisma.rMHboxProfile.update({
              where: {
                userId: ranking.userId,
              },
              data: {
                totalGamesPlayed: {
                  increment: 1,
                },
                totalWins: isWinner
                  ? {
                      increment: 1,
                    }
                  : undefined,
                totalScore: {
                  increment: ranking.score,
                },
                totalPlayTimeMs: {
                  increment: durationMs,
                },
                minigameStats: currentStats as object,
                currentWinStreak: newCurrentStreak,
                bestWinStreak: newBestStreak,
              },
            });

            profileId = existingProfile.id;
          } else {
            // Create new profile
            const newProfile = await prisma.rMHboxProfile.create({
              data: {
                userId: ranking.userId,
                totalGamesPlayed: 1,
                totalWins: isWinner ? 1 : 0,
                totalScore: ranking.score,
                totalPlayTimeMs: durationMs,
                minigameStats: {
                  [minigameId]: {
                    gamesPlayed: 1,
                    wins: isWinner ? 1 : 0,
                    bestScore: ranking.score,
                    totalScore: ranking.score,
                    totalRank: ranking.rank,
                    averageRank: ranking.rank,
                  } satisfies MinigameStatEntry,
                } as object,
                currentWinStreak: isWinner ? 1 : 0,
                bestWinStreak: isWinner ? 1 : 0,
              },
            });
            profileId = newProfile.id;
          }

          // Create RMHboxMatchPlayer record
          await prisma.rMHboxMatchPlayer.create({
            data: {
              matchId: match.id,
              profileId,
              userId: ranking.userId,
              userName: player.userName,
              rank: ranking.rank,
              score: ranking.score,
              wasWinner: isWinner,
              stats: (ranking.deltas ?? {}) as object,
            },
          });
        }),
      );

      for (const outcome of settled) {
        if (outcome.status === 'rejected') {
          logger.error({
            event: 'match_player_persist_error',
            matchId: match.id,
            lobbyId,
            minigameId,
            error: String(outcome.reason),
          });
        }
      }

      // The boards read before this match are stale now.
      invalidateLeaderboardBoards();

      logger.info({
        event: 'match_persisted',
        matchId: match.id,
        lobbyId,
        minigameId,
        playerCount: results.rankings.length,
        persistedCount: settled.filter((o) => o.status === 'fulfilled').length,
        skippedGuestCount: skipped,
      });
    } catch (err) {
      // Fire-and-forget — log but NEVER throw
      logger.error({
        event: 'match_persist_error',
        lobbyId,
        minigameId,
        error: String(err),
      });
    }
  }
}
