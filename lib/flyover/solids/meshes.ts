/**
 * The ten wireframe solids (Sprint 16, 16; REF-F29, E15): vertices and edges, each from a pure function, fitted to a unit
 * ball (the farthest vertex lies at radius 1, the centre of the box at the origin), at most `MAX_EDGES` edges each.
 * The reference's eight forms (torus, icosahedron, trefoil knot, sphere, Möbius strip, helix, saddle, tesseract) are
 * common geometry; the Klein bottle (an immersion) and the spine bead are this site's own. Pure and framework-free.
 *
 * A mesh is flat arrays (`verts` x, y, z per vertex; `edges` two vertex indices per edge) so a redraw rotates and
 * projects them without allocating. `surface` is set where the edges are the skeleton of a closed surface: the surface's
 * vertices and edges come first in the arrays, and its face count lets a test check the Euler characteristic.
 */

export const SOLID_IDS = [
  'torus',
  'icosahedron',
  'trefoil',
  'sphere',
  'mobius',
  'helix',
  'saddle',
  'tesseract',
  'klein',
  'bead',
] as const;
export type SolidId = (typeof SOLID_IDS)[number];

/** No mesh has more edges than this (one redraw strokes them all). */
export const MAX_EDGES = 400;

/** One dimension of a solid's drawing-sheet label: a symbol and its value (the number is formatted for the locale). */
export interface SolidDim {
  sym: string;
  value: number;
}

export interface Mesh {
  readonly id: SolidId;
  /** x, y, z per vertex, in the unit ball (y down, z toward the viewer once posed). */
  readonly verts: Float64Array;
  /** Two vertex indices per edge. */
  readonly edges: Uint16Array;
  readonly vertexCount: number;
  readonly edgeCount: number;
  /** The radius every vertex is within: 1. */
  readonly radius: 1;
  /** The skeleton of a closed surface at the start of the arrays, with its face count (V − E + F is its Euler number). */
  readonly surface?: { vertices: number; edges: number; faces: number; euler: number };
  /** The dimensions in the label ("R 1 · r 0.4"). */
  readonly dims: readonly SolidDim[];
}

interface Builder {
  verts: number[];
  edges: number[];
  seen: Set<number>;
}

const builder = (): Builder => ({ verts: [], edges: [], seen: new Set() });

function vertex(b: Builder, x: number, y: number, z: number): number {
  b.verts.push(x, y, z);
  return b.verts.length / 3 - 1;
}

function edge(b: Builder, i: number, j: number): void {
  if (i === j) return;
  const lo = Math.min(i, j);
  const hi = Math.max(i, j);
  const key = lo * 65536 + hi;
  if (b.seen.has(key)) return;
  b.seen.add(key);
  b.edges.push(lo, hi);
}

/** Centre the bounding box on the origin and scale so the farthest vertex is at radius 1. */
function fit(b: Builder): Float64Array {
  const v = b.verts;
  const lo = [Infinity, Infinity, Infinity];
  const hi = [-Infinity, -Infinity, -Infinity];
  for (let i = 0; i < v.length; i += 3) {
    for (let k = 0; k < 3; k += 1) {
      const c = v[i + k] as number;
      lo[k] = Math.min(lo[k] as number, c);
      hi[k] = Math.max(hi[k] as number, c);
    }
  }
  const mid = [0, 1, 2].map((k) => ((lo[k] as number) + (hi[k] as number)) / 2);
  let far = 0;
  for (let i = 0; i < v.length; i += 3) {
    far = Math.max(
      far,
      Math.hypot(
        (v[i] as number) - (mid[0] as number),
        (v[i + 1] as number) - (mid[1] as number),
        (v[i + 2] as number) - (mid[2] as number),
      ),
    );
  }
  const k = far > 0 ? 1 / far : 1;
  const out = new Float64Array(v.length);
  for (let i = 0; i < v.length; i += 3) {
    out[i] = ((v[i] as number) - (mid[0] as number)) * k;
    out[i + 1] = ((v[i + 1] as number) - (mid[1] as number)) * k;
    out[i + 2] = ((v[i + 2] as number) - (mid[2] as number)) * k;
  }
  return out;
}

