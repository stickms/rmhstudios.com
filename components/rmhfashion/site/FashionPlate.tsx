/**
 * A fashion plate, drawn as a couture croquis: nine heads tall, weight on one leg (hips tilt one way, shoulders the
 * other), a long neck, arms off the body, an ink oval for a head with a hair mass and no face. Procedural from the
 * rows the 3D studio dresses: the look's height, build and taper shape the body, and each garment is drawn from the
 * body part it covers plus its own thickness, in the order the wardrobe layers it (`layered()`: thinnest first).
 * Change a look's row in `lib/fashion/collections.ts` and the plate, the lookbook and the studio all change with it.
 *
 * How it is drawn, so it stays a drawing and not an icon:
 * - Ink with a varied line. Every outline is drawn twice, the second copy nudged down and across, so edges that face
 *   the shadow side carry a heavier line than the ones facing the light.
 * - Washes. A garment is its dye at about 85% over the paper, a darker pooled edge, and one light-to-dark band across
 *   the figure from a gradient shared by the page (`FashionPlateDefs`). The whole figure then passes through one shared
 *   static displacement filter (feTurbulence, a unit and a half), so wash edges are not vector-perfect.
 * - Folds. Each garment gets the few lines its type needs: a skirt's falling folds, a coat's lapel roll, button
 *   stand and hem break, a trouser crease, a shirt's placket.
 * - Paper and a plate mark. No grey ellipse: a short ink ground line under the feet.
 *
 * Cost: about 70 SVG nodes a plate, one filter pass a plate, no script, no animation.
 */
import type { ReactNode } from 'react';
import { layered, type Outfit } from '@/lib/fashion/wardrobe';
import { swatchVar, type SwatchId } from '@/lib/fashion/palette';
import { lerp } from '@/lib/core/math';

type Pt = [number, number];

const paint = (s: SwatchId) => `var(${swatchVar(s)})`;
const INK = 'var(--f-plate-ink, #1d1813)';
const f = (n: number) => Math.round(n * 10) / 10;
const at = (p: Pt) => `${f(p[0])} ${f(p[1])}`;
const lerpPt = (a: Pt, b: Pt, t: number): Pt => [lerp(a[0], b[0], t), lerp(a[1], b[1], t)];

/** Catmull-Rom through the points, as cubic segments from the current point (the first point) onward. */
function seg(p: Pt[]): string {
  let d = '';
  for (let i = 0; i < p.length - 1; i++) {
    const p0 = p[Math.max(0, i - 1)]!;
    const p1 = p[i]!;
    const p2 = p[i + 1]!;
    const p3 = p[Math.min(p.length - 1, i + 2)]!;
    const c1: Pt = [p1[0] + (p2[0] - p0[0]) / 6, p1[1] + (p2[1] - p0[1]) / 6];
    const c2: Pt = [p2[0] - (p3[0] - p1[0]) / 6, p2[1] - (p3[1] - p1[1]) / 6];
    d += `C${at(c1)} ${at(c2)} ${at(p2)}`;
  }
  return d;
}
/** A closed smooth blob through the points. */
function blob(p: Pt[]): string {
  const n = p.length;
  let d = `M${at(p[0]!)}`;
  for (let i = 0; i < n; i++) {
    const p0 = p[(i - 1 + n) % n]!;
    const p1 = p[i]!;
    const p2 = p[(i + 1) % n]!;
    const p3 = p[(i + 2) % n]!;
    const c1: Pt = [p1[0] + (p2[0] - p0[0]) / 6, p1[1] + (p2[1] - p0[1]) / 6];
    const c2: Pt = [p2[0] - (p3[0] - p1[0]) / 6, p2[1] - (p3[1] - p1[1]) / 6];
    d += `C${at(c1)} ${at(c2)} ${at(p2)}`;
  }
  return `${d}Z`;
}
const line = (...p: Pt[]) => `M${at(p[0]!)}${seg(p)}`;

/* ── the body ─────────────────────────────────────────────────────────────── */

interface Joint {
  p: Pt;
  w: number;
}

export interface Body {
  sx: (y: number) => number;
  half: (y: number) => number;
  /** A point on the torso silhouette `out` off the skin at raw height `y`, tilted by the stance. */
  tx: (side: -1 | 1, y: number, out?: number) => Pt;
  tw: (side: -1 | 1, p: Pt) => Pt;
  arm: (side: -1 | 1) => Joint[];
  leg: (side: -1 | 1) => Joint[];
  ankle: (side: -1 | 1) => Pt;
  head: Pt;
  neckTop: Pt;
  neckBase: Pt;
  waistC: Pt;
  hipW: number;
  sw: number;
}

/** Interpolate a table of [y, value] rows. */
function table(rows: [number, number][], y: number): number {
  if (y <= rows[0]![0]) return rows[0]![1];
  for (let i = 1; i < rows.length; i++) {
    const a = rows[i - 1]!;
    const b = rows[i]!;
    if (y <= b[0]) return lerp(a[1], b[1], (y - a[0]) / (b[0] - a[0]));
  }
  return rows[rows.length - 1]![1];
}

