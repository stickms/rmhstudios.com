/**
 * What the tracker's pages read. A stack member's figures come from the stored lines; any other account is read live
 * from the community API and cached for ten minutes, never stored. Server-only.
 */
import { prisma } from '@/lib/prisma.server';
import { cached } from '@/lib/cached.server';
import { proxied } from './img';
import { recentBriefings } from './briefing.server';
import {
  activity,
  badgeAt,
  duos,
  feed,
  form,
  heroTable,
  hourOfWeek,
  inWindow,
  impactMode,
  isMatchmade,
  isRanked,
  newestFirst,
  partyRecord,
  rankHistory,
  summarize,
  type HeroAggregate,
} from './stats';
import { loadLines, readHeroAggregates, readImpactWeights, readMates, trackerTimeZone } from './store.server';
import { impactInput, type ImpactMode, type ModeInputs } from './impact';
import { DEADLOCK_CACHE_TAG } from './sync.server';
import {
  fetchHeroStats,
  fetchMatchHistory,
  fetchMatchMetadata,
  fetchMateStats,
  fetchRanks,
  fetchSteamProfiles,
  searchSteam,
  UpstreamError,
  type MateAggregate,
  type SteamProfile,
} from './upstream.server';
import { parseSteamId } from '@/lib/steam/ids';
import { resolveSteamAccount, resolveVanityUrl } from '@/lib/steam/web-api.server';
import type {
  LookupHit,
  MatchBoard,
  MatchLine,
  MateLine,
  PlayerIdentity,
  PlayerReport,
  StackMemberCard,
  StackOverview,
  Summary,
  WindowKey,
} from './types';

const WINDOWS: WindowKey[] = ['today', 'week', 'month', 'all'];
const now = () => Math.floor(Date.now() / 1000);

function windows(lines: readonly MatchLine[], at: number, tz: string): Record<WindowKey, Summary> {
  const matchmade = lines.filter(isMatchmade);
  return Object.fromEntries(WINDOWS.map((w) => [w, summarize(inWindow(matchmade, w, at, tz))])) as Record<
    WindowKey,
    Summary
  >;
}

/** Impact's inputs for each window, one summary per kind of game the player has games of in it. */
function modeWindows(lines: readonly MatchLine[], at: number, tz: string): Record<WindowKey, ModeInputs> {
  const byMode = new Map<ImpactMode, MatchLine[]>();
  for (const l of lines) {
    const mode = impactMode(l);
    if (!mode) continue;
    const list = byMode.get(mode);
    if (list) list.push(l);
    else byMode.set(mode, [l]);
  }
  const out = {} as Record<WindowKey, ModeInputs>;
  for (const w of WINDOWS) {
    const inputs: ModeInputs = {};
    for (const [mode, list] of byMode) {
      const s = summarize(inWindow(list, w, at, tz));
      if (s.matches > 0) inputs[mode] = impactInput(s);
    }
    out[w] = inputs;
  }
  return out;
}

/* ------------------------------------------------------------------ */
/*  The stack                                                          */
/* ------------------------------------------------------------------ */

async function memberRows() {
  // bounded: the RMH Stack, a list an admin keeps by hand (a handful of members)
  return prisma.deadlockStackMember.findMany({
    orderBy: [{ sortOrder: 'asc' }, { createdAt: 'asc' }],
    select: {
      accountId: true,
      displayName: true,
      nickname: true,
      bio: true,
      sortOrder: true,
      player: {
        select: {
          personaName: true,
          avatarUrl: true,
          profileUrl: true,
          countryCode: true,
          rankBadge: true,
          lastSyncedAt: true,
          lastSyncError: true,
        },
      },
    },
  });
}

type MemberRow = Awaited<ReturnType<typeof memberRows>>[number];

function identityOf(m: MemberRow): PlayerIdentity {
  return {
    accountId: m.accountId,
    name: m.displayName ?? m.player.personaName ?? `Player ${m.accountId}`,
    personaName: m.player.personaName,
    avatar: proxied(m.player.avatarUrl),
    profileUrl: m.player.profileUrl,
    countryCode: m.player.countryCode,
    rankBadge: m.player.rankBadge,
    isStack: true,
    lastSyncedAt: m.player.lastSyncedAt ? Math.floor(m.player.lastSyncedAt.getTime() / 1000) : null,
    lastSyncError: m.player.lastSyncError,
    displayName: m.displayName,
    nickname: m.nickname,
    bio: m.bio,
  };
}

