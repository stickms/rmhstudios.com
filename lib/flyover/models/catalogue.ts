/**
 * The wireframe models (Sprint 16, 18; REF-F33, E19): eight original line drawings of the things RMH Studios is made of,
 * each a pure function of its own dimensions in metres. A model is a list of 3D line segments (x to the right, y up from
 * the floor, z toward the viewer; centred on x and z, standing on y = 0) and the parts that move: a pendulum swings
 * about a horizontal axis through its pivot, a knockable part tips about one, a spinning part turns about the vertical
 * axis through its pivot. Nothing here is imported or traced: every segment is built from the numbers below.
 *
 * No DOM, no canvas and no clock: the family projects, draws and moves what this module describes.
 */

/** x0, y0, z0, x1, y1, z1 in metres. */
export type Seg = readonly [number, number, number, number, number, number];
export type V3 = readonly [number, number, number];

export type PartKind = 'pendulum' | 'knock' | 'spin';

export interface ModelPart {
  id: string;
  kind: PartKind;
  /** The point the part turns about, metres. A pendulum and a knockable part turn about the z axis through it. */
  pivot: V3;
  /** The part's segments at rest, in the model's own coordinates. */
  segments: Seg[];
  /** Metres from the pivot to the part's centre of mass (a pendulum's length) or to its far end (a knockable's). */
  length: number;
}

export interface Model {
  id: ModelId;
  segments: Seg[];
  /** Width (x), height (y) and depth (z) in metres: every segment, parts at rest included, lies inside it. */
  size: { w: number; h: number; d: number };
  parts: ModelPart[];
}

export const MODEL_IDS = ['arcade', 'record', 'desk', 'bookshelf', 'camera', 'coatstand', 'kiosk', 'plant'] as const;
export type ModelId = (typeof MODEL_IDS)[number];

/** The most segments a model may have (FR-1). */
export const MAX_SEGMENTS = 600;

/** The sign on the kiosk reads the site's name: a name, not a sentence, so it is not translated. */
export const SITE_NAME = 'RMH Studios';

// ── The builder ─────────────────────────────────────────────────────────────────────────────────────────────────────

class Wire {
  readonly segs: Seg[] = [];

  line(a: V3, b: V3): this {
    this.segs.push([a[0], a[1], a[2], b[0], b[1], b[2]]);
    return this;
  }

  poly(points: readonly V3[], close = false): this {
    for (let i = 1; i < points.length; i += 1) this.line(points[i - 1] as V3, points[i] as V3);
    if (close && points.length > 2) this.line(points[points.length - 1] as V3, points[0] as V3);
    return this;
  }

  /** The twelve edges of an axis-aligned box. */
  box(x0: number, y0: number, z0: number, x1: number, y1: number, z1: number): this {
    const c = (x: number, y: number, z: number): V3 => [x, y, z];
    this.poly([c(x0, y0, z0), c(x1, y0, z0), c(x1, y0, z1), c(x0, y0, z1)], true);
    this.poly([c(x0, y1, z0), c(x1, y1, z0), c(x1, y1, z1), c(x0, y1, z1)], true);
    for (const [x, z] of [
      [x0, z0],
      [x1, z0],
      [x1, z1],
      [x0, z1],
    ] as const) {
      this.line(c(x, y0, z), c(x, y1, z));
    }
    return this;
  }

  /** A rectangle in a plane of constant z. */
  rectZ(x0: number, y0: number, x1: number, y1: number, z: number): this {
    return this.poly(
      [
        [x0, y0, z],
        [x1, y0, z],
        [x1, y1, z],
        [x0, y1, z],
      ],
      true,
    );
  }

  /** A rectangle in a plane of constant x. */
  rectX(y0: number, z0: number, y1: number, z1: number, x: number): this {
    return this.poly(
      [
        [x, y0, z0],
        [x, y1, z0],
        [x, y1, z1],
        [x, y0, z1],
      ],
      true,
    );
  }

  /** A circle of `n` chords about an axis through (cx, cy, cz), from angle `from` over `sweep` radians. */
  circle(
    cx: number,
    cy: number,
    cz: number,
    r: number,
    axis: 'x' | 'y' | 'z',
    n = 16,
    from = 0,
    sweep = 2 * Math.PI,
  ): this {
    const pts: V3[] = [];
    const full = Math.abs(sweep - 2 * Math.PI) < 1e-9;
    for (let i = 0; i < (full ? n : n + 1); i += 1) {
      const a = from + (sweep * i) / n;
      const u = Math.cos(a) * r;
      const v = Math.sin(a) * r;
      pts.push(axis === 'y' ? [cx + u, cy, cz + v] : axis === 'x' ? [cx, cy + u, cz + v] : [cx + u, cy + v, cz]);
    }
    return this.poly(pts, full);
  }

