/**
 * Rebar & Rutabaga, the front page's margin almanac and the nine spheres' cousins (the maximalist redesign,
 * docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Home"). Pure: every function takes the
 * instant it is asked about, so the server renders the almanac for the render date and the client recomputes it.
 *
 * Methods, named so they can be checked (sources in components/rebar-rutabaga/sources/index.md):
 *   - Tonight's seatings come from `hours.ts` (`statusAt`), the same rules the Visit page reads.
 *   - Seasons are the astronomical ones, from the instants of the equinoxes and solstices by Jean Meeus's mean-term
 *     polynomials for 2000 to 3000 (Astronomical Algorithms, 2nd ed., chapter 27, table 27.B), without the periodic
 *     correction: good to well under an hour, which is all a date needs.
 *   - Göteborg's daylight is NOAA's "General Solar Position Calculations": the fractional-year declination series and
 *     the sunrise hour angle at a zenith of 90.833 degrees (refraction and the sun's radius), at local noon.
 *   - The Moon's phase is its mean age since the new moon of 2000-01-06 18:14 UTC, over the mean synodic month of
 *     29.530588853 days (Meeus, chapter 49). The mean age can be half a day out; the page says "about".
 *   - The cousins' sizes are twice the mean radius in JPL's Solar System Dynamics tables (planets and satellites).
 */
import type { CourseId } from './course-ids';
import { statusAt, stockholmNow, type Closure, type Ymd } from './hours';

const DAY_MS = 86_400_000;

// ── tonight ───────────────────────────────────────────────────────────

export type ServicePhase = 'before' | 'doors-first' | 'first' | 'doors-second' | 'second' | 'done';

export type Tonight =
  /** A service night: where the evening has got to. */
  | { kind: 'service'; phase: ServicePhase }
  /** Tuesday: private dining only; `next` is the next public night. */
  | { kind: 'private'; next: Ymd }
  /** Shut tonight; `reason` names a closure (July, midsummer, winter) or is null for Sunday and Monday. */
  | { kind: 'closed'; reason: Closure | null; next: Ymd };

/** What tonight holds at the restaurant, in Stockholm time. */
export function tonightAt(now: Date): Tonight {
  const s = statusAt(now);
  switch (s.kind) {
    case 'before':
      return { kind: 'service', phase: 'before' };
    case 'doors':
      return { kind: 'service', phase: s.seating === 0 ? 'doors-first' : 'doors-second' };
    case 'seating':
      return { kind: 'service', phase: s.seating === 0 ? 'first' : 'second' };
    case 'done':
      return { kind: 'service', phase: 'done' };
    case 'private':
      return { kind: 'private', next: s.next };
    case 'closed':
      return { kind: 'closed', reason: s.reason, next: s.next };
  }
}

// ── seasons ───────────────────────────────────────────────────────────

export type SeasonEvent = 'march-equinox' | 'june-solstice' | 'september-equinox' | 'december-solstice';
export type Season = 'spring' | 'summer' | 'autumn' | 'winter';

const EVENTS: readonly SeasonEvent[] = ['march-equinox', 'june-solstice', 'september-equinox', 'december-solstice'];
const SEASON_AFTER: Record<SeasonEvent, Season> = {
  'march-equinox': 'spring',
  'june-solstice': 'summer',
  'september-equinox': 'autumn',
  'december-solstice': 'winter',
};

/** Meeus table 27.B: JDE0 = c0 + c1·Y + c2·Y² + c3·Y³ + c4·Y⁴, Y = (year − 2000) / 1000. */
const MEEUS_27B: Record<SeasonEvent, readonly [number, number, number, number, number]> = {
  'march-equinox': [2451623.80984, 365242.37404, 0.05169, -0.00411, -0.00057],
  'june-solstice': [2451716.56767, 365241.62603, 0.00325, 0.00888, -0.0003],
  'september-equinox': [2451810.21715, 365242.01767, -0.11575, 0.00337, 0.00078],
  'december-solstice': [2451900.05952, 365242.74049, -0.06223, -0.00823, 0.00032],
};

