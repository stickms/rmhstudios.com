/**
 * The geometry of the Carceri plate (the landing hero): a run of voussoired portals receding to one vanishing
 * point, a central flight of stairs climbing between them, a flying stair, a gallery and hanging chains. Pure
 * functions that return SVG path data in a 1600 x 1000 view box, so the drawing is deterministic and testable and
 * the component only lays it out.
 *
 * Perspective is a single scale about the vanishing point: a point P at depth z projects to VP + (P - VP) / z.
 */

export const VIEW_W = 1600;
export const VIEW_H = 1000;
export const VP = { x: 800, y: 400 } as const;

/** Depths of the receding portals, nearest first (z = 1 is the picture plane). */
export const PORTAL_DEPTHS = [1, 1.45, 2.05, 2.85, 3.9, 5.3, 7.2] as const;

/** Depth and height of each tread of the central flight. */
export const STAIR_STEPS = 14;
const STAIR_Z0 = 1.04;
const STAIR_DZ = 0.085;
const RISER = 52;
const STAIR_HALF = 290;

type Pt = readonly [number, number];

/** Projects a world point at depth z. */
export function project(x: number, y: number, z: number): Pt {
  const s = 1 / z;
  return [round(VP.x + (x - VP.x) * s), round(VP.y + (y - VP.y) * s)];
}

function round(n: number): number {
  return Math.round(n * 10) / 10;
}

const M = (p: Pt) => `M${p[0]} ${p[1]}`;
const L = (p: Pt) => `L${p[0]} ${p[1]}`;

/** A semicircular arc of world radius r about (800, spring) at depth z, as an SVG arc from left to right. */
function arc(r: number, spring: number, z: number): string {
  const a = project(VP.x - r, spring, z);
  const b = project(VP.x + r, spring, z);
  const pr = round(r / z);
  return `${M(a)}A${pr} ${pr} 0 0 1 ${b[0]} ${b[1]}`;
}

const SPRING = 330;
const R_IN = 470;
const R_OUT = 680;
const FLOOR = 1000;

export interface Portal {
  /** Pier edges, the two arcs and the impost blocks. */
  frame: string;
  /** Radial joints between the arcs (the voussoirs) and the keystone. */
  voussoirs: string;
  /** The pier faces, closed, for hatching. */
  piers: string;
}

export function portal(z: number): Portal {
  const p = (x: number, y: number) => project(x, y, z);
  const frame = [
    // Inner pier edges and outer pier edges.
    M(p(VP.x - R_IN, FLOOR)) + L(p(VP.x - R_IN, SPRING)),
    M(p(VP.x + R_IN, FLOOR)) + L(p(VP.x + R_IN, SPRING)),
    M(p(VP.x - R_OUT, FLOOR)) + L(p(VP.x - R_OUT, SPRING)),
    M(p(VP.x + R_OUT, FLOOR)) + L(p(VP.x + R_OUT, SPRING)),
    // Imposts.
    M(p(VP.x - R_OUT - 20, SPRING)) + L(p(VP.x - R_IN + 20, SPRING)),
    M(p(VP.x + R_IN - 20, SPRING)) + L(p(VP.x + R_OUT + 20, SPRING)),
    M(p(VP.x - R_OUT - 20, SPRING + 26)) + L(p(VP.x - R_IN + 20, SPRING + 26)),
    M(p(VP.x + R_IN - 20, SPRING + 26)) + L(p(VP.x + R_OUT + 20, SPRING + 26)),
    arc(R_IN, SPRING, z),
    arc(R_OUT, SPRING, z),
  ].join('');

  const joints: string[] = [];
  const n = 13;
  for (let i = 1; i < n; i++) {
    const t = Math.PI - (Math.PI * i) / n;
    const a = project(VP.x + Math.cos(t) * R_IN, SPRING - Math.sin(t) * R_IN, z);
    const b = project(VP.x + Math.cos(t) * R_OUT, SPRING - Math.sin(t) * R_OUT, z);
    joints.push(M(a) + L(b));
  }
  // Keystone: a wedge proud of the arch at the crown.
  const k1 = p(VP.x - 44, SPRING - R_IN + 6);
  const k2 = p(VP.x + 44, SPRING - R_IN + 6);
  const k3 = p(VP.x + 64, SPRING - R_OUT - 30);
  const k4 = p(VP.x - 64, SPRING - R_OUT - 30);
  joints.push(`${M(k1)}${L(k2)}${L(k3)}${L(k4)}Z`);

  const piers = [
    `${M(p(VP.x - R_OUT, FLOOR))}${L(p(VP.x - R_OUT, SPRING + 26))}${L(p(VP.x - R_IN, SPRING + 26))}${L(p(VP.x - R_IN, FLOOR))}Z`,
    `${M(p(VP.x + R_IN, FLOOR))}${L(p(VP.x + R_IN, SPRING + 26))}${L(p(VP.x + R_OUT, SPRING + 26))}${L(p(VP.x + R_OUT, FLOOR))}Z`,
  ].join('');

  return { frame, voussoirs: joints.join(''), piers };
}

