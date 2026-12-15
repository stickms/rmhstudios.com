/**
 * The tracker's global pages, read from the community API's analytics and builds endpoints and from Steam's news feed,
 * each cached in every process (L1 and Redis) keyed only by the page's own fixed choices (rank bracket, window,
 * hero id, region), so a burst of readers costs the upstream one query. The shaping is `meta.ts`. Server-only.
 *
 * The community API queues uncached analytics queries when it is busy and asks clients not to send many at once
 * ("Load Shedding" in its docs): every section here is cached for an hour or more, and a hero's page asks for its
 * sections one after another rather than all together. A section that fails is left empty on that page, not cached.
 */
import { cached } from '@/lib/cached.server';
import { orFallback } from '@/lib/errors/settle';
import { prisma } from '@/lib/prisma.server';
import { isPatchPost, parseNewsBody } from '@/lib/steam/news';
import { getAppNews } from '@/lib/steam/news.server';
import { getAssets } from './assets.server';
import { proxied } from './img';
import {
  BRACKET_MIN_BADGE,
  abilityPaths,
  extremes,
  heroBoard,
  heroChanges,
  itemBoard,
  matchupsAgainst,
  matchupsWith,
  rankShares,
  rowsOf,
  toBuild,
  toLeaderboard,
  type AbilityInfo,
  type BuildLanguage,
  type BuildPage,
  type BuildSort,
  type HeroBuild,
  type HeroDetail,
  type HeroMetaBoard,
  type ItemMetaBoard,
  type ItemMetaRow,
  type Leaderboard,
  type LeaderboardRegion,
  type Matchup,
  type MetaFilters,
  type PatchNote,
  type RankShare,
  type StackOnHero,
} from './meta';
import { GAME_MODE, MATCH_MODE } from './stats';
import { getJson } from './upstream.server';

const HOUR = 60 * 60 * 1000;
const DAY_S = 24 * 60 * 60;
/** Deadlock's Steam app id. */
const DEADLOCK_APP_ID = 1422450;

/* ------------------------------------------------------------------ */
/*  Scope                                                              */
/* ------------------------------------------------------------------ */

/** Unix seconds of the last big patch, from the API's list of them. */
async function lastBigPatch(): Promise<number> {
  return cached('deadlock:meta:big-day:v1', 6 * HOUR, async () => {
    const days = await getJson<unknown>('/v1/patches/big-days', 15_000);
    const latest = (Array.isArray(days) ? days : [])
      .map((d) => (typeof d === 'string' ? Date.parse(d) : NaN))
      .filter((t) => Number.isFinite(t))
      .sort((a, b) => b - a)[0];
    return latest ? Math.floor(latest / 1000) : 0;
  });
}

/** Where a window starts, on the hour so repeated reads ask the upstream the same question. */
async function windowStart(filters: MetaFilters): Promise<number> {
  const hour = Math.floor(Date.now() / 1000 / 3600) * 3600;
  if (filters.window === 'week') return hour - 7 * DAY_S;
  if (filters.window === 'month') return hour - 30 * DAY_S;
  const patch = await orFallback(lastBigPatch(), 0, { source: 'deadlock:big-day' });
  // A patch older than 90 days (or none known) reads as the last 90 days, so a query stays bounded.
  return Math.max(patch, hour - 90 * DAY_S);
}

/** The query string every analytics read shares: matchmade 6v6 games in the window and bracket. */
function scopeQuery(filters: MetaFilters, since: number): string {
  const parts = ['game_mode=normal', 'match_mode=ranked,unranked', `min_unix_timestamp=${since}`];
  const minBadge = BRACKET_MIN_BADGE[filters.rank];
  if (minBadge > 0) parts.push(`min_average_badge=${minBadge}`);
  return parts.join('&');
}

const key = (part: string, f: MetaFilters) => `deadlock:meta:${part}:v1:${f.rank}:${f.window}`;

/* ------------------------------------------------------------------ */
/*  Heroes                                                             */
/* ------------------------------------------------------------------ */

export function getHeroBoard(filters: MetaFilters): Promise<HeroMetaBoard> {
  return cached(
    key('heroes', filters),
    HOUR,
    async () => {
      const since = await windowStart(filters);
      const raw = await getJson<unknown>(`/v1/analytics/hero-stats?${scopeQuery(filters, since)}`, 45_000);
      const { heroes, matches } = heroBoard(raw);
      return { filters, since, matches, generatedAt: Date.now(), heroes };
    },
    { shouldCache: (v) => (v as HeroMetaBoard).heroes.length > 0 },
  );
}

