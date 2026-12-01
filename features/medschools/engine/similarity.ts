/**
 * "People like you": how close an Admit member is to the signed-in viewer, and the fixed-size group of the nearest.
 * Pure and server-side only: the viewer comes from their private tracker and stats, the candidates from the person
 * tables, and nothing here knows a user id or an Admit id (a candidate is a pseudonym and its facts).
 *
 * The group is always the nearest `COHORT_K`, never "everyone matching a filter", and exists only with at least
 * `COHORT_MIN` candidates scoring above zero, so a viewer cannot narrow it to one person by typing a tracker.
 */
import type { MedProgram } from './types';
import { dedupeHash } from './dedupe';

export const COHORT_K = 30;
export const COHORT_MIN = 5;

/** Days of cycle apart beyond which two interview dates at one school stop counting as close. */
const TIMING_CAP_DAYS = 30;
/** GPA and MCAT differences beyond which two figures stop counting as close. */
const GPA_CAP = 0.5;
const MCAT_CAP = 10;

const W_SCHOOLS = 0.5;
const W_PROGRAM = 0.15;
const W_TIMING = 0.2;
const W_STATS = 0.15;

export interface Viewer {
  program: MedProgram | null;
  /** Schools the viewer applied to (slug or id; the same space as the candidates' keys). */
  schools: ReadonlySet<string>;
  /** The viewer's interview day of cycle per school. */
  interviewDays: ReadonlyMap<string, number>;
  gpa: number | null;
  mcat: number | null;
}

export interface Candidate {
  personHash: string;
  program: MedProgram | null;
  /** The member's interview day of cycle per school. */
  interviewDays: ReadonlyMap<string, number>;
  gpa: number | null;
  mcat: number | null;
}

const closeness = (diff: number, cap: number): number => Math.max(0, 1 - Math.abs(diff) / cap);

/** 0 to 1: interview-school overlap, program, timing at shared schools, and GPA and MCAT where both sides have them. */
export function score(v: Viewer, c: Candidate): number {
  const theirs = new Set(c.interviewDays.keys());
  const union = new Set([...v.schools, ...v.interviewDays.keys(), ...theirs]);
  const mine = new Set([...v.schools, ...v.interviewDays.keys()]);
  let shared = 0;
  for (const s of theirs) if (mine.has(s)) shared++;
  const schools = union.size === 0 ? 0 : shared / union.size;

  const program =
    v.program === null || c.program === null ? (v.program === c.program ? 1 : 0.5) : v.program === c.program ? 1 : 0;

  const gaps: number[] = [];
  for (const [school, day] of v.interviewDays) {
    const other = c.interviewDays.get(school);
    if (other !== undefined) gaps.push(Math.abs(day - other));
  }
  const timing = gaps.length === 0 ? 0 : closeness(gaps.reduce((a, b) => a + b, 0) / gaps.length, TIMING_CAP_DAYS);

  const stats: number[] = [];
  if (v.gpa !== null && c.gpa !== null) stats.push(closeness(v.gpa - c.gpa, GPA_CAP));
  if (v.mcat !== null && c.mcat !== null) stats.push(closeness(v.mcat - c.mcat, MCAT_CAP));
  const statsScore = stats.length === 0 ? 0 : stats.reduce((a, b) => a + b, 0) / stats.length;

  // Program alone must not make a stranger a match: it counts only beside a shared school or a close stat.
  const programPart = shared > 0 || statsScore > 0 ? W_PROGRAM * program : 0;
  const total = W_SCHOOLS * schools + programPart + W_TIMING * timing + W_STATS * statsScore;
  return Math.min(1, Math.max(0, total));
}

/** The nearest `COHORT_K` candidates with a positive score, or null under `COHORT_MIN`. Order never reveals a score. */
export function nearest(v: Viewer, candidates: readonly Candidate[], secret: string): Candidate[] | null {
  const scored = candidates
    .map((c) => ({
      c,
      s: score(v, c),
      // Without a usable secret the pseudonym itself (already a keyed hash) orders ties; the order is never shown.
      tie: secret.length >= 16 ? dedupeHash(secret, 'ADMIT', `cohort:${c.personHash}`) : c.personHash,
    }))
    .filter((x) => x.s > 0);
  if (scored.length < COHORT_MIN) return null;
  scored.sort((a, b) => b.s - a.s || (a.tie < b.tie ? -1 : a.tie > b.tie ? 1 : 0));
  return scored.slice(0, COHORT_K).map((x) => x.c);
}