  add(other: Wire): this {
    this.segs.push(...other.segs);
    return this;
  }
}

/** A small deterministic generator for the books' sizes: the same shelf every time. */
function lcg(seed: number): () => number {
  let s = seed >>> 0;
  return () => {
    s = (Math.imul(s, 1664525) + 1013904223) >>> 0;
    return s / 4294967296;
  };
}

// ── The stroke letters of the kiosk's sign ──────────────────────────────────────────────────────────────────────────

/** Capital letters on a unit-high cell 0.66 wide (the letters of the site's name); each glyph is a few polylines. */
const GLYPH_W = 0.66;
const GLYPHS: Readonly<Record<string, ReadonlyArray<ReadonlyArray<readonly [number, number]>>>> = {
  R: [
    [
      [0, 0],
      [0, 1],
      [0.5, 1],
      [0.62, 0.9],
      [0.62, 0.62],
      [0.5, 0.52],
      [0, 0.52],
    ],
    [
      [0.3, 0.52],
      [0.66, 0],
    ],
  ],
  M: [
    [
      [0, 0],
      [0, 1],
      [0.33, 0.45],
      [0.66, 1],
      [0.66, 0],
    ],
  ],
  H: [
    [
      [0, 0],
      [0, 1],
    ],
    [
      [0.66, 0],
      [0.66, 1],
    ],
    [
      [0, 0.5],
      [0.66, 0.5],
    ],
  ],
  S: [
    [
      [0.66, 0.9],
      [0.56, 1],
      [0.1, 1],
      [0, 0.9],
      [0, 0.62],
      [0.1, 0.52],
      [0.56, 0.48],
      [0.66, 0.38],
      [0.66, 0.1],
      [0.56, 0],
      [0.1, 0],
      [0, 0.1],
    ],
  ],
  T: [
    [
      [0, 1],
      [0.66, 1],
    ],
    [
      [0.33, 1],
      [0.33, 0],
    ],
  ],
  U: [
    [
      [0, 1],
      [0, 0.1],
      [0.1, 0],
      [0.56, 0],
      [0.66, 0.1],
      [0.66, 1],
    ],
  ],
  D: [
    [
      [0, 0],
      [0, 1],
      [0.45, 1],
      [0.66, 0.8],
      [0.66, 0.2],
      [0.45, 0],
      [0, 0],
    ],
  ],
  I: [
    [
      [0.15, 1],
      [0.5, 1],
    ],
    [
      [0.33, 1],
      [0.33, 0],
    ],
    [
      [0.15, 0],
      [0.5, 0],
    ],
  ],
  O: [
    [
      [0.1, 0],
      [0, 0.1],
      [0, 0.9],
      [0.1, 1],
      [0.56, 1],
      [0.66, 0.9],
      [0.66, 0.1],
      [0.56, 0],
      [0.1, 0],
    ],
  ],
};

/** The width of a line of letters, metres, for letters `cap` high with the given gap between them. */
export function signWidth(text: string, cap: number, gap: number): number {
  let w = 0;
  let first = true;
  for (const ch of text.toUpperCase()) {
    if (!first) w += gap;
    first = false;
    w += ch === ' ' ? cap * 0.5 : GLYPH_W * cap * 0.75;
  }
  return w;
}

/** Letters drawn on a plane of constant z, centred on x = `cx`, their baseline at `y0`. */
function stroke(w: Wire, text: string, cx: number, y0: number, z: number, cap: number, gap: number): void {
  const sx = cap * 0.75;
  let x = cx - signWidth(text, cap, gap) / 2;
  for (const ch of text.toUpperCase()) {
    if (ch === ' ') {
      x += cap * 0.5 + gap;
      continue;
    }
    const glyph = GLYPHS[ch];
    if (glyph) {
      for (const run of glyph) {
        w.poly(run.map(([u, v]) => [x + u * sx, y0 + v * cap, z] as const));
      }
    }
    x += GLYPH_W * sx + gap;
  }
}

