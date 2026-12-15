/**
 * Impact: who led the stack over a window, when the stack queues together and so mostly shares its wins. Win rate
 * alone cannot separate players who were in the same games, so impact weighs what each player did in them.
 *
 * 1. Each player's figures over the window: kills, assists and deaths a game; souls, hero damage, healing and
 *    objective damage a minute; and win rate.
 * 2. Each figure is pulled toward the stack's average by phantom games at that average: as many as the eligible
 *    players' median game count, and at least `MIN_PRIOR_GAMES`. In a week, three lucky games do not outrank thirty
 *    steady ones; today, when everyone has played two or three, the pull is two or three games too. Damage, healing
 *    and objective figures count only the games with full scoreboard detail, so their pull is set by those counts.
 * 3. Each pulled figure becomes a standard score against the eligible players (how many spreads above or below the
 *    stack's average), capped at `Z_CAP` so one freak figure cannot carry a player alone. Deaths count against.
 * 4. The weighted mean of those scores is the player's impact; a figure the player has no data for (no detailed games)
 *    is left out and the other weights fill its place, so missing data neither helps nor hurts.
 * 5. Shown as a rating: 50 is the stack's average and every 15 points is one spread.
 *
 * The weights favour the fight (kills, assists, staying alive) and the farm, keep a share for support and
 * objectives, and leave win rate a smaller part.
 *
 * Kinds of game. Ranked, unranked and Street Brawl games are not alike (Street Brawl is a short 4v4 with far more kills
 * a minute), so `modeImpactBoard` runs the steps above once per kind, comparing each player only with the others who
 * played that kind, and then takes each player's scores together, each weighed by the games they played of that kind
 * times that kind's weight. Admins set the weights on the stack page (`DeadlockSettings`); 0 leaves a kind out.
 * Pure and client-safe.
 */
import type { Summary } from './types';

export type ImpactKey =
  | 'avgKills'
  | 'avgAssists'
  | 'avgDeaths'
  | 'soulsPerMin'
  | 'damagePerMin'
  | 'healingPerMin'
  | 'objDamagePerMin'
  | 'winRate';

interface Factor {
  key: ImpactKey;
  weight: number;
  /** -1 when lower is better. */
  sign: 1 | -1;
  /** Over games with scoreboard detail only. */
  detail: boolean;
}

export const IMPACT_FACTORS: readonly Factor[] = [
  { key: 'avgKills', weight: 0.17, sign: 1, detail: false },
  { key: 'avgAssists', weight: 0.15, sign: 1, detail: false },
  { key: 'avgDeaths', weight: 0.12, sign: -1, detail: false },
  { key: 'soulsPerMin', weight: 0.15, sign: 1, detail: false },
  { key: 'damagePerMin', weight: 0.13, sign: 1, detail: true },
  { key: 'healingPerMin', weight: 0.06, sign: 1, detail: true },
  { key: 'objDamagePerMin', weight: 0.08, sign: 1, detail: true },
  { key: 'winRate', weight: 0.14, sign: 1, detail: false },
];

/** The fewest phantom games at the stack's average added to a player's figures. */
export const MIN_PRIOR_GAMES = 2;
/** The most one figure's standard score may count, either way. */
export const Z_CAP = 2.5;

/** What impact reads from a summary: its figures and its counts. */
export type ImpactInput = Pick<Summary, ImpactKey | 'matches' | 'detailMatches' | 'wins' | 'losses'>;

export function impactInput(s: Summary): ImpactInput {
  return {
    matches: s.matches,
    detailMatches: s.detailMatches,
    wins: s.wins,
    losses: s.losses,
    avgKills: s.avgKills,
    avgAssists: s.avgAssists,
    avgDeaths: s.avgDeaths,
    soulsPerMin: s.soulsPerMin,
    damagePerMin: s.damagePerMin,
    healingPerMin: s.healingPerMin,
    objDamagePerMin: s.objDamagePerMin,
    winRate: s.winRate,
  };
}

