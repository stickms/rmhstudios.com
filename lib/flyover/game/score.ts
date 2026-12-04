/**
 * Spine Run's score, grade and best time (Sprint 16, feature 22, FR-3; REF-F40). Pure but for the two storage helpers at
 * the end (`lib/core/persist`, which never throws).
 *
 * score = (nodes eaten / nodes on the page) x 0.4 + (words eaten / words on the path) x 0.4 + (jumps cleared / holes) x 0.2,
 * scaled by a time factor (par is the page's length at the cruise speed; a run at or under par keeps its whole score).
 * A term whose denominator is nothing (no graph on the page, no holes at tier 0) is dropped and the others renormalised
 * to fill the whole, so tier 0 weighs nodes and words 0.5 each (FR-2).
 *
 * Twelve grades in steps of 0.048 from A++ at 0.56 down to D- below 0.08.
 */
import { readJson, writeJson } from '@/lib/core/persist';
import type { SurfaceKind } from '../types';

/** The device's best finish times, one per surface kind (`lib/device-data/registry.ts`). */
export const BEST_KEY = 'rmh-flyover-best';
export const W_NODES = 0.4;
export const W_WORDS = 0.4;
export const W_JUMPS = 0.2;
/** The slowest a run may be scaled to: twice par or worse keeps half the score. */
export const TIME_FACTOR_MIN = 0.5;

/** Best grade first. The last, `D-`, is everything below the final threshold. */
export const GRADES = ['A++', 'A+', 'A', 'A−', 'B+', 'B', 'B−', 'C+', 'C', 'C−', 'D', 'D−'] as const;
export type Grade = (typeof GRADES)[number];
/** The lowest score each grade but the last takes (A++ at 0.56, then 0.048 less each step). */
export const THRESHOLDS: readonly number[] = [0.56, 0.512, 0.464, 0.416, 0.368, 0.32, 0.272, 0.224, 0.176, 0.128, 0.08];

export interface Tally {
  nodesEaten: number;
  nodesSeen: number;
  wordsEaten: number;
  wordsSeen: number;
  jumps: number;
  holes: number;
}

export interface Weights {
  nodes: number;
  words: number;
  jumps: number;
}

/** The weights of the terms that have something to measure, renormalised to one. All zero when nothing does. */
export function weights(t: Pick<Tally, 'nodesSeen' | 'wordsSeen' | 'holes'>): Weights {
  const raw = {
    nodes: t.nodesSeen > 0 ? W_NODES : 0,
    words: t.wordsSeen > 0 ? W_WORDS : 0,
    jumps: t.holes > 0 ? W_JUMPS : 0,
  };
  const sum = raw.nodes + raw.words + raw.jumps;
  if (sum <= 0) return raw;
  return { nodes: raw.nodes / sum, words: raw.words / sum, jumps: raw.jumps / sum };
}

const share = (part: number, whole: number): number => (whole > 0 ? Math.min(1, Math.max(0, part / whole)) : 0);

/** par / time, kept within `[TIME_FACTOR_MIN, 1]`; a run with no time or no par is not scaled. */
export function timeFactor(timeS: number, parS: number): number {
  if (!(timeS > 0) || !(parS > 0)) return 1;
  return Math.min(1, Math.max(TIME_FACTOR_MIN, parS / timeS));
}

/** The run's score, 0 to 1. */
export function score(t: Tally, timeS: number, parS: number): number {
  const w = weights(t);
  const raw =
    w.nodes * share(t.nodesEaten, t.nodesSeen) +
    w.words * share(t.wordsEaten, t.wordsSeen) +
    w.jumps * share(t.jumps, t.holes);
  return raw * timeFactor(timeS, parS);
}

/** The grade a score earns. */
export function gradeFor(s: number): Grade {
  const value = Number.isFinite(s) ? s : 0;
  for (let i = 0; i < THRESHOLDS.length; i += 1) {
    // The thresholds are decimals: a score computed to the last bit must not fall a grade for a rounding error.
    if (value + 1e-9 >= (THRESHOLDS[i] ?? Infinity)) return GRADES[i] ?? 'D−';
  }
  return 'D−';
}

export interface Breakdown {
  nodes: number;
  words: number;
  jumps: number;
}
/** What the finish card's line reports: the counts that made the score. */
export function breakdown(t: Tally): Breakdown {
  return { nodes: t.nodesEaten, words: t.wordsEaten, jumps: t.jumps };
}

// ── Best time ───────────────────────────────────────────────────────────────────────────────────────────────────────

/** Best finish time per surface kind, whole milliseconds. */
export type BestTimes = Partial<Record<SurfaceKind, number>>;

const KINDS: readonly SurfaceKind[] = ['feed', 'thread', 'profile', 'discovery', 'inbox', 'collection', 'reading'];

/** The stored value, kept only where it is a positive number under a known kind. */
export function parseBest(value: unknown): BestTimes | undefined {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) return undefined;
  const out: BestTimes = {};
  for (const kind of KINDS) {
    const v = (value as Record<string, unknown>)[kind];
    if (typeof v === 'number' && Number.isFinite(v) && v > 0) out[kind] = Math.round(v);
  }
  return out;
}

/** `times` with `ms` recorded for `kind` when it beats the best (or there is none); `isBest` says whether it did. */
export function withBest(
  times: BestTimes,
  kind: SurfaceKind,
  ms: number,
): { times: BestTimes; isBest: boolean; best: number } {
  const old = times[kind];
  const value = Math.max(1, Math.round(ms));
  if (old === undefined || value < old) return { times: { ...times, [kind]: value }, isBest: true, best: value };
  return { times, isBest: false, best: old };
}

export function loadBest(): BestTimes {
  return readJson<BestTimes>(BEST_KEY, {}, { validate: parseBest });
}

export function saveBest(times: BestTimes): boolean {
  return writeJson(BEST_KEY, times);
}