// ── 1. The arcade cabinet ───────────────────────────────────────────────────────────────────────────────────────────

function arcade(): Model {
  const W = 0.7;
  const H = 1.8;
  const D = 0.9;
  const hw = W / 2;
  const w = new Wire();
  // The side profile as (z, y); both sides, and an edge across at every corner.
  const side: ReadonlyArray<readonly [number, number]> = [
    [-0.45, 0],
    [0.32, 0],
    [0.32, 0.92],
    [0.45, 0.92],
    [0.45, 1.02],
    [0.3, 1.02],
    [0.22, 1.52],
    [0.3, 1.52],
    [0.3, 1.8],
    [-0.45, 1.8],
  ];
  for (const x of [-hw, hw])
    w.poly(
      side.map(([z, y]) => [x, y, z] as const),
      true,
    );
  for (const [z, y] of side) w.line([-hw, y, z], [hw, y, z]);
  // The screen: a grid on the slanted face between the deck and the marquee.
  const sz = (s: number): number => 0.3 - 0.08 * s;
  const sy = (s: number): number => 1.02 + 0.5 * s;
  const left = -0.26;
  const right = 0.26;
  for (let i = 0; i <= 6; i += 1) {
    const s = 0.08 + (0.84 * i) / 6;
    w.line([left, sy(s), sz(s)], [right, sy(s), sz(s)]);
  }
  for (let j = 0; j <= 8; j += 1) {
    const x = left + ((right - left) * j) / 8;
    w.line([x, sy(0.08), sz(0.08)], [x, sy(0.92), sz(0.92)]);
  }
  // The control deck: buttons, the stick's collar, a coin door under it, the marquee above the screen.
  for (const x of [0.05, 0.14, 0.23]) w.circle(x, 1.025, 0.38, 0.025, 'y', 10);
  w.circle(-0.14, 1.025, 0.38, 0.045, 'y', 12);
  w.rectZ(-0.12, 0.45, 0.12, 0.75, 0.32);
  w.rectZ(-0.06, 0.62, -0.02, 0.7, 0.32).rectZ(0.02, 0.62, 0.06, 0.7, 0.32);
  w.rectZ(-0.28, 1.58, 0.28, 1.76, 0.3);
  w.line([-0.28, 1.67, 0.3], [0.28, 1.67, 0.3]);
  // The stick: a lever that can be knocked, with a ball on its end.
  const stick = new Wire();
  stick.line([-0.14, 1.02, 0.38], [-0.14, 1.2, 0.38]);
  stick.circle(-0.14, 1.23, 0.38, 0.03, 'y', 10);
  stick.circle(-0.14, 1.23, 0.38, 0.03, 'z', 10);
  return {
    id: 'arcade',
    segments: w.segs,
    size: { w: W, h: H, d: D },
    parts: [{ id: 'joystick', kind: 'knock', pivot: [-0.14, 1.02, 0.38], segments: stick.segs, length: 0.21 }],
  };
}

// ── 2. The record player on its sideboard ───────────────────────────────────────────────────────────────────────────