export interface MatchupTable {
  good: Record<number, Matchup[]>;
  bad: Record<number, Matchup[]>;
  with: Record<number, Matchup[]>;
}

/**
 * Every hero's best and worst matchups and best teammates, from the two whole-roster matrices (about 1 MB together),
 * kept as five of each per hero. A pairing counts once it has a fifth of the hero's typical pairing's games.
 */
export function getMatchups(filters: MetaFilters): Promise<MatchupTable> {
  return cached(key('matchups', filters), 2 * HOUR, async () => {
    const since = await windowStart(filters);
    const q = scopeQuery(filters, since);
    const counter = await getJson<unknown>(`/v1/analytics/hero-counter-stats?${q}&min_matches=30`, 60_000);
    const synergy = await getJson<unknown>(`/v1/analytics/hero-synergy-stats?${q}&min_matches=30`, 60_000);
    const heroIds = new Set(
      rowsOf(counter)
        .map((r) => Number(r.hero_id))
        .filter((n) => n > 0),
    );
    const table: MatchupTable = { good: {}, bad: {}, with: {} };
    const floor = (list: Matchup[]) => {
      if (!list.length) return 0;
      const mean = list.reduce((s, m) => s + m.games, 0) / list.length;
      return Math.max(30, Math.round(mean / 5));
    };
    for (const id of heroIds) {
      const vs = matchupsAgainst(counter, id, 0);
      const { top, bottom } = extremes(
        vs.filter((m) => m.games >= floor(vs)),
        5,
      );
      table.good[id] = top;
      table.bad[id] = bottom;
      const mates = matchupsWith(synergy, id, 0);
      table.with[id] = extremes(
        mates.filter((m) => m.games >= floor(mates)),
        5,
      ).top;
    }
    return table;
  });
}

/** A hero's abilities, ultimate last, for its ability-order grid. */
export function getAbilities(heroId: number): Promise<AbilityInfo[]> {
  return cached(`deadlock:meta:abilities:v1:${heroId}`, 12 * HOUR, async () => {
    const raw = await getJson<unknown>(`/v1/assets/items/by-hero-id/${heroId}`, 30_000);
    const abilities = rowsOf(raw)
      .filter((r) => r.type === 'ability' && (r.ability_type === 'signature' || r.ability_type === 'ultimate'))
      .map((r) => ({
        id: Number(r.id),
        name: typeof r.name === 'string' ? r.name : '',
        image: proxied(typeof r.image_webp === 'string' ? r.image_webp : typeof r.image === 'string' ? r.image : null),
        ultimate: r.ability_type === 'ultimate',
      }))
      .filter((a) => a.id > 0)
      .sort((a, b) => Number(a.ultimate) - Number(b.ultimate));
    return abilities.map(({ ultimate: _u, ...a }, i) => ({ ...a, slot: i + 1 }));
  });
}

function getAbilityPaths(filters: MetaFilters, heroId: number) {
  return cached(`${key('ability-paths', filters)}:${heroId}`, 2 * HOUR, async () => {
    const since = await windowStart(filters);
    const raw = await getJson<unknown>(
      `/v1/analytics/ability-order-stats?hero_id=${heroId}&${scopeQuery(filters, since)}&min_matches=20`,
      45_000,
    );
    return abilityPaths(raw, 12, 5);
  });
}

/** Item figures over every hero, or over one hero's games. */
export function getItemBoard(filters: MetaFilters, heroId: number | null): Promise<ItemMetaBoard> {
  return cached(
    `${key('items', filters)}:${heroId ?? 'all'}`,
    HOUR,
    async () => {
      const [board, assets] = [await getHeroBoard(filters), await getAssets()];
      const hero = heroId ? board.heroes.find((h) => h.heroId === heroId) : null;
      if (heroId && !hero) return { ...scopeOf(board), heroId, baseWinRate: 0, items: [] };
      const scopeGames = hero ? hero.games : board.heroes.reduce((s, h) => s + h.games, 0);
      const minMatches = Math.max(20, Math.round(scopeGames / 2000));
      const raw = await getJson<unknown>(
        `/v1/analytics/item-stats?${scopeQuery(filters, board.since)}&min_matches=${minMatches}${
          heroId ? `&hero_id=${heroId}` : ''
        }`,
        45_000,
      );
      const items = itemBoard(raw, scopeGames).filter((i) => assets.items[i.itemId]);
      return { ...scopeOf(board), heroId, baseWinRate: hero ? hero.winRate : 0.5, items };
    },
    { shouldCache: (v) => (v as ItemMetaBoard).items.length > 0 },
  );
}