const jdToDate = (jd: number) => new Date((jd - 2440587.5) * DAY_MS);
const dateToJd = (d: Date) => d.getTime() / DAY_MS + 2440587.5;

/** The instant (UTC, to within the hour) of an equinox or solstice. */
export function seasonEventAt(year: number, event: SeasonEvent): Date {
  const y = (year - 2000) / 1000;
  const [c0, c1, c2, c3, c4] = MEEUS_27B[event];
  return jdToDate(c0 + c1 * y + c2 * y * y + c3 * y ** 3 + c4 * y ** 4);
}

const stockholmDay = (d: Date): Ymd => {
  const l = stockholmNow(d);
  return { y: l.y, m: l.m, d: l.d };
};
const ymdIndex = (a: Ymd) => Date.UTC(a.y, a.m - 1, a.d) / DAY_MS;

export interface SeasonInfo {
  season: Season;
  /** The next equinox or solstice, and its date in Stockholm. */
  next: SeasonEvent;
  nextAt: Date;
  nextDay: Ymd;
  /** Calendar days from today (Stockholm) to that date; 0 on the day itself. */
  daysToNext: number;
}

/** The astronomical season in the northern hemisphere at an instant, and the next turn of the year. */
export function seasonAt(now: Date): SeasonInfo {
  const year = stockholmNow(now).y;
  const all: { event: SeasonEvent; at: Date }[] = [];
  for (const y of [year - 1, year, year + 1]) for (const e of EVENTS) all.push({ event: e, at: seasonEventAt(y, e) });
  all.sort((a, b) => a.at.getTime() - b.at.getTime());
  const t = now.getTime();
  let last = all[0]!;
  let next = all[all.length - 1]!;
  for (let i = 0; i < all.length; i++) {
    if (all[i]!.at.getTime() <= t) last = all[i]!;
    else {
      next = all[i]!;
      break;
    }
  }
  const nextDay = stockholmDay(next.at);
  return {
    season: SEASON_AFTER[last.event],
    next: next.event,
    nextAt: next.at,
    nextDay,
    daysToNext: ymdIndex(nextDay) - ymdIndex(stockholmDay(now)),
  };
}

// ── daylight ──────────────────────────────────────────────────────────

/** Göteborg, Gustaf Adolfs torg: the point the daylight is reckoned for. */
export const GOTEBORG = { lat: 57.7072, lon: 11.9668 } as const;

const rad = (deg: number) => (deg * Math.PI) / 180;

/** Minutes from sunrise to sunset on a date at a latitude (NOAA's series at local noon). 0 in polar night. */
export function daylightMinutes(day: Ymd, lat: number = GOTEBORG.lat): number {
  const leap = (day.y % 4 === 0 && day.y % 100 !== 0) || day.y % 400 === 0;
  const doy = ymdIndex(day) - ymdIndex({ y: day.y, m: 1, d: 1 }) + 1;
  const g = ((2 * Math.PI) / (leap ? 366 : 365)) * (doy - 1);
  const decl =
    0.006918 -
    0.399912 * Math.cos(g) +
    0.070257 * Math.sin(g) -
    0.006758 * Math.cos(2 * g) +
    0.000907 * Math.sin(2 * g) -
    0.002697 * Math.cos(3 * g) +
    0.00148 * Math.sin(3 * g);
  const phi = rad(lat);
  const cosH = Math.cos(rad(90.833)) / (Math.cos(phi) * Math.cos(decl)) - Math.tan(phi) * Math.tan(decl);
  if (cosH >= 1) return 0;
  if (cosH <= -1) return 24 * 60;
  const hDeg = (Math.acos(cosH) * 180) / Math.PI;
  return Math.round(8 * hDeg);
}

