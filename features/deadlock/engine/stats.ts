/**
 * Everything the tracker derives from match lines: summaries, hero tables, activity, streaks, duos. Pure and
 * client-safe; the server runs it over stored lines (a stack member) or a live history (a looked-up account).
 */
import { getZonedParts } from '@/lib/core/zoned-time';
import type { ImpactMode } from './impact';
import type {
  ActivityDay,
  Best,
  DuoLine,
  HeroLine,
  MatchLine,
  RankPoint,
  StackFeedMatch,
  Summary,
  WindowKey,
} from './types';

/** Deadlock's match modes (`ECitadelMatchMode`). */
export const MATCH_MODE = {
  unranked: 1,
  privateLobby: 2,
  coopBot: 3,
  ranked: 4,
  serverTest: 5,
  tutorial: 6,
  heroLabs: 7,
  placement: 8,
} as const;

/** Deadlock's game modes (`ECitadelGameMode`): 6v6 is 1, Street Brawl is 4. */
export const GAME_MODE = { normal: 1, streetBrawl: 4 } as const;

const MATCHMADE = new Set<number>([MATCH_MODE.unranked, MATCH_MODE.ranked, MATCH_MODE.placement]);

/** A 6v6 game found by matchmaking: what every figure on the tracker counts unless it says otherwise. */
export function isMatchmade(m: Pick<MatchLine, 'gameMode' | 'matchMode'>): boolean {
  return m.gameMode === GAME_MODE.normal && MATCHMADE.has(m.matchMode);
}

/** Which kind of game impact counts this as, or null for one it never counts (lobbies, bots, Hero Labs). */
export function impactMode(m: Pick<MatchLine, 'gameMode' | 'matchMode'>): ImpactMode | null {
  if (m.gameMode === GAME_MODE.streetBrawl) return MATCHMADE.has(m.matchMode) ? 'brawl' : null;
  if (m.gameMode !== GAME_MODE.normal) return null;
  if (m.matchMode === MATCH_MODE.ranked || m.matchMode === MATCH_MODE.placement) return 'ranked';
  return m.matchMode === MATCH_MODE.unranked ? 'unranked' : null;
}

export function isRanked(m: Pick<MatchLine, 'gameMode' | 'matchMode'>): boolean {
  return m.gameMode === GAME_MODE.normal && m.matchMode === MATCH_MODE.ranked;
}

const DAY = 86_400;

/** 'YYYY-MM-DD' of a unix time in a time zone. */
export function dayKey(tSec: number, timeZone: string): string {
  const { year, month, day } = getZonedParts(new Date(tSec * 1000), timeZone);
  return `${year}-${String(month).padStart(2, '0')}-${String(day).padStart(2, '0')}`;
}

/** Which lines fall in a window, ending at `now`. 'today' is the calendar day in `timeZone`. */
export function inWindow(lines: readonly MatchLine[], window: WindowKey, now: number, timeZone: string): MatchLine[] {
  if (window === 'all') return [...lines];
  if (window === 'today') {
    const today = dayKey(now, timeZone);
    return lines.filter((m) => now - m.startedAt < 2 * DAY && dayKey(m.startedAt, timeZone) === today);
  }
  const span = window === 'week' ? 7 * DAY : 30 * DAY;
  return lines.filter((m) => now - m.startedAt < span);
}

const div = (a: number, b: number) => (b > 0 ? a / b : 0);
const kdaOf = (k: number, d: number, a: number) => (k + a) / Math.max(1, d);

function better(best: Best | null, value: number, m: MatchLine): Best {
  return !best || value > best.value ? { value, matchId: m.matchId, heroId: m.heroId } : best;
}

/** Newest first, the way every list in the tracker is kept. */
export function newestFirst(lines: readonly MatchLine[]): MatchLine[] {
  return [...lines].sort((a, b) => b.startedAt - a.startedAt || b.matchId - a.matchId);
}