function finish(
  id: SolidId,
  b: Builder,
  dims: readonly SolidDim[],
  surface?: { vertices: number; edges: number; faces: number },
): Mesh {
  const verts = fit(b);
  // Never carry a farthest vertex a hair past 1 through rounding.
  for (let i = 0; i < verts.length; i += 1) verts[i] = Math.max(-1, Math.min(1, verts[i] as number));
  const mesh: Mesh = {
    id,
    verts,
    edges: Uint16Array.from(b.edges),
    vertexCount: verts.length / 3,
    edgeCount: b.edges.length / 2,
    radius: 1,
    dims,
    ...(surface ? { surface: { ...surface, euler: surface.vertices - surface.edges + surface.faces } } : {}),
  };
  return mesh;
}

const TAU = Math.PI * 2;

/** A torus: `major` rings round the tube, `minor` vertices on each. R : r = 1 : 0.4. */
function torus(): Mesh {
  const b = builder();
  const M = 16;
  const N = 8;
  const R = 1;
  const r = 0.4;
  const at = (i: number, j: number): number => (i % M) * N + (j % N);
  for (let i = 0; i < M; i += 1) {
    const u = (i / M) * TAU;
    for (let j = 0; j < N; j += 1) {
      const v = (j / N) * TAU;
      vertex(b, (R + r * Math.cos(v)) * Math.cos(u), r * Math.sin(v), (R + r * Math.cos(v)) * Math.sin(u));
    }
  }
  for (let i = 0; i < M; i += 1) {
    for (let j = 0; j < N; j += 1) {
      edge(b, at(i, j), at(i, j + 1));
      edge(b, at(i, j), at(i + 1, j));
    }
  }
  return finish(
    'torus',
    b,
    [
      { sym: 'R', value: 1 },
      { sym: 'r', value: 0.4 },
    ],
    {
      vertices: M * N,
      edges: 2 * M * N,
      faces: M * N,
    },
  );
}

/** The icosahedron: 12 vertices, 30 edges, 20 faces. */
function icosahedron(): Mesh {
  const b = builder();
  const t = (1 + Math.sqrt(5)) / 2;
  const base: Array<[number, number, number]> = [
    [-1, t, 0],
    [1, t, 0],
    [-1, -t, 0],
    [1, -t, 0],
    [0, -1, t],
    [0, 1, t],
    [0, -1, -t],
    [0, 1, -t],
    [t, 0, -1],
    [t, 0, 1],
    [-t, 0, -1],
    [-t, 0, 1],
  ];
  for (const [x, y, z] of base) vertex(b, x, y, z);
  // Every pair at the minimum distance (2) is an edge.
  for (let i = 0; i < base.length; i += 1) {
    for (let j = i + 1; j < base.length; j += 1) {
      const p = base[i] as [number, number, number];
      const q = base[j] as [number, number, number];
      if (Math.abs(Math.hypot(p[0] - q[0], p[1] - q[1], p[2] - q[2]) - 2) < 1e-9) edge(b, i, j);
    }
  }
  return finish(
    'icosahedron',
    b,
    [
      { sym: 'V', value: 12 },
      { sym: 'E', value: 30 },
    ],
    {
      vertices: 12,
      edges: 30,
      faces: 20,
    },
  );
}

/** The (2, 3) torus knot, the trefoil, as one closed curve. */
function trefoil(): Mesh {
  const b = builder();
  const n = 120;
  const p = 2;
  const q = 3;
  for (let i = 0; i < n; i += 1) {
    const t = (i / n) * TAU;
    const r = Math.cos(q * t) + 2;
    vertex(b, r * Math.cos(p * t), r * Math.sin(p * t), -Math.sin(q * t));
  }
  for (let i = 0; i < n; i += 1) edge(b, i, (i + 1) % n);
  return finish('trefoil', b, [
    { sym: 'p', value: p },
    { sym: 'q', value: q },
  ]);
}

/** A sphere of 12 meridians and 5 parallels (poles on the y axis). */
function sphere(): Mesh {
  const b = builder();
  const meridians = 12;
  const parallels = 5;
  const top = vertex(b, 0, -1, 0);
  const rings: number[][] = [];
  for (let k = 1; k <= parallels; k += 1) {
    const phi = (k / (parallels + 1)) * Math.PI;
    const ring: number[] = [];
    for (let i = 0; i < meridians; i += 1) {
      const u = (i / meridians) * TAU;
      ring.push(vertex(b, Math.sin(phi) * Math.cos(u), -Math.cos(phi), Math.sin(phi) * Math.sin(u)));
    }
    rings.push(ring);
  }
  const bottom = vertex(b, 0, 1, 0);
  for (let i = 0; i < meridians; i += 1) {
    edge(b, top, rings[0]?.[i] as number);
    for (let k = 0; k + 1 < parallels; k += 1) edge(b, rings[k]?.[i] as number, rings[k + 1]?.[i] as number);
    edge(b, rings[parallels - 1]?.[i] as number, bottom);
  }
  for (const ring of rings)
    for (let i = 0; i < meridians; i += 1) edge(b, ring[i] as number, ring[(i + 1) % meridians] as number);
  const faces = meridians * (parallels - 1) + 2 * meridians;
  return finish('sphere', b, [{ sym: 'r', value: 1 }], {
    vertices: meridians * parallels + 2,
    edges: meridians * parallels + meridians * (parallels + 1),
    faces,
  });
}

