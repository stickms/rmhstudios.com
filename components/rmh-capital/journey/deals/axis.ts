/**
 * Where a dollar amount stands along the Deals chapter's track, now that the empty decades are one axis break.
 *
 * The track is the decade stretches from $1 (x = 0) to $100 (x = 2), then the break (one decade of track standing for
 * x = 2 to 7, $100 to $10 million), then the stretches from $10 million (x = 7) to $10 trillion (x = 13). The rail's
 * readout runs linearly in x across the break, so inside it the same linear map is the honest one.
 *
 * Pure numbers, shared by the page and its test. The coin columns and the compare bracket are placed by
 * `axisFraction`, as a fraction of the whole track.
 */
import { DECADES } from '../../ui/magnitude';

/** The empty span: the axis value where the break begins and where it ends. */
export const BREAK_FROM = 2;
export const BREAK_TO = 7;

/** The break's width, in decades of track. */
export const BREAK_WIDTH = 1;

/** The whole track from $1 to $10 trillion, in decades of track: 2 + 1 + 6. */
export const AXIS_DECADES = BREAK_FROM + BREAK_WIDTH + (DECADES - BREAK_TO);

/** Decades of track from the axis origin to log10(dollars) `x`. */
export function axisUnits(x: number): number {
  if (x <= BREAK_FROM) return x;
  if (x >= BREAK_TO) return BREAK_FROM + BREAK_WIDTH + (x - BREAK_TO);
  return BREAK_FROM + ((x - BREAK_FROM) / (BREAK_TO - BREAK_FROM)) * BREAK_WIDTH;
}

/** 0 to 1: where log10(dollars) `x` stands along the whole track. */
export function axisFraction(x: number): number {
  return axisUnits(x) / AXIS_DECADES;
}
