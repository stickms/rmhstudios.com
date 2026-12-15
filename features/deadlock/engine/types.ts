/**
 * Shapes shared by the Deadlock tracker's server and pages. Client-safe: types only.
 *
 * Times on the wire are unix seconds. Account ids are SteamID3 numbers (the 32-bit Steam "account id").
 */

import type { ModeInputs, ModeWeights } from './impact';

/** What the match metadata adds to a match line (stored for recent stack matches). */
export interface MatchDetails {
  playerDamage: number;
  damageTaken: number;
  healing: number;
  objDamage: number;
  creepDamage: number;
  neutralDamage: number;
  shotsHit: number;
  shotsMissed: number;
  heroBulletsHit: number;
  heroBulletsCrit: number;
  /** Valve's MVP rank for the match: 1 is the match MVP. Null before Valve reported it. */
  mvpRank: number | null;
  /** Item ids the player held at the end (never sold). */
  items: number[];
  /** Average badge of the player's team, when the match has one. */
  teamBadge: number | null;
}

/** One account's line in one match. */
export interface MatchLine {
  matchId: number;
  heroId: number;
  startedAt: number;
  durationS: number;
  gameMode: number;
  matchMode: number;
  team: number;
  won: boolean;
  kills: number;
  deaths: number;
  assists: number;
  netWorth: number;
  lastHits: number;
  denies: number;
  heroLevel: number;
  abandonedS: number | null;
  rankBadge: number | null;
  rankDelta: number | null;
  details: MatchDetails | null;
}

/** A best single game: the value and the match it came from. */
export interface Best {
  value: number;
  matchId: number;
  heroId: number;
}

export interface Streak {
  won: boolean;
  count: number;
}

/** Everything the tracker derives from a set of match lines. */
export interface Summary {
  matches: number;
  wins: number;
  losses: number;
  /** 0 to 1; 0 when there are no matches. */
  winRate: number;
  kills: number;
  deaths: number;
  assists: number;
  avgKills: number;
  avgDeaths: number;
  avgAssists: number;
  /** (kills + assists) / deaths, with deaths floored at 1. */
  kda: number;
  avgNetWorth: number;
  soulsPerMin: number;
  lastHitsPerMin: number;
  avgLastHits: number;
  avgDenies: number;
  avgDurationS: number;
  avgLevel: number;
  timePlayedS: number;
  abandons: number;
  /** Matches that carry `details`; the per-minute damage figures below are over these only. */
  detailMatches: number;
  damagePerMin: number;
  damageTakenPerMin: number;
  healingPerMin: number;
  objDamagePerMin: number;
  /** Shots hit / shots fired, 0 to 1. */
  accuracy: number;
  /** Crits / hero bullets hit, 0 to 1. */
  critRate: number;
  mvps: number;
  bestKills: Best | null;
  bestAssists: Best | null;
  bestNetWorth: Best | null;
  bestKda: Best | null;
  bestDamage: Best | null;
  current: Streak | null;
  longestWinStreak: number;
  longestLossStreak: number;
  rankDelta: number;
}

export interface HeroLine {
  heroId: number;
  matches: number;
  wins: number;
  winRate: number;
  kills: number;
  deaths: number;
  assists: number;
  kda: number;
  avgKills: number;
  avgDeaths: number;
  avgAssists: number;
  soulsPerMin: number;
  lastHitsPerMin: number;
  avgDurationS: number;
  lastPlayed: number;
  /** From the upstream per-hero aggregates, when the account has them. */
  damagePerMin: number | null;
  accuracy: number | null;
  critRate: number | null;
  objDamagePerMin: number | null;
  damageMitigatedPerMin: number | null;
}

/** A day of play: 'YYYY-MM-DD' in the tracker's time zone. */
export interface ActivityDay {
  day: string;
  matches: number;
  wins: number;
}

export interface RankPoint {
  t: number;
  badge: number;
}

export interface MateLine {
  accountId: number;
  name: string | null;
  avatar: string | null;
  matches: number;
  wins: number;
  isStack: boolean;
}

export interface PlayerIdentity {
  accountId: number;
  name: string;
  personaName: string | null;
  avatar: string | null;
  profileUrl: string | null;
  countryCode: string | null;
  rankBadge: number;
  isStack: boolean;
  lastSyncedAt: number | null;
  lastSyncError: string | null;
  /** A stack member's display name, callsign and short bio, as an admin set them on the stack page. */
  displayName?: string | null;
  nickname?: string | null;
  bio?: string | null;
}

