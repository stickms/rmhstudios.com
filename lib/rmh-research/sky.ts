/**
 * The archive's night sky: every paper a star, every citation a line from the
 * citing star inward to the cited one. Computed from the real catalogue, not
 * decorated: angle is the paper's field (twelve sectors of 30 degrees, in the
 * site's display order, so the four divisions sit side by side), radius is its
 * year (the oldest work at the core), star size is its resonance, and a hollow
 * ring is a paper nothing resonates with yet.
 *
 * Pure and deterministic: the same catalogue gives the same sky on the server
 * and in the browser (a hash of the id gives each star its stable jitter).
 */
import type { FieldId, Paper } from './types';

export const SKY_SIZE = 1000;
export const SKY_CENTRE = SKY_SIZE / 2;
/** Radius of the first year and of the last, in viewBox units. */
export const SKY_R_MIN = 70;
export const SKY_R_MAX = 440;
const SECTOR = 30;

export interface SkyStar {
  id: string;
  x: number;
  y: number;
  /** Drawn radius, from the paper's resonance. */
  r: number;
  year: number;
  field: FieldId;
  sector: number;
  resonance: number;
  /** Years since the first year of the sky: drives the arrival delay. */
  order: number;
  report: boolean;
}

export interface SkyEdge {
  /** The citing paper (outer end). */
  from: string;
  /** The cited paper (inner end). */
  to: string;
  d: string;
  /** Years since the first year, of the citing paper. */
  order: number;
}

export interface SkySector {
  field: FieldId;
  index: number;
  angle: number;
  x: number;
  y: number;
  anchor: 'start' | 'middle' | 'end';
}

export interface Sky {
  stars: SkyStar[];
  edges: SkyEdge[];
  years: { year: number; r: number }[];
  sectors: SkySector[];
  from: number;
  to: number;
}

/** A small, stable hash of a string in [0, 1). */
export function unitHash(text: string, salt = 0): number {
  let h = 2166136261 ^ salt;
  for (let i = 0; i < text.length; i++) {
    h ^= text.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  h ^= h >>> 15;
  h = Math.imul(h, 2246822507);
  h ^= h >>> 13;
  return ((h >>> 0) % 100000) / 100000;
}

const polar = (angleDeg: number, r: number) => {
  const a = (angleDeg * Math.PI) / 180;
  return { x: SKY_CENTRE + r * Math.cos(a), y: SKY_CENTRE + r * Math.sin(a) };
};
const round = (n: number) => Math.round(n * 10) / 10;

export function buildSky(papers: readonly Paper[], fieldOrder: readonly FieldId[], resonanceOf: (id: string) => number): Sky {
  const years = papers.map((p) => p.year);
  const from = Math.min(...years);
  const to = Math.max(...years);
  const span = Math.max(1, to - from);
  const radiusOf = (year: number) => SKY_R_MIN + ((year - from) / span) * (SKY_R_MAX - SKY_R_MIN);

  const stars: SkyStar[] = papers.map((p) => {
    const sector = Math.max(0, fieldOrder.indexOf(p.field));
    const angle = -90 + sector * SECTOR + 3 + unitHash(p.id, 1) * (SECTOR - 6);
    const r = radiusOf(p.year) + (unitHash(p.id, 2) - 0.5) * 16;
    const { x, y } = polar(angle, r);
    const resonance = resonanceOf(p.id);
    return {
      id: p.id,
      x: round(x),
      y: round(y),
      r: round(resonance > 0 ? 3 + Math.sqrt(resonance) * 2.6 : 3.4),
      year: p.year,
      field: p.field,
      sector,
      resonance,
      order: p.year - from,
      report: p.kind === 'report',
    };
  });
  const byId = new Map(stars.map((s) => [s.id, s]));

  const edges: SkyEdge[] = [];
  for (const p of papers) {
    const a = byId.get(p.id);
    if (!a) continue;
    for (const ref of new Set(p.refs)) {
      const b = byId.get(ref);
      if (!b || b === a) continue;
      // Bend the line toward the core: a citation is a path inward, to the work that was there first.
      const cx = SKY_CENTRE + ((a.x + b.x) / 2 - SKY_CENTRE) * 0.42;
      const cy = SKY_CENTRE + ((a.y + b.y) / 2 - SKY_CENTRE) * 0.42;
      edges.push({ from: a.id, to: b.id, order: a.order, d: `M${a.x} ${a.y}Q${round(cx)} ${round(cy)} ${b.x} ${b.y}` });
    }
  }

  const ringYears = [...new Set([from, from + Math.round(span / 3), from + Math.round((span * 2) / 3), to])];
  const sectors: SkySector[] = fieldOrder.map((field, index) => {
    const angle = -90 + index * SECTOR + SECTOR / 2;
    const { x, y } = polar(angle, SKY_R_MAX + 40);
    const cos = Math.cos((angle * Math.PI) / 180);
    return { field, index, angle, x: round(x), y: round(y), anchor: cos > 0.3 ? 'start' : cos < -0.3 ? 'end' : 'middle' };
  });

  return { stars, edges, years: ringYears.map((year) => ({ year, r: round(radiusOf(year)) })), sectors, from, to };
}

/** The star nearest a point in viewBox units, or `null` when none lies within `reach`. */
export function nearestStar(stars: readonly SkyStar[], x: number, y: number, reach: number): SkyStar | null {
  let best: SkyStar | null = null;
  let bestD = reach * reach;
  for (const s of stars) {
    const d = (s.x - x) ** 2 + (s.y - y) ** 2;
    if (d <= bestD) {
      best = s;
      bestD = d;
    }
  }
  return best;
}
