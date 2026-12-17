/**
 * Rebar & Rutabaga, the kitchen (the maximalist redesign, docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md,
 * "Kitchen"): what is true and what is computed on the ticket rail. The words are in `components/rebar-rutabaga/KitchenPage.tsx`
 * as literal `t()` calls. Sources: `components/rebar-rutabaga/sources/kitchen.md`.
 *
 * Pure and deterministic. The one time-dependent fact, which docket is on the pass now, is `passBoard(now)`: fed the
 * render instant on the server and the reader's clock on the client, always read in Stockholm time (`hours.ts`), so a
 * guest in Tokyo sees the kitchen's evening, not their own.
 */
import { HOUSE, greatCircleKm, type LatLon } from './course-field';
import { SEATING_START_MIN, SERVICE_DOW, addDays, closureOn, nextServiceDay, stockholmNow, type Ymd } from './hours';
import type { Producer } from './producers';

/** Minutes after the guest sits down that each course leaves the pass, in running order. */
export const LEAVES_PASS_MIN = [12, 24, 41, 62, 80, 98, 118, 140, 158] as const;
/** A seating's length at the table, in minutes: 2 h 50 min (the same as `SEATING_LENGTH_MIN` in hours.ts). */
export const SEATING_MIN = 170;
/**
 * House: a sphere is plated in the four minutes before it leaves, because it holds about four minutes (the service
 * lede). In that window its docket is "on the pass now".
 */
export const PLATING_MIN = 4;

export type DocketState =
  /** Being plated now; leaves at `leaves` (minutes after midnight, Stockholm). */
  | { kind: 'pass'; leaves: number }
  /** Left the pass `ago` minutes ago, at `left`. */
  | { kind: 'gone'; left: number; ago: number }
  /** The seating is under way and this one leaves in `inMin` minutes. */
  | { kind: 'due'; leaves: number; inMin: number }
  /** Not under way yet: leaves at `leaves` on `day` (today when `today`), in seating `seating`. */
  | { kind: 'later'; leaves: number; day: Ymd; today: boolean; seating: 0 | 1 };

export interface PassBoard {
  /** Stockholm wall clock, minutes after midnight. */
  now: number;
  /** The seating the dockets are for: the one under way, else the next one. */
  seating: 0 | 1;
  day: Ymd;
  today: boolean;
  /** A seating is at the table right now. */
  live: boolean;
  /** The docket on the pass now, if any (index into the courses). */
  onPass: number | null;
  dockets: DocketState[];
}

const same = (a: Ymd, b: Ymd) => a.y === b.y && a.m === b.m && a.d === b.d;

/**
 * The ticket rail at an instant. Method: read the Stockholm date and time; if today is a service day (Wednesday to
 * Saturday, no closure) and a seating has not finished, the dockets belong to it (the first seating until 17:30 + 170
 * min, then the second); otherwise to the first seating of the next service day. Each course leaves at the seating's
 * start plus its `LEAVES_PASS_MIN`; it is on the pass in the `PLATING_MIN` minutes before that.
 */
export function passBoard(now: Date, leaves: readonly number[] = LEAVES_PASS_MIN): PassBoard {
  const l = stockholmNow(now);
  const today: Ymd = { y: l.y, m: l.m, d: l.d };
  const serviceToday = SERVICE_DOW.includes(l.dow) && !closureOn(today);
  let seating: 0 | 1 = 0;
  let day: Ymd = today;
  if (serviceToday && l.min < SEATING_START_MIN[0] + SEATING_MIN) seating = 0;
  else if (serviceToday && l.min < SEATING_START_MIN[1] + SEATING_MIN) seating = 1;
  else day = nextServiceDay(addDays(today, 1));
  const isToday = same(day, today);
  const start = SEATING_START_MIN[seating];
  const live = isToday && l.min >= start;
  let onPass: number | null = null;
  const dockets = leaves.map((m, i): DocketState => {
    const at = start + m;
    if (!live) return { kind: 'later', leaves: at, day, today: isToday, seating };
    if (l.min >= at) return { kind: 'gone', left: at, ago: l.min - at };
    if (l.min >= at - PLATING_MIN) {
      onPass = i;
      return { kind: 'pass', leaves: at };
    }
    return { kind: 'due', leaves: at, inMin: at - l.min };
  });
  return { now: l.min, seating, day, today: isToday, live, onPass, dockets };
}

/** The next docket to leave on a board, or null when every one has gone. */
export function nextDocket(b: PassBoard): number | null {
  const i = b.dockets.findIndex((d) => d.kind !== 'gone');
  return i < 0 ? null : i;
}

/**
 * Where each supplier's ingredient starts, for the crow-flies distance. Real places carry real coordinates (Wikipedia,
 * read 2026-12-17, see sources/kitchen.md). The eight that a course page also names use the course page's points
 * (`COURSE_FIELD` in course-field.ts) so the two pages print the same number; a test holds them equal. `house` marks a
 * point the restaurant chose because the copy names no place: a point on the bearing in `producers.ts`, never farther
 * than the kitchen's road distance.
 */
export const SUPPLIER_PLACES: Readonly<Record<Producer['id'], LatLon & { house: boolean }>> = {
  birch: { lat: 57.9303, lon: 12.5334, house: false }, // Alingsås
  oyster: { lat: 58.6913, lon: 11.2525, house: false }, // Grebbestad, Bohuslän coast
  swede: { lat: 57.1056, lon: 12.2508, house: false }, // Varberg
  cod: { lat: 57.7089, lon: 11.9443, house: true }, // the auction, inside the city
  marrow: { lat: 57.056, lon: 12.54, house: true }, // a butcher in Halland
  lingon: { lat: 58.7, lon: 12.467, house: false }, // Mellerud, Dalsland
  reindeer: { lat: 67.05, lon: 17.55, house: false }, // Sarek
  cloud: { lat: 65.6, lon: 20.3, house: true }, // the middle of Norrbotten (location withheld)
  rye: { lat: 58.25, lon: 13.35, house: true }, // the middle of Västergötland
  beer: { lat: 57.671, lon: 12.372, house: true }, // Bruket Bryggeri's yard
  coffee: { lat: 57.6996, lon: 11.9272, house: true }, // Kaffeverket's roastery
};

/** Great-circle kilometres from Verkstadsgatan to where a supplier's ingredient starts, rounded to the kilometre. */
export function crowKm(id: Producer['id']): number {
  return Math.round(greatCircleKm(HOUSE, SUPPLIER_PLACES[id]));
}
