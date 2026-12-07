/**
 * The citation river of one paper (its page's figure): every paper that cites
 * it is a ribbon one unit thick, flowing left to right through the three gates
 * of the r-index. A ribbon that shares an author is cut at the first gate
 * (`self`), one from work nobody built on at the second (`dead`), and a
 * ribbon from another field doubles in width at the third (`carried`). What
 * reaches the bar at the right is the paper's resonance, to the unit.
 *
 * Ribbons are sorted carried, live, dead, self, so the survivors stay together
 * at the top and the cut ones peel off downward: nothing crosses. Pure
 * geometry; the verdicts come from `classifyCitation` (r-index.ts).
 */
import type { CitationKind } from './r-index';

export const RIVER_WIDTH = 760;
export const RIVER_TOP = 58;
const GATE_X = { independent: 250, live: 430, carried: 600 } as const;
const END_X = 690;
const ORDER: readonly CitationKind[] = ['carried', 'live', 'dead', 'self'];

export interface RiverInput {
  id: string;
  kind: CitationKind;
}

export interface RiverRibbon {
  id: string;
  kind: CitationKind;
  /** Outline of the ribbon. */
  d: string;
  /** Where the ribbon ends: a gate that cut it, or the bar. */
  endX: number;
  /** Vertical centre at its end. */
  endY: number;
  /** Thickness at its end, for the cap. */
  endH: number;
  cut: 'independent' | 'live' | null;
}

export interface River {
  width: number;
  height: number;
  unit: number;
  gates: { key: 'independent' | 'live' | 'carried'; x: number }[];
  ribbons: RiverRibbon[];
  bar: { x: number; y: number; h: number; w: number };
  score: number;
}

interface Waypoint {
  x: number;
  top: number;
  th: number;
}

const r1 = (n: number) => Math.round(n * 10) / 10;

/** A smooth band through waypoints with horizontal tangents at each. */
function band(points: readonly Waypoint[]): string {
  const first = points[0];
  if (!first) return '';
  let top = `M${r1(first.x)} ${r1(first.top)}`;
  let bottom = '';
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1] as Waypoint;
    const b = points[i] as Waypoint;
    const mx = (a.x + b.x) / 2;
    top += `C${r1(mx)} ${r1(a.top)} ${r1(mx)} ${r1(b.top)} ${r1(b.x)} ${r1(b.top)}`;
  }
  const last = points[points.length - 1] as Waypoint;
  bottom += `L${r1(last.x)} ${r1(last.top + last.th)}`;
  for (let i = points.length - 1; i > 0; i--) {
    const a = points[i] as Waypoint;
    const b = points[i - 1] as Waypoint;
    const mx = (a.x + b.x) / 2;
    bottom += `C${r1(mx)} ${r1(a.top + a.th)} ${r1(mx)} ${r1(b.top + b.th)} ${r1(b.x)} ${r1(b.top + b.th)}`;
  }
  return `${top}${bottom}Z`;
}

export function buildRiver(citing: readonly RiverInput[]): River {
  const sorted = [...citing].sort((a, b) => ORDER.indexOf(a.kind) - ORDER.indexOf(b.kind));
  const n = sorted.length;
  const carriedN = sorted.filter((c) => c.kind === 'carried').length;
  const liveN = sorted.filter((c) => c.kind === 'live').length;
  const score = liveN + carriedN * 2;
  const unit = Math.max(5, Math.min(14, Math.floor(190 / Math.max(n, score, 1))));
  const gap = Math.max(2, Math.round(unit / 4));
  const slot = unit + gap;
  const wide = unit * 2 + gap;

  let carriedSeen = 0;
  let liveSeen = 0;
  const ribbons: RiverRibbon[] = sorted.map((c, k) => {
    const top0 = RIVER_TOP + k * slot;
    const start: Waypoint = { x: 0, top: top0, th: unit };
    if (c.kind === 'self' || c.kind === 'dead') {
      const x = c.kind === 'self' ? GATE_X.independent : GATE_X.live;
      const drift = c.kind === 'self' ? 9 : 5;
      return {
        id: c.id,
        kind: c.kind,
        d: band([start, { x: x - 36, top: top0, th: unit }, { x, top: top0 + drift, th: unit }]),
        endX: x,
        endY: top0 + drift + unit / 2,
        endH: unit,
        cut: c.kind === 'self' ? 'independent' : 'live',
      };
    }
    const mid: Waypoint = { x: GATE_X.live + 40, top: top0, th: unit };
    let end: Waypoint;
    if (c.kind === 'carried') {
      end = { x: END_X, top: RIVER_TOP + carriedSeen * (wide + gap), th: wide };
      carriedSeen++;
    } else {
      end = { x: END_X, top: RIVER_TOP + carriedN * (wide + gap) + liveSeen * slot, th: unit };
      liveSeen++;
    }
    const turn: Waypoint = { x: GATE_X.carried, top: end.top, th: end.th };
    return {
      id: c.id,
      kind: c.kind,
      d: band([start, mid, turn, end]),
      endX: END_X,
      endY: end.top + end.th / 2,
      endH: end.th,
      cut: null,
    };
  });

  const barH = carriedN * (wide + gap) + liveN * slot;
  const heightA = n * slot;
  const height = RIVER_TOP + Math.max(heightA, barH, 24) + 36;
  return {
    width: RIVER_WIDTH,
    height,
    unit,
    gates: [
      { key: 'independent', x: GATE_X.independent },
      { key: 'live', x: GATE_X.live },
      { key: 'carried', x: GATE_X.carried },
    ],
    ribbons,
    bar: { x: END_X, y: RIVER_TOP, h: Math.max(barH - gap, 0), w: 9 },
    score,
  };
}
