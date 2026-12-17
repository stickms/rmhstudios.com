/**
 * The cellar page's pure facts and shapes (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md,
 * "Cellar"): the descent from the hall's slab to the old oil store 3.2 m below, the temperature falling with it, the
 * ground it passes through, where each rack sits, the store's 1,400 bottles by region, and one irregular speck per
 * bottle.
 *
 * What is true of the world (Göteborg's clay and rock, the wine regions' soils) is sourced in
 * `components/rebar-rutabaga/sources/cellar.md`; what is true only of the house (which layer sits at which depth under
 * this hall, the bottle count by region) is marked there as a house fact and agrees with `copy.ts` and `CellarPage`.
 *
 * Pure and deterministic, so the server and the client draw the same specks.
 */
import { clamp01 } from '@/lib/core/math';
import { rng } from './organic';

/** The depth of the floor of the oil store below the hall's slab, metres; and the temperature at each end, °C. */
export const STORE_DEPTH_M = 3.2;
export const HALL_TEMP_C = 19;
export const STORE_TEMP_C = 11;

/** Depth and temperature at a fraction of the way down. Pure, so a test can hold the ends. */
export function readingAt(p: number): { depth: number; temp: number } {
  const q = clamp01(p);
  return {
    depth: Math.round(q * STORE_DEPTH_M * 10) / 10,
    temp: Math.round(HALL_TEMP_C - q * (HALL_TEMP_C - STORE_TEMP_C)),
  };
}

/** The temperature printed at a depth in metres: the same straight fall the gauge reads (`readingAt`). */
export const tempAtDepth = (m: number): number => readingAt(m / STORE_DEPTH_M).temp;

/** The first rack hangs 0.4 m down and each of the nine racks below it another 0.2 m: 0.4 m to 2.0 m. */
export const RACK_TOP_M = 0.4;
export const RACK_STEP_M = 0.2;
export const rackDepth = (i: number): number => Math.round((RACK_TOP_M + i * RACK_STEP_M) * 10) / 10;

/** Where the groundwater stands under the hall (a house fact): between the last rack and the store. */
export const WATER_DEPTH_M = 2.4;

export type StratumId = 'fill' | 'crust' | 'clay' | 'water' | 'store' | 'rock';

/**
 * The ground under the hall, layer by layer (house facts: the sequence is the one SGU describes for central Göteborg,
 * the depths are this hall's). `from`/`to` in metres below the slab; the rock has no `to` and is far below.
 */
export const STRATA: readonly { id: StratumId; from: number; to: number | null }[] = [
  { id: 'fill', from: 0, to: 0.4 },
  { id: 'crust', from: 0.4, to: 1.2 },
  { id: 'clay', from: 1.2, to: WATER_DEPTH_M },
  { id: 'water', from: WATER_DEPTH_M, to: STORE_DEPTH_M },
  { id: 'store', from: STORE_DEPTH_M, to: STORE_DEPTH_M },
  { id: 'rock', from: 50, to: null },
];

/** The layer at a depth in metres (the store floor and below sits in the wet clay until the rock). */
export function stratumAt(m: number): StratumId {
  if (m < 0.4) return 'fill';
  if (m < 1.2) return 'crust';
  if (m < WATER_DEPTH_M) return 'clay';
  if (m < STORE_DEPTH_M) return 'water';
  if (m < 50) return 'store';
  return 'rock';
}

// ── the palette ──────────────────────────────────────────────────────────

/**
 * Ochre and rust at the slab, plum and petrol in the clay, neon cyan, magenta and acid green on black-violet at the
 * store. `rr-cellar.css` writes the same hexes on `.rp-p-cellar`.
 */
export const C = {
  ochre: '#eaa31b',
  rust: '#a5340e',
  umber: '#2a1204',
  cream: '#fff1cc',
  cobalt: '#2440d8',
  clay: '#b9a6d6',
  plum: '#5a1a6e',
  petrol: '#0a5a68',
  night: '#12061f',
  cyan: '#1ae9ff',
  magenta: '#ff2bd1',
  acid: '#b9ff1f',
} as const;

/** Every text colour on the flat field it sits on: [text, field]. Each holds 4.5:1 (cellar.max.test.tsx). */
export const CELLAR_PAIRS: readonly (readonly [string, string])[] = [
  [C.umber, C.ochre],
  [C.umber, C.cream],
  [C.umber, C.clay],
  [C.cream, C.rust],
  [C.cream, C.cobalt],
  [C.cream, C.plum],
  [C.cream, C.petrol],
  [C.cream, C.night],
  [C.cyan, C.night],
  [C.acid, C.night],
  [C.magenta, C.night],
  [C.night, C.cyan],
  [C.night, C.magenta],
  [C.night, C.acid],
  [C.ochre, C.night],
  [C.ochre, C.umber],
];

// ── the bottles ──────────────────────────────────────────────────────────

export type RegionId = 'mosel' | 'loire' | 'jura' | 'chablis' | 'rhone' | 'burgenland' | 'champagne' | 'sweden' | 'elsewhere';
export type SpeckKind = 'shard' | 'lump' | 'burr';