export function summarize(input: readonly MatchLine[]): Summary {
  const lines = newestFirst(input);
  let wins = 0;
  let kills = 0;
  let deaths = 0;
  let assists = 0;
  let netWorth = 0;
  let lastHits = 0;
  let denies = 0;
  let duration = 0;
  let level = 0;
  let abandons = 0;
  let rankDelta = 0;
  let detailMatches = 0;
  let detailDuration = 0;
  let damage = 0;
  let damageTaken = 0;
  let healing = 0;
  let objDamage = 0;
  let shotsHit = 0;
  let shotsFired = 0;
  let bulletsHit = 0;
  let crits = 0;
  let mvps = 0;
  let bestKills: Best | null = null;
  let bestAssists: Best | null = null;
  let bestNetWorth: Best | null = null;
  let bestKda: Best | null = null;
  let bestDamage: Best | null = null;

  for (const m of lines) {
    if (m.won) wins++;
    kills += m.kills;
    deaths += m.deaths;
    assists += m.assists;
    netWorth += m.netWorth;
    lastHits += m.lastHits;
    denies += m.denies;
    duration += m.durationS;
    level += m.heroLevel;
    if (m.abandonedS) abandons++;
    rankDelta += m.rankDelta ?? 0;
    bestKills = better(bestKills, m.kills, m);
    bestAssists = better(bestAssists, m.assists, m);
    bestNetWorth = better(bestNetWorth, m.netWorth, m);
    bestKda = better(bestKda, Math.round(kdaOf(m.kills, m.deaths, m.assists) * 100) / 100, m);
    const d = m.details;
    if (d) {
      detailMatches++;
      detailDuration += m.durationS;
      damage += d.playerDamage;
      damageTaken += d.damageTaken;
      healing += d.healing;
      objDamage += d.objDamage;
      shotsHit += d.shotsHit;
      shotsFired += d.shotsHit + d.shotsMissed;
      bulletsHit += d.heroBulletsHit;
      crits += d.heroBulletsCrit;
      if (d.mvpRank === 1) mvps++;
      bestDamage = better(bestDamage, d.playerDamage, m);
    }
  }

  const { current, longestWin, longestLoss } = streaks(lines);
  const n = lines.length;
  const minutes = duration / 60;
  const detailMinutes = detailDuration / 60;
  return {
    matches: n,
    wins,
    losses: n - wins,
    winRate: div(wins, n),
    kills,
    deaths,
    assists,
    avgKills: div(kills, n),
    avgDeaths: div(deaths, n),
    avgAssists: div(assists, n),
    kda: n ? kdaOf(kills, deaths, assists) : 0,
    avgNetWorth: div(netWorth, n),
    soulsPerMin: div(netWorth, minutes),
    lastHitsPerMin: div(lastHits, minutes),
    avgLastHits: div(lastHits, n),
    avgDenies: div(denies, n),
    avgDurationS: div(duration, n),
    avgLevel: div(level, n),
    timePlayedS: duration,
    abandons,
    detailMatches,
    damagePerMin: div(damage, detailMinutes),
    damageTakenPerMin: div(damageTaken, detailMinutes),
    healingPerMin: div(healing, detailMinutes),
    objDamagePerMin: div(objDamage, detailMinutes),
    accuracy: div(shotsHit, shotsFired),
    critRate: div(crits, bulletsHit),
    mvps,
    bestKills,
    bestAssists,
    bestNetWorth,
    bestKda,
    bestDamage,
    current,
    longestWinStreak: longestWin,
    longestLossStreak: longestLoss,
    rankDelta,
  };
}

/** Streaks over lines sorted newest first. */
export function streaks(newest: readonly MatchLine[]): {
  current: Summary['current'];
  longestWin: number;
  longestLoss: number;
} {
  let longestWin = 0;
  let longestLoss = 0;
  let run = 0;
  let runWon: boolean | null = null;
  let current: Summary['current'] = null;
  for (const m of newest) {
    if (runWon === m.won) run++;
    else {
      if (runWon !== null && current === null) current = { won: runWon, count: run };
      runWon = m.won;
      run = 1;
    }
    if (m.won) longestWin = Math.max(longestWin, run);
    else longestLoss = Math.max(longestLoss, run);
  }
  if (runWon !== null && current === null) current = { won: runWon, count: run };
  return { current, longestWin, longestLoss };
}

/** Upstream per-hero aggregates, trimmed to what the hero table shows. */
export interface HeroAggregate {
  heroId: number;
  damagePerMin: number;
  accuracy: number;
  critRate: number;
  objDamagePerMin: number;
  damageMitigatedPerMin: number;
}

export function heroTable(lines: readonly MatchLine[], aggregates: readonly HeroAggregate[] = []): HeroLine[] {
  const byHero = new Map<number, MatchLine[]>();
  for (const m of lines) {
    const list = byHero.get(m.heroId);
    if (list) list.push(m);
    else byHero.set(m.heroId, [m]);
  }
  const agg = new Map(aggregates.map((a) => [a.heroId, a]));
  const out: HeroLine[] = [];
  for (const [heroId, list] of byHero) {
    const s = summarize(list);
    const a = agg.get(heroId);
    out.push({
      heroId,
      matches: s.matches,
      wins: s.wins,
      winRate: s.winRate,
      kills: s.kills,
      deaths: s.deaths,
      assists: s.assists,
      kda: s.kda,
      avgKills: s.avgKills,
      avgDeaths: s.avgDeaths,
      avgAssists: s.avgAssists,
      soulsPerMin: s.soulsPerMin,
      lastHitsPerMin: s.lastHitsPerMin,
      avgDurationS: s.avgDurationS,
      lastPlayed: Math.max(...list.map((m) => m.startedAt)),
      damagePerMin: a?.damagePerMin ?? null,
      accuracy: a?.accuracy ?? null,
      critRate: a?.critRate ?? null,
      objDamagePerMin: a?.objDamagePerMin ?? null,
      damageMitigatedPerMin: a?.damageMitigatedPerMin ?? null,
    });
  }
  return out.sort((x, y) => y.matches - x.matches || y.lastPlayed - x.lastPlayed);
}

