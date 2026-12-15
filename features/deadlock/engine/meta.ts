/**
 * The tracker's global pages: hero and item figures across every matchmade game the community API has parsed,
 * community builds, regional leaderboards and patch notes. Types, filters and the pure shaping of upstream rows.
 * Client-safe; the reads are in `meta.server.ts`.
 *
 * Every rate here is over player-games: a hero's win rate is its wins over the games it was in, and its pick rate is
 * the share of matches it appeared in (12 players a match, so a hero's games over a twelfth of all hero-games). An
 * item's pick rate is the share of a hero's (or every hero's) games in which it was bought.
 */
import type { NewsBlock } from '@/lib/steam/news';

/** Rank brackets, by the match's average badge (`tier * 10 + subrank`). */
export const RANK_BRACKETS = ['all', 'emissary', 'oracle', 'ascendant'] as const;
export type RankBracket = (typeof RANK_BRACKETS)[number];
export const BRACKET_MIN_BADGE: Readonly<Record<RankBracket, number>> = {
  all: 0,
  emissary: 61,
  oracle: 81,
  ascendant: 101,
};

/** How far back the figures reach: since the last big patch, the last week, or the last 30 days. */
export const META_WINDOWS = ['patch', 'week', 'month'] as const;
export type MetaWindow = (typeof META_WINDOWS)[number];

export interface MetaFilters {
  rank: RankBracket;
  window: MetaWindow;
}
export const DEFAULT_META_FILTERS: MetaFilters = { rank: 'all', window: 'patch' };

export function metaFilters(raw: { rank?: string | null; window?: string | null }): MetaFilters {
  const rank = (RANK_BRACKETS as readonly string[]).includes(raw.rank ?? '') ? (raw.rank as RankBracket) : 'all';
  const window = (META_WINDOWS as readonly string[]).includes(raw.window ?? '') ? (raw.window as MetaWindow) : 'patch';
  return { rank, window };
}

/** A row under this many games is shown, but marked as too few to read much into. */
export const THIN_SAMPLE = 1_000;

/** What every global page says about where its figures come from. */
export interface MetaScope {
  filters: MetaFilters;
  /** Unix seconds the window starts at. */
  since: number;
  /** Matches counted (hero-games over 12). */
  matches: number;
  generatedAt: number;
}

export interface HeroMetaRow {
  heroId: number;
  games: number;
  wins: number;
  winRate: number;
  pickRate: number;
  kills: number;
  deaths: number;
  assists: number;
  kda: number;
  souls: number;
  damage: number;
}

export interface HeroMetaBoard extends MetaScope {
  heroes: HeroMetaRow[];
}

export interface ItemMetaRow {
  itemId: number;
  games: number;
  winRate: number;
  /** Share of the games in scope in which it was bought. */
  pickRate: number;
  /** Average game minute it was bought at. */
  buyMinute: number;
}

export interface ItemMetaBoard extends MetaScope {
  heroId: number | null;
  /** The win rate of every game in scope, so an item's rate reads against it. */
  baseWinRate: number;
  items: ItemMetaRow[];
}

export interface Matchup {
  heroId: number;
  games: number;
  winRate: number;
}

export interface AbilityInfo {
  id: number;
  name: string;
  image: string | null;
  /** signature slot 1 to 4 (the ultimate is 4), when known. */
  slot: number | null;
}

export interface AbilityPath {
  /** Ability ids in the order the points went in. */
  order: number[];
  games: number;
  winRate: number;
}

export interface BuildItem {
  itemId: number;
  note: string | null;
}

export interface BuildPhase {
  name: string;
  note: string | null;
  items: BuildItem[];
}

export interface HeroBuild {
  buildId: number;
  heroId: number;
  name: string;
  description: string | null;
  authorId: number;
  version: number;
  updatedAt: number;
  /** All-time and this week's favourites; the community API leaves out whichever the list is not sorted by. */
  favorites: number | null;
  weeklyFavorites: number | null;
  phases: BuildPhase[];
}

