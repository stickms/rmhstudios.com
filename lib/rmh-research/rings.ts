/**
 * The academy as a felled tree: one ring per year of the chronicle, 2011 at the pith and the latest year at the bark.
 * A ring is as thick as the year's paper count; it is cut into arcs, one per division, as wide as that division's share
 * of the year's papers. The outline of each ring is wobbled by a seeded noise of the year, so the shape looks grown and
 * is the same on every render (server and client). Pure: the page draws what this returns.
 */
import { PAPERS } from './catalog';
import { FIELDS } from './fields';
import type { ChronicleYear } from './history';
import type { DivisionId } from './types';

export const DIVISION_ORDER: readonly DivisionId[] = ['formal', 'physical', 'life', 'human'];

/** The pith's radius and a ring's thickness range, in drawing units. */
export const PITH = 16;
export const MIN_THICK = 7;
export const MAX_THICK = 21;
/** Sampling step along a ring, in degrees. */
export const STEP_DEG = 6;

export interface RingArc {
  /** `null` for a year with no papers: one neutral arc around the ring. */
  division: DivisionId | null;
  /** Angles in radians, clockwise from twelve o'clock. */
  from: number;
  to: number;
  count: number;
}

export interface Ring {
  year: number;
  papers: number;
  /** Mean radii: the ring runs from `inner` to `outer` before the wobble. */
  inner: number;
  outer: number;
  arcs: RingArc[];
  /** The wobble's phases (radians) for this year. */
  phase: readonly [number, number, number];
}

function hash(n: number): number {
  let h = (n ^ 0x9e3779b9) >>> 0;
  h = Math.imul(h ^ (h >>> 16), 0x85ebca6b) >>> 0;
  h = Math.imul(h ^ (h >>> 13), 0xc2b2ae35) >>> 0;
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}

/** Papers by year and division, from the catalogue. */
export function papersByYearDivision(): Map<number, Record<DivisionId, number>> {
  const division = new Map(FIELDS.map((f) => [f.id, f.division] as const));
  const out = new Map<number, Record<DivisionId, number>>();
  for (const p of PAPERS) {
    const d = division.get(p.field);
    if (!d) continue;
    const row = out.get(p.year) ?? { formal: 0, physical: 0, life: 0, human: 0 };
    row[d]++;
    out.set(p.year, row);
  }
  return out;
}

export function buildRings(rows: readonly ChronicleYear[], byDivision: ReadonlyMap<number, Record<DivisionId, number>> = papersByYearDivision()): Ring[] {
  const max = Math.max(1, ...rows.map((r) => r.papers));
  let radius = PITH;
  return rows.map((r) => {
    const thick = MIN_THICK + (r.papers / max) * (MAX_THICK - MIN_THICK);
    const inner = radius;
    radius += thick;
    const counts = byDivision.get(r.year);
    const total = counts ? DIVISION_ORDER.reduce((a, d) => a + counts[d], 0) : 0;
    const arcs: RingArc[] = [];
    if (!counts || total === 0) {
      arcs.push({ division: null, from: 0, to: Math.PI * 2, count: 0 });
    } else {
      let a = 0;
      for (const d of DIVISION_ORDER) {
        if (counts[d] === 0) continue;
        const span = (counts[d] / total) * Math.PI * 2;
        arcs.push({ division: d, from: a, to: a + span, count: counts[d] });
        a += span;
      }
    }
    return {
      year: r.year,
      papers: r.papers,
      inner,
      outer: radius,
      arcs,
      phase: [hash(r.year * 3 + 1) * 6.283, hash(r.year * 3 + 2) * 6.283, hash(r.year * 3 + 3) * 6.283] as const,
    };
  });
}

/** The radius of ring `i`'s outer outline at angle `theta`: its mean radius plus a grown-looking wobble. */
export function outerRadius(ring: Ring, theta: number): number {
  const thick = ring.outer - ring.inner;
  const w = Math.sin(3 * theta + ring.phase[0]) * 0.6 + Math.sin(5 * theta + ring.phase[1]) * 0.3 + Math.sin(9 * theta + ring.phase[2]) * 0.1;
  return ring.outer + w * thick * 0.34;
}

const f = (x: number) => x.toFixed(1);
const point = (r: number, theta: number): string => `${f(Math.sin(theta) * r)} ${f(-Math.cos(theta) * r)}`;

/** The outline of ring `i` as a closed path (centred on the origin). */
export function outlinePath(ring: Ring): string {
  const n = Math.round(360 / STEP_DEG);
  const pts = Array.from({ length: n }, (_, k) => point(outerRadius(ring, (k * STEP_DEG * Math.PI) / 180), (k * STEP_DEG * Math.PI) / 180));
  return `M${pts.join(' L')} Z`;
}

/** One arc of ring `i`: between the ring below's outline (or the pith) and its own, from `from` to `to`. */
export function arcPath(rings: readonly Ring[], i: number, arc: RingArc): string {
  const ring = rings[i]!;
  const below = i > 0 ? rings[i - 1]! : null;
  const inner = (t: number) => (below ? outerRadius(below, t) : PITH);
  const steps = Math.max(2, Math.ceil(((arc.to - arc.from) * 180) / Math.PI / STEP_DEG));
  const ts = Array.from({ length: steps + 1 }, (_, k) => arc.from + ((arc.to - arc.from) * k) / steps);
  const out = ts.map((t) => point(outerRadius(ring, t), t));
  const back = [...ts].reverse().map((t) => point(inner(t), t));
  return `M${out.join(' L')} L${back.join(' L')} Z`;
}

/** The angle at which a field's crack runs, a fixed spread of the twelve fields around the tree. */
export function crackAngle(fieldIndex: number): number {
  return ((fieldIndex * 30 + 15 + (fieldIndex % 2) * 7) * Math.PI) / 180;
}

/** Where a point at `radius` and angle `theta` sits (the page uses it for labels). */
export function at(radius: number, theta: number): { x: number; y: number } {
  return { x: Math.sin(theta) * radius, y: -Math.cos(theta) * radius };
}
