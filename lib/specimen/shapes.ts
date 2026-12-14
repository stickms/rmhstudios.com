/**
 * THE SPECIMEN'S FORMS (components/shell/MarginSpecimen.tsx). Each form is the same number of points on a solid, a
 * surface or a set of edges, fitted inside the unit sphere, so any form can flow into any other point for point. Pure
 * and deterministic: the same form is the same points on the server, in a test and in every browser.
 */

export const SPECIMEN_POINTS = 640;

export const SHAPE_IDS = [
  'sphere',
  'torus',
  'knot',
  'cube',
  'helix',
  'icosahedron',
  'octahedron',
  'spiral',
  'stack',
  'hyperboloid',
  'mobius',
  'wave',
  'rings',
] as const;
export type ShapeId = (typeof SHAPE_IDS)[number];

const TAU = Math.PI * 2;
const GOLDEN = Math.PI * (3 - Math.sqrt(5));

/** A small deterministic noise in [-1, 1], for a little life in the spiral's thickness. */
function hash(i: number): number {
  const s = Math.sin(i * 127.1 + 311.7) * 43758.5453;
  return (s - Math.floor(s)) * 2 - 1;
}

type Gen = (i: number, n: number) => [number, number, number];

/** Points along the edges of a polyhedron, spread evenly over its edges. */
function edges(vertices: readonly (readonly [number, number, number])[], pairs: readonly (readonly [number, number])[]): Gen {
  return (i, n) => {
    const e = pairs[i % pairs.length]!;
    const per = Math.ceil(n / pairs.length);
    const s = (Math.floor(i / pairs.length) + 0.5) / per;
    const a = vertices[e[0]]!;
    const b = vertices[e[1]]!;
    return [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s, a[2] + (b[2] - a[2]) * s];
  };
}

const PHI = (1 + Math.sqrt(5)) / 2;
const ICO_V = [
  [-1, PHI, 0],
  [1, PHI, 0],
  [-1, -PHI, 0],
  [1, -PHI, 0],
  [0, -1, PHI],
  [0, 1, PHI],
  [0, -1, -PHI],
  [0, 1, -PHI],
  [PHI, 0, -1],
  [PHI, 0, 1],
  [-PHI, 0, -1],
  [-PHI, 0, 1],
] as const;
/** The icosahedron's 30 edges: every pair of vertices at the edge length (2). */
const ICO_E: [number, number][] = [];
for (let a = 0; a < ICO_V.length; a++) {
  for (let b = a + 1; b < ICO_V.length; b++) {
    const d = Math.hypot(ICO_V[a]![0] - ICO_V[b]![0], ICO_V[a]![1] - ICO_V[b]![1], ICO_V[a]![2] - ICO_V[b]![2]);
    if (Math.abs(d - 2) < 1e-6) ICO_E.push([a, b]);
  }
}
const OCT_V = [
  [1, 0, 0],
  [-1, 0, 0],
  [0, 1, 0],
  [0, -1, 0],
  [0, 0, 1],
  [0, 0, -1],
] as const;
const OCT_E: [number, number][] = [];
for (let a = 0; a < OCT_V.length; a++) {
  for (let b = a + 1; b < OCT_V.length; b++) if (a >> 1 !== b >> 1) OCT_E.push([a, b]);
}

