/**
 * Theatrum Machinae Cerebri — the microsite's ornament, computed.
 *
 * Every drawing on the site (brass gears, ink-and-filigree neurons, Jacquard
 * punched cards, the acanthus filigree of the frames) is drawn from these pure
 * functions as SVG path data, so it costs no image request, scales to any size,
 * and its strokes can be drawn in (each path is rendered with `pathLength="1"`).
 * Output is deterministic for a given seed, which keeps server and client
 * markup identical.
 *
 * Coordinates are centred on the origin unless a function says otherwise.
 */
import { mulberry32 } from '@/lib/core/rng';

export type Pt = readonly [number, number];

/** Two decimals is far below a device pixel at any size the site draws, and keeps the markup small. */
export function fmt(n: number): string {
  const r = Math.round(n * 100) / 100;
  return Object.is(r, -0) ? '0' : String(r);
}

export function polar(r: number, a: number, cx = 0, cy = 0): Pt {
  return [cx + r * Math.cos(a), cy + r * Math.sin(a)];
}

export function circle(r: number, cx = 0, cy = 0): string {
  return `M${fmt(cx + r)} ${fmt(cy)}A${fmt(r)} ${fmt(r)} 0 1 0 ${fmt(cx - r)} ${fmt(cy)}A${fmt(r)} ${fmt(r)} 0 1 0 ${fmt(cx + r)} ${fmt(cy)}`;
}

export function polygon(pts: readonly Pt[]): string {
  return `M${pts.map(([x, y]) => `${fmt(x)} ${fmt(y)}`).join('L')}Z`;
}

export function line(a: Pt, b: Pt): string {
  return `M${fmt(a[0])} ${fmt(a[1])}L${fmt(b[0])} ${fmt(b[1])}`;
}

/** A Catmull-Rom curve through `pts`, as cubic Béziers. */
export function smooth(pts: readonly Pt[], closed = false, tension = 1): string {
  if (pts.length < 2) return '';
  const n = pts.length;
  const at = (i: number): Pt => (closed ? pts[(i + n) % n]! : pts[Math.max(0, Math.min(n - 1, i))]!);
  let d = `M${fmt(pts[0]![0])} ${fmt(pts[0]![1])}`;
  const last = closed ? n : n - 1;
  for (let i = 0; i < last; i++) {
    const p0 = at(i - 1);
    const p1 = at(i);
    const p2 = at(i + 1);
    const p3 = at(i + 2);
    const c1: Pt = [p1[0] + ((p2[0] - p0[0]) / 6) * tension, p1[1] + ((p2[1] - p0[1]) / 6) * tension];
    const c2: Pt = [p2[0] - ((p3[0] - p1[0]) / 6) * tension, p2[1] - ((p3[1] - p1[1]) / 6) * tension];
    d += `C${fmt(c1[0])} ${fmt(c1[1])} ${fmt(c2[0])} ${fmt(c2[1])} ${fmt(p2[0])} ${fmt(p2[1])}`;
  }
  return closed ? `${d}Z` : d;
}

/**
 * A logarithmic spiral (the volute of every acanthus scroll) from radius `r0` at
 * angle `a0`, curling `turns` times inward to `r1`. `dir` 1 is clockwise on screen.
 */
export function spiral(
  cx: number,
  cy: number,
  r0: number,
  r1: number,
  a0: number,
  turns: number,
  dir: 1 | -1 = 1,
): Pt[] {
  const steps = Math.max(12, Math.round(turns * 28));
  const k = Math.log(r1 / r0) / steps;
  const out: Pt[] = [];
  for (let i = 0; i <= steps; i++) {
    const a = a0 + dir * (i / steps) * turns * Math.PI * 2;
    out.push(polar(r0 * Math.exp(k * i), a, cx, cy));
  }
  return out;
}

/** A leaf (a pointed teardrop) from `base` toward angle `a`, `len` long and `wid` wide. */
export function leaf(base: Pt, a: number, len: number, wid: number): string {
  const tip = polar(len, a, base[0], base[1]);
  const mid = polar(len * 0.45, a, base[0], base[1]);
  const n = a + Math.PI / 2;
  const l = polar(wid / 2, n, mid[0], mid[1]);
  const r = polar(-wid / 2, n, mid[0], mid[1]);
  return smooth([base, l, tip, r], true, 0.9);
}

/* ── brass gear ───────────────────────────────────────────────────────────── */