/**
 * The 1,400 bottles by region (house facts; `copy.ts` says the store is "mostly the cool, high-acid wines": Mosel, Jura,
 * Chablis, the Loire, the northern Rhône). Each region has its own speck kind as well as its own colours, so the field
 * is never read by colour alone.
 */
export const BOTTLE_REGIONS: readonly { id: RegionId; n: number; kind: SpeckKind; fill: readonly [string, string] }[] = [
  { id: 'mosel', n: 260, kind: 'shard', fill: ['#1ae9ff', '#7ff4ff'] },
  { id: 'loire', n: 240, kind: 'lump', fill: ['#b9ff1f', '#e2ff8a'] },
  { id: 'jura', n: 220, kind: 'burr', fill: ['#ff2bd1', '#ff86e6'] },
  { id: 'chablis', n: 200, kind: 'shard', fill: ['#fff1cc', '#ffd76a'] },
  { id: 'rhone', n: 180, kind: 'lump', fill: ['#ff6a2b', '#ffa36b'] },
  { id: 'burgenland', n: 90, kind: 'burr', fill: ['#a97bff', '#d1b8ff'] },
  { id: 'champagne', n: 70, kind: 'shard', fill: ['#eaa31b', '#ffe08a'] },
  { id: 'sweden', n: 40, kind: 'lump', fill: ['#4dff9e', '#a8ffd0'] },
  { id: 'elsewhere', n: 100, kind: 'burr', fill: ['#ff4f6d', '#ff9cab'] },
];

export const BOTTLE_TOTAL = 1400;
/** The field is drawn in a 700 × 800 box: 35 places across and 40 down, scattered off any grid. */
export const FIELD_W = 700;
export const FIELD_H = 800;

export interface Speck {
  region: RegionId;
  tone: 0 | 1;
  x: number;
  y: number;
  /** The outline as relative steps from (x, y), each a whole unit. */
  steps: (readonly [number, number])[];
}

/**
 * One speck per bottle: each its own irregular outline (five to nine vertices, a wandering radius, the region's kind of
 * edge), size and tone, scattered by a heavy jitter so no row or column survives, and sorted into wavy strata by region.
 */
export function bottleSpecks(seed = 1400): Speck[] {
  const r = rng(seed);
  const cols = 35;
  const rows = 40;
  const cw = FIELD_W / cols;
  const ch = FIELD_H / rows;
  // Places: a jittered lattice, then ordered by a wavy depth so the regions lie in bands like strata.
  const places = Array.from({ length: cols * rows }, (_, i) => {
    const cx = (i % cols) + 0.5;
    const cy = Math.floor(i / cols) + 0.5;
    const x = (cx + (r() - 0.5) * 1.15) * cw;
    const y = (cy + (r() - 0.5) * 1.15) * ch;
    const wave = Math.sin(x / 90 + 0.6) * 46 + Math.sin(x / 31 + 2.1) * 14 + (r() - 0.5) * 30;
    return { x, y, key: y + wave };
  });
  places.sort((a, b) => a.key - b.key);
  const out: Speck[] = [];
  let k = 0;
  for (const reg of BOTTLE_REGIONS) {
    for (let j = 0; j < reg.n; j++) {
      const p = places[k++]!;
      const size = 3.2 + r() * r() * 7.5;
      const n = reg.kind === 'burr' ? 8 + Math.floor(r() * 2) * 2 : 5 + Math.floor(r() * 4);
      const a0 = r() * Math.PI * 2;
      const stretch = 0.6 + r() * 0.8;
      const pts: [number, number][] = [];
      for (let v = 0; v < n; v++) {
        const a = a0 + ((v + (r() - 0.5) * 0.7) / n) * Math.PI * 2;
        let rad: number;
        if (reg.kind === 'shard') rad = size * (0.45 + r() * 0.95);
        else if (reg.kind === 'burr') rad = size * (v % 2 === 0 ? 0.95 + r() * 0.5 : 0.35 + r() * 0.25);
        else rad = size * (0.72 + r() * 0.5);
        pts.push([Math.round(p.x + Math.cos(a) * rad * stretch), Math.round(p.y + Math.sin(a) * rad)]);
      }
      const [sx, sy] = pts[0]!;
      const steps = pts.slice(1).map(([x, y], i) => [x - pts[i]![0], y - pts[i]![1]] as const);
      out.push({ region: reg.id, tone: r() < 0.35 ? 1 : 0, x: sx, y: sy, steps });
    }
  }
  return out;
}

/** The specks of one region and tone as one compound path (`M…l…z` per speck: straight steps only). */
export function speckPath(specks: readonly Speck[], region: RegionId, tone: 0 | 1): string {
  let d = '';
  for (const s of specks) {
    if (s.region !== region || s.tone !== tone) continue;
    d += `M${s.x} ${s.y}`;
    for (const [dx, dy] of s.steps) d += `l${dx} ${dy}`;
    d += 'z';
  }
  return d;
}