async function buildOverview(): Promise<StackOverview> {
  const tz = trackerTimeZone();
  const at = now();
  const [members, briefings, impactWeights] = await Promise.all([
    memberRows(),
    recentBriefings(14),
    readImpactWeights(),
  ]);
  const lines = await loadLines(members.map((m) => m.accountId));
  const cards: StackMemberCard[] = members.map((m) => {
    const mine = lines.filter((l) => l.accountId === m.accountId);
    const matchmade = mine.filter(isMatchmade);
    const month = inWindow(matchmade, 'month', at, tz);
    return {
      identity: identityOf(m),
      windows: windows(mine, at, tz),
      form: form(matchmade, 10),
      topHeroes: heroTable(month)
        .slice(0, 3)
        .map((h) => ({ heroId: h.heroId, matches: h.matches, winRate: h.winRate })),
      lastMatchAt: mine[0]?.startedAt ?? null,
      rankWeekAgo: badgeAt(mine, at - 7 * 86_400),
      impact: modeWindows(mine, at, tz),
      sortOrder: m.sortOrder,
    };
  });
  const matchmade = lines.filter(isMatchmade);
  const month = inWindow(matchmade, 'month', at, tz) as typeof lines;
  const party = partyRecord(month);
  const latest = briefings[0] ?? null;
  return {
    members: cards,
    totals: windows(lines, at, tz),
    feed: feed(lines, 30),
    duos: duos(month).slice(0, 12),
    partyMatches: party.matches,
    partyWins: party.wins,
    briefing: latest,
    briefings,
    timeZone: tz,
    generatedAt: at,
    impactWeights,
  };
}

export function getStackOverview(): Promise<StackOverview> {
  return cached('deadlock:stack:v2', 60_000, buildOverview, { tags: [DEADLOCK_CACHE_TAG] });
}

/* ------------------------------------------------------------------ */
/*  One player                                                         */
/* ------------------------------------------------------------------ */

interface PlayerSource {
  identity: PlayerIdentity;
  lines: MatchLine[];
  heroAggregates: HeroAggregate[];
  mates: MateAggregate[];
  live: boolean;
}

async function storedSource(accountId: number): Promise<PlayerSource | null> {
  const player = await prisma.deadlockPlayer.findUnique({
    where: { accountId },
    include: { member: { select: { displayName: true, nickname: true, bio: true } } },
  });
  if (!player?.member) return null;
  const lines = await loadLines([accountId]);
  return {
    identity: {
      accountId,
      name: player.member.displayName ?? player.personaName ?? `Player ${accountId}`,
      personaName: player.personaName,
      avatar: proxied(player.avatarUrl),
      profileUrl: player.profileUrl,
      countryCode: player.countryCode,
      rankBadge: player.rankBadge,
      isStack: true,
      lastSyncedAt: player.lastSyncedAt ? Math.floor(player.lastSyncedAt.getTime() / 1000) : null,
      lastSyncError: player.lastSyncError,
      nickname: player.member.nickname,
      bio: player.member.bio,
    },
    lines,
    heroAggregates: readHeroAggregates(player.heroStats),
    mates: readMates(player.mateStats)?.rows ?? [],
    live: false,
  };
}

async function liveSource(accountId: number): Promise<PlayerSource> {
  const [lines, profiles, ranks, heroes, mates] = await Promise.all([
    fetchMatchHistory(accountId),
    fetchSteamProfiles([accountId]).catch(() => new Map<number, SteamProfile>()),
    fetchRanks([accountId]).catch(() => new Map<number, number>()),
    fetchHeroStats([accountId]).catch(() => new Map<number, HeroAggregate[]>()),
    fetchMateStats(accountId).catch(() => [] as MateAggregate[]),
  ]);
  const p = profiles.get(accountId);
  if (!lines.length && !p) throw new UpstreamError('not found', 404);
  return {
    identity: {
      accountId,
      name: p?.personaName ?? `Player ${accountId}`,
      personaName: p?.personaName ?? null,
      avatar: proxied(p?.avatar),
      profileUrl: p?.profileUrl ?? null,
      countryCode: p?.countryCode ?? null,
      rankBadge: ranks.get(accountId) ?? 0,
      isStack: false,
      lastSyncedAt: now(),
      lastSyncError: null,
    },
    lines: newestFirst(lines),
    heroAggregates: heroes.get(accountId) ?? [],
    mates,
    live: true,
  };
}

