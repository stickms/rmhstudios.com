/**
 * The arithmetic behind the facilities sheets and the campus model, kept out of React and three.js so the drawing, the
 * live model and the tests read the same numbers.
 *
 * - `rackLayout`: how many rack rows a hall holds and how many racks are lit for the committed share.
 * - `codeStretch`: the Anybody width axis (50 to 150) the campus code is set in, taken from the hall's aspect.
 * - `pueArc`: where a PUE sits on the dial (1.0 to 1.4) and where the 1.20 target tick is.
 */
import { PUE_TARGET, type Campus } from './campuses';
import type { HallSpec } from './hall-hull';

/** The pitch of a cold aisle plus two rows of cabinets, metres. */
export const ROW_PITCH_M = 3.6;
/** One cabinet along its row, metres. */
export const RACK_PITCH_M = 0.9;
/** Share of the hall's length the rows occupy; the rest is the meet-me room and plant. */
export const ROW_FILL = 0.8;

export interface RackLayout {
  rows: number;
  perRow: number;
  total: number;
  /** Cabinets lit for the committed share. */
  lit: number;
}

export function rackLayout(c: Pick<Campus, 'hall' | 'committed'>): RackLayout {
  const rows = Math.max(1, Math.floor((c.hall.width - 8) / ROW_PITCH_M));
  const perRow = Math.max(1, Math.round((c.hall.length * ROW_FILL) / RACK_PITCH_M));
  const total = rows * perRow;
  return { rows, perRow, total, lit: Math.round(total * c.committed) };
}

/** The shortest and longest aspects among the estate map to the narrowest and widest the face allows. */
const ASPECT_MIN = 1.6;
const ASPECT_MAX = 2.6;
export const STRETCH_MIN = 62;
export const STRETCH_MAX = 150;

/** The width axis for a hall: its length over its width, mapped to 62%..150%. It is data, not decoration. */
export function codeStretch(hall: Pick<HallSpec, 'length' | 'width'>): number {
  const aspect = hall.length / hall.width;
  const t = Math.max(0, Math.min(1, (aspect - ASPECT_MIN) / (ASPECT_MAX - ASPECT_MIN)));
  return Math.round(STRETCH_MIN + t * (STRETCH_MAX - STRETCH_MIN));
}

export const PUE_BEST = 1;
export const PUE_WORST = 1.4;

/** 0 at a perfect 1.00, 1 at the 1.40 floor. */
export function pueFraction(pue: number): number {
  return Math.max(0, Math.min(1, (pue - PUE_BEST) / (PUE_WORST - PUE_BEST)));
}

/** Where the target tick sits on the same scale. */
export const TARGET_FRACTION = pueFraction(PUE_TARGET);

/** The campus accent ids, matching `--dcb-c-<first three letters>` in theme.css. */
export function accentVar(id: string): string {
  return `var(--dcb-c-${id.slice(0, 3)})`;
}

/** The hall as a plan, in metres, for a sheet at a common scale: the row rectangles and the hatched committed run. */
export function planRows(c: Pick<Campus, 'hall' | 'committed'>) {
  const { rows } = rackLayout(c);
  const runLength = c.hall.length * ROW_FILL;
  const x0 = (c.hall.length - runLength) / 2;
  const y0 = (c.hall.width - (rows - 1) * ROW_PITCH_M) / 2;
  return Array.from({ length: rows }, (_, i) => ({
    x: x0,
    y: y0 + i * ROW_PITCH_M,
    length: runLength,
    lit: runLength * c.committed,
  }));
}