/** Matches per day for the `days` days ending today, oldest first, empty days included. */
export function activity(lines: readonly MatchLine[], now: number, timeZone: string, days = 182): ActivityDay[] {
  const counts = new Map<string, ActivityDay>();
  const keys: string[] = [];
  // Step back over calendar dates, not 24-hour spans, so a daylight-saving day is neither skipped nor doubled.
  const [y, mo, d] = dayKey(now, timeZone).split('-').map(Number) as [number, number, number];
  const today = Date.UTC(y, mo - 1, d);
  for (let i = days - 1; i >= 0; i--) {
    const key = new Date(today - i * DAY * 1000).toISOString().slice(0, 10);
    counts.set(key, { day: key, matches: 0, wins: 0 });
    keys.push(key);
  }
  const oldest = now - days * DAY - DAY;
  for (const m of lines) {
    if (m.startedAt < oldest) continue;
    const row = counts.get(dayKey(m.startedAt, timeZone));
    if (!row) continue;
    row.matches++;
    if (m.won) row.wins++;
  }
  return keys.map((k) => counts.get(k)!);
}

/** Matches per hour of the week, UTC: index = weekday (0 Sunday) * 24 + hour. */
export function hourOfWeek(lines: readonly MatchLine[]): number[] {
  const out = Array.from({ length: 168 }, () => 0);
  for (const m of lines) {
    const d = new Date(m.startedAt * 1000);
    out[d.getUTCDay() * 24 + d.getUTCHours()]!++;
  }
  return out;
}

/** The badge after each ranked match that reports one, oldest first, at most `limit` points. */
export function rankHistory(lines: readonly MatchLine[], limit = 240): RankPoint[] {
  const points = lines
    .filter((m) => m.rankBadge != null && m.rankBadge > 0)
    .map((m) => ({ t: m.startedAt, badge: m.rankBadge! }))
    .sort((a, b) => a.t - b.t);
  return points.slice(-limit);
}

/** The badge as of `at`: the last ranked badge reported at or before it. */
export function badgeAt(lines: readonly MatchLine[], at: number): number | null {
  let best: RankPoint | null = null;
  for (const m of lines) {
    if (m.rankBadge == null || m.rankBadge <= 0 || m.startedAt > at) continue;
    if (!best || m.startedAt > best.t) best = { t: m.startedAt, badge: m.rankBadge };
  }
  return best?.badge ?? null;
}

/** The last `n` results, newest first. */
export function form(lines: readonly MatchLine[], n = 10): boolean[] {
  return newestFirst(lines)
    .slice(0, n)
    .map((m) => m.won);
}

type StackLine = MatchLine & { accountId: number };

/** Group stack members' lines by match: the feed, newest first. */
export function feed(lines: readonly StackLine[], limit = 30): StackFeedMatch[] {
  const byMatch = new Map<number, StackFeedMatch>();
  for (const m of lines) {
    let row = byMatch.get(m.matchId);
    if (!row) {
      row = { matchId: m.matchId, startedAt: m.startedAt, durationS: m.durationS, matchMode: m.matchMode, players: [] };
      byMatch.set(m.matchId, row);
    }
    row.players.push({
      accountId: m.accountId,
      heroId: m.heroId,
      team: m.team,
      won: m.won,
      kills: m.kills,
      deaths: m.deaths,
      assists: m.assists,
      netWorth: m.netWorth,
    });
  }
  return [...byMatch.values()].sort((a, b) => b.startedAt - a.startedAt || b.matchId - a.matchId).slice(0, limit);
}

/** Every pair of members who were on the same team in a match, with their record together, most played first. */
export function duos(lines: readonly StackLine[]): DuoLine[] {
  const pairs = new Map<string, DuoLine>();
  for (const match of feed(lines, Number.MAX_SAFE_INTEGER)) {
    const ps = [...match.players].sort((x, y) => x.accountId - y.accountId);
    for (let i = 0; i < ps.length; i++) {
      for (let j = i + 1; j < ps.length; j++) {
        const a = ps[i]!;
        const b = ps[j]!;
        if (a.team !== b.team) continue;
        const key = `${a.accountId}:${b.accountId}`;
        const row = pairs.get(key) ?? { a: a.accountId, b: b.accountId, matches: 0, wins: 0 };
        row.matches++;
        if (a.won) row.wins++;
        pairs.set(key, row);
      }
    }
  }
  return [...pairs.values()].sort((x, y) => y.matches - x.matches || y.wins - x.wins);
}

/** Matches where two or more members were on the same team, and how many of those were won. */
export function partyRecord(lines: readonly StackLine[]): { matches: number; wins: number } {
  let matches = 0;
  let wins = 0;
  for (const match of feed(lines, Number.MAX_SAFE_INTEGER)) {
    const teams = new Map<number, { n: number; won: boolean }>();
    for (const p of match.players) {
      const t = teams.get(p.team) ?? { n: 0, won: p.won };
      t.n++;
      teams.set(p.team, t);
    }
    const party = [...teams.values()].find((t) => t.n >= 2);
    if (party) {
      matches++;
      if (party.won) wins++;
    }
  }
  return { matches, wins };
}