export function bodyFor(o: Outfit): Body {
  const { build, taper } = o.figure;
  const sw = 20.5 + build * 4.5 + taper * 5;
  const bw = 15 + build * 4;
  const ww = 11.4 + build * 5 - taper * 3.4;
  const hw = 19 + build * 6.5;
  const sx = (y: number) =>
    table(
      [
        [96, 98],
        [170, 100.5],
        [214, 101.5],
        [400, 101.5],
      ],
      y,
    );
  const half = (y: number) =>
    table(
      [
        [95, 6.4],
        [100, sw - 1],
        [112, sw - 3],
        [124, bw + 2],
        [136, bw],
        [152, (bw + ww) / 2 + 0.6],
        [170, ww],
        [192, (ww + hw) / 2 + 1.2],
        [212, hw],
        [232, hw * 0.96],
        [320, hw * 0.9],
      ],
      y,
    );
  // The stance: shoulders tilt one way, hips the other, and the tilt eases out down the legs.
  const s = (y: number) =>
    table(
      [
        [100, 1],
        [212, -1],
        [232, -1],
        [300, -0.35],
      ],
      y,
    );
  const tw = (side: -1 | 1, p: Pt): Pt => [p[0], p[1] + -side * 3.6 * s(p[1])];
  const tx = (side: -1 | 1, y: number, out = 0): Pt => tw(side, [sx(y) + side * (half(y) + out), y]);

  const shoulder = (side: -1 | 1): Pt => tw(side, [sx(103) + side * (sw - 3.5), 103]);
  const arm = (side: -1 | 1): Joint[] => {
    const sh = shoulder(side);
    const wide = 1 + build * 0.18;
    const elbow: Pt = side === -1 ? [sh[0] - 6.5, 160] : [sh[0] + 11, 156];
    const wrist: Pt = side === -1 ? [sh[0] - 3, 213] : [sh[0] + 6.5, 208];
    const mid1 = lerpPt(sh, elbow, 0.42);
    const mid2 = lerpPt(elbow, wrist, 0.3);
    return [
      { p: sh, w: 7.3 * wide },
      { p: mid1, w: 6.3 * wide },
      { p: elbow, w: 4.8 * wide },
      { p: mid2, w: 5.1 * wide },
      { p: wrist, w: 3.1 * wide },
    ];
  };
  const hipJ = (side: -1 | 1): Pt => tw(side, [sx(216) + side * hw * 0.5, 216]);
  const leg = (side: -1 | 1): Joint[] => {
    const hip = hipJ(side);
    const knee: Pt = side === -1 ? [92.5, 304] : [117, 306];
    const ankle: Pt = side === -1 ? [89.5, 401] : [127, 398];
    const wide = 1 + build * 0.16;
    const t1 = lerpPt(hip, knee, 0.4);
    const calf = lerpPt(knee, ankle, 0.3);
    return [
      { p: hip, w: 11.8 * wide },
      { p: t1, w: 10.4 * wide },
      { p: knee, w: 6.7 * wide },
      { p: calf, w: 7.2 * wide },
      { p: ankle, w: 3.9 * wide },
    ];
  };
  return {
    sx,
    half,
    tx,
    tw,
    arm,
    leg,
    ankle: (side) => leg(side)[4]!.p,
    head: [96, 52],
    neckTop: [97, 72],
    neckBase: [98, 96],
    waistC: [sx(170), 170],
    hipW: hw,
    sw,
  };
}

/** The outline of a limb through its joints, `grow` wider than the body, ending flat or rounded. */
function limb(js: Joint[], grow = 0, taperEnd = 0): Pt[] {
  const L: Pt[] = [];
  const R: Pt[] = [];
  js.forEach((j, i) => {
    const a = js[Math.max(0, i - 1)]!.p;
    const b = js[Math.min(js.length - 1, i + 1)]!.p;
    const dx = b[0] - a[0];
    const dy = b[1] - a[1];
    const m = Math.hypot(dx, dy) || 1;
    const nx = -dy / m;
    const ny = dx / m;
    const w = j.w + grow + (i === js.length - 1 ? taperEnd : 0);
    L.push([j.p[0] + nx * w, j.p[1] + ny * w]);
    R.push([j.p[0] - nx * w, j.p[1] - ny * w]);
  });
  return [...L, ...R.reverse()];
}
/** A limb outline as a closed path with a straight cut at both ends (a sleeve or a trouser leg). */
function limbPath(js: Joint[], grow = 0, taperEnd = 0): string {
  const o = limb(js, grow, taperEnd);
  const n = js.length;
  const left = o.slice(0, n);
  const right = o.slice(n);
  return `M${at(left[0]!)}${seg(left)}L${at(right[0]!)}${seg(right)}Z`;
}
/** The first `to` (0..1) of a limb by length, with a joint interpolated at the cut. */
function cut(js: Joint[], to: number): Joint[] {
  const lens = js.slice(1).map((j, i) => Math.hypot(j.p[0] - js[i]!.p[0], j.p[1] - js[i]!.p[1]));
  const total = lens.reduce((a, b) => a + b, 0);
  let want = total * to;
  const out: Joint[] = [js[0]!];
  for (let i = 0; i < lens.length; i++) {
    const l = lens[i]!;
    if (want >= l - 0.001) {
      out.push(js[i + 1]!);
      want -= l;
    } else {
      const t = want / l;
      out.push({ p: lerpPt(js[i]!.p, js[i + 1]!.p, t), w: lerp(js[i]!.w, js[i + 1]!.w, t) });
      break;
    }
  }
  return out;
}

/* ── one garment = shapes (washed) + lines (inked) ─────────────────────────── */

interface Shape {
  d: string;
  fill?: string;
  /** An open path to ink instead of the outline (a panel whose bottom edge dissolves into the shape under it). */
  ink?: string;
  /** No pooled edge: the shape's boundary should not show. */
  seamless?: boolean;
}
interface Layer {
  shapes: Shape[];
  /** Folds and stitches: hairlines drawn once, not doubled. */
  folds?: string[];
  dots?: Pt[];
}

const none: Layer = { shapes: [] };

function bodice(b: Body, y1: number, out: number, sleeveless = false, scoop = 6, strap = 0): Shape {
  const left: Pt[] = [];
  const right: Pt[] = [];
  const ys = [101, 112, 124, 136, 152, 170, 192, y1].filter((y) => y <= y1);
  if (ys.at(-1) !== y1) ys.push(y1);
  for (const y of ys) {
    left.push(b.tx(-1, y, out + (y < 110 && sleeveless ? -1.5 : 0)));
    right.push(b.tx(1, y, out + (y < 110 && sleeveless ? -1.5 : 0)));
  }
  const nl: Pt = [b.neckBase[0] - 7.4, 94];
  const nr: Pt = [b.neckBase[0] + 7.4, 94];
  const nm: Pt = [b.neckBase[0], 94 + scoop];
  const top = strap ? `L${at([left[0]![0] + strap * 0.5, left[0]![1] + 1])}` : '';
  void top;
  const d = `M${at(nl)}${seg([nl, left[0]!, ...left.slice(1)])}L${at(right.at(-1)!)}${seg([...right].reverse())}L${at(nr)}Q${at(nm)} ${at(nl)}Z`;
  return { d };
}

function sleeves(b: Body, to: number, grow: number, fill: string, taperEnd = 0): Shape[] {
  return ([-1, 1] as const).map((s) => ({ d: limbPath(cut(b.arm(s), to), grow, taperEnd), fill }));
}

function legsOf(b: Body, to: number, grow: number, flare = 0): { d: string }[] {
  return ([-1, 1] as const).map((s) => ({ d: limbPath(cut(b.leg(s), to), grow, flare) }));
}

/** Two short wrinkles at an elbow. */
function elbowFolds(b: Body, s: -1 | 1): string[] {
  const e = b.arm(s)[2]!.p;
  return [
    line([e[0] - 5, e[1] - 4], [e[0], e[1] - 2], [e[0] + 5, e[1] - 4]),
    line([e[0] - 4, e[1] + 4], [e[0], e[1] + 6], [e[0] + 4, e[1] + 4]),
  ];
}