async function source(accountId: number): Promise<PlayerSource | null> {
  const stored = await cached(`deadlock:player:${accountId}`, 60_000, () => storedSource(accountId), {
    tags: [DEADLOCK_CACHE_TAG],
  });
  if (stored) return stored;
  try {
    return await cached(`deadlock:live:v1:${accountId}`, 10 * 60_000, () => liveSource(accountId), { l2: true });
  } catch (err) {
    if (err instanceof UpstreamError && err.status === 404) return null;
    throw err;
  }
}

async function mateLines(mates: readonly MateAggregate[]): Promise<MateLine[]> {
  if (!mates.length) return [];
  const ids = mates.map((m) => m.mateId);
  const [stack, profiles] = await Promise.all([
    // bounded: the RMH Stack, a list an admin keeps by hand (a handful of members)
    prisma.deadlockStackMember.findMany({ where: { accountId: { in: ids } }, select: { accountId: true } }),
    cached(`deadlock:profiles:${ids.join(',')}`, 6 * 60 * 60_000, async () => [
      ...(await fetchSteamProfiles(ids).catch(() => new Map<number, SteamProfile>())).values(),
    ]),
  ]);
  const stackSet = new Set(stack.map((s) => s.accountId));
  const byId = new Map(profiles.map((p) => [p.accountId, p]));
  return mates.map((m) => ({
    accountId: m.mateId,
    name: byId.get(m.mateId)?.personaName ?? null,
    avatar: proxied(byId.get(m.mateId)?.avatar),
    matches: m.matches,
    wins: m.wins,
    isStack: stackSet.has(m.mateId),
  }));
}

export const MATCH_PAGE = 30;

export type MatchFilter = 'all' | 'matchmade' | 'ranked' | 'unranked' | 'private';

export function filterLines(lines: readonly MatchLine[], filter: MatchFilter, heroId?: number): MatchLine[] {
  return lines.filter((m) => {
    if (heroId && m.heroId !== heroId) return false;
    switch (filter) {
      case 'matchmade':
        return isMatchmade(m);
      case 'ranked':
        return isRanked(m);
      case 'unranked':
        return isMatchmade(m) && !isRanked(m);
      case 'private':
        return m.matchMode === 2;
      default:
        return true;
    }
  });
}

/** The player page, or null for an account with no profile and no games. */
export async function getPlayerReport(accountId: number): Promise<PlayerReport | null> {
  const src = await source(accountId);
  if (!src) return null;
  const tz = trackerTimeZone();
  const at = now();
  const matchmade = src.lines.filter(isMatchmade);
  return {
    identity: src.identity,
    windows: windows(src.lines, at, tz),
    ranked: summarize(src.lines.filter(isRanked)),
    heroes: heroTable(matchmade, src.heroAggregates),
    activity: activity(matchmade, at, tz, 182),
    hourOfWeek: hourOfWeek(matchmade),
    rankHistory: rankHistory(src.lines),
    form: form(matchmade, 20),
    mates: await mateLines(src.mates),
    matches: src.lines.slice(0, MATCH_PAGE),
    totalMatches: src.lines.length,
    live: src.live,
    generatedAt: at,
  };
}

export async function getPlayerMatches(
  accountId: number,
  opts: { offset: number; filter: MatchFilter; heroId?: number },
): Promise<{ matches: MatchLine[]; total: number } | null> {
  const src = await source(accountId);
  if (!src) return null;
  const lines = filterLines(src.lines, opts.filter, opts.heroId);
  return { matches: lines.slice(opts.offset, opts.offset + MATCH_PAGE), total: lines.length };
}

/* ------------------------------------------------------------------ */
/*  Lookup                                                             */
/* ------------------------------------------------------------------ */

/**
 * The lookup box. Any Steam id form or profile link names one account (`lib/steam`); a custom profile link is asked
 * of Steam; anything else is a name search, and a single word is also tried as a custom profile name, whose account
 * then comes first.
 */