export interface HeroDetail extends MetaScope {
  hero: HeroMetaRow | null;
  /** Its place by win rate among every hero, 1 first. */
  winRank: number | null;
  heroCount: number;
  /** Enemies it beats most and loses to most. */
  goodAgainst: Matchup[];
  badAgainst: Matchup[];
  /** Teammates it wins most with. */
  bestWith: Matchup[];
  items: ItemMetaRow[];
  abilities: AbilityInfo[];
  abilityPaths: AbilityPath[];
  changes: HeroChange[];
  /** The stack's own matchmade games on the hero, most played first. */
  stack: StackOnHero[];
}

export interface StackOnHero {
  accountId: number;
  name: string;
  games: number;
  wins: number;
}

export const BUILD_SORTS = ['weekly', 'favorites', 'updated'] as const;
export type BuildSort = (typeof BUILD_SORTS)[number];

/** The languages the game's build browser files builds under (the community API's `build_language`). */
export const BUILD_LANGUAGES = [
  'English',
  'German',
  'French',
  'Italian',
  'Korean',
  'SpanishSpain',
  'ChineseSimplified',
  'Russian',
  'Thai',
  'Japanese',
  'PortuguesePortugal',
  'Polish',
  'Czech',
  'Turkish',
  'PortugueseBrazil',
  'Ukrainian',
  'SpanishLatinAmerica',
  'Vietnamese',
] as const;
export type BuildLanguage = (typeof BUILD_LANGUAGES)[number];

const LOCALE_BUILD_LANGUAGE: Readonly<Record<string, BuildLanguage>> = {
  de: 'German',
  fr: 'French',
  it: 'Italian',
  ko: 'Korean',
  es: 'SpanishSpain',
  zh: 'ChineseSimplified',
  ru: 'Russian',
  th: 'Thai',
  ja: 'Japanese',
  pl: 'Polish',
  cs: 'Czech',
  tr: 'Turkish',
  pt: 'PortugueseBrazil',
  uk: 'Ukrainian',
  vi: 'Vietnamese',
};

/** The build language for a site locale ("pt-BR", "ru"), English where the game has no builds in it. */
export function buildLanguageFor(locale: string): BuildLanguage {
  return LOCALE_BUILD_LANGUAGE[locale.toLowerCase().split('-')[0] ?? ''] ?? 'English';
}

export interface BuildPage {
  builds: HeroBuild[];
  /** The offset of the next page, or null at the end. */
  next: number | null;
}

export const LEADERBOARD_REGIONS = ['NAmerica', 'Europe', 'Asia', 'SAmerica', 'Oceania'] as const;
export type LeaderboardRegion = (typeof LEADERBOARD_REGIONS)[number];

export interface LeaderboardEntry {
  rank: number;
  name: string;
  topHeroes: number[];
  /** A stack member whose account is among the entry's possible accounts (the API cannot always tell which). */
  stackAccountId: number | null;
  stackName: string | null;
}

export interface Leaderboard {
  region: LeaderboardRegion;
  heroId: number | null;
  entries: LeaderboardEntry[];
  generatedAt: number;
}

export interface RankShare {
  badge: number;
  players: number;
}

export interface PatchNote {
  id: string;
  title: string;
  /** Unix seconds. */
  date: number;
  /** The post on the Steam store. */
  url: string;
  blocks: NewsBlock[];
}

/** One patch's lines about a hero, for its page. */
export interface HeroChange {
  patchId: string;
  title: string;
  date: number;
  lines: string[];
}

/* ------------------------------------------------------------------ */
/*  Shaping                                                            */
/* ------------------------------------------------------------------ */

type Row = Record<string, unknown>;
const num = (v: unknown): number => (typeof v === 'number' && Number.isFinite(v) ? v : 0);
const str = (v: unknown): string | null => (typeof v === 'string' && v.trim().length > 0 ? v.trim() : null);
export const rowsOf = (v: unknown): Row[] =>
  Array.isArray(v) ? (v.filter((r) => r && typeof r === 'object') as Row[]) : [];

const rate = (wins: number, games: number) => (games > 0 ? wins / games : 0);

/** Players a match. Deadlock is 6v6. */
const PER_MATCH = 12;