function garment(id: string, fill: string, b: Body): Layer {
  const cx = b.neckBase[0];
  switch (id) {
    /* ── base layer ── */
    case 'tank-top': {
      const s = bodice(b, 198, 0.6, true, 10);
      return { shapes: [{ ...s, fill }], folds: [line(b.tx(-1, 160, 0.5), [b.sx(176) - 2, 176], b.tx(1, 160, 0.5))] };
    }
    case 't-shirt':
    case 'polo-shirt': {
      const sh = sleeves(b, 0.27, 2.6, fill);
      const s = bodice(b, 204, 1.6, false, id === 'polo-shirt' ? 12 : 5);
      const folds = [line(b.tx(-1, 190, 1.6), b.tx(-1, 204, 1.6))];
      if (id === 'polo-shirt')
        folds.push(line([cx - 6, 96], [cx, 112], [cx + 6, 96]), line([cx, 108], [cx + 0.5, 150]));
      return { shapes: [...sh, { ...s, fill }], folds };
    }
    case 'long-sleeve-tee':
    case 'shirt':
    case 'blouse': {
      const g = id === 'blouse' ? 3.2 : 2.2;
      const sh = sleeves(b, 0.99, g, fill, id === 'blouse' ? 1.8 : 0);
      const s = bodice(b, 206, id === 'blouse' ? 3 : 1.8, false, id === 'shirt' ? 8 : 6);
      const folds: string[] = [...elbowFolds(b, -1), ...elbowFolds(b, 1)];
      for (const sd of [-1, 1] as const) {
        const w = b.arm(sd)[4]!.p;
        folds.push(line([w[0] - 5, w[1] - 5], [w[0], w[1] - 3.5], [w[0] + 5, w[1] - 5]));
      }
      if (id === 'shirt') {
        folds.push(
          line([cx - 8, 94], [cx - 1, 110], [cx - 7, 112]),
          line([cx + 8, 94], [cx + 1, 110], [cx + 7, 112]),
          line([cx, 110], [b.sx(206), 206]),
        );
      }
      if (id === 'blouse')
        folds.push(
          line([cx - 7, 99], [cx - 3.5, 103], [cx, 99], [cx + 3.5, 103], [cx + 7, 99]),
          line(b.tx(-1, 170, 3), [b.sx(176), 178], b.tx(1, 170, 3)),
        );
      return { shapes: [...sh, { ...s, fill }], folds };
    }
    /* ── mid layer ── */
    case 'jumper':
    case 'sweatshirt':
    case 'hoodie':
    case 'cardigan': {
      const sh = sleeves(b, 0.99, 3.6, fill);
      const s = bodice(b, 216, 4.4, false, id === 'cardigan' ? 14 : 5);
      const folds: string[] = [
        ...elbowFolds(b, -1),
        ...elbowFolds(b, 1),
        line(b.tx(-1, 208, 4.4), [b.sx(210) + 1, 213], b.tx(1, 208, 4.4)),
      ];
      for (const sd of [-1, 1] as const) {
        const w = b.arm(sd)[4]!.p;
        folds.push(line([w[0] - 5.5, w[1] - 7], [w[0], w[1] - 5.5], [w[0] + 5.5, w[1] - 7]));
      }
      const shapes: Shape[] = [...sh, { ...s, fill }];
      if (id === 'hoodie')
        folds.push(
          line([cx - 10, 99], [cx, 108], [cx + 10, 99]),
          line([cx - 3, 108], [cx - 4, 140]),
          line([cx + 3, 108], [cx + 4, 140]),
        );
      if (id === 'cardigan')
        folds.push(
          line([cx, 108], [b.sx(214), 214]),
          line([cx + 6, 140], [cx + 7, 142]),
          line([cx + 6, 170], [cx + 7, 172]),
        );
      if (id === 'jumper') folds.push(line([cx - 8, 95], [cx, 103], [cx + 8, 95]));
      return { shapes, folds };
    }
    /* ── outer layer ── */
    case 'jacket':
    case 'blazer':
    case 'coat':
    case 'parka':
    case 'raincoat':
    case 'gilet': {
      const hem = { jacket: 222, blazer: 232, gilet: 218, parka: 262, coat: 306, raincoat: 312 }[id];
      const flare = id === 'coat' ? 11 : id === 'raincoat' ? 9 : id === 'parka' ? 5 : 1.5;
      const base = id === 'gilet' ? 3.6 : 5.2;
      const o = (y: number) => base + (flare * Math.max(0, y - 190)) / Math.max(1, hem - 190);
      const sh = id === 'gilet' ? [] : sleeves(b, 0.99, 4.6, fill);
      const left: Pt[] = [];
      const right: Pt[] = [];
      const ys: number[] = [101, 112, 124, 136, 152, 170, 190, 212];
      for (let y = 230; y < hem; y += 20) ys.push(y);
      ys.push(hem);
      const clipped = ys.filter((y) => y <= hem);
      for (const y of clipped) {
        left.push(b.tx(-1, y, o(y) + (id === 'gilet' && y < 112 ? -3 : 0)));
        right.push(b.tx(1, y, o(y) + (id === 'gilet' && y < 112 ? -3 : 0)));
      }
      const nl: Pt = [cx - 8.2, 93];
      const nr: Pt = [cx + 8.2, 93];
      const hemL = left.at(-1)!;
      const hemR = right.at(-1)!;
      const body = `M${at(nl)}${seg([nl, ...left])}Q${at([(hemL[0] + hemR[0]) / 2, Math.max(hemL[1], hemR[1]) + 3])} ${at(hemR)}${seg([...right].reverse())}L${at(nr)}Q${at([cx, 100])} ${at(nl)}Z`;
      const mid = (y: number): Pt => [lerp(b.tx(-1, y)[0], b.tx(1, y)[0], 0.5) + 0.8, y];
      const front = line([cx + 0.8, 100], mid(150), mid(210), [mid(hem)[0] + 1, hem + 1]);
      const folds: string[] = [front];
      if (id === 'blazer' || id === 'coat' || id === 'raincoat') {
        folds.push(
          line([cx - 8, 94], [cx - 2, 112], [cx + 0.8, 138]),
          line([cx + 8, 94], [cx + 5, 108], [cx + 0.8, 138]),
          line([cx - 8, 94], [cx - 15, 107], [cx - 5, 121], [cx + 0.8, 138]),
        );
        folds.push(line([cx - 13, 140], [cx - 6, 142]));
      }
      if (id === 'parka')
        folds.push(
          line([cx - 11, 94], [cx - 15, 104], [cx, 112], [cx + 15, 104], [cx + 11, 94]),
          line(b.tx(-1, 206, 5), [b.sx(210), 211], b.tx(1, 206, 5)),
        );
      for (const y of id === 'jacket' || id === 'gilet' ? [150, 184] : [142, 170, 198])
        folds.push(line([cx + 4.6, y], [cx + 5.4, y + 1.6]));
      // The hem break: the cloth buckles where it meets the thigh.
      if (hem > 240) {
        const lh = b.tx(-1, hem - 6, o(hem));
        const rh = b.tx(1, hem - 6, o(hem));
        folds.push(
          line(lh, [lh[0] + 12, lh[1] + 5], [lh[0] + 22, lh[1] + 1]),
          line(rh, [rh[0] - 12, rh[1] + 6], [rh[0] - 21, rh[1] + 1]),
        );
        folds.push(
          line([cx - 10, 214], [cx - 12, 262], [cx - 15, hem - 4]),
          line([cx + 12, 214], [cx + 15, 262], [cx + 19, hem - 4]),
        );
      }
      for (const sd of [-1, 1] as const) {
        if (id !== 'gilet') folds.push(...elbowFolds(b, sd));
      }
      const shapes: Shape[] = [...sh, { d: body, fill }];
      return { shapes, folds };
    }
    /* ── legs ── */
    case 'trousers':
    case 'jeans':
    case 'joggers':
    case 'leggings':
    case 'shorts':
    case 'jumpsuit': {
      const to = id === 'shorts' ? 0.27 : 0.995;
      const g = id === 'leggings' ? 0.8 : id === 'jeans' ? 2.4 : id === 'joggers' ? 3.4 : id === 'shorts' ? 3.6 : 3;
      const flare = id === 'trousers' ? 1.8 : id === 'joggers' ? -1.2 : 0;
      const lg = legsOf(b, to, g, flare).map((x) => ({ ...x, fill }));
      const waist = (() => {
        const ys = [168, 180, 192, 204, 216, 228];
        const o = 0.9 + g * 0.25;
        const L = ys.map((y) => b.tx(-1, y, y < 190 ? 1 : o));
        const R = ys.map((y) => b.tx(1, y, y < 190 ? 1 : o));
        return {
          d: `M${at(L[0]!)}${seg(L)}L${at(R.at(-1)!)}${seg([...R].reverse())}Z`,
          ink: `M${at(L[0]!)}${seg(L)}M${at(R[0]!)}${seg(R)}M${at(L[0]!)}L${at(R[0]!)}`,
        };
      })();
      const folds: string[] = [line(b.tx(-1, 176, 1), [b.sx(180), 182], b.tx(1, 176, 1))];
      for (const sd of [-1, 1] as const) {
        const js = cut(b.leg(sd), to);
        const kneeIn = js.length > 3;
        if (id === 'trousers' || id === 'jeans') {
          folds.push(line(lerpPt(js[0]!.p, js[1]!.p, 0.6), ...js.slice(2).map((j) => j.p)));
          if (kneeIn) {
            const k = js[2]!.p;
            folds.push(line([k[0] - 4, k[1] - 7], [k[0], k[1] - 4], [k[0] + 4, k[1] - 7]));
            const a = js.at(-1)!.p;
            folds.push(line([a[0] - 6, a[1] - 9], [a[0], a[1] - 6.5], [a[0] + 6, a[1] - 9]));
          }
        }
        if (id === 'joggers' || id === 'leggings') {
          const a = js.at(-1)!.p;
          folds.push(line([a[0] - 5, a[1] - 6], [a[0], a[1] - 4], [a[0] + 5, a[1] - 6]));
        }
      }
      folds.push(line([b.sx(180), 182], [b.sx(232), 230]));
      const shapes: Shape[] = [...lg, { ...waist, fill, seamless: true }];
      if (id === 'jumpsuit') {
        const s = bodice(b, 172, 1.6, true, 8);
        const sh = sleeves(b, 0.3, 2.6, fill);
        shapes.push(...sh, { ...s, fill });
        folds.push(line(b.tx(-1, 172, 2), b.tx(1, 172, 2)));
      }
      return { shapes, folds };
    }
    case 'skirt':
    case 'dress': {
      const hem = id === 'dress' ? 318 : 296;
      const flare = id === 'dress' ? 24 : 17;
      const topY = id === 'dress' ? 170 : 168;
      const fullL = (y: number): Pt => {
        const t = Math.max(0, (y - 205) / (hem - 205));
        return b.tx(-1, y, 1.8 + flare * t ** 1.15);
      };
      const fullR = (y: number): Pt => {
        const t = Math.max(0, (y - 205) / (hem - 205));
        return b.tx(1, y, 1.8 + flare * t ** 1.15);
      };
      const ys = [topY, 190, 210, lerp(210, hem, 0.35), lerp(210, hem, 0.7), hem];
      const L = ys.map(fullL);
      const R = ys.map(fullR);
      const hl = L.at(-1)!;
      const hr = R.at(-1)!;
      const skirt = `M${at(L[0]!)}${seg(L)}Q${at([(hl[0] + hr[0]) / 2, Math.max(hl[1], hr[1]) + 9])} ${at(hr)}${seg([...R].reverse())}Z`;
      const folds: string[] = [line(L[0]!, R[0]!)];
      for (const t of [0.14, 0.32, 0.5, 0.68, 0.86]) {
        const top = lerpPt(L[0]!, R[0]!, t);
        const hemP = lerpPt(hl, hr, t);
        const bow = (t - 0.5) * 7;
        folds.push(
          line(
            [top[0], top[1] + 2],
            [lerp(top[0], hemP[0], 0.5) + bow, lerp(top[1], hemP[1], 0.5)],
            [hemP[0] + (t - 0.5) * 4, hemP[1] + 2],
          ),
        );
      }
      const shapes: Shape[] = [{ d: skirt, fill }];
      if (id === 'dress') {
        const s = bodice(b, topY + 2, 1.5, true, 10);
        shapes.push({ ...s, fill });
        folds.push(
          line([cx - 7, 96], [cx - 9, 140], b.tx(-1, 170, 1.5)),
          line([cx + 7, 96], [cx + 9, 140], b.tx(1, 170, 1.5)),
        );
      }
      return { shapes, folds };
    }
    /* ── feet ── */
    case 'socks': {
      return {
        shapes: ([-1, 1] as const).map((s) => {
          const js = b.leg(s);
          const a = js[4]!;
          const c = js[3]!;
          const top = lerpPt(c.p, a.p, 0.45);
          return {
            d: limbPath(
              [
                { p: top, w: lerp(c.w, a.w, 0.45) + 0.9 },
                { p: a.p, w: a.w + 0.9 },
              ],
              0,
            ),
            fill,
          };
        }),

        folds: [],
      };
    }
    case 'trainers':
    case 'boots':
    case 'dress-shoes':
    case 'sandals':
      return shoes(b, id, fill);
    /* ── head and face ── */
    case 'cap':
      return {
        shapes: [
          {
            d: `M${at([b.head[0] - 15.5, b.head[1] - 9])}Q${at([b.head[0] - 14, b.head[1] - 26])} ${at([b.head[0] + 2, b.head[1] - 25])}Q${at([b.head[0] + 15, b.head[1] - 24])} ${at([b.head[0] + 15.5, b.head[1] - 9])}Z`,
            fill,
          },
          {
            d: `M${at([b.head[0] + 8, b.head[1] - 10])}Q${at([b.head[0] + 22, b.head[1] - 11])} ${at([b.head[0] + 30, b.head[1] - 6])}Q${at([b.head[0] + 20, b.head[1] - 5])} ${at([b.head[0] + 8, b.head[1] - 7])}Z`,
            fill,
          },
        ],
        folds: [line([b.head[0] + 1, b.head[1] - 25], [b.head[0] + 2, b.head[1] - 10])],
      };
    case 'beanie':
      return {
        shapes: [
          {
            d: `M${at([b.head[0] - 16, b.head[1] - 8])}Q${at([b.head[0] - 17, b.head[1] - 29])} ${at([b.head[0], b.head[1] - 28])}Q${at([b.head[0] + 17, b.head[1] - 29])} ${at([b.head[0] + 16, b.head[1] - 8])}Q${at([b.head[0], b.head[1] - 12])} ${at([b.head[0] - 16, b.head[1] - 8])}Z`,
            fill,
          },
        ],
        folds: [
          line([b.head[0] - 15, b.head[1] - 13], [b.head[0], b.head[1] - 16], [b.head[0] + 15, b.head[1] - 13]),
          line([b.head[0] - 8, b.head[1] - 26], [b.head[0] - 6, b.head[1] - 14]),
          line([b.head[0] + 3, b.head[1] - 28], [b.head[0] + 3, b.head[1] - 15]),
        ],
      };
    case 'bucket-hat':
      return {
        shapes: [
          {
            d: `M${at([b.head[0] - 15, b.head[1] - 10])}Q${at([b.head[0] - 15, b.head[1] - 28])} ${at([b.head[0], b.head[1] - 27])}Q${at([b.head[0] + 15, b.head[1] - 28])} ${at([b.head[0] + 15, b.head[1] - 10])}L${at([b.head[0] + 25, b.head[1] - 5])}Q${at([b.head[0], b.head[1] - 1])} ${at([b.head[0] - 25, b.head[1] - 5])}Z`,
            fill,
          },
        ],
        folds: [line([b.head[0] - 15, b.head[1] - 10], [b.head[0], b.head[1] - 7], [b.head[0] + 15, b.head[1] - 10])],
      };
    case 'headband':
      return {
        shapes: [
          {
            d: `M${at([b.head[0] - 14.5, b.head[1] - 11])}Q${at([b.head[0], b.head[1] - 21])} ${at([b.head[0] + 14.5, b.head[1] - 11])}L${at([b.head[0] + 14, b.head[1] - 6])}Q${at([b.head[0], b.head[1] - 16])} ${at([b.head[0] - 14, b.head[1] - 6])}Z`,
            fill,
          },
        ],
        folds: [],
      };
    case 'hood':
      return {
        shapes: [
          {
            d: `M${at([cx - 11, 92])}Q${at([cx - 24, 96])} ${at([cx - 20, 112])}Q${at([cx, 118])} ${at([cx + 20, 112])}Q${at([cx + 24, 96])} ${at([cx + 11, 92])}Q${at([cx, 104])} ${at([cx - 11, 92])}Z`,
            fill,
          },
        ],
        folds: [line([cx - 14, 98], [cx - 8, 109]), line([cx + 14, 98], [cx + 8, 109])],
      };
    case 'glasses':
    case 'sunglasses': {
      const [hx, hy] = b.head;
      const lensA = `M${at([hx - 1, hy - 1])}h8.5v6q-4.2 3.4 -8.5 0z`;
      const lensB = `M${at([hx + 10.5, hy - 1])}h5.5v5.5q-2.6 2.8 -5.5 0z`;
      return {
        shapes:
          id === 'sunglasses'
            ? [
                { d: lensA, fill: 'var(--rmhfash-swatch-ink)' },
                { d: lensB, fill: 'var(--rmhfash-swatch-ink)' },
              ]
            : [{ d: lensA }, { d: lensB }],
        folds: [line([hx - 1, hy - 1], [hx - 12, hy - 2]), line([hx + 8.5, hy - 1], [hx + 10.5, hy - 1])],
      };
    }
    case 'face-mask': {
      const [hx, hy] = b.head;
      return {
        shapes: [
          {
            d: `M${at([hx - 8, hy + 6])}Q${at([hx + 4, hy + 3])} ${at([hx + 15, hy + 6])}L${at([hx + 13, hy + 17])}Q${at([hx + 3, hy + 22])} ${at([hx - 7, hy + 15])}Z`,
            fill,
          },
        ],
        folds: [line([hx - 8, hy + 8], [hx - 13, hy + 4]), line([hx - 4, hy + 11], [hx + 8, hy + 10])],
      };
    }
    case 'scarf':
      return {
        shapes: [
          {
            d: `M${at([cx - 9, 86])}Q${at([cx, 98])} ${at([cx + 11, 86])}L${at([cx + 13, 95])}Q${at([cx + 1, 107])} ${at([cx - 11, 95])}Z`,
            fill,
          },
          { d: `M${at([cx + 4, 98])}L${at([cx + 14, 100])}L${at([cx + 20, 164])}L${at([cx + 9, 166])}Z`, fill },
        ],
        folds: [line([cx + 9, 100], [cx + 13, 160]), line([cx - 8, 92], [cx, 101], [cx + 9, 92])],
      };
    case 'necklace':
    case 'chain': {
      const pts: Pt[] = [
        [cx - 7.5, 93],
        [cx - 6, 102],
        [cx, 108],
        [cx + 6, 102],
        [cx + 7.5, 93],
      ];
      return {
        shapes: [],
        folds: [line(...pts)],
        dots:
          id === 'necklace'
            ? [
                [cx - 6, 102],
                [cx - 3, 106.2],
                [cx, 108],
                [cx + 3, 106.2],
                [cx + 6, 102],
              ]
            : undefined,
      };
    }
    case 'earrings': {
      const [hx, hy] = b.head;
      const e: Pt[] = [
        [hx - 14, hy + 8],
        [hx + 15, hy + 9],
      ];
      return { shapes: e.map(([x, y]) => ({ d: `M${at([x, y])}q-1.6 4 0 8q1.6 -4 0 -8z`, fill })), folds: [] };
    }
    /* ── hands, wrists, waist, bags ── */
    case 'gloves':
      return { shapes: ([-1, 1] as const).map((s) => ({ d: handPath(b, s), fill })), folds: [] };
    case 'watch':
    case 'bracelet': {
      const w = b.arm(-1)[4]!.p;
      return {
        shapes: [
          {
            d: `M${at([w[0] - 4.4, w[1] - 3])}L${at([w[0] + 4.4, w[1] - 3])}L${at([w[0] + 4.2, w[1] + 0.8])}L${at([w[0] - 4.2, w[1] + 0.8])}Z`,
            fill,
          },
        ],
        folds: id === 'watch' ? [line([w[0] - 1.6, w[1] - 2.2], [w[0] + 1.6, w[1] - 2.2])] : [],
      };
    }
    case 'ring': {
      const w = b.arm(1)[4]!.p;
      return { shapes: [], folds: [`M${at([w[0] + 0.5, w[1] + 15])}q2 -2 4 0`], dots: undefined };
    }
    case 'belt': {
      const l = b.tx(-1, 171, 2.4);
      const r = b.tx(1, 171, 2.4);
      const l2 = b.tx(-1, 177, 2.4);
      const r2 = b.tx(1, 177, 2.4);
      return {
        shapes: [{ d: `M${at(l)}L${at(r)}L${at(r2)}L${at(l2)}Z`, fill }],
        folds: [`M${at([b.sx(174) - 3, 170])}h6v8h-6z`],
      };
    }
    case 'tote-bag': {
      const w = b.arm(1)[4]!.p;
      const x = w[0] + 6;
      return {
        shapes: [{ d: `M${at([x - 17, 244])}L${at([x + 17, 244])}L${at([x + 20, 290])}L${at([x - 20, 290])}Z`, fill }],
        folds: [
          line([x - 8, 244], [x - 5, 222], [w[0] + 1, 212]),
          line([x + 8, 244], [x + 5, 222], [w[0] + 1, 212]),
          line([x - 17, 252], [x + 17, 252]),
        ],
      };
    }
    case 'crossbody-bag': {
      const sh = b.tx(-1, 100, 0);
      const hipR = b.tx(1, 214, 1);
      return {
        shapes: [
          {
            d: `M${at([hipR[0] - 6, 206])}L${at([hipR[0] + 17, 207])}L${at([hipR[0] + 16, 228])}L${at([hipR[0] - 7, 228])}Z`,
            fill,
          },
        ],
        folds: [
          line([sh[0] + 12, 99], [b.sx(150) + 2, 150], [hipR[0] + 2, 205]),
          line([hipR[0] - 6, 215], [hipR[0] + 17, 216]),
        ],
      };
    }
    case 'backpack':
      return {
        shapes: ([-1, 1] as const).map((s) => ({
          d: `M${at([b.sx(101) + s * (b.sw - 11), 97])}L${at([b.sx(101) + s * (b.sw - 6), 99])}L${at([b.sx(170) + s * (b.half(170) + 7), 174])}L${at([b.sx(170) + s * (b.half(170) + 2.6), 175])}Z`,
          fill,
        })),
        folds: [],
      };
    default:
      return none;
  }
}