function record(): Model {
  const W = 1.2;
  const H = 0.92;
  const D = 0.42;
  const w = new Wire();
  // The sideboard: a body on four slanted legs, two doors, a drawer.
  w.box(-0.6, 0.12, -0.21, 0.6, 0.62, 0.21);
  for (const [x, z] of [
    [-0.5, -0.15],
    [0.5, -0.15],
    [-0.5, 0.15],
    [0.5, 0.15],
  ] as const) {
    w.line([x, 0.12, z], [x * 1.08, 0, z * 1.1]);
  }
  w.rectZ(-0.57, 0.16, -0.03, 0.5, 0.21);
  w.rectZ(0.03, 0.16, 0.57, 0.5, 0.21);
  w.rectZ(-0.57, 0.53, 0.57, 0.6, 0.21);
  w.line([-0.05, 0.31, 0.21], [-0.05, 0.4, 0.21]).line([0.05, 0.31, 0.21], [0.05, 0.4, 0.21]);
  // The player on top: a box, a tonearm, a knob.
  w.box(-0.36, 0.62, -0.19, 0.16, 0.7, 0.19);
  w.circle(0.1, 0.66, 0.19, 0.02, 'z', 8);
  w.poly([
    [0.12, 0.7, -0.14],
    [0.12, 0.76, -0.14],
    [0.06, 0.76, -0.02],
    [0.0, 0.76, 0.06],
  ]);
  w.circle(0.12, 0.7, -0.14, 0.025, 'y', 8);
  // A stack of sleeves leaning at the right end of the sideboard.
  for (let i = 0; i < 6; i += 1) {
    const x = 0.28 + i * 0.05;
    w.rectX(0.62, -0.16, 0.92, 0.16, x);
  }
  // The platter turns about the vertical axis through its centre.
  const platter = new Wire();
  const cx = -0.12;
  const cz = 0;
  platter.circle(cx, 0.714, cz, 0.14, 'y', 28);
  platter.circle(cx, 0.7, cz, 0.14, 'y', 28);
  platter.circle(cx, 0.714, cz, 0.11, 'y', 24);
  platter.circle(cx, 0.714, cz, 0.04, 'y', 12);
  for (let i = 0; i < 6; i += 1) {
    const a = (i * Math.PI) / 3;
    platter.line(
      [cx + Math.cos(a) * 0.05, 0.714, cz + Math.sin(a) * 0.05],
      [cx + Math.cos(a) * 0.105, 0.714, cz + Math.sin(a) * 0.105],
    );
  }
  platter.line([cx, 0.714, cz], [cx, 0.74, cz]);
  return {
    id: 'record',
    segments: w.segs,
    size: { w: W, h: H, d: D },
    parts: [{ id: 'platter', kind: 'spin', pivot: [cx, 0.714, cz], segments: platter.segs, length: 0.14 }],
  };
}

// ── 3. The studio desk ──────────────────────────────────────────────────────────────────────────────────────────────

function desk(): Model {
  const W = 1.6;
  const H = 1.7;
  const D = 0.8;
  const w = new Wire();
  w.box(-0.8, 0.72, -0.4, 0.8, 0.76, 0.4);
  for (const [x, z] of [
    [-0.78, -0.38],
    [-0.78, 0.38],
    [0.78, 0.38],
  ] as const) {
    w.box(x - 0.02, 0, z - 0.02, x + 0.02, 0.72, z + 0.02);
  }
  // A drawer unit under the right end.
  w.box(0.3, 0.2, -0.38, 0.78, 0.72, 0.38);
  for (let i = 0; i < 3; i += 1) {
    const y = 0.24 + i * 0.16;
    w.rectZ(0.33, y, 0.75, y + 0.13, 0.38);
    w.line([0.5, y + 0.065, 0.38], [0.58, y + 0.065, 0.38]);
  }
  // Two monitors on their stands, a keyboard, a mouse.
  for (const cx of [-0.4, 0.2]) {
    w.box(cx - 0.27, 0.95, -0.17, cx + 0.27, 1.3, -0.14);
    w.rectZ(cx - 0.24, 0.98, cx + 0.24, 1.27, -0.13);
    w.line([cx, 0.76, -0.2], [cx, 0.95, -0.155]);
    w.rectZ(cx - 0.09, 0.76, cx + 0.09, 0.762, -0.2).line([cx - 0.09, 0.76, -0.26], [cx + 0.09, 0.76, -0.26]);
    w.line([cx - 0.09, 0.76, -0.2], [cx - 0.09, 0.76, -0.26]).line([cx + 0.09, 0.76, -0.2], [cx + 0.09, 0.76, -0.26]);
  }
  w.box(-0.4, 0.76, 0.04, 0.1, 0.785, 0.2);
  for (let r = 1; r < 3; r += 1) w.line([-0.4, 0.785, 0.04 + r * 0.0533], [0.1, 0.785, 0.04 + r * 0.0533]);
  w.box(0.2, 0.76, 0.08, 0.26, 0.78, 0.16);
  // A post and a boom over the desk carry the lamp.
  w.box(0.68, 0.76, -0.37, 0.72, 1.7, -0.33);
  w.box(0.08, 1.67, -0.37, 0.72, 1.7, -0.33);
  w.box(0.08, 1.67, -0.33, 0.12, 1.7, -0.25);
  const lamp = new Wire();
  const pivot: V3 = [0.1, 1.67, -0.25];
  lamp.line(pivot, [0.1, 1.36, -0.25]);
  lamp.circle(0.1, 1.36, -0.25, 0.05, 'y', 12);
  lamp.circle(0.1, 1.22, -0.25, 0.14, 'y', 16);
  for (let i = 0; i < 4; i += 1) {
    const a = (i * Math.PI) / 2;
    lamp.line(
      [0.1 + Math.cos(a) * 0.05, 1.36, -0.25 + Math.sin(a) * 0.05],
      [0.1 + Math.cos(a) * 0.14, 1.22, -0.25 + Math.sin(a) * 0.14],
    );
  }
  lamp.circle(0.1, 1.2, -0.25, 0.035, 'z', 8);
  return {
    id: 'desk',
    segments: w.segs,
    size: { w: W, h: H, d: D },
    parts: [{ id: 'lamp', kind: 'pendulum', pivot, segments: lamp.segs, length: 0.4 }],
  };
}