/**
 * Items over the games in which any of `enemyIds` was on the other team, for one hero (or every hero), for the build
 * advisor's counter questions. Win rates only mean something side by side, so the rows keep their game counts.
 */
export function getItemsAgainst(
  filters: MetaFilters,
  heroId: number | null,
  enemyIds: readonly number[],
): Promise<{ items: ItemMetaRow[]; baseWinRate: number }> {
  const enemies = [...new Set(enemyIds)].sort((a, b) => a - b).slice(0, 5);
  return cached(
    `${key('items-vs', filters)}:${heroId ?? 'all'}:${enemies.join(',')}`,
    HOUR,
    async () => {
      const since = await windowStart(filters);
      const raw = await getJson<unknown>(
        `/v1/analytics/item-stats?${scopeQuery(filters, since)}&min_matches=50&enemy_hero_ids=${enemies.join(',')}${
          heroId ? `&hero_id=${heroId}` : ''
        }`,
        45_000,
      );
      const rows = itemBoard(raw, 0);
      const total = rows.reduce((s, r) => s + r.games, 0);
      const wins = rows.reduce((s, r) => s + r.games * r.winRate, 0);
      return { items: rows, baseWinRate: total > 0 ? wins / total : 0.5 };
    },
    { shouldCache: (v) => (v as { items: ItemMetaRow[] }).items.length > 0 },
  );
}

function scopeOf(board: HeroMetaBoard) {
  return { filters: board.filters, since: board.since, matches: board.matches, generatedAt: board.generatedAt };
}

/** The stack's own matchmade 6v6 games on a hero, from the stored games. */
async function stackOnHero(heroId: number): Promise<StackOnHero[]> {
  const where = {
    heroId,
    gameMode: GAME_MODE.normal,
    matchMode: { in: [MATCH_MODE.unranked, MATCH_MODE.ranked, MATCH_MODE.placement] },
  };
  // bounded: grouped by account, and only stack members' games are stored (a handful of accounts)
  const [games, wins, names] = await Promise.all([
    prisma.deadlockPlayerMatch.groupBy({ by: ['accountId'], where, _count: { _all: true } }),
    prisma.deadlockPlayerMatch.groupBy({ by: ['accountId'], where: { ...where, won: true }, _count: { _all: true } }),
    stackNames(),
  ]);
  const winsBy = new Map(wins.map((w) => [w.accountId, w._count._all]));
  return games
    .filter((g) => names.has(g.accountId))
    .map((g) => ({
      accountId: g.accountId,
      name: names.get(g.accountId)!,
      games: g._count._all,
      wins: winsBy.get(g.accountId) ?? 0,
    }))
    .sort((a, b) => b.games - a.games);
}

/** Stack members' names as the stack page shows them. */
async function stackNames(): Promise<Map<number, string>> {
  // bounded: the RMH Stack, a list an admin keeps by hand (a handful of members)
  const rows = await prisma.deadlockStackMember.findMany({
    select: { accountId: true, displayName: true, player: { select: { personaName: true } } },
  });
  return new Map(rows.map((r) => [r.accountId, r.displayName ?? r.player.personaName ?? `Player ${r.accountId}`]));
}

/** One hero's page, or null for a hero the game does not have. */
export async function getHeroDetail(filters: MetaFilters, heroId: number): Promise<HeroDetail | null> {
  const assets = await getAssets();
  const asset = assets.heroes[heroId];
  if (!asset) return null;
  const board = await getHeroBoard(filters);
  const index = board.heroes.findIndex((h) => h.heroId === heroId);
  const src = (part: string) => ({ source: `deadlock:hero-${part}` });
  // One after another, not together: see the file comment.
  const matchups = await orFallback(getMatchups(filters), null, src('matchups'));
  const items = await orFallback(getItemBoard(filters, heroId), null, src('items'));
  const abilities = await orFallback(getAbilities(heroId), [], src('abilities'));
  const paths = await orFallback(getAbilityPaths(filters, heroId), [], src('paths'));
  const notes = await orFallback(getPatchNotes(), [], src('patches'));
  const stack = await orFallback(stackOnHero(heroId), [], src('stack'));
  return {
    ...scopeOf(board),
    hero: board.heroes[index] ?? null,
    winRank: index >= 0 ? index + 1 : null,
    heroCount: board.heroes.length,
    goodAgainst: matchups?.good[heroId] ?? [],
    badAgainst: matchups?.bad[heroId] ?? [],
    bestWith: matchups?.with[heroId] ?? [],
    items: (items?.items ?? []).slice(0, 40),
    abilities,
    abilityPaths: paths,
    changes: heroChanges(notes, asset.name, 4),
    stack,
  };
}