/** A hand: a tapered almond with the thumb as its own sliver, continuing the forearm's line. */
function handPath(b: Body, s: -1 | 1): string {
  const arm = b.arm(s);
  const el = arm[2]!.p;
  const w = arm[4]!.p;
  const dx = w[0] - el[0];
  const dy = w[1] - el[1];
  const m = Math.hypot(dx, dy);
  const ux = dx / m;
  const uy = dy / m;
  const nx = -uy;
  const ny = ux;
  const P = (along: number, across: number): Pt => [w[0] + ux * along + nx * across, w[1] + uy * along + ny * across];
  const palm = [P(0, -3.2), P(7, -4.6), P(15, -4), P(26, -0.4), P(15, 3.9), P(7, 4.4), P(0, 3.2)];
  const thumb = s === -1 ? 1 : -1;
  return `${blob(palm)}M${at(P(3, thumb * 3.6))}${seg([P(3, thumb * 3.6), P(8, thumb * 7), P(14, thumb * 7.6), P(10, thumb * 4.2)])}Z`;
}

/** A foot in profile-ish, pointed, heel lifted. `dir` is the way the toe points. */
function footPath(b: Body, s: -1 | 1): string {
  const a = b.ankle(s);
  const d = s === -1 ? -1 : 1;
  const P = (x: number, y: number): Pt => [a[0] + d * x, a[1] + y];
  return `M${at(P(-3.6, -1))}L${at(P(3.8, -1))}C${at(P(4.4, 5))} ${at(P(9, 9))} ${at(P(19, 16))}L${at(P(7.5, 16.2))}C${at(P(4, 15))} ${at(P(-1, 13.5))} ${at(P(-3.6, 12))}C${at(P(-4.8, 8))} ${at(P(-4.3, 3))} ${at(P(-3.6, -1))}Z`;
}

