/** Numbers for the home hero's scroll hand-off (HomePage) and the still parallax (Still). Pure, so they are tested. */

/** The hero hands off only from this viewport width up (CSS px). */
export const HERO_OUT_MIN_WIDTH = 760;
export const HERO_OUT_QUERY = `(min-width: ${HERO_OUT_MIN_WIDTH}px) and (prefers-reduced-motion: no-preference)`;

export const HERO_PLATE_FROM = 'inset(0vw 0vw 0vh 0vw)';
export const HERO_PLATE_TO = 'inset(0vw 4vw 10vh 4vw)';
export const HERO_PLATE_SCALE = 1.08;
/** Drift of the hero copy in vh, and the share of the scroll range by which it has faded out. */
export const HERO_COPY_DRIFT_VH = 18;
export const HERO_COPY_FADE_END = 0.7;
/** The scroll cue is gone after this share of the range. */
export const HERO_CUE_FADE_END = 0.15;

/** The still's image is this much taller than its frame (1.12 = 12%), centred, so there is room to travel. */
export const STILL_OVERSCAN = 1.12;

/**
 * Largest yPercent (of the image's own height) that keeps the frame covered: the spare height per side is
 * (overscan - 1) / 2 of the frame, which is that over the overscan as a share of the image. For 12% that is
 * 5.357, a hair under the 6 a naive reading gives, which would expose a 0.7% sliver at the extremes.
 */
export function stillTravelPercent(overscan: number = STILL_OVERSCAN): number {
  return ((overscan - 1) / 2 / overscan) * 100;
}