/* ------------------------------------------------------------------ */
/*  Builds                                                             */
/* ------------------------------------------------------------------ */

export const BUILD_PAGE = 12;
const SORT_PARAM: Record<BuildSort, string> = {
  weekly: 'weekly_favorites',
  favorites: 'favorites',
  updated: 'updated_at',
};

export interface BuildQuery {
  heroId: number | null;
  sort: BuildSort;
  /** Only builds written in this language, or every language when null. */
  lang: BuildLanguage | null;
  /** A name to search for, already trimmed and capped by the endpoint. */
  search: string;
  start: number;
}

/** A page of community builds. A search is cached for less time than a plain listing. */
export function getBuilds(q: BuildQuery): Promise<BuildPage> {
  const search = q.search.toLowerCase();
  return cached(
    `deadlock:meta:builds:v2:${q.heroId ?? 'all'}:${q.sort}:${q.lang ?? 'any'}:${q.start}:${encodeURIComponent(search)}`,
    search ? 10 * 60 * 1000 : 30 * 60 * 1000,
    async () => {
      const params = new URLSearchParams({
        sort_by: SORT_PARAM[q.sort],
        sort_direction: 'desc',
        only_latest: 'true',
        limit: String(BUILD_PAGE + 1),
        start: String(q.start),
      });
      if (q.heroId) params.set('hero_id', String(q.heroId));
      if (q.lang) params.set('build_language', q.lang);
      if (search) params.set('search_name', search);
      const raw = await getJson<unknown>(`/v1/builds?${params.toString()}`, 30_000);
      const builds = (Array.isArray(raw) ? raw : []).map(toBuild).filter((b): b is HeroBuild => b !== null);
      return {
        builds: builds.slice(0, BUILD_PAGE),
        next: builds.length > BUILD_PAGE ? q.start + BUILD_PAGE : null,
      };
    },
  );
}

/* ------------------------------------------------------------------ */
/*  Leaderboards, ranks, patches                                       */
/* ------------------------------------------------------------------ */

export async function getLeaderboard(region: LeaderboardRegion, heroId: number | null): Promise<Leaderboard> {
  const board = await cached(`deadlock:meta:leaderboard:v1:${region}:${heroId ?? 'all'}`, 15 * 60 * 1000, async () => {
    const raw = await getJson<unknown>(`/v1/leaderboard/${region}${heroId ? `/${heroId}` : ''}`, 30_000);
    return { raw: trimLeaderboard(raw), generatedAt: Date.now() };
  });
  // Matched to the stack on every read, so a member added a minute ago shows at once.
  const names = await orFallback(stackNames(), new Map<number, string>(), { source: 'deadlock:leaderboard-stack' });
  return { region, heroId, entries: toLeaderboard(board.raw, names), generatedAt: board.generatedAt };
}

/** The upstream board without fields the page never reads, so the cached copy stays small. */
function trimLeaderboard(raw: unknown) {
  const entries = rowsOf((raw as Record<string, unknown> | null)?.entries).map((e) => ({
    account_name: e.account_name,
    possible_account_ids: e.possible_account_ids,
    rank: e.rank,
    top_hero_ids: e.top_hero_ids,
  }));
  return { entries };
}

/** How many players hold each badge, over the last 30 days. */
export function getRankShares(): Promise<RankShare[]> {
  return cached(
    'deadlock:meta:badges:v1',
    6 * HOUR,
    async () => rankShares(await getJson<unknown>('/v1/analytics/badge-distribution', 30_000)),
    { shouldCache: (v) => (v as RankShare[]).length > 0 },
  );
}

/** The game's latest patch notes from its Steam announcements, newest first. */
export function getPatchNotes(): Promise<PatchNote[]> {
  return cached(
    'deadlock:meta:patches:v1',
    HOUR,
    async () => {
      const news = await getAppNews(DEADLOCK_APP_ID, 40);
      return news
        .filter(isPatchPost)
        .slice(0, 20)
        .map((n) => ({ id: n.id, title: n.title, date: n.date, url: n.url, blocks: parseNewsBody(n.contents) }))
        .filter((n) => n.blocks.length > 0);
    },
    { shouldCache: (v) => (v as PatchNote[]).length > 0 },
  );
}