function shoes(b: Body, kind: string, fill: string): Layer {
  const shapes: Shape[] = [];
  const folds: string[] = [];
  for (const s of [-1, 1] as const) {
    const a = b.ankle(s);
    const d = s === -1 ? -1 : 1;
    const P = (x: number, y: number): Pt => [a[0] + d * x, a[1] + y];
    if (kind === 'boots') {
      const js = b.leg(s);
      const top = lerpPt(js[2]!.p, js[4]!.p, 0.62);
      const wTop = lerp(js[2]!.w, js[4]!.w, 0.62) + 2.2;
      const T = (dx: number, dy: number): Pt => [top[0] + dx, top[1] + dy];
      shapes.push({
        d: `M${at(T(d * wTop, 0))}L${at(T(-d * wTop, 0))}L${at(P(-5.3, -1))}L${at(P(-4.8, 14))}L${at(P(7.5, 17))}L${at(P(19, 16.2))}C${at(P(10, 10))} ${at(P(6.2, 6))} ${at(P(5.6, -1))}Z`,
        fill,
      });
      folds.push(
        line([top[0] - wTop + 2, top[1] + 1.5], [top[0], top[1] + 3], [top[0] + wTop - 2, top[1] + 1.5]),
        line(P(-4.8, 14), P(8, 15.4)),
      );
    } else if (kind === 'sandals') {
      folds.push(
        line(P(-3.6, 12.2), P(7, 16.4), P(19, 16.2)),
        line(P(3.8, -1), P(0, 8), P(-3.6, 12.2)),
        line(P(-3.6, 4), P(3, 5.5)),
        line(P(5, 11), P(10, 12.2)),
      );
      shapes.push({ d: `M${at(P(-4, 12))}L${at(P(19, 15.8))}L${at(P(19, 17.4))}L${at(P(-4, 14))}Z`, fill });
    } else {
      shapes.push({
        d: `M${at(P(-3.9, -1))}L${at(P(4.2, -1))}C${at(P(4.8, 5))} ${at(P(9, 9))} ${at(P(19.6, 16))}L${at(P(8, 16.6))}L${at(P(-4.4, 13.4))}C${at(P(-5.3, 8))} ${at(P(-4.7, 3))} ${at(P(-3.9, -1))}Z`,
        fill,
      });
      if (kind === 'dress-shoes')
        shapes.push({ d: `M${at(P(-4.6, 12))}L${at(P(-1.6, 12.4))}L${at(P(-2.4, 20))}L${at(P(-4.8, 20))}Z`, fill });
      if (kind === 'trainers') {
        shapes.push({
          d: `M${at(P(-5, 13))}L${at(P(21, 15.6))}L${at(P(21, 19))}L${at(P(-5, 17.6))}Z`,
          fill: 'var(--rmhfash-swatch-bone)',
        });
        folds.push(line(P(1, 3), P(7, 7), P(11, 8.6)), line(P(-4.2, 3), P(3.6, 4)));
      } else folds.push(line(P(-3.9, -1), P(1, 4), P(4.2, -1)));
    }
  }
  return { shapes, folds };
}

