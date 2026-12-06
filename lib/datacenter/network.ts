/**
 * The backbone, as data: round-trip times between campuses and the estate's network figures.
 *
 * Moved out of the Network page so the campus pages can read the same matrix (each campus lists its latency to the
 * other five) and so the matrix can be tested. Symmetric by construction — one triangle, mirrored — so the two halves
 * can never disagree the way a hand-typed 6×6 grid eventually does.
 */

/** Median round trip between two campuses over the private backbone, milliseconds, keyed `A|B` by campus code. */
const RTT: Record<string, number> = {
  'ASH-01|PDX-01': 61,
  'ASH-01|DUB-02': 68,
  'ASH-01|FRA-03': 82,
  'ASH-01|SIN-01': 214,
  'ASH-01|GRU-01': 118,
  'PDX-01|DUB-02': 128,
  'PDX-01|FRA-03': 142,
  'PDX-01|SIN-01': 168,
  'PDX-01|GRU-01': 176,
  'DUB-02|FRA-03': 21,
  'DUB-02|SIN-01': 186,
  'DUB-02|GRU-01': 174,
  'FRA-03|SIN-01': 162,
  'FRA-03|GRU-01': 196,
  'SIN-01|GRU-01': 328,
};

/** Round trip between two campus codes in milliseconds; `null` for a campus to itself or an unknown pair. */
export function rtt(a: string, b: string): number | null {
  if (a === b) return null;
  return RTT[`${a}|${b}`] ?? RTT[`${b}|${a}`] ?? null;
}

/** Every pair in the matrix, for tests and the network drawing. */
export function rttPairs(): { a: string; b: string; ms: number }[] {
  return Object.entries(RTT).map(([key, ms]) => {
    const [a, b] = key.split('|') as [string, string];
    return { a, b, ms };
  });
}

/** Backbone capacity between campuses, gigabits per second per path. */
export const BACKBONE_GBPS = 400;
/** Settlement-free peers, at least. */
export const PEERS = 640;
/** Internet exchanges the backbone is on. */
export const EXCHANGES = 9;
/** Upstream transit providers. */
export const TRANSIT_PROVIDERS = 4;
/** Always-on volumetric scrubbing capacity, terabits per second. */
export const SCRUB_TBPS = 18;

/**
 * Where each campus sits on the drawing of the backbone: an equirectangular projection of its real longitude and
 * latitude onto a 1000 × 500 plate (x = (lon + 180) / 360, y = (90 − lat) / 180).
 */
export const CAMPUS_COORDS: Record<string, { lon: number; lat: number }> = {
  'ASH-01': { lon: -77.49, lat: 39.04 },
  'DUB-02': { lon: -6.26, lat: 53.35 },
  'SIN-01': { lon: 103.82, lat: 1.35 },
  'FRA-03': { lon: 8.68, lat: 50.11 },
  'PDX-01': { lon: -122.99, lat: 45.52 },
  'GRU-01': { lon: -46.63, lat: -23.55 },
};

/** A campus's point on the 1000 × 500 plate. */
export function plate(code: string): { x: number; y: number } {
  const c = CAMPUS_COORDS[code];
  if (!c) return { x: 500, y: 250 };
  return { x: ((c.lon + 180) / 360) * 1000, y: ((90 - c.lat) / 180) * 500 };
}
