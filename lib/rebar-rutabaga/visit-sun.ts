/**
 * Rebar & Rutabaga, the Visit page's sky (the maximalist redesign,
 * docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Visit"): when the sun sets over the door
 * tonight, and how that sits against the doors at 17:15. Pure: every function takes the date or instant it is asked
 * about, so the server renders the render date and the client recomputes it. Sources:
 * components/rebar-rutabaga/sources/visit.md.
 *
 * Method: NOAA's "General Solar Position Calculations" (the fractional-year series for the equation of time and the
 * declination, the hour angle at a zenith of 90.833 degrees for refraction and the sun's radius), evaluated at the hour
 * of sunset itself and refined once, for the point on Verkstadsgatan (`VISIT_POINT` in visit-way.ts). The UTC instant
 * is turned into Stockholm wall time with `stockholmNow`, so summer time is the zone database's. Good to a minute or
 * two against timeanddate.com, which is all a page that says "about" needs.
 */
import { DOORS_MIN, stockholmNow, type Ymd } from './hours';
import { seasonEventAt, type SeasonEvent } from './home-almanac';
import { VISIT_POINT } from './visit-way';

const DAY_MS = 86_400_000;
const rad = (d: number) => (d * Math.PI) / 180;
const deg = (r: number) => (r * 180) / Math.PI;

const isLeap = (y: number) => (y % 4 === 0 && y % 100 !== 0) || y % 400 === 0;
const dayOfYear = (a: Ymd) => (Date.UTC(a.y, a.m - 1, a.d) - Date.UTC(a.y, 0, 1)) / DAY_MS + 1;

/** NOAA's equation of time (minutes) and declination (radians) for a day of the year at an hour UTC. */
function solar(a: Ymd, hourUtc: number): { eqTime: number; decl: number } {
  const g = ((2 * Math.PI) / (isLeap(a.y) ? 366 : 365)) * (dayOfYear(a) - 1 + (hourUtc - 12) / 24);
  const eqTime = 229.18 * (0.000075 + 0.001868 * Math.cos(g) - 0.032077 * Math.sin(g) - 0.014615 * Math.cos(2 * g) - 0.040849 * Math.sin(2 * g));
  const decl =
    0.006918 -
    0.399912 * Math.cos(g) +
    0.070257 * Math.sin(g) -
    0.006758 * Math.cos(2 * g) +
    0.000907 * Math.sin(2 * g) -
    0.002697 * Math.cos(3 * g) +
    0.00148 * Math.sin(3 * g);
  return { eqTime, decl };
}

/** Sunset in minutes after midnight UTC for one guess of the hour, or null when the sun does not set or rise. */
function sunsetUtcMin(a: Ymd, lat: number, lon: number, hourUtc: number): number | null {
  const { eqTime, decl } = solar(a, hourUtc);
  const phi = rad(lat);
  const cosH = Math.cos(rad(90.833)) / (Math.cos(phi) * Math.cos(decl)) - Math.tan(phi) * Math.tan(decl);
  if (cosH > 1 || cosH < -1) return null;
  const ha = deg(Math.acos(cosH));
  return 720 - 4 * (lon - ha) - eqTime;
}

export interface Sunset {
  /** The instant of sunset. */
  at: Date;
  /** Stockholm wall time of sunset, minutes after midnight. */
  min: number;
  /** Minutes from sunset to the first doors (17:15): positive when the sun is down before the doors open. */
  beforeDoors: number;
}

/** Sunset on a calendar date over the door on Verkstadsgatan, in Stockholm time. Null only in polar day or night. */
export function sunsetOn(a: Ymd, lat: number = VISIT_POINT.lat, lon: number = VISIT_POINT.lon): Sunset | null {
  let m = sunsetUtcMin(a, lat, lon, 15);
  if (m === null) return null;
  // Refine once at the hour just found: the series moves a little through the day.
  m = sunsetUtcMin(a, lat, lon, m / 60) ?? m;
  const at = new Date(Date.UTC(a.y, a.m - 1, a.d) + Math.round(m * 60_000));
  const local = stockholmNow(at);
  return { at, min: local.min, beforeDoors: DOORS_MIN[0] - local.min };
}

/** Tonight's sunset: the Stockholm date of `now`. */
export function sunsetTonight(now: Date): Sunset | null {
  const l = stockholmNow(now);
  return sunsetOn({ y: l.y, m: l.m, d: l.d });
}

/** The Stockholm date an equinox or solstice falls on, and the sunset that evening. */
export function seasonSunset(year: number, event: SeasonEvent): { day: Ymd; sunset: Sunset | null } {
  const l = stockholmNow(seasonEventAt(year, event));
  const day = { y: l.y, m: l.m, d: l.d };
  return { day, sunset: sunsetOn(day) };
}