/* ── the figure under the clothes ──────────────────────────────────────────── */

function hairPath(b: Body): string {
  const [hx, hy] = b.head;
  const pts: Pt[] = [
    [hx + 6, hy - 22],
    [hx - 6, hy - 22.5],
    [hx - 14.4, hy - 14],
    [hx - 15.2, hy - 1],
    [hx - 14, hy + 11],
    [hx - 11, hy + 21],
    [hx - 5, hy + 20],
    [hx - 6, hy + 8],
    [hx - 4, hy - 4],
    [hx + 4, hy - 13],
    [hx + 12, hy - 15],
    [hx + 14, hy - 10],
  ];
  return blob(pts);
}

function chignon(b: Body): string {
  const [hx, hy] = b.head;
  return blob([
    [hx - 15, hy + 12],
    [hx - 21, hy + 13],
    [hx - 23, hy + 20],
    [hx - 18, hy + 25],
    [hx - 11, hy + 22],
  ]);
}

function Shapes({ shapes }: { shapes: Shape[] }) {
  return (
    <>
      {shapes.map((s, i) => (
        <g key={i}>
          {s.fill ? (
            <>
              <path d={s.d} fill="var(--f-plate-paper, #efe6d4)" />
              <path
                d={s.d}
                fillOpacity={0.86}
                strokeOpacity={0.55}
                style={{
                  fill: s.fill,
                  stroke: s.seamless ? 'none' : `color-mix(in srgb, ${s.fill} 58%, #1a0f0a)`,
                  strokeWidth: 1.5,
                  strokeLinejoin: 'round',
                }}
              />
              <path d={s.d} fill="url(#rmhf-plate-wash)" />
            </>
          ) : null}
          <Outline d={s.ink ?? s.d} />
        </g>
      ))}
    </>
  );
}