export async function lookup(q: string): Promise<LookupHit[]> {
  const parsed = parseSteamId(q);
  if (parsed.kind === 'empty') return [];
  const blank = (accountId: number): SteamProfile => ({
    accountId,
    personaName: null,
    avatar: null,
    profileUrl: null,
    countryCode: null,
    matchesLast30d: null,
  });
  const exactId = async (): Promise<number | null> => {
    if (parsed.kind !== 'name') return (await resolveSteamAccount(q))?.accountId ?? null;
    const vanity = parsed.vanity;
    return vanity
      ? cached(`deadlock:vanity:${vanity.toLowerCase()}`, 10 * 60_000, () => resolveVanityUrl(vanity))
      : null;
  };
  const [exact, found] = await Promise.all([
    exactId(),
    parsed.kind === 'name'
      ? cached(`deadlock:search:${parsed.query.toLowerCase()}`, 10 * 60_000, () => searchSteam(parsed.query, 12))
      : Promise.resolve<SteamProfile[]>([]),
  ]);
  let profiles = found;
  if (exact) {
    const own =
      found.find((p) => p.accountId === exact) ??
      (await fetchSteamProfiles([exact]).catch(() => new Map<number, SteamProfile>())).get(exact) ??
      blank(exact);
    profiles = [own, ...found.filter((p) => p.accountId !== exact)];
  }
  const stack = new Set(
    // bounded: the RMH Stack, a list an admin keeps by hand (a handful of members)
    (
      await prisma.deadlockStackMember.findMany({
        where: { accountId: { in: profiles.map((p) => p.accountId) } },
        select: { accountId: true },
      })
    ).map((s) => s.accountId),
  );
  return profiles.map((p) => ({
    accountId: p.accountId,
    name: p.personaName ?? `Player ${p.accountId}`,
    avatar: proxied(p.avatar),
    isStack: stack.has(p.accountId),
    matchesLast30d: p.matchesLast30d,
  }));
}

/* ------------------------------------------------------------------ */
/*  One match                                                          */
/* ------------------------------------------------------------------ */

async function buildBoard(matchId: number): Promise<MatchBoard | null> {
  const meta = await fetchMatchMetadata(matchId);
  if (!meta || !meta.players.length) return null;
  const ids = meta.players.map((p) => p.accountId).filter((id) => id > 0);
  const profiles = await fetchSteamProfiles(ids).catch(() => new Map<number, SteamProfile>());
  return {
    matchId: meta.matchId,
    startedAt: meta.startedAt,
    durationS: meta.durationS,
    matchMode: meta.matchMode,
    gameMode: meta.gameMode,
    winningTeam: meta.winningTeam,
    teamBadges: meta.teamBadges,
    players: meta.players.map((p) => {
      const fired = p.details.shotsHit + p.details.shotsMissed;
      return {
        accountId: p.accountId,
        name: profiles.get(p.accountId)?.personaName ?? null,
        isStack: false,
        team: p.team,
        heroId: p.heroId,
        level: p.level,
        kills: p.kills,
        deaths: p.deaths,
        assists: p.assists,
        netWorth: p.netWorth,
        lastHits: p.lastHits,
        denies: p.denies,
        playerDamage: p.details.playerDamage,
        objDamage: p.details.objDamage,
        healing: p.details.healing,
        damageTaken: p.details.damageTaken,
        accuracy: fired ? p.details.shotsHit / fired : 0,
        mvpRank: p.details.mvpRank,
        items: p.details.items,
        abandoned: p.abandoned,
      };
    }),
  };
}

export async function getMatchBoard(matchId: number): Promise<MatchBoard | null> {
  let board: MatchBoard | null;
  try {
    // A finished match never changes: keep it for a day.
    board = await cached(`deadlock:match:v1:${matchId}`, 24 * 60 * 60_000, () => buildBoard(matchId), {
      shouldCache: (v) => v != null,
    });
  } catch (err) {
    if (err instanceof UpstreamError && err.status === 404) return null;
    throw err;
  }
  if (!board) return null;
  const stack = new Set(
    // bounded: the RMH Stack, a list an admin keeps by hand (a handful of members)
    (
      await prisma.deadlockStackMember.findMany({
        where: { accountId: { in: board.players.map((p) => p.accountId) } },
        select: { accountId: true },
      })
    ).map((s) => s.accountId),
  );
  return { ...board, players: board.players.map((p) => ({ ...p, isStack: stack.has(p.accountId) })) };
}