/** The kinds of game impact weighs apart. Ranked includes placement games. */
export type ImpactMode = 'ranked' | 'unranked' | 'brawl';
export const IMPACT_MODES: readonly ImpactMode[] = ['ranked', 'unranked', 'brawl'];
export type ModeWeights = Record<ImpactMode, number>;
export type ModeInputs = Partial<Record<ImpactMode, ImpactInput>>;

/** Ranked counts in full, unranked a little less, Street Brawl (short, kill-heavy, 4v4) least. */
export const DEFAULT_MODE_WEIGHTS: Readonly<ModeWeights> = { ranked: 1, unranked: 0.7, brawl: 0.3 };
export const MAX_MODE_WEIGHT = 2;

export interface ImpactLine<T> {
  item: T;
  /** The weighted mean standard score; 0 is the stack's average. */
  score: number;
  /** `score` as a rating, 50 at the average, 15 a spread, 0 to 100. */
  rating: number;
  /** Each counted figure's capped standard score, signed so that higher is better. */
  parts: Partial<Record<ImpactKey, number>>;
  /** The figure that did the most for this player (largest weighted score above the average), or null. */
  best: ImpactKey | null;
}

function median(values: number[]): number {
  if (!values.length) return 0;
  const v = [...values].sort((a, b) => a - b);
  const mid = v.length >> 1;
  return v.length % 2 ? v[mid]! : (v[mid - 1]! + v[mid]!) / 2;
}

function meanSd(values: number[]): { mean: number; sd: number } {
  if (!values.length) return { mean: 0, sd: 0 };
  const mean = values.reduce((a, b) => a + b, 0) / values.length;
  const sd = Math.sqrt(values.reduce((a, b) => a + (b - mean) ** 2, 0) / values.length);
  return { mean, sd };
}

/**
 * Impact for every item with at least `minGames` games, best first. Items below the minimum are left out. With one
 * eligible player every score is 0 (rating 50): there is nobody to compare against.
 */
export function impactBoard<T>(
  items: readonly T[],
  summary: (item: T) => ImpactInput,
  minGames: number,
): ImpactLine<T>[] {
  const eligible = items.filter((it) => summary(it).matches >= Math.max(1, minGames));
  const stats = new Map<ImpactKey, { mean: number; sd: number; prior: number }>();
  for (const f of IMPACT_FACTORS) {
    const have = eligible.map(summary).filter((s) => (f.detail ? s.detailMatches > 0 : s.matches > 0));
    const prior = Math.max(MIN_PRIOR_GAMES, median(have.map((s) => (f.detail ? s.detailMatches : s.matches))));
    stats.set(f.key, have.length >= 2 ? { ...meanSd(have.map((s) => s[f.key])), prior } : { mean: 0, sd: 0, prior });
  }
  const lines = eligible.map((item) => {
    const s = summary(item);
    const parts: Partial<Record<ImpactKey, number>> = {};
    let sum = 0;
    let weights = 0;
    let best: ImpactKey | null = null;
    let bestPull = 0;
    for (const f of IMPACT_FACTORS) {
      const n = f.detail ? s.detailMatches : s.matches;
      const st = stats.get(f.key)!;
      if (n <= 0 || st.sd === 0) continue;
      const pulled = (n * s[f.key] + st.prior * st.mean) / (n + st.prior);
      const z = Math.max(-Z_CAP, Math.min(Z_CAP, (f.sign * (pulled - st.mean)) / st.sd));
      parts[f.key] = z;
      sum += f.weight * z;
      weights += f.weight;
      if (f.weight * z > bestPull) {
        bestPull = f.weight * z;
        best = f.key;
      }
    }
    const score = weights > 0 ? sum / weights : 0;
    const rating = Math.round(Math.max(0, Math.min(100, 50 + 15 * score)));
    return { item, score, rating, parts, best };
  });
  return lines.sort((a, b) => b.score - a.score || summary(b.item).matches - summary(a.item).matches);
}

export interface ModeImpactLine<T> {
  item: T;
  /** The weighted mean of the player's per-kind scores; 0 is the average. */
  score: number;
  /** `score` as a rating, 50 at the average, 15 a spread, 0 to 100. */
  rating: number;
  /** The figure, and the kind of game, that did the most for this player, or null. */
  best: { key: ImpactKey; mode: ImpactMode } | null;
  /** Each counted kind's score and games. */
  modes: Partial<Record<ImpactMode, { score: number; games: number }>>;
  /** Games, wins and losses over the counted kinds. */
  record: { matches: number; wins: number; losses: number };
}

