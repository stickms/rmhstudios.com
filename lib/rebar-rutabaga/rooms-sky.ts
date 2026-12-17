/**
 * Rebar & Rutabaga, the rooms page's sky (the maximalist redesign, docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md,
 * "Rooms"): a constellation for each room, the shape it is drawn in, how high its brightest star climbs over
 * Göteborg, and where the sun stands at seven in the evening. Pure: every function takes the instant or the date it is
 * asked about, so the server renders the render date and the client recomputes it.
 *
 * Methods, named so they can be checked (sources in components/rebar-rutabaga/sources/rooms.md):
 *   - The sun's altitude is NOAA's "General Solar Position Calculations" (NOAA Global Monitoring Laboratory): the
 *     fractional-year series for the declination and the equation of time, the true solar time at the longitude, the
 *     hour angle and the zenith angle. Geometric (no refraction), good to a few tenths of a degree, which is all a
 *     line of copy needs.
 *   - Seven in the evening is 19:00 on the wall clock in Stockholm time (`Europe/Stockholm`, read through
 *     `stockholmNow` in hours.ts), so summer time moves it as it moves the dining room.
 *   - A star's highest altitude is its upper culmination, 90 - |latitude - declination| degrees, geometric; below 0
 *     the star never rises. Declinations are J2000, from each star's catalogue entry.
 *   - Star positions for the drawings are J2000 right ascension (hours) and declination (degrees), rounded: they draw
 *     the shape, they are not for pointing a telescope.
 */
import type { RoomId } from './plan';
import { GOTEBORG } from './home-almanac';
import { stockholmNow, type Ymd } from './hours';

export type ConstellationId = 'libra' | 'fornax' | 'aquarius' | 'norma';

export interface Star {
  /** Right ascension, hours. */
  ra: number;
  /** Declination, degrees. */
  dec: number;
  /** Apparent magnitude, for the size of the splat. */
  mag: number;
}

export interface Constellation {
  id: ConstellationId;
  /** Its Latin name, as the IAU writes it. */
  latin: string;
  stars: readonly Star[];
  /** Index pairs joined by the figure's lines. */
  lines: readonly (readonly [number, number])[];
  /** The brightest star: its usual designation and J2000 declination. */
  brightest: { name: string; dec: number };
}

/** Each room's constellation. The reasons are on the page (`rooms.max.why*`). */
export const ROOM_CONSTELLATION: Readonly<Record<RoomId, ConstellationId>> = {
  weighbridge: 'libra',
  hall: 'fornax',
  bath: 'aquarius',
  patterns: 'norma',
};

export const CONSTELLATIONS: Readonly<Record<ConstellationId, Constellation>> = {
  libra: {
    id: 'libra',
    latin: 'Libra',
    // α², β, γ, σ, υ, τ Librae
    stars: [
      { ra: 14.848, dec: -16.04, mag: 2.75 },
      { ra: 15.283, dec: -9.383, mag: 2.61 },
      { ra: 15.592, dec: -14.79, mag: 3.9 },
      { ra: 15.068, dec: -25.28, mag: 3.25 },
      { ra: 15.617, dec: -28.14, mag: 3.6 },
      { ra: 15.645, dec: -29.78, mag: 3.66 },
    ],
    lines: [
      [3, 0],
      [0, 1],
      [1, 2],
      [2, 0],
      [2, 4],
      [4, 5],
    ],
    brightest: { name: 'β Librae (Zubeneschamali)', dec: -9.383 },
  },
  fornax: {
    id: 'fornax',
    latin: 'Fornax',
    // α, β, ν Fornacis
    stars: [
      { ra: 3.201, dec: -28.99, mag: 3.9 },
      { ra: 2.818, dec: -32.41, mag: 4.45 },
      { ra: 2.075, dec: -29.3, mag: 4.69 },
    ],
    lines: [
      [0, 1],
      [1, 2],
    ],
    brightest: { name: 'α Fornacis (Dalim)', dec: -28.988 },
  },
  aquarius: {
    id: 'aquarius',
    latin: 'Aquarius',
    // ε, β, α, γ, ζ, η, π, θ, λ, τ, δ, 88 Aquarii
    stars: [
      { ra: 20.795, dec: -9.5, mag: 3.77 },
      { ra: 21.526, dec: -5.571, mag: 2.87 },
      { ra: 22.096, dec: -0.32, mag: 2.95 },
      { ra: 22.361, dec: -1.39, mag: 3.84 },
      { ra: 22.48, dec: -0.02, mag: 3.65 },
      { ra: 22.589, dec: -0.12, mag: 4.04 },
      { ra: 22.421, dec: 1.38, mag: 4.66 },
      { ra: 22.28, dec: -7.78, mag: 4.16 },
      { ra: 22.877, dec: -7.58, mag: 3.73 },
      { ra: 22.827, dec: -13.59, mag: 4.05 },
      { ra: 22.911, dec: -15.82, mag: 3.27 },
      { ra: 23.157, dec: -21.17, mag: 3.66 },
    ],
    lines: [
      [0, 1],
      [1, 2],
      [2, 3],
      [3, 4],
      [4, 5],
      [4, 6],
      [2, 7],
      [7, 8],
      [8, 9],
      [9, 10],
      [10, 11],
    ],
    brightest: { name: 'β Aquarii (Sadalsuud)', dec: -5.571 },
  },
  norma: {
    id: 'norma',
    latin: 'Norma',
    // η, γ², ε, δ Normae
    stars: [
      { ra: 16.054, dec: -49.23, mag: 4.65 },
      { ra: 16.331, dec: -50.155, mag: 4.02 },
      { ra: 16.453, dec: -47.55, mag: 4.46 },
      { ra: 16.108, dec: -45.17, mag: 4.72 },
    ],
    lines: [
      [0, 1],
      [1, 2],
      [2, 3],
      [3, 0],
    ],
    brightest: { name: 'γ² Normae', dec: -50.155 },
  },
};