export interface GearPaths {
  /** The toothed rim as one closed outline. */
  rim: string;
  /** The spokes between hub and rim. */
  spokes: string;
  /** The hub ring and its bore. */
  hub: string;
}

/**
 * A difference-engine gear: `teeth` trapezoidal teeth on a rim of radius 100,
 * `spokes` curved spokes and a hub with a bore. Teeth are cut as straight-sided
 * trapezoids, which is how the earliest cut-gear engravings draw them.
 */
export function gear({ teeth = 24, spokes = 6 }: { teeth?: number; spokes?: number } = {}): GearPaths {
  const pts: Pt[] = [];
  const step = (Math.PI * 2) / teeth;
  for (let i = 0; i < teeth; i++) {
    const a = i * step;
    pts.push(
      polar(86, a - step * 0.28),
      polar(100, a - step * 0.14),
      polar(100, a + step * 0.14),
      polar(86, a + step * 0.28),
    );
  }
  const rim = polygon(pts) + circle(70);
  let sp = '';
  for (let i = 0; i < spokes; i++) {
    const a = (i / spokes) * Math.PI * 2;
    const a0 = polar(22, a);
    const a1 = polar(70, a + 0.22);
    const mid = polar(46, a + 0.02);
    sp += smooth([a0, mid, a1]);
  }
  const hub = circle(22) + circle(9) + line([-9, 0], [9, 0]);
  return { rim, spokes: sp, hub };
}

/* ── ink neuron ───────────────────────────────────────────────────────────── */

export interface NeuronPaths {
  /** The soma and its nucleus. */
  soma: string;
  /** The dendritic tree: branching, tapering strokes. */
  dendrites: string;
  /** The axon: one long stem with a few collaterals. */
  axon: string;
  /** Spines and boutons as tiny rings along the branches. */
  buttons: string;
}

/**
 * A Cajal-style neuron drawn in line: a soma at the origin, a dendritic tree
 * that forks recursively (angle and length jittered from `seed`), and an axon
 * running down with collaterals. Spans roughly -150..150 on both axes.
 */
export function neuron({ seed = 1, depth = 4 }: { seed?: number; depth?: number } = {}): NeuronPaths {
  const rand = mulberry32(seed * 7919 + 13);
  const soma = circle(11) + circle(4);
  let dendrites = '';
  let buttons = '';
  const branch = (from: Pt, a: number, len: number, d: number) => {
    const to: Pt = polar(len, a, from[0], from[1]);
    const bend: Pt = polar(len * 0.5, a + (rand() - 0.5) * 0.5, from[0], from[1]);
    dendrites += smooth([from, bend, to]);
    if (d % 2 === 0) buttons += circle(1.6, to[0], to[1]);
    if (d <= 0) return;
    const spread = 0.35 + rand() * 0.45;
    branch(to, a - spread, len * (0.66 + rand() * 0.12), d - 1);
    branch(to, a + spread, len * (0.66 + rand() * 0.12), d - 1);
  };
  const stems = 5;
  for (let i = 0; i < stems; i++) {
    const a = -Math.PI / 2 + (i - (stems - 1) / 2) * 0.62 + (rand() - 0.5) * 0.2;
    branch(polar(11, a), a, 46 + rand() * 10, depth);
  }
  const axPts: Pt[] = [];
  for (let i = 0; i <= 6; i++) axPts.push([Math.sin(i * 0.8 + seed) * 7, 11 + i * 22]);
  let axon = smooth(axPts);
  for (const i of [3, 5]) {
    const base = axPts[i]!;
    const dir = i === 3 ? 1 : -1;
    axon += smooth([base, [base[0] + dir * 22, base[1] + 6], [base[0] + dir * 40, base[1] + 4]]);
    buttons += circle(2, base[0] + dir * 40, base[1] + 4);
  }
  buttons += circle(2.4, axPts[6]![0], axPts[6]![1]);
  return { soma, dendrites, axon, buttons };
}

/* ── jacquard punched card ────────────────────────────────────────────────── */

export interface CardPaths {
  /** The card outline with its clipped corner. */
  card: string;
  /** The holes (rounded squares) as one path. */
  holes: string;
  /** The lacing holes along the long edges. */
  lacing: string;
}

/**
 * A Jacquard card 220 x 80: a grid of 22 x 6 positions where `bits` (a string of
 * "0" and "1", column-major) decides which are punched. Used to draw the same
 * bytes the page quotes, such as a seed or a hash prefix.
 */