/** One outline, drawn twice with the second copy nudged down and across: the shadow side carries the heavier line. */
function Outline({ d }: { d: string }) {
  return (
    <g fill="none" stroke={INK} strokeLinecap="round" strokeLinejoin="round">
      <path d={d} strokeWidth={0.62} />
      <path d={d} strokeWidth={0.62} transform="translate(0.75 0.55)" opacity="0.9" />
    </g>
  );
}

function Inks({ folds, dots }: { folds?: string[]; dots?: Pt[] }) {
  return (
    <g fill="none" stroke={INK} strokeLinecap="round" strokeLinejoin="round">
      {folds?.map((d, i) => (
        <path key={`f${i}`} d={d} strokeWidth={0.5} opacity="0.78" />
      ))}
      {dots?.map((p, i) => (
        <ellipse key={`d${i}`} cx={f(p[0])} cy={f(p[1])} rx="1.1" ry="1.5" fill={INK} stroke="none" opacity="0.8" />
      ))}
    </g>
  );
}

function Body({ b, tone }: { b: Body; tone: SwatchId }) {
  const skin = paint(tone);
  const torso = (() => {
    const ys = [96, 101, 112, 124, 136, 152, 170, 192, 212, 232];
    const L = ys.map((y) => b.tx(-1, y, 0));
    const R = ys.map((y) => b.tx(1, y, 0));
    const nl: Pt = [b.neckBase[0] - 5.8, 92];
    const nr: Pt = [b.neckBase[0] + 5.8, 92];
    return `M${at(nl)}${seg([nl, ...L.slice(1)])}L${at(R.at(-1)!)}${seg([...R.slice(1)].reverse())}L${at(nr)}Z`;
  })();
  const neck = blob([
    [b.neckTop[0] - 5.2, b.neckTop[1] - 3],
    [b.neckTop[0] - 4.9, b.neckTop[1] + 12],
    [b.neckBase[0] - 6.2, b.neckBase[1]],
    [b.neckBase[0] + 6.2, b.neckBase[1]],
    [b.neckTop[0] + 4.9, b.neckTop[1] + 12],
    [b.neckTop[0] + 5.2, b.neckTop[1] - 3],
  ]);
  const [hx, hy] = b.head;
  const head = blob([
    [hx, hy - 21.6],
    [hx + 11.6, hy - 15],
    [hx + 14, hy - 1],
    [hx + 9.5, hy + 13],
    [hx + 1.5, hy + 21.4],
    [hx - 6.5, hy + 14.5],
    [hx - 12.5, hy + 1],
    [hx - 11.5, hy - 14],
  ]);
  const limbs: { d: string }[] = [];
  const feet: { d: string }[] = [];
  const hands: { d: string }[] = [];
  for (const s of [-1, 1] as const) {
    limbs.push({ d: limbPath(b.leg(s)) });
    feet.push({ d: footPath(b, s) });
    limbs.push({ d: limbPath(b.arm(s)) });
    hands.push({ d: handPath(b, s) });
  }
  const shapes: Shape[] = [
    ...feet,
    ...limbs.slice(0, 1),
    ...[limbs[2]!],
    { d: torso },
    { d: neck },
    { d: head },
    ...[limbs[1]!, limbs[3]!],
    ...hands,
  ].map((x) => ({ ...x, fill: skin }));
  // The hair is a wash of its own, in ink.
  return (
    <g>
      <Shapes shapes={shapes} />
      <path d={hairPath(b)} fill={INK} fillOpacity="0.88" />
      <path d={chignon(b)} fill={INK} fillOpacity="0.88" />
      <path
        d={line([hx - 8, hy - 20], [hx - 12, hy - 10], [hx - 13, hy + 4])}
        fill="none"
        stroke="var(--f-plate-paper, #efe6d4)"
        strokeOpacity="0.5"
        strokeWidth="0.7"
      />
      <Inks
        folds={[
          // collarbones, navel, knee and elbow marks: the few lines a croquis keeps
          line([b.neckBase[0] - 12, 100], [b.neckBase[0] - 4, 102.5]),
          line([b.neckBase[0] + 12, 99], [b.neckBase[0] + 4, 102.5]),
          line([b.waistC[0] - 2, 184], [b.waistC[0] - 1.4, 186]),
        ]}
      />
    </g>
  );
}