const rad = (d: number) => (d * Math.PI) / 180;
const deg = (r: number) => (r * 180) / Math.PI;

/**
 * A constellation's stars laid flat in a box: a local gnomonic-free projection (right ascension scaled by the cosine
 * of the mean declination, east to the left as on a sky chart), fitted into `w` by `h` with `pad`, aspect kept.
 */
export function chartPoints(c: Constellation, w: number, h: number, pad = 8): { x: number; y: number; mag: number }[] {
  const meanDec = c.stars.reduce((s, st) => s + st.dec, 0) / c.stars.length;
  const k = Math.cos(rad(meanDec));
  const raw = c.stars.map((s) => ({ x: -s.ra * 15 * k, y: -s.dec, mag: s.mag }));
  const xs = raw.map((p) => p.x);
  const ys = raw.map((p) => p.y);
  const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  const scale = Math.min((w - pad * 2) / Math.max(1e-6, x1 - x0), (h - pad * 2) / Math.max(1e-6, y1 - y0));
  const ox = (w - (x1 - x0) * scale) / 2;
  const oy = (h - (y1 - y0) * scale) / 2;
  return raw.map((p) => ({
    x: Math.round((ox + (p.x - x0) * scale) * 100) / 100,
    y: Math.round((oy + (p.y - y0) * scale) * 100) / 100,
    mag: p.mag,
  }));
}

/** How high a star of declination `dec` climbs over a latitude, in degrees (geometric). Below 0: it never rises. */
export const highestAltitude = (dec: number, lat: number = GOTEBORG.lat): number => 90 - Math.abs(lat - dec);

// ── the sun ───────────────────────────────────────────────────────────

/** The sun's altitude in degrees at an instant over a place (NOAA's general solar position, geometric). */
export function sunAltitude(at: Date, lat: number = GOTEBORG.lat, lon: number = GOTEBORG.lon): number {
  const y = at.getUTCFullYear();
  const leap = (y % 4 === 0 && y % 100 !== 0) || y % 400 === 0;
  const doy = Math.floor((Date.UTC(y, at.getUTCMonth(), at.getUTCDate()) - Date.UTC(y, 0, 1)) / 86_400_000) + 1;
  const hour = at.getUTCHours() + at.getUTCMinutes() / 60 + at.getUTCSeconds() / 3600;
  const g = ((2 * Math.PI) / (leap ? 366 : 365)) * (doy - 1 + (hour - 12) / 24);
  const eqtime =
    229.18 *
    (0.000075 + 0.001868 * Math.cos(g) - 0.032077 * Math.sin(g) - 0.014615 * Math.cos(2 * g) - 0.040849 * Math.sin(2 * g));
  const decl =
    0.006918 -
    0.399912 * Math.cos(g) +
    0.070257 * Math.sin(g) -
    0.006758 * Math.cos(2 * g) +
    0.000907 * Math.sin(2 * g) -
    0.002697 * Math.cos(3 * g) +
    0.00148 * Math.sin(3 * g);
  // True solar time in minutes (the instant is in UTC, so the zone offset is 0).
  const tst = hour * 60 + eqtime + 4 * lon;
  const ha = rad(tst / 4 - 180);
  const phi = rad(lat);
  const cosZ = Math.sin(phi) * Math.sin(decl) + Math.cos(phi) * Math.cos(decl) * Math.cos(ha);
  return 90 - deg(Math.acos(Math.max(-1, Math.min(1, cosZ))));
}

/** The instant the wall clock in Stockholm reads 19:00 on a date (Central European Time or its summer time). */
export function sevenPm(day: Ymd): Date {
  for (const off of [1, 2]) {
    const at = new Date(Date.UTC(day.y, day.m - 1, day.d, 19 - off));
    const s = stockholmNow(at);
    if (s.min === 19 * 60 && s.d === day.d) return at;
  }
  return new Date(Date.UTC(day.y, day.m - 1, day.d, 18));
}

/** The light, by the sun's altitude: the standard twilight bands, and a low "golden" sun under six degrees. */
export type Light = 'day' | 'low' | 'civil' | 'nautical' | 'astronomical' | 'night';

export function lightFor(alt: number): Light {
  if (alt >= 6) return 'day';
  if (alt >= 0) return 'low';
  if (alt >= -6) return 'civil';
  if (alt >= -12) return 'nautical';
  if (alt >= -18) return 'astronomical';
  return 'night';
}

export interface SevenPm {
  day: Ymd;
  /** Sun's altitude at 19:00, degrees, one decimal. */
  alt: number;
  light: Light;
  /** The same at 19:00 on the June and December solstice dates of that year (21 June, 21 December). */
  june: number;
  december: number;
}

const r1 = (n: number) => Math.round(n * 10) / 10;

/** The sun over Göteborg at seven in the evening, Stockholm time, on the day `now` falls on there. */
export function sevenPmAt(now: Date): SevenPm {
  const s = stockholmNow(now);
  const day = { y: s.y, m: s.m, d: s.d };
  const alt = r1(sunAltitude(sevenPm(day)));
  return {
    day,
    alt,
    light: lightFor(alt),
    june: r1(sunAltitude(sevenPm({ y: s.y, m: 6, d: 21 }))),
    december: r1(sunAltitude(sevenPm({ y: s.y, m: 12, d: 21 }))),
  };
}