/** Today's daylight in Göteborg, and how it changed since yesterday (minutes, signed). */
export function daylightAt(now: Date): { minutes: number; change: number } {
  const today = stockholmDay(now);
  const minutes = daylightMinutes(today);
  const yesterday = new Date(Date.UTC(today.y, today.m - 1, today.d) - DAY_MS);
  const prev = daylightMinutes({ y: yesterday.getUTCFullYear(), m: yesterday.getUTCMonth() + 1, d: yesterday.getUTCDate() });
  return { minutes, change: minutes - prev };
}

// ── the Moon ──────────────────────────────────────────────────────────

export const SYNODIC_DAYS = 29.530588853;
/** New moon of 2000-01-06 18:14 UTC, as a Julian day. */
const NEW_MOON_JD = 2451550.25972;

export type MoonPhase = 'new' | 'waxing-crescent' | 'first-quarter' | 'waxing-gibbous' | 'full' | 'waning-gibbous' | 'last-quarter' | 'waning-crescent';
const PHASES: readonly MoonPhase[] = ['new', 'waxing-crescent', 'first-quarter', 'waxing-gibbous', 'full', 'waning-gibbous', 'last-quarter', 'waning-crescent'];

/** The Moon's mean age in days, its phase in eighths, and the lit share of its disc (0..100, whole per cent). */
export function moonAt(now: Date): { age: number; phase: MoonPhase; lit: number } {
  const age = (((dateToJd(now) - NEW_MOON_JD) % SYNODIC_DAYS) + SYNODIC_DAYS) % SYNODIC_DAYS;
  const phase = PHASES[Math.floor((age / SYNODIC_DAYS) * 8 + 0.5) % 8]!;
  const lit = Math.round(((1 - Math.cos((2 * Math.PI * age) / SYNODIC_DAYS)) / 2) * 100);
  return { age, phase, lit };
}

// ── the cousins ───────────────────────────────────────────────────────

/** Mean diameters in km: twice the mean radius in JPL's tables (ssd.jpl.nasa.gov, planets and satellites). */
export const BODY_KM = {
  Mimas: 396.4,
  Titan: 5149.52,
  Pluto: 2376.6,
  Moon: 3474.8,
  Earth: 12742.02,
  Europa: 3121.6,
  Triton: 2705.2,
  Io: 3642.98,
  Charon: 1212,
  Enceladus: 504.2,
  Uranus: 50724,
  Jupiter: 139822,
} as const;
export type Body = keyof typeof BODY_KM;

export interface Cousin {
  /** The sphere's own cousin, drawn beside it. */
  body: Body;
  /** The other sphere this one is measured against, and that sphere's stand-in for the comparison. */
  against: CourseId;
  againstBody: Body;
}

/**
 * Each sphere and a body of the solar system whose size against another body matches the sphere's size against
 * another course, to within half a per cent (the test holds it): course diameter / other course diameter ≈ body /
 * other body.
 */
export const COUSINS: Record<CourseId, Cousin> = {
  'birch-caviar': { body: 'Mimas', against: 'rye-espuma', againstBody: 'Titan' },
  'rye-espuma': { body: 'Pluto', against: 'rutabaga-400', againstBody: 'Moon' },
  'oyster-reverse': { body: 'Earth', against: 'marrow-pearls', againstBody: 'Moon' },
  'rutabaga-400': { body: 'Moon', against: 'reindeer-smoke', againstBody: 'Europa' },
  'cod-nitro': { body: 'Europa', against: 'rye-espuma', againstBody: 'Triton' },
  'marrow-pearls': { body: 'Io', against: 'birch-caviar', againstBody: 'Charon' },
  'reindeer-smoke': { body: 'Titan', against: 'gravel', againstBody: 'Charon' },
  'cloudberry-frozen': { body: 'Enceladus', against: 'oyster-reverse', againstBody: 'Mimas' },
  gravel: { body: 'Uranus', against: 'oyster-reverse', againstBody: 'Jupiter' },
};
