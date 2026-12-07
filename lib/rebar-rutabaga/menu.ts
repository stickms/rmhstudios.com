/**
 * Rebar & Rutabaga: the tasting menu as data.
 *
 * ## Why every course is a sphere
 *
 * The kitchen's technique is **spherification**: a liquid is bound with a
 * hydrocolloid and set into a skin, so it arrives as a ball that holds its shape
 * until it is bitten and then is liquid again. Nine of the nine courses are one
 * or another form of it. The menu page draws them at that true size on a
 * millimetre plate, and each course page draws one sphere at its own scale
 * (`Specimen.tsx`).
 *
 * ## Facts here, words elsewhere
 *
 * This file carries only what is TRUE about a course: its running order, the
 * diameter it is served at, its temperature, how long the bath sets it. Every
 * word said about it lives in `components/rebar-rutabaga/copy.ts`, keyed by
 * `Course.id`, because `i18next-cli` extracts by reading source and cannot see
 * through a computed key: strings kept here and interpolated into `t()` would
 * never reach `locales/` and every locale would silently serve English (root
 * `CLAUDE.md` §5). The id is the join, and nothing is said twice.
 */

/** The hydrocolloid technique a course is built with. */
import type { CourseId } from './course-ids';

export type Technique = 'direct' | 'reverse' | 'frozen-reverse' | 'fluid-gel' | 'espuma' | 'aerogel';

export interface Course {
  /** Stable key fragment — the i18n key stem in `copy.ts`. Never rename these. */
  id: CourseId;
  /** 1-based running order. */
  no: number;
  technique: Technique;
  /** Finished sphere diameter in millimetres — drives the drawn pearl's size. */
  diameterMm: number;
  /** Serve temperature in °C. Fine-dining menus carry this; so does this one. */
  tempC: number;
  /**
   * Seconds the sphere sits in its bath, as the bath line in `copy.ts` says it. 0 for a course that is set by cold or
   * folded, with no bath at all (the fluid gel and the aerogel).
   */
  bathSec: number;
  /** The one on the sign. Exactly one course may carry this. */
  signature?: true;
}

export const COURSES: readonly Course[] = [
  {
    id: 'birch-caviar',
    no: 1,
    technique: 'direct',
    diameterMm: 2,
    tempC: 4,
    bathSec: 45,
  },
  {
    id: 'rye-espuma',
    no: 2,
    technique: 'espuma',
    diameterMm: 26,
    tempC: 52,
    bathSec: 90,
  },
  {
    id: 'oyster-reverse',
    no: 3,
    technique: 'reverse',
    diameterMm: 22,
    tempC: 10,
    bathSec: 90,
  },
  {
    id: 'rutabaga-400',
    no: 4,
    technique: 'reverse',
    diameterMm: 38,
    tempC: 62,
    bathSec: 180,
    signature: true,
  },
  {
    id: 'cod-nitro',
    no: 5,
    technique: 'frozen-reverse',
    diameterMm: 30,
    tempC: 48,
    bathSec: 20,
  },
  {
    id: 'marrow-pearls',
    no: 6,
    technique: 'fluid-gel',
    diameterMm: 6,
    tempC: 66,
    bathSec: 0,
  },
  {
    id: 'reindeer-smoke',
    no: 7,
    technique: 'reverse',
    diameterMm: 34,
    tempC: 56,
    bathSec: 120,
  },
  {
    id: 'cloudberry-frozen',
    no: 8,
    technique: 'frozen-reverse',
    diameterMm: 28,
    tempC: 2,
    bathSec: 180,
  },
  {
    id: 'gravel',
    no: 9,
    technique: 'aerogel',
    diameterMm: 8,
    tempC: 18,
    bathSec: 0,
  },
];

/** Millimetres of the smallest and largest sphere on the menu: the ends of the width axis on a course page. */
export const MIN_DIAMETER_MM = 2;
export const MAX_DIAMETER_MM = 38;

/** The serving-temperature axis of the thermometers and the plate, in degrees Celsius. */
export const TEMP_AXIS_C = { min: -20, max: 70 } as const;

export { MENU_PRICE_SEK, WINE_PAIRING_SEK, JUICE_PAIRING_SEK } from './prices';