// ── 4. The bookshelf (the library) ──────────────────────────────────────────────────────────────────────────────────

function bookshelf(): Model {
  // 1.1 m, not 1: Arabic writes exactly one metre as the bare unit word, with no number.
  const W = 1.1;
  const H = 1.8;
  const D = 0.32;
  const hw = W / 2;
  const hd = D / 2;
  const w = new Wire();
  w.box(-hw, 0, -hd, -hw + 0.03, H, hd);
  w.box(hw - 0.03, 0, -hd, hw, H, hd);
  const shelves = [0.0, 0.36, 0.72, 1.08, 1.44, 1.775];
  for (const y of shelves) w.box(-hw + 0.03, y, -hd, hw - 0.03, y + 0.025, hd);
  const rand = lcg(18);
  const parts: ModelPart[] = [];
  // Books stand on each shelf; the two that can be knocked are built apart from the rest.
  const knockAt = new Map<string, string>([
    ['2:3', 'book-a'],
    ['3:5', 'book-b'],
  ]);
  for (let s = 0; s < 5; s += 1) {
    const top = (shelves[s] as number) + 0.025;
    const room = (shelves[s + 1] as number) - top - 0.03;
    let x = -hw + 0.05;
    let i = 0;
    while (x < hw - 0.1) {
      const bw = 0.035 + rand() * 0.045;
      const bh = Math.min(room, 0.22 + rand() * 0.1);
      if (x + bw > hw - 0.05) break;
      if (rand() < 0.12) {
        x += 0.06;
        continue;
      }
      const knock = knockAt.get(`${s}:${i}`);
      const target = knock ? new Wire() : w;
      if (knock) target.box(x, top, -hd + 0.03, x + bw, top + bh, hd - 0.03);
      else {
        // The books that stay are drawn as a front and two lines running back along the top: six lines, not twelve.
        const zf = hd - 0.03;
        target.rectZ(x, top, x + bw, top + bh, zf);
        target.line([x, top + bh, zf], [x, top + bh, -zf]);
        target.line([x + bw, top + bh, zf], [x + bw, top + bh, -zf]);
      }
      if (knock) {
        parts.push({
          id: knock,
          kind: 'knock',
          pivot: [x + bw, top, 0],
          segments: target.segs,
          length: bh,
        });
      }
      x += bw + 0.004;
      i += 1;
    }
  }
  return { id: 'bookshelf', segments: w.segs, size: { w: W, h: H, d: D }, parts };
}

// ── 5. The camera on a tripod (RMHTube) ─────────────────────────────────────────────────────────────────────────────

function camera(): Model {
  const W = 0.8;
  const H = 1.7;
  const D = 0.9;
  const w = new Wire();
  const head: V3 = [0, 1.36, 0];
  for (const deg of [90, 210, 330]) {
    const a = (deg * Math.PI) / 180;
    const foot: V3 = [Math.cos(a) * 0.38, 0, Math.sin(a) * 0.4];
    w.line(head, foot);
    w.line([head[0] + 0.015, head[1], head[2]], [foot[0] + 0.015, 0, foot[2]]);
  }
  w.line([0, 1.0, 0], [0, 1.36, 0]).line([0.02, 1.0, 0], [0.02, 1.36, 0]);
  w.circle(0, 1.38, 0, 0.05, 'y', 12);
  w.box(-0.13, 1.4, -0.14, 0.13, 1.6, 0.12);
  // The lens: a barrel along z with a front ring.
  w.circle(0, 1.5, 0.12, 0.07, 'z', 16).circle(0, 1.5, 0.3, 0.07, 'z', 16).circle(0, 1.5, 0.3, 0.045, 'z', 12);
  for (let i = 0; i < 4; i += 1) {
    const a = (i * Math.PI) / 2;
    w.line([Math.cos(a) * 0.07, 1.5 + Math.sin(a) * 0.07, 0.12], [Math.cos(a) * 0.07, 1.5 + Math.sin(a) * 0.07, 0.3]);
  }
  // The viewfinder, a recording light, and the play triangle of RMHTube on both sides.
  w.box(-0.04, 1.6, -0.12, 0.04, 1.7, -0.02);
  w.circle(0.09, 1.56, 0.121, 0.012, 'z', 6);
  for (const x of [-0.131, 0.131]) {
    w.poly(
      [
        [x, 1.54, -0.07],
        [x, 1.46, -0.07],
        [x, 1.5, 0.01],
      ],
      true,
    );
  }
  return { id: 'camera', segments: w.segs, size: { w: W, h: H, d: D }, parts: [] };
}