export function punchCard(bits: string): CardPaths {
  const card = 'M-110 -40H100L110 -30V40H-110Z';
  let holes = '';
  const cols = 22;
  const rows = 6;
  for (let c = 0; c < cols; c++) {
    for (let r = 0; r < rows; r++) {
      if ((bits[(c * rows + r) % Math.max(1, bits.length)] ?? '0') !== '1') continue;
      const x = -100 + c * 9.2;
      const y = -22 + r * 8.8;
      holes += `M${fmt(x)} ${fmt(y)}h5v5h-5Z`;
    }
  }
  let lacing = '';
  for (const x of [-96, -32, 32, 96]) lacing += circle(2, x, -34) + circle(2, x, 34);
  return { card, holes, lacing };
}

/** The bits for a card from any string: each character's code as 7 bits, repeated to fill the card. */
export function bitsOf(text: string): string {
  let out = '';
  for (const ch of text) out += (ch.codePointAt(0) ?? 0).toString(2).padStart(7, '0');
  return out || '0';
}

/* ── filigree ─────────────────────────────────────────────────────────────── */

export interface FiligreePaths {
  /** The double fillet along the two edges. */
  fillet: string;
  /** The acanthus stems and their volutes. */
  scroll: string;
  /** Leaves along the stems. */
  leaves: string;
  /** A rank of pearls along each edge. */
  pearls: string;
}

/**
 * One corner of a frame, in a 200 x 200 box with the corner at the origin and the
 * two arms running along +x and +y. The other corners are this one mirrored (CSS
 * transforms), so the frame stays symmetrical in both writing directions.
 */
export function filigreeCorner(): FiligreePaths {
  const s = 200;
  const fillet = `M${s} 2L2 2L2 ${s}M${s} 9L9 9L9 ${s}`;

  // The corner volute, then a stem along each arm that ends in a smaller volute.
  const volute = smooth(spiral(46, 46, 30, 3, Math.PI * 1.25, 1.6, 1));
  let scroll = volute;
  const stems: Pt[][] = [
    [
      [30, 22],
      [70, 18],
      [110, 26],
      [150, 18],
      [178, 26],
    ],
    [
      [22, 30],
      [18, 70],
      [26, 110],
      [18, 150],
      [26, 178],
    ],
  ];
  for (const stem of stems) scroll += smooth(stem);
  scroll += smooth(spiral(176, 36, 13, 2, -Math.PI / 2, 1.3, 1));
  scroll += smooth(spiral(36, 176, 13, 2, Math.PI, 1.3, -1));
  // A second, finer tendril curling off each stem.
  scroll += smooth([
    [92, 22],
    [104, 40],
    [96, 52],
    [86, 46],
  ]);
  scroll += smooth([
    [22, 92],
    [40, 104],
    [52, 96],
    [46, 86],
  ]);

  let leaves = '';
  for (const [x, a] of [
    [60, -0.5],
    [124, 0.55],
    [140, -0.45],
  ] as const) {
    leaves += leaf([x, 22], a, 24, 10);
    leaves += leaf([22, x], Math.PI / 2 - a, 24, 10);
  }
  leaves += leaf([46, 46], Math.PI / 4, 34, 16);

  let pearls = '';
  for (let i = 0; i < 6; i++) {
    const d = 66 + i * 22;
    pearls += circle(2.4, d, 2 + 3.5);
    pearls += circle(2.4, 2 + 3.5, d);
  }
  return { fillet, scroll, leaves, pearls };
}

/* ── divider ──────────────────────────────────────────────────────────────── */

/**
 * A botanical rule: a stem from the centre out to each end, leaves alternating
 * along it, a volute at each end. Spans x -500..500, centred on y 0; the centre
 * is left empty for a small specimen.
 */
export function divider(): { stem: string; leaves: string } {
  let stem = '';
  let leaves = '';
  for (const side of [-1, 1] as const) {
    const pts: Pt[] = [];
    for (let i = 0; i <= 10; i++) {
      const x = side * (60 + i * 40);
      pts.push([x, Math.sin(i * 0.9) * 4]);
    }
    stem += smooth(pts);
    stem += smooth(spiral(side * 486, -10, 12, 2, side === 1 ? Math.PI / 2 : Math.PI / 2, 1.4, side === 1 ? -1 : 1));
    for (let i = 1; i < 10; i++) {
      const x = side * (60 + i * 40);
      const up = i % 2 ? -1 : 1;
      leaves += leaf([x, Math.sin(i * 0.9) * 4], up * (Math.PI / 2 - side * 0.7), 22 - i, 9);
    }
  }
  return { stem, leaves };
}