/** `/v1/analytics/hero-stats` rows (no bucket) into the board, sorted by win rate. */
export function heroBoard(raw: unknown): { heroes: HeroMetaRow[]; matches: number } {
  const rows = rowsOf(raw).filter((r) => num(r.hero_id) > 0 && num(r.matches) > 0);
  const heroGames = rows.reduce((sum, r) => sum + num(r.matches), 0);
  const matches = Math.round(heroGames / PER_MATCH);
  const heroes = rows
    .map((r): HeroMetaRow => {
      const games = num(r.matches);
      const kills = num(r.total_kills) / games;
      const deaths = num(r.total_deaths) / games;
      const assists = num(r.total_assists) / games;
      return {
        heroId: num(r.hero_id),
        games,
        wins: num(r.wins),
        winRate: rate(num(r.wins), games),
        pickRate: matches > 0 ? games / matches : 0,
        kills,
        deaths,
        assists,
        kda: (kills + assists) / Math.max(deaths, 1),
        souls: num(r.total_net_worth) / games,
        damage: num(r.total_player_damage) / games,
      };
    })
    .sort((a, b) => b.winRate - a.winRate || b.games - a.games);
  return { heroes, matches };
}

/**
 * `/v1/analytics/item-stats` rows into the board. `scopeGames` is the player-games in scope (a hero's games, or
 * every hero's), so an item's pick rate is its games over those. Items the asset list does not know (removed or
 * never sold) are dropped by the caller.
 */
export function itemBoard(raw: unknown, scopeGames: number): ItemMetaRow[] {
  return rowsOf(raw)
    .filter((r) => num(r.item_id) > 0 && num(r.matches) > 0)
    .map((r) => ({
      itemId: num(r.item_id),
      games: num(r.matches),
      winRate: rate(num(r.wins), num(r.matches)),
      pickRate: scopeGames > 0 ? Math.min(1, num(r.matches) / scopeGames) : 0,
      buyMinute: num(r.avg_buy_time_s) / 60,
    }))
    .sort((a, b) => b.games - a.games);
}

/** One hero's matchups from `/v1/analytics/hero-counter-stats`: its win rate against each enemy. */
export function matchupsAgainst(raw: unknown, heroId: number, minGames: number): Matchup[] {
  return rowsOf(raw)
    .filter((r) => num(r.hero_id) === heroId && num(r.enemy_hero_id) > 0 && num(r.matches_played) >= minGames)
    .map((r) => ({
      heroId: num(r.enemy_hero_id),
      games: num(r.matches_played),
      winRate: rate(num(r.wins), num(r.matches_played)),
    }));
}

/** One hero's teammates from `/v1/analytics/hero-synergy-stats` (pairs listed once, either way round). */
export function matchupsWith(raw: unknown, heroId: number, minGames: number): Matchup[] {
  const out: Matchup[] = [];
  for (const r of rowsOf(raw)) {
    const a = num(r.hero_id1);
    const b = num(r.hero_id2);
    if (a !== heroId && b !== heroId) continue;
    const games = num(r.matches_played);
    if (games < minGames || a === b) continue;
    out.push({ heroId: a === heroId ? b : a, games, winRate: rate(num(r.wins), games) });
  }
  return out;
}

/** The strongest and weakest `n` of a matchup list, by win rate. */
export function extremes(list: Matchup[], n: number): { top: Matchup[]; bottom: Matchup[] } {
  const sorted = [...list].sort((a, b) => b.winRate - a.winRate || b.games - a.games);
  return { top: sorted.slice(0, n), bottom: sorted.slice(-n).reverse() };
}

/**
 * `/v1/analytics/ability-order-stats` rows into the most played paths. Paths are compared over their first `depth`
 * points (the rest varies with how long a game ran), merged, and the `n` most played kept.
 */
export function abilityPaths(raw: unknown, depth: number, n: number): AbilityPath[] {
  const merged = new Map<string, { order: number[]; games: number; wins: number }>();
  for (const r of rowsOf(raw)) {
    const order = Array.isArray(r.abilities) ? r.abilities.filter((a): a is number => typeof a === 'number') : [];
    if (order.length < depth) continue;
    const head = order.slice(0, depth);
    const key = head.join(',');
    const games = num(r.matches);
    const cur = merged.get(key) ?? { order: head, games: 0, wins: 0 };
    cur.games += games;
    cur.wins += num(r.wins);
    merged.set(key, cur);
  }
  return [...merged.values()]
    .sort((a, b) => b.games - a.games)
    .slice(0, n)
    .map((p) => ({ order: p.order, games: p.games, winRate: rate(p.wins, p.games) }));
}

