import { MARK_KINDS, SLOTS_A_DAY, WEEK_DAYS, type MarkKind, type Marks } from '@/lib/wrapped/marks';

export const SLOTS = SLOTS_A_DAY * WEEK_DAYS;
/** The lanes of the strip from its top edge down: the highest note first, as on a real one. */
export const LANES: readonly MarkKind[] = [...MARK_KINDS].reverse();

/** Seconds for the strip to pass the comb, and to reach it and to go back. */
export const RUN = 14;
export const LEAD = 0.9;
export const BACK = 0.9;

export interface Hole {
  kind: MarkKind;
  lane: number;
  slot: number;
  count: number;
}

/** Every hole in the strip, in the order the comb meets them. */
export const holesOf = (marks: Marks): Hole[] =>
  LANES.flatMap((kind, lane) =>
    marks[kind].filter(([slot]) => slot < SLOTS).map(([slot, count]) => ({ kind, lane, slot, count })),
  ).sort((a, b) => a.slot - b.slot || a.lane - b.lane);

/** How tall a hole is cut, as a share of its lane: one like is a dot, a dozen fill it. */
export const depth = (count: number): number => Math.min(0.86, 0.34 + 0.15 * Math.log2(Math.max(1, count)));

/** When a slot passes the comb, in seconds from the press of the button. */
export const passes = (slot: number): number => LEAD + ((slot + 0.5) / SLOTS) * RUN;

/** What happened on one day of the strip. */
export const onDay = (marks: Marks, kind: MarkKind, day: number): number =>
  marks[kind].reduce((sum, [slot, count]) => (Math.floor(slot / SLOTS_A_DAY) === day ? sum + count : sum), 0);

/** A pentatonic scale has no two notes that quarrel, so any week is a tune. Two octaves up from the A below middle C. */
const SCALE = [0, 2, 4, 7, 9];
/** Each day leans on another step of the scale, so the week goes somewhere and comes home on its last day. */
const DAYS = [0, 3, 1, 4, 2, 3, 0];
const LANE_STEPS = [0, 2, 4, 5, 7, 9];

/** The pitch of a hole in hertz. */
export function pitch({ lane, slot }: Pick<Hole, 'lane' | 'slot'>): number {
  const step = LANE_STEPS[LANES.length - 1 - lane]! + DAYS[Math.floor(slot / SLOTS_A_DAY)]!;
  const semitones = SCALE[step % SCALE.length]! + 12 * Math.floor(step / SCALE.length);
  return 261.63 * 2 ** (semitones / 12);
}