/**
 * The shared washes: one gradient (a light band on the lit side, a darker one on the shadow side) and the one static
 * displacement filter every plate passes through. Mounted once by the layout; plates refer to them by id.
 */
export function FashionPlateDefs() {
  return (
    <svg
      className="plate-defs"
      width="0"
      height="0"
      aria-hidden="true"
      focusable="false"
      style={{ position: 'absolute' }}
    >
      <defs>
        <linearGradient id="rmhf-plate-wash" gradientUnits="userSpaceOnUse" x1="58" y1="0" x2="144" y2="0">
          <stop offset="0" stopColor="#fff" stopOpacity="0.34" />
          <stop offset="0.36" stopColor="#fff" stopOpacity="0" />
          <stop offset="0.66" stopColor="#1a0f0a" stopOpacity="0" />
          <stop offset="1" stopColor="#1a0f0a" stopOpacity="0.2" />
        </linearGradient>
        <filter
          id="rmhf-plate-bleed"
          filterUnits="userSpaceOnUse"
          x="0"
          y="0"
          width="200"
          height="440"
          colorInterpolationFilters="sRGB"
        >
          <feTurbulence type="fractalNoise" baseFrequency="0.045" numOctaves="2" seed="7" result="n" />
          <feDisplacementMap in="SourceGraphic" in2="n" scale="1.6" xChannelSelector="R" yChannelSelector="G" />
        </filter>
      </defs>
    </svg>
  );
}

/** Taller figures stand taller on the plate, scaled about their feet. */
export const plateScale = (o: Outfit) => 0.86 + ((o.figure.height - 1.45) / 0.6) * 0.14;

/** The plate's own geometry, for pages that draw on it: the body, the scale and each worn garment's outlines. */
export interface PlateGeometry {
  body: Body;
  k: number;
  /** The outline paths of a garment worn in this outfit (empty if it is not worn). */
  outline: (id: string) => string[];
}

export function plateGeometry(outfit: Outfit): PlateGeometry {
  const body = bodyFor(outfit);
  return {
    body,
    k: plateScale(outfit),
    outline: (id) => {
      const worn = outfit.worn.find((w) => w.garment === id);
      return worn ? garment(id, 'none', body).shapes.map((s) => s.d) : [];
    },
  };
}

/** The group transform a plate puts its figure in, so a drawing over it lines up. */
export const plateTransform = (k: number) => `translate(100 424) scale(${k.toFixed(3)}) translate(-100 -424)`;

/**
 * The plate. `title` names the look for assistive technology (the plate is otherwise an image); without one it
 * is decorative. `hot` dims every layer but one (the garment under the pointer in the album's ladder).
 */
export function FashionPlate({
  outfit,
  title,
  className = '',
  hot,
  overlay,
}: {
  outfit: Outfit;
  title?: string;
  className?: string;
  hot?: string | null;
  /** Pencil marks drawn over the figure, in the plate's own coordinates (pattern-making hatches, a ghost outline). */
  overlay?: (geo: PlateGeometry) => ReactNode;
}) {
  const b = bodyFor(outfit);
  const k = plateScale(outfit);
  const layers = layered(outfit).map(({ item }) => ({ item, layer: garment(item.garment, paint(item.swatch), b) }));
  return (
    <svg
      className={`plate ${className}`.trim()}
      viewBox="16 0 168 440"
      role={title ? 'img' : undefined}
      aria-label={title}
      aria-hidden={title ? undefined : true}
      focusable="false"
    >
      <rect x="16" width="168" height="440" fill="var(--f-plate-paper, #efe6d4)" />
      <rect x="21.5" y="6.5" width="157" height="427" fill="none" stroke={INK} strokeOpacity="0.38" strokeWidth="0.6" />
      <g transform={plateTransform(k)} filter="url(#rmhf-plate-bleed)">
        <path
          d={`M${at([62, 417.5])}Q${at([100, 415.4])} ${at([146, 418])}Q${at([100, 418.8])} ${at([62, 417.5])}Z`}
          fill={INK}
          fillOpacity="0.55"
        />
        <Body b={b} tone={outfit.tone} />
        {layers.map(({ item, layer }) => (
          <g
            key={item.garment}
            data-garment={item.garment}
            style={hot ? { opacity: hot === item.garment ? 1 : 0.22, transition: 'opacity 160ms' } : undefined}
          >
            <Shapes shapes={layer.shapes} />
            <Inks folds={layer.folds} dots={layer.dots} />
          </g>
        ))}
      </g>
      {overlay ? <g transform={plateTransform(k)}>{overlay(plateGeometry(outfit))}</g> : null}
    </svg>
  );
}