/** One `/v1/builds` entry, or null when it has no hero or id. Text is trimmed and capped; it is shown as text. */
export function toBuild(entry: unknown): HeroBuild | null {
  if (!entry || typeof entry !== 'object') return null;
  const e = entry as Row;
  const b = (e.hero_build ?? {}) as Row;
  const buildId = num(b.hero_build_id);
  const heroId = num(b.hero_id);
  if (!buildId || !heroId) return null;
  const details = (b.details ?? {}) as Row;
  const phases: BuildPhase[] = rowsOf(details.mod_categories)
    .map((c) => ({
      name: cap(str(c.name), 40) ?? '',
      note: cap(str(c.description), 400),
      items: rowsOf(c.mods)
        .filter((m) => num(m.ability_id) > 0)
        .map((m) => ({ itemId: num(m.ability_id), note: cap(str(m.annotation), 160) })),
    }))
    .filter((p) => p.items.length > 0);
  return {
    buildId,
    heroId,
    name: cap(str(b.name), 80) ?? `Build ${buildId}`,
    description: cap(str(b.description), 600),
    authorId: num(b.author_account_id),
    version: num(b.version),
    updatedAt: num(b.last_updated_timestamp),
    favorites: typeof e.num_favorites === 'number' ? e.num_favorites : null,
    weeklyFavorites: typeof e.num_weekly_favorites === 'number' ? e.num_weekly_favorites : null,
    phases,
  };
}

function cap(s: string | null, max: number): string | null {
  if (!s) return null;
  const flat = s.replace(/\s+/g, ' ').trim();
  return flat.length > max ? `${flat.slice(0, max - 1).trimEnd()}…` : flat;
}

/** `/v1/leaderboard/{region}` entries, each matched to a stack member where one of its possible accounts is one. */
export function toLeaderboard(raw: unknown, stack: ReadonlyMap<number, string>): LeaderboardEntry[] {
  const entries = rowsOf((raw as Row | null)?.entries);
  return entries
    .map((e) => {
      const possible = Array.isArray(e.possible_account_ids)
        ? e.possible_account_ids.filter((a): a is number => typeof a === 'number')
        : [];
      return {
        rank: num(e.rank),
        name: cap(str(e.account_name), 40) ?? '',
        topHeroes: Array.isArray(e.top_hero_ids)
          ? e.top_hero_ids.filter((h): h is number => typeof h === 'number').slice(0, 3)
          : [],
        stackAccountId: null as number | null,
        stackName: null as string | null,
        possible,
      };
    })
    .filter((e) => e.rank > 0)
    .sort((a, b) => a.rank - b.rank)
    .map(({ possible, ...e }) => {
      const hit = possible.find((a) => stack.has(a));
      return hit === undefined ? e : { ...e, stackAccountId: hit, stackName: stack.get(hit) ?? null };
    });
}

/** `/v1/analytics/badge-distribution` into players per badge, lowest first. */
export function rankShares(raw: unknown): RankShare[] {
  return rowsOf(raw)
    .map((r) => ({ badge: num(r.badge_level), players: num(r.unique_players) }))
    .filter((r) => r.badge > 0 && r.players > 0)
    .sort((a, b) => a.badge - b.badge);
}

/**
 * A hero's lines in the given patches: list items that open with its name and a colon ("Bebop: Sticky Bomb ..."),
 * which is how Valve writes every hero change. Street Brawl sections are kept, under their own lines.
 */
export function heroChanges(notes: readonly PatchNote[], heroName: string, maxPatches: number): HeroChange[] {
  const prefix = `${heroName.toLowerCase()}:`;
  const out: HeroChange[] = [];
  for (const n of notes) {
    let section: string | null = null;
    const lines: string[] = [];
    for (const b of n.blocks) {
      if (b.kind === 'sub' || b.kind === 'head') section = b.text;
      else if (b.kind === 'item' && b.text.toLowerCase().startsWith(prefix)) {
        const line = b.text.slice(prefix.length).trim();
        lines.push(section && /street brawl/i.test(section) ? `${section}: ${line}` : line);
      }
    }
    if (lines.length) out.push({ patchId: n.id, title: n.title, date: n.date, lines });
    if (out.length >= maxPatches) break;
  }
  return out;
}