// ── 6. The coat stand with headphones (RMHMusic) ────────────────────────────────────────────────────────────────────

function coatstand(): Model {
  const W = 0.6;
  const H = 1.7;
  const D = 0.7;
  const w = new Wire();
  w.box(-0.015, 0.06, -0.015, 0.015, 1.7, 0.015);
  w.circle(0, 0.06, 0, 0.05, 'y', 12);
  for (const deg of [90, 210, 330]) {
    const a = (deg * Math.PI) / 180;
    const foot: V3 = [Math.cos(a) * 0.32, 0, Math.sin(a) * 0.32];
    w.line([0, 0.06, 0], foot);
    w.line([0, 0.09, 0], [foot[0], 0.03, foot[2]]);
  }
  // Four hooks near the top, bent out and up.
  const hook = (deg: number): V3 => {
    const a = (deg * Math.PI) / 180;
    const c = Math.cos(a);
    const s = Math.sin(a);
    w.poly([
      [0, 1.6, 0],
      [0.1 * c, 1.6, 0.1 * s],
      [0.18 * c, 1.63, 0.18 * s],
      [0.2 * c, 1.69, 0.2 * s],
    ]);
    return [0.18 * c, 1.63, 0.18 * s];
  };
  const hang = hook(45);
  hook(135);
  hook(315);
  const coat = hook(225);
  // A coat hung from the fourth hook.
  const [cx, cy, cz] = coat;
  w.poly(
    [
      [cx - 0.12, cy - 0.12, cz],
      [cx - 0.04, cy - 0.02, cz],
      [cx + 0.04, cy - 0.02, cz],
      [cx + 0.12, cy - 0.12, cz],
      [cx + 0.1, cy - 0.5, cz],
      [cx - 0.1, cy - 0.5, cz],
    ],
    true,
  );
  w.line([cx, cy - 0.02, cz], [cx, cy - 0.5, cz]);
  // The headphones: a band over the hook and a cup at each end.
  const phones = new Wire();
  const [px, py, pz] = hang;
  const band: V3[] = [];
  for (let i = 0; i <= 12; i += 1) {
    const t = (i / 12) * Math.PI;
    band.push([px + Math.cos(t) * 0.09, py - 0.12 + Math.sin(t) * 0.12, pz]);
  }
  phones.poly(band);
  for (const side of [-1, 1]) {
    const x = px + side * 0.09;
    phones.circle(x, py - 0.17, pz, 0.05, 'x', 12);
    phones.circle(x + side * 0.03, py - 0.17, pz, 0.05, 'x', 12);
    phones.line([x, py - 0.17 + 0.05, pz], [x + side * 0.03, py - 0.17 + 0.05, pz]);
    phones.line([x, py - 0.17 - 0.05, pz], [x + side * 0.03, py - 0.17 - 0.05, pz]);
  }
  return {
    id: 'coatstand',
    segments: w.segs,
    size: { w: W, h: H, d: D },
    parts: [{ id: 'headphones', kind: 'pendulum', pivot: [px, py, pz], segments: phones.segs, length: 0.15 }],
  };
}

// ── 7. The kiosk with its sign ──────────────────────────────────────────────────────────────────────────────────────