/** Weights read from storage or a request, kept to 0 to `MAX_MODE_WEIGHT`; anything unreadable is the default. */
export function cleanWeights(w: Partial<Record<ImpactMode, unknown>> | null | undefined): ModeWeights {
  const out = { ...DEFAULT_MODE_WEIGHTS };
  for (const m of IMPACT_MODES) {
    const v = w?.[m];
    if (typeof v === 'number' && Number.isFinite(v))
      out[m] = Math.round(Math.max(0, Math.min(MAX_MODE_WEIGHT, v)) * 100) / 100;
  }
  return out;
}

/**
 * Impact over every kind of game with a weight above 0, best first. Items with fewer than `minGames` games across those
 * kinds are left out. Within a kind, a player is compared only with the eligible players who played it.
 */
export function modeImpactBoard<T>(
  items: readonly T[],
  inputs: (item: T) => ModeInputs,
  weights: ModeWeights,
  minGames: number,
): ModeImpactLine<T>[] {
  const active = IMPACT_MODES.filter((m) => weights[m] > 0);
  const games = (it: T) => active.reduce((n, m) => n + (inputs(it)[m]?.matches ?? 0), 0);
  const eligible = items.filter((it) => games(it) >= Math.max(1, minGames));
  const boards = new Map<ImpactMode, Map<T, ImpactLine<T>>>();
  for (const m of active) {
    const played = eligible.filter((it) => (inputs(it)[m]?.matches ?? 0) > 0);
    boards.set(m, new Map(impactBoard(played, (it) => inputs(it)[m]!, 1).map((l) => [l.item, l])));
  }
  const lines = eligible.map((item) => {
    const mine = inputs(item);
    const modes: ModeImpactLine<T>['modes'] = {};
    const record = { matches: 0, wins: 0, losses: 0 };
    let sum = 0;
    let weightSum = 0;
    let best: ModeImpactLine<T>['best'] = null;
    let bestPull = 0;
    for (const m of active) {
      const input = mine[m];
      const line = boards.get(m)!.get(item);
      if (!input?.matches || !line) continue;
      const w = weights[m] * input.matches;
      sum += w * line.score;
      weightSum += w;
      modes[m] = { score: line.score, games: input.matches };
      record.matches += input.matches;
      record.wins += input.wins;
      record.losses += input.losses;
      for (const f of IMPACT_FACTORS) {
        const z = line.parts[f.key];
        if (z === undefined || w * f.weight * z <= bestPull) continue;
        bestPull = w * f.weight * z;
        best = { key: f.key, mode: m };
      }
    }
    const score = weightSum > 0 ? sum / weightSum : 0;
    const rating = Math.round(Math.max(0, Math.min(100, 50 + 15 * score)));
    return { item, score, rating, best, modes, record };
  });
  return lines.sort((a, b) => b.score - a.score || b.record.matches - a.record.matches);
}

/** The kinds' names in English, for the OG card and the briefing's facts; the pages translate their own. */
export const MODE_NAMES_EN: Readonly<Record<ImpactMode, string>> = {
  ranked: 'ranked',
  unranked: 'unranked',
  brawl: 'Street Brawl',
};

/**
 * The figure to show for a line: its best figure, with the summary of the kind of game it came from. With no figure
 * above the average, the kind the player played most and no key (the pages then show kills a game).
 */
export function leadFigure<T>(
  line: ModeImpactLine<T>,
  inputs: ModeInputs,
): { key: ImpactKey | null; mode: ImpactMode | null; input: ImpactInput | null } {
  if (line.best) return { key: line.best.key, mode: line.best.mode, input: inputs[line.best.mode] ?? null };
  let mode: ImpactMode | null = null;
  let most = 0;
  for (const m of IMPACT_MODES) {
    const games = line.modes[m]?.games ?? 0;
    if (games > most) {
      most = games;
      mode = m;
    }
  }
  return { key: null, mode, input: mode ? (inputs[mode] ?? null) : null };
}