export type WindowKey = 'today' | 'week' | 'month' | 'all';

/** The player page. */
export interface PlayerReport {
  identity: PlayerIdentity;
  /** Over matchmade games (unranked, ranked, placement), by window. */
  windows: Record<WindowKey, Summary>;
  /** Ranked games only, all time. */
  ranked: Summary;
  heroes: HeroLine[];
  /** The last 26 weeks, oldest first, with empty days included. */
  activity: ActivityDay[];
  /** Matches per hour of the week in UTC: index = day (0 Sunday) * 24 + hour. */
  hourOfWeek: number[];
  rankHistory: RankPoint[];
  form: boolean[];
  mates: MateLine[];
  matches: MatchLine[];
  totalMatches: number;
  /** True when the report was read live from the upstream API (an account not on the stack). */
  live: boolean;
  generatedAt: number;
}

/** One RMH Stack member on the overview. */
export interface StackMemberCard {
  identity: PlayerIdentity;
  windows: Record<WindowKey, Summary>;
  form: boolean[];
  topHeroes: { heroId: number; matches: number; winRate: number }[];
  lastMatchAt: number | null;
  /** Rank badge seven days ago, from the match lines, for the movement arrow. */
  rankWeekAgo: number | null;
  /** Impact's inputs by window and kind of game (`impact.ts`); a kind with no games is absent. */
  impact: Record<WindowKey, ModeInputs>;
  /** Where an admin put the member on the stack page. */
  sortOrder: number;
}

/** A match two or more stack members played, or one member's match, for the feed. */
export interface StackFeedMatch {
  matchId: number;
  startedAt: number;
  durationS: number;
  matchMode: number;
  players: {
    accountId: number;
    heroId: number;
    team: number;
    won: boolean;
    kills: number;
    deaths: number;
    assists: number;
    netWorth: number;
  }[];
}

export interface DuoLine {
  a: number;
  b: number;
  matches: number;
  wins: number;
}

export interface Briefing {
  day: string;
  body: string;
  updatedAt: number;
}

export interface StackOverview {
  members: StackMemberCard[];
  /** Stack-wide totals, by window. */
  totals: Record<WindowKey, Summary>;
  feed: StackFeedMatch[];
  duos: DuoLine[];
  /** Matches with two or more members on the same team, last 30 days. */
  partyMatches: number;
  partyWins: number;
  briefing: Briefing | null;
  briefings: Briefing[];
  timeZone: string;
  generatedAt: number;
  /** How much each kind of game counts toward impact, as an admin set it. */
  impactWeights: ModeWeights;
}

export interface HeroAsset {
  id: number;
  name: string;
  small: string | null;
  card: string | null;
  /** The hero's painted collage background (transparent on the left), when the repo holds it. */
  bg: string | null;
  /** The hero's name in the game's own lettering (white SVG), when the repo holds it. */
  nameArt: string | null;
}

export interface RankAsset {
  tier: number;
  name: string;
  color: string;
  /** Badge image per subrank (index 0 is the tier's plain badge). */
  images: (string | null)[];
}

export interface ItemAsset {
  id: number;
  name: string;
  image: string | null;
  slot: string | null;
  tier: number | null;
  cost: number | null;
}

export interface DeadlockAssets {
  heroes: Record<number, HeroAsset>;
  ranks: RankAsset[];
  items: Record<number, ItemAsset>;
}

/** A row in a search result. */
export interface LookupHit {
  accountId: number;
  name: string;
  avatar: string | null;
  isStack: boolean;
  matchesLast30d: number | null;
}

/** A match's full scoreboard, from its metadata. */
export interface MatchBoard {
  matchId: number;
  startedAt: number;
  durationS: number;
  matchMode: number;
  gameMode: number;
  winningTeam: number;
  teamBadges: [number | null, number | null];
  players: {
    accountId: number;
    name: string | null;
    isStack: boolean;
    team: number;
    heroId: number;
    level: number;
    kills: number;
    deaths: number;
    assists: number;
    netWorth: number;
    lastHits: number;
    denies: number;
    playerDamage: number;
    objDamage: number;
    healing: number;
    damageTaken: number;
    accuracy: number;
    mvpRank: number | null;
    items: number[];
    abandoned: boolean;
  }[];
}