function kiosk(): Model {
  const W = 1.6;
  const H = 2.3;
  const D = 0.8;
  const w = new Wire();
  w.box(-0.8, 0, -0.4, 0.8, 1.05, 0.4);
  w.rectZ(-0.74, 0.08, 0.74, 0.97, 0.4);
  w.line([0, 0.08, 0.4], [0, 0.97, 0.4]);
  for (const [x, z] of [
    [-0.78, -0.38],
    [0.78, -0.38],
    [-0.78, 0.38],
    [0.78, 0.38],
  ] as const) {
    w.box(x - 0.02, 1.05, z - 0.02, x + 0.02, 2.0, z + 0.02);
  }
  w.box(-0.8, 2.0, -0.4, 0.8, 2.04, 0.4);
  // A screen on the counter and a stack of leaflets.
  w.box(-0.3, 1.05, 0.05, 0.3, 1.4, 0.09);
  w.rectZ(-0.27, 1.09, 0.27, 1.37, 0.1);
  w.line([0, 1.05, 0.07], [0, 1.4, 0.07]);
  w.box(0.5, 1.05, 0.12, 0.7, 1.09, 0.3);
  // The sign: a board above the roof and the site's name in line letters on its face.
  w.box(-0.7, 2.08, -0.03, 0.7, 2.3, 0.03);
  stroke(w, SITE_NAME, 0, 2.13, 0.031, 0.12, 0.03);
  w.line([-0.4, 2.04, 0], [-0.4, 2.08, 0]).line([0.4, 2.04, 0], [0.4, 2.08, 0]);
  return { id: 'kiosk', segments: w.segs, size: { w: W, h: H, d: D }, parts: [] };
}

// ── 8. The plant ────────────────────────────────────────────────────────────────────────────────────────────────────

function plant(): Model {
  const W = 0.64;
  const H = 1.2;
  const D = 0.5;
  const w = new Wire();
  // The pot: a tapering cylinder with a soil ring.
  w.circle(0, 0, 0, 0.12, 'y', 14).circle(0, 0.3, 0, 0.18, 'y', 14).circle(0, 0.27, 0, 0.16, 'y', 14);
  for (let i = 0; i < 6; i += 1) {
    const a = (i * Math.PI) / 3;
    w.line([Math.cos(a) * 0.12, 0, Math.sin(a) * 0.12], [Math.cos(a) * 0.18, 0.3, Math.sin(a) * 0.18]);
  }
  // The stem, with a small crown of upright leaves at its head.
  w.poly([
    [0, 0.27, 0],
    [0.01, 0.6, 0],
    [-0.01, 0.9, 0],
    [0, 1.0, 0],
  ]);
  for (const [dx, dz, top] of [
    [-0.14, 0, 1.15],
    [0.14, 0, 1.2],
    [0, -0.12, 1.12],
    [0, 0.12, 1.1],
  ] as const) {
    w.poly(
      [
        [0, 1.0, 0],
        [dx * 0.5 + 0.03, 1.07, dz * 0.5],
        [dx, top, dz],
        [dx * 0.5 - 0.03, 1.07, dz * 0.5],
      ],
      true,
    );
  }
  // Four drooping leaves, each a part that sways about where it joins the stem.
  const parts: ModelPart[] = [];
  const leaves: ReadonlyArray<readonly [number, number, number]> = [
    [0.6, 1, 0.1],
    [0.74, -1, -0.1],
    [0.86, 1, -0.1],
    [0.98, -1, 0.1],
  ];
  leaves.forEach(([y, dir, dz], i) => {
    const leaf = new Wire();
    const len = 0.4;
    const a = 0.8;
    const ux = dir * Math.sin(a);
    const uy = -Math.cos(a);
    const nx = -uy;
    const ny = ux;
    const at = (t: number, off: number): V3 => [0.005 + ux * len * t + nx * off, y + uy * len * t + ny * off, dz * t];
    leaf.poly([at(0, 0), at(0.35, 0.05), at(0.75, 0.04), at(1, 0), at(0.75, -0.04), at(0.35, -0.05)], true);
    leaf.line(at(0, 0), at(1, 0));
    parts.push({
      id: `leaf-${i + 1}`,
      kind: 'pendulum',
      pivot: [0.005, y, 0],
      segments: leaf.segs,
      length: 0.2,
    });
  });
  return { id: 'plant', segments: w.segs, size: { w: W, h: H, d: D }, parts };
}

/** The eight models, in the order they stand along the page. */
export const MODELS: readonly Model[] = [
  arcade(),
  record(),
  desk(),
  bookshelf(),
  camera(),
  coatstand(),
  kiosk(),
  plant(),
];

export function modelAt(index: number): Model {
  const n = MODELS.length;
  return MODELS[((index % n) + n) % n] as Model;
}
