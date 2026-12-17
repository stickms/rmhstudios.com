/**
 * Rebar & Rutabaga: a ground laid as a collage of torn pieces, not a stack of full-width bands (owner, 2026-12-17:
 * "laid out too regularly and grid-oriented"). Shared by the footer and the reservations page; each places the
 * pieces with its own CSS from the custom properties returned here.
 *
 * A box (a section, the footer) gets about five pieces per screen of its height: roughly two in five large (80% to
 * 130% of the box wide, hung off one edge or the other), the rest mid-sized (35% to 65%, anywhere across). Each piece
 * is tilted 3 to 9deg (large ones 3 to 6deg, so their corners stay inside their neighbours), cut by a different
 * outline from its neighbours (torn sheet, ragged polygon, blob, splat, starburst; the splat and starburst only on mid
 * pieces, where their bites show the pieces below rather than the ground), and set at its own height, so a line drawn
 * across the box crosses several pictures. Every piece reaches 2.2 to 3 slots tall and the slots overlap, so the
 * pieces cover the box about one and a half times over; a picture under them all (the caller's base) takes what
 * still shows through.
 *
 * Positions differ on a wide and a narrow screen (a section is wide and short on one, narrow and tall on the other),
 * so the caller asks for both: piece i takes `--x --y --w --h --r` wide and `--xm --ym --wm --hm --rm` narrow, and a
 * piece one layout does not use is marked `wideOnly` or `narrowOnly`. Pure and seeded: the server and client agree.
 */
import { jitterPolygonCss, polygonCss, rng, splatCss, starburstCss, tornPoints } from '@/lib/rebar-rutabaga/organic';

export interface CollageBox {
  /** The box's usual size in CSS pixels, and the height of a screen at that width. */
  w: number;
  h: number;
  screen: number;
}

export interface CollagePiece {
  /** Index into the caller's picture list. */
  pic: number;
  clip: string;
  vars: Record<string, string>;
  wideOnly: boolean;
  narrowOnly: boolean;
  /** A large piece (they come first, so the mid pieces lie over them). */
  big: boolean;
}

type Shape = 'torn' | 'jitter' | 'blob' | 'splat' | 'star';
const BIG_SHAPES: readonly Shape[] = ['torn', 'jitter', 'blob'];
const MID_SHAPES: readonly Shape[] = ['torn', 'jitter', 'blob', 'splat', 'star'];

/** A torn sheet as a clip-path, bitten `tear` pixels deep on a box of about `w` by `h`. */
export function tornClip(seed: number, w: number, h: number, tear: number): string {
  const pts = tornPoints({ seed, w, h, tear, perSide: Math.max(40, Math.round(Math.max(w, h) / 14)) });
  return `polygon(${pts.map(([x, y]) => `${Math.round((x / w) * 1000) / 10}% ${Math.round((y / h) * 1000) / 10}%`).join(', ')})`;
}

function clipOf(shape: Shape, seed: number): string {
  switch (shape) {
    case 'torn':
      return tornClip(seed, 1000, 700, 22);
    case 'jitter':
      return jitterPolygonCss({ seed, tear: 4, perSide: 22 });
    case 'blob':
      return polygonCss({ seed, points: 96, roughness: 0.1, spikes: 0.03 });
    case 'splat':
      return splatCss({ seed, fingers: 6 + (seed % 4) });
    case 'star':
      return starburstCss({ seed, rays: 11 + (seed % 7), inner: 0.72, jitter: 0.2 });
  }
}

/** Is piece k a large one? Two in five, never three large in a row, the same on both widths. */
const isBig = (k: number) => k % 5 === 0 || k % 5 === 3;

interface Placed {
  x: number;
  y: number;
  w: number;
  h: number;
  r: number;
}

function place(seed: number, n: number, box: CollageBox): Placed[] {
  const r = rng(seed);
  const slot = 100 / n;
  const out: Placed[] = [];
  let side = r() < 0.5 ? -1 : 1;
  let turn = r() < 0.5 ? -1 : 1;
  for (let k = 0; k < n; k++) {
    const big = isBig(k);
    let w: number;
    let x: number;
    let h = slot * (big ? 2.4 + r() * 0.6 : 2.2 + r() * 0.8);
    if (big) {
      w = 80 + r() * 50;
      side = -side;
      // hang off one edge: by 4% to 26% of the box, so the far edge lands anywhere from mid-box to past the edge
      x = side < 0 ? -4 - r() * 22 : 100 - w + 4 + r() * 22;
    } else {
      w = 35 + r() * 30;
      x = -8 + r() * (100 - w + 16);
    }
    // keep a piece between half as tall and twice as tall as it is wide, on screen
    const aspect = (h * box.h) / (w * box.w);
    if (aspect < 0.45) h = (0.45 * w * box.w) / box.h;
    if (aspect > 2) h = (2 * w * box.w) / box.h;
    const mid = (k + 0.5) * slot + (r() - 0.5) * slot * 0.9;
    let y = mid - h / 2;
    if (k === 0) y = Math.min(y, -4);
    if (k === n - 1 && y + h < 104) y = 104 - h;
    turn = r() < 0.75 ? -turn : turn;
    const tilt = turn * (big ? 3 + r() * 3 : 3.5 + r() * 5.5);
    out.push({ x, y, w, h, r: tilt });
  }
  return out;
}

/**
 * The pieces of a collage over `pics` pictures: `wide` and `narrow` are the box at a wide and a narrow screen. The
 * picture order starts at a seeded place and no piece shares a picture with the one before it.
 */
export function collage(seed: number, picCount: number, wide: CollageBox, narrow: CollageBox): CollagePiece[] {
  const count = (b: CollageBox) => Math.max(5, Math.min(24, Math.round((5 * b.h) / b.screen)));
  const nW = count(wide);
  const nN = count(narrow);
  const n = Math.max(nW, nN);
  const pw = place(seed + 1, nW, wide);
  const pn = place(seed + 2, nN, narrow);
  const r = rng(seed + 3);
  const out: CollagePiece[] = [];
  let lastShape: Shape | null = null;
  let pic = Math.floor(r() * picCount);
  for (let k = 0; k < n; k++) {
    const pool = (isBig(k) ? BIG_SHAPES : MID_SHAPES).filter((s) => s !== lastShape);
    const shape = pool[Math.floor(r() * pool.length)]!;
    lastShape = shape;
    if (picCount > 1) pic = (pic + 1 + Math.floor(r() * (picCount - 1))) % picCount;
    const vars: Record<string, string> = {
      '--o': `${Math.round(10 + r() * 80)}% ${Math.round(10 + r() * 80)}%`,
    };
    const a = pw[k];
    const b = pn[k];
    if (a) Object.assign(vars, { '--x': `${a.x.toFixed(1)}%`, '--y': `${a.y.toFixed(1)}%`, '--w': `${a.w.toFixed(1)}%`, '--h': `${a.h.toFixed(1)}%`, '--r': `${a.r.toFixed(1)}deg` });
    if (b) Object.assign(vars, { '--xm': `${b.x.toFixed(1)}%`, '--ym': `${b.y.toFixed(1)}%`, '--wm': `${b.w.toFixed(1)}%`, '--hm': `${b.h.toFixed(1)}%`, '--rm': `${b.r.toFixed(1)}deg` });
    out.push({ pic, clip: clipOf(shape, seed * 13 + k * 101), vars, wideOnly: !b, narrowOnly: !a, big: isBig(k) });
  }
  // large pieces lie under the mid ones
  return [...out.filter((p) => p.big), ...out.filter((p) => !p.big)];
}
