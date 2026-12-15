/**
 * The tracker's tables: reading stored match lines, and writing what the worker brings back. Server-only.
 */
import type { Prisma } from '@prisma/client';
import { prisma } from '@/lib/prisma.server';
import { isValidZone } from '@/lib/toolbox/timezones';
import { cleanWeights, type ModeWeights } from './impact';
import type { HeroAggregate } from './stats';
import type { MateAggregate } from './upstream.server';
import type { MatchDetails, MatchLine } from './types';

/** The tracker's day boundary ("today", the daily briefing). */
export function trackerTimeZone(): string {
  const tz = process.env.DEADLOCK_TIMEZONE?.trim() || 'America/New_York';
  return isValidZone(tz) ? tz : 'UTC';
}

export const LINE_SELECT = {
  accountId: true,
  matchId: true,
  heroId: true,
  startedAt: true,
  durationS: true,
  gameMode: true,
  matchMode: true,
  team: true,
  won: true,
  kills: true,
  deaths: true,
  assists: true,
  netWorth: true,
  lastHits: true,
  denies: true,
  heroLevel: true,
  abandonedS: true,
  rankBadge: true,
  rankDelta: true,
  details: true,
} satisfies Prisma.DeadlockPlayerMatchSelect;

type LineRow = Prisma.DeadlockPlayerMatchGetPayload<{ select: typeof LINE_SELECT }>;

export function rowToLine(r: LineRow): MatchLine & { accountId: number } {
  return {
    accountId: r.accountId,
    matchId: Number(r.matchId),
    heroId: r.heroId,
    startedAt: Math.floor(r.startedAt.getTime() / 1000),
    durationS: r.durationS,
    gameMode: r.gameMode,
    matchMode: r.matchMode,
    team: r.team,
    won: r.won,
    kills: r.kills,
    deaths: r.deaths,
    assists: r.assists,
    netWorth: r.netWorth,
    lastHits: r.lastHits,
    denies: r.denies,
    heroLevel: r.heroLevel,
    abandonedS: r.abandonedS,
    rankBadge: r.rankBadge,
    rankDelta: r.rankDelta,
    details: (r.details as MatchDetails | null) ?? null,
  };
}

/** Stored lines for these accounts, newest first, optionally only since `sinceSec`. */
export async function loadLines(
  accountIds: readonly number[],
  sinceSec?: number,
): Promise<(MatchLine & { accountId: number })[]> {
  if (!accountIds.length) return [];
  // bounded: stored games exist only for stack members (a handful), a few thousand each at most; every figure needs them all
  const rows = await prisma.deadlockPlayerMatch.findMany({
    where: {
      accountId: { in: [...accountIds] },
      ...(sinceSec ? { startedAt: { gte: new Date(sinceSec * 1000) } } : {}),
    },
    select: LINE_SELECT,
    orderBy: { startedAt: 'desc' },
  });
  return rows.map(rowToLine);
}

/** Insert the lines this account does not have yet. Returns how many were new. */
export async function storeNewLines(accountId: number, lines: readonly MatchLine[]): Promise<number> {
  const have = new Set(
    // bounded: one stack member's stored games (a few thousand ids at most)
    (await prisma.deadlockPlayerMatch.findMany({ where: { accountId }, select: { matchId: true } })).map((r) =>
      Number(r.matchId),
    ),
  );
  const fresh = lines.filter((m) => !have.has(m.matchId) && m.startedAt > 0);
  for (let i = 0; i < fresh.length; i += 1000) {
    await prisma.deadlockPlayerMatch.createMany({
      data: fresh.slice(i, i + 1000).map((m) => ({
        accountId,
        matchId: BigInt(m.matchId),
        heroId: m.heroId,
        startedAt: new Date(m.startedAt * 1000),
        durationS: m.durationS,
        gameMode: m.gameMode,
        matchMode: m.matchMode,
        team: m.team,
        won: m.won,
        kills: m.kills,
        deaths: m.deaths,
        assists: m.assists,
        netWorth: m.netWorth,
        lastHits: m.lastHits,
        denies: m.denies,
        heroLevel: m.heroLevel,
        abandonedS: m.abandonedS,
        rankBadge: m.rankBadge,
        rankDelta: m.rankDelta,
      })),
      skipDuplicates: true,
    });
  }
  return fresh.length;
}

export interface StoredMates {
  at: number;
  rows: MateAggregate[];
}

export function readHeroAggregates(json: unknown): HeroAggregate[] {
  return Array.isArray(json) ? (json as HeroAggregate[]) : [];
}

export function readMates(json: unknown): StoredMates | null {
  const v = json as StoredMates | null;
  return v && typeof v.at === 'number' && Array.isArray(v.rows) ? v : null;
}

export async function stackAccountIds(): Promise<number[]> {
  // bounded: the RMH Stack, a list an admin keeps by hand (a handful of members)
  const rows = await prisma.deadlockStackMember.findMany({ select: { accountId: true } });
  return rows.map((r) => r.accountId);
}

/** How much each kind of game counts toward impact: the settings row an admin saves, or the defaults. */
export async function readImpactWeights(): Promise<ModeWeights> {
  const row = await prisma.deadlockSettings.findUnique({
    where: { id: 1 },
    select: { rankedWeight: true, unrankedWeight: true, brawlWeight: true },
  });
  return cleanWeights(row ? { ranked: row.rankedWeight, unranked: row.unrankedWeight, brawl: row.brawlWeight } : null);
}