const GENERATORS: Record<ShapeId, Gen> = {
  // The globe's own body: an even Fibonacci sphere.
  sphere: (i, n) => {
    const y = 1 - ((i + 0.5) / n) * 2;
    const r = Math.sqrt(1 - y * y);
    const a = i * GOLDEN;
    return [Math.cos(a) * r, y, Math.sin(a) * r];
  },
  torus: (i, n) => {
    const rows = 16;
    const cols = Math.ceil(n / rows);
    const u = ((i % cols) / cols) * TAU;
    const v = (Math.floor(i / cols) / rows) * TAU + (i % 2) * 0.2;
    const R = 0.68;
    const r = 0.3;
    return [(R + r * Math.cos(v)) * Math.cos(u), r * Math.sin(v), (R + r * Math.cos(v)) * Math.sin(u)];
  },
  // A (2,3) torus knot, drawn as a thin tube.
  knot: (i, n) => {
    const t = (i / n) * TAU;
    const phi = i * 2.4;
    const k = 2 + Math.cos(3 * t);
    const x = k * Math.cos(2 * t);
    const z = k * Math.sin(2 * t);
    const y = Math.sin(3 * t);
    const rl = Math.hypot(x, z) || 1;
    const tube = 0.32;
    return [
      (x + (x / rl) * Math.cos(phi) * tube) / 3.2,
      (y + Math.sin(phi) * tube) / 3.2 + 0,
      (z + (z / rl) * Math.cos(phi) * tube) / 3.2,
    ];
  },
  // A lattice over the six faces.
  cube: (i, n) => {
    const face = i % 6;
    const side = Math.ceil(Math.sqrt(n / 6));
    const k = Math.floor(i / 6);
    const a = ((k % side) / (side - 1)) * 2 - 1;
    const b = (Math.floor(k / side) / (side - 1)) * 2 - 1;
    const s = 0.6;
    const sign = face % 2 ? -1 : 1;
    if (face < 2) return [sign * s, a * s, b * s];
    if (face < 4) return [a * s, sign * s, b * s];
    return [a * s, b * s, sign * s];
  },
  // Two strands and their rungs.
  helix: (i, n) => {
    const rung = i % 9 === 0;
    const t = i / n;
    const a = t * TAU * 2.5;
    const y = t * 1.9 - 0.95;
    if (rung) {
      const s = hash(i) * 0.5 + 0.5;
      const x0 = Math.cos(a) * 0.45;
      const z0 = Math.sin(a) * 0.45;
      return [x0 + (-x0 - x0) * s, y, z0 + (-z0 - z0) * s];
    }
    const strand = i % 2 ? Math.PI : 0;
    return [Math.cos(a + strand) * 0.45, y, Math.sin(a + strand) * 0.45];
  },
  icosahedron: edges(ICO_V, ICO_E),
  octahedron: edges(OCT_V, OCT_E),
  // Three arms wound round a bright core.
  spiral: (i, n) => {
    const arm = i % 3;
    const t = Math.floor(i / 3) / (n / 3);
    const r = Math.sqrt(t) * 0.95;
    const a = (arm / 3) * TAU + r * 5.2 + hash(i) * 0.18;
    return [Math.cos(a) * r, hash(i + 7) * 0.06 * (1 - r), Math.sin(a) * r];
  },
  // Rings stacked like pages.
  stack: (i, n) => {
    const rings = 7;
    const k = i % rings;
    const a = (Math.floor(i / rings) / Math.ceil(n / rings)) * TAU;
    const y = (k / (rings - 1)) * 1.4 - 0.7;
    const r = 0.72 - Math.abs(y) * 0.18;
    return [Math.cos(a) * r, y, Math.sin(a) * r];
  },
  // A hyperboloid of one sheet: straight lines that make a curve.
  hyperboloid: (i, n) => {
    const lines = 32;
    const line = i % lines;
    const s = (Math.floor(i / lines) / (Math.ceil(n / lines) - 1)) * 2 - 1;
    const a = (line / lines) * TAU + (line % 2 ? 1 : -1) * 1.1 * s;
    const r = 0.38 * Math.sqrt(1 + (s / 0.55) ** 2) * 0.62;
    return [Math.cos(a) * r, s * 0.9, Math.sin(a) * r];
  },
  mobius: (i, n) => {
    const across = 8;
    const u = (Math.floor(i / across) / Math.ceil(n / across)) * TAU;
    const v = ((i % across) / (across - 1)) * 0.7 - 0.35;
    const k = 1 + v * Math.cos(u / 2);
    return [k * Math.cos(u) * 0.72, v * Math.sin(u / 2) * 0.72, k * Math.sin(u) * 0.72];
  },
  // A rippled sheet.
  wave: (i, n) => {
    const side = Math.ceil(Math.sqrt(n));
    const a = ((i % side) / (side - 1)) * 2 - 1;
    const b = (Math.floor(i / side) / (side - 1)) * 2 - 1;
    return [a * 0.78, Math.sin(a * 3.2) * Math.cos(b * 3.2) * 0.2, b * 0.78];
  },
  // Two rings through each other, as two people in a conversation.
  rings: (i, n) => {
    const second = i % 2;
    const a = (Math.floor(i / 2) / Math.ceil(n / 2)) * TAU;
    const tube = (i % 6 < 2 ? 1 : -1) * 0.04;
    const r = 0.5 + tube;
    return second
      ? [0.26 + Math.cos(a) * r, 0, Math.sin(a) * r]
      : [-0.26 + Math.cos(a) * r, Math.sin(a) * r, 0];
  },
};

const cache = new Map<ShapeId, Float32Array>();

/** The form's points, `xyz` interleaved, inside the unit sphere. Memoized; do not write into the result. */
export function shapePoints(id: ShapeId, n = SPECIMEN_POINTS): Float32Array {
  if (n === SPECIMEN_POINTS) {
    const hit = cache.get(id);
    if (hit) return hit;
  }
  const out = new Float32Array(n * 3);
  const gen = GENERATORS[id];
  let max = 0;
  for (let i = 0; i < n; i++) {
    const [x, y, z] = gen(i, n);
    out[i * 3] = x;
    out[i * 3 + 1] = y;
    out[i * 3 + 2] = z;
    max = Math.max(max, Math.hypot(x, y, z));
  }
  if (max > 0) for (let i = 0; i < out.length; i++) out[i]! /= max;
  if (n === SPECIMEN_POINTS) cache.set(id, out);
  return out;
}

/** The form after `id`, round the list: what a press on the specimen turns it into. */
export function nextShape(id: ShapeId): ShapeId {
  return SHAPE_IDS[(SHAPE_IDS.indexOf(id) + 1) % SHAPE_IDS.length]!;
}

/** Each place's form, by the path's first segment; anywhere else takes a form from the path, so it is stable. */
const PLACE_SHAPES: Readonly<Record<string, ShapeId>> = {
  '': 'sphere',
  explore: 'torus',
  create: 'icosahedron',
  games: 'cube',
  news: 'wave',
  library: 'stack',
  communities: 'helix',
  store: 'octahedron',
  predictions: 'hyperboloid',
  exchange: 'spiral',
  developer: 'knot',
  services: 'mobius',
  ventures: 'spiral',
  messages: 'rings',
  inbox: 'rings',
  notifications: 'rings',
  u: 'sphere',
  settings: 'cube',
  blog: 'wave',
};

export function shapeForPath(pathname: string): ShapeId {
  const first = pathname.split('/').filter(Boolean)[0] ?? '';
  const known = PLACE_SHAPES[first];
  if (known) return known;
  let h = 0;
  for (const c of first) h = (h * 31 + c.charCodeAt(0)) >>> 0;
  return SHAPE_IDS[h % SHAPE_IDS.length]!;
}