/** A Möbius strip: three lines along a band of one half twist, rungs across it every second step. */
function mobius(): Mesh {
  const b = builder();
  const N = 48;
  const K = 3;
  const half = 0.35;
  const at = (i: number, k: number): number => i * K + k;
  for (let i = 0; i < N; i += 1) {
    const u = (i / N) * TAU;
    for (let k = 0; k < K; k += 1) {
      const s = (k / (K - 1) - 0.5) * 2 * half;
      const r = 1 + s * Math.cos(u / 2);
      vertex(b, r * Math.cos(u), s * Math.sin(u / 2), r * Math.sin(u));
    }
  }
  for (let i = 0; i < N; i += 1) {
    const next = (i + 1) % N;
    // Past the seam the band has turned half way: line k meets line K − 1 − k.
    for (let k = 0; k < K; k += 1) edge(b, at(i, k), at(next, next === 0 ? K - 1 - k : k));
    if (i % 2 === 0) for (let k = 0; k + 1 < K; k += 1) edge(b, at(i, k), at(i, k + 1));
  }
  return finish('mobius', b, [
    { sym: 'R', value: 1 },
    { sym: 'w', value: 0.7 },
  ]);
}

/** A double helix: two strands three turns tall, a rung every third step. */
function helix(): Mesh {
  const b = builder();
  const turns = 3;
  const per = 24;
  const n = turns * per + 1;
  const radius = 0.5;
  const strand = (phase: number): number[] => {
    const out: number[] = [];
    for (let i = 0; i < n; i += 1) {
      const a = (i / per) * TAU + phase;
      out.push(vertex(b, radius * Math.cos(a), (i / (n - 1) - 0.5) * 1.8, radius * Math.sin(a)));
    }
    return out;
  };
  const one = strand(0);
  const two = strand(Math.PI);
  for (let i = 0; i + 1 < n; i += 1) {
    edge(b, one[i] as number, one[i + 1] as number);
    edge(b, two[i] as number, two[i + 1] as number);
  }
  for (let i = 0; i < n; i += 3) edge(b, one[i] as number, two[i] as number);
  return finish('helix', b, [
    { sym: 'r', value: 0.5 },
    { sym: 'n', value: turns },
  ]);
}

/** A hyperbolic paraboloid, z = x² − y², over a 9 × 9 grid. */
function saddle(): Mesh {
  const b = builder();
  const n = 9;
  const reach = 0.62;
  for (let i = 0; i < n; i += 1) {
    const x = (i / (n - 1) - 0.5) * 2 * reach;
    for (let j = 0; j < n; j += 1) {
      const y = (j / (n - 1) - 0.5) * 2 * reach;
      vertex(b, x, x * x - y * y, y);
    }
  }
  for (let i = 0; i < n; i += 1) {
    for (let j = 0; j < n; j += 1) {
      if (j + 1 < n) edge(b, i * n + j, i * n + j + 1);
      if (i + 1 < n) edge(b, i * n + j, (i + 1) * n + j);
    }
  }
  return finish('saddle', b, [
    { sym: 'a', value: 1 },
    { sym: 'b', value: 1 },
  ]);
}