/** The vault band between two consecutive portals' inner arches, closed, for hatching (the intrados in shadow). */
export function vaultBand(zNear: number, zFar: number): string {
  const bFar = project(VP.x + R_IN, SPRING, zFar);
  const aFar = project(VP.x - R_IN, SPRING, zFar);
  const rFar = round(R_IN / zFar);
  return `${arc(R_IN, SPRING, zNear)}${L(bFar)}A${rFar} ${rFar} 0 0 0 ${aFar[0]} ${aFar[1]}Z`;
}

/** Orthogonals: the floor edges and imposts running back to the vanishing point between the nearest and farthest portal. */
export function orthogonals(): string {
  const zA = PORTAL_DEPTHS[0];
  const zB = PORTAL_DEPTHS[PORTAL_DEPTHS.length - 1];
  const lines: Array<[number, number]> = [
    [VP.x - R_IN, FLOOR],
    [VP.x + R_IN, FLOOR],
    [VP.x - R_IN, SPRING],
    [VP.x + R_IN, SPRING],
  ];
  return lines.map(([x, y]) => M(project(x, y, zA)) + L(project(x, y, zB))).join('');
}

export interface Stair {
  /** Tread nosings and riser feet, as horizontal lines. */
  treads: string;
  /** The riser faces, closed, for hatching. */
  risers: string;
  /** Strings and handrails with their balusters. */
  rails: string;
  /** Where each tread's nosing meets the left string, for the rung numerals. */
  nosings: Pt[];
}

export function stair(): Stair {
  const treads: string[] = [];
  const risers: string[] = [];
  const nosings: Pt[] = [];
  const left: Pt[] = [];
  const right: Pt[] = [];
  const railL: Pt[] = [];
  const railR: Pt[] = [];
  const balusters: string[] = [];
  for (let i = 0; i < STAIR_STEPS; i++) {
    const z = STAIR_Z0 + i * STAIR_DZ;
    const yFoot = FLOOR - i * RISER;
    const yTop = yFoot - RISER;
    const a = project(VP.x - STAIR_HALF, yFoot, z);
    const b = project(VP.x + STAIR_HALF, yFoot, z);
    const c = project(VP.x + STAIR_HALF, yTop, z);
    const d = project(VP.x - STAIR_HALF, yTop, z);
    risers.push(`${M(a)}${L(b)}${L(c)}${L(d)}Z`);
    treads.push(M(d) + L(c));
    nosings.push(d);
    left.push(a, d);
    right.push(b, c);
    const rl = project(VP.x - STAIR_HALF, yTop - 120, z);
    const rr = project(VP.x + STAIR_HALF, yTop - 120, z);
    railL.push(rl);
    railR.push(rr);
    balusters.push(M(d) + L(rl), M(c) + L(rr));
  }
  const poly = (pts: Pt[]) => pts.map((p, i) => (i === 0 ? M(p) : L(p))).join('');
  return {
    treads: treads.join(''),
    risers: risers.join(''),
    rails: [poly(left), poly(right), poly(railL), poly(railR), balusters.join('')].join(''),
    nosings,
  };
}

/** The gallery that crosses the vault at the head of the flight: deck, balustrade and its piers. */
export function gallery(): string {
  const z = STAIR_Z0 + STAIR_STEPS * STAIR_DZ;
  const y = FLOOR - STAIR_STEPS * RISER;
  const x0 = VP.x - R_IN;
  const x1 = VP.x + R_IN;
  const parts = [
    M(project(x0, y, z)) + L(project(x1, y, z)),
    M(project(x0, y + 34, z)) + L(project(x1, y + 34, z)),
    M(project(x0, y - 110, z)) + L(project(x1, y - 110, z)),
  ];
  for (let i = 0; i <= 24; i++) {
    const x = x0 + ((x1 - x0) * i) / 24;
    parts.push(M(project(x, y, z)) + L(project(x, y - 110, z)));
  }
  return parts.join('');
}

/** A flying stair: a zigzag of treads with its soffit, from `from` climbing `steps` treads of (dx, dy). */
export function flyingStair(
  from: Pt,
  steps: number,
  dx: number,
  dy: number,
  depth = 40,
): { treads: string; soffit: string } {
  let d = M(from);
  let [x, y] = from;
  for (let i = 0; i < steps; i++) {
    y += dy;
    d += `L${round(x)} ${round(y)}`;
    x += dx;
    d += `L${round(x)} ${round(y)}`;
  }
  const end: Pt = [round(x), round(y)];
  const soffit = `${M(from)}${L(end)}L${end[0]} ${round(end[1] + depth)}L${from[0]} ${round(from[1] + depth)}Z`;
  return { treads: d, soffit };
}

/** A hanging chain as alternating links (an oval seen flat, then one edge-on) from (x, top) down `links` links. */
export function chain(x: number, top: number, links: number, size = 22): string {
  const parts: string[] = [];
  const r = round(size * 0.32);
  const run = round(size * 0.5);
  for (let i = 0; i < links; i++) {
    const y = round(top + i * size * 0.8);
    if (i % 2 === 0) {
      parts.push(`M${round(x - r)} ${round(y + r)}a${r} ${r} 0 0 1 ${2 * r} 0v${run}a${r} ${r} 0 0 1 ${-2 * r} 0z`);
    } else {
      parts.push(`M${x} ${y}v${round(size * 0.95)}`);
    }
  }
  return parts.join('');
}