/** A tesseract as a cube within a cube (its perspective projection into three dimensions): 16 vertices, 32 edges. */
function tesseract(): Mesh {
  const b = builder();
  const outer: number[] = [];
  const inner: number[] = [];
  for (let m = 0; m < 8; m += 1) {
    const x = m & 1 ? 1 : -1;
    const y = m & 2 ? 1 : -1;
    const z = m & 4 ? 1 : -1;
    outer.push(vertex(b, x, y, z));
  }
  for (let m = 0; m < 8; m += 1) {
    const x = m & 1 ? 1 : -1;
    const y = m & 2 ? 1 : -1;
    const z = m & 4 ? 1 : -1;
    inner.push(vertex(b, x * 0.5, y * 0.5, z * 0.5));
  }
  for (let m = 0; m < 8; m += 1) {
    for (const bit of [1, 2, 4]) {
      if (!(m & bit)) {
        edge(b, outer[m] as number, outer[m | bit] as number);
        edge(b, inner[m] as number, inner[m | bit] as number);
      }
    }
    edge(b, outer[m] as number, inner[m] as number);
  }
  return finish('tesseract', b, [
    { sym: 'V', value: 16 },
    { sym: 'E', value: 32 },
  ]);
}

/** A Klein bottle (the figure-eight immersion): 18 × 10 vertices; past the seam the tube has turned over. */
function klein(): Mesh {
  const b = builder();
  const N = 18;
  const M = 10;
  const a = 2;
  const at = (i: number, j: number): number => i * M + j;
  for (let i = 0; i < N; i += 1) {
    const u = (i / N) * TAU;
    for (let j = 0; j < M; j += 1) {
      const v = (j / M) * TAU;
      const r = a + Math.cos(u / 2) * Math.sin(v) - Math.sin(u / 2) * Math.sin(2 * v);
      vertex(b, r * Math.cos(u), Math.sin(u / 2) * Math.sin(v) + Math.cos(u / 2) * Math.sin(2 * v), r * Math.sin(u));
    }
  }
  for (let i = 0; i < N; i += 1) {
    const next = (i + 1) % N;
    for (let j = 0; j < M; j += 1) {
      edge(b, at(i, j), at(i, (j + 1) % M));
      // The seam reverses the tube: v → −v.
      edge(b, at(i, j), at(next, next === 0 ? (M - j) % M : j));
    }
  }
  return finish('klein', b, [{ sym: 'a', value: a }]);
}

/** The spine bead: a sphere of 24 meridians threaded on a vertical line, the spine's dot made solid. */
function bead(): Mesh {
  const b = builder();
  const meridians = 24;
  const parallels = 5;
  const r = 0.8;
  const top = vertex(b, 0, -r, 0);
  const rings: number[][] = [];
  for (let k = 1; k <= parallels; k += 1) {
    const phi = (k / (parallels + 1)) * Math.PI;
    const ring: number[] = [];
    for (let i = 0; i < meridians; i += 1) {
      const u = (i / meridians) * TAU;
      ring.push(vertex(b, r * Math.sin(phi) * Math.cos(u), -r * Math.cos(phi), r * Math.sin(phi) * Math.sin(u)));
    }
    rings.push(ring);
  }
  const bottom = vertex(b, 0, r, 0);
  const surfaceVertices = b.verts.length / 3;
  for (let i = 0; i < meridians; i += 1) {
    edge(b, top, rings[0]?.[i] as number);
    for (let k = 0; k + 1 < parallels; k += 1) edge(b, rings[k]?.[i] as number, rings[k + 1]?.[i] as number);
    edge(b, rings[parallels - 1]?.[i] as number, bottom);
  }
  for (const ring of rings)
    for (let i = 0; i < meridians; i += 1) edge(b, ring[i] as number, ring[(i + 1) % meridians] as number);
  const surfaceEdges = b.edges.length / 2;
  // The thread, through both poles.
  const above = vertex(b, 0, -1, 0);
  const below = vertex(b, 0, 1, 0);
  edge(b, above, top);
  edge(b, bottom, below);
  return finish('bead', b, [{ sym: 'n', value: meridians }], {
    vertices: surfaceVertices,
    edges: surfaceEdges,
    faces: meridians * (parallels - 1) + 2 * meridians,
  });
}

const MAKERS: Record<SolidId, () => Mesh> = {
  torus,
  icosahedron,
  trefoil,
  sphere,
  mobius,
  helix,
  saddle,
  tesseract,
  klein,
  bead,
};

const cache = new Map<SolidId, Mesh>();

/** The mesh of a solid (made once). */
export function meshFor(id: SolidId): Mesh {
  let mesh = cache.get(id);
  if (!mesh) {
    mesh = MAKERS[id]();
    cache.set(id, mesh);
  }
  return mesh;
}

/** The solid the `k`-th slot of a surface carries: the ten in turn. */
export function solidAt(index: number): SolidId {
  const n = SOLID_IDS.length;
  return SOLID_IDS[((index % n) + n) % n] as SolidId;
}
