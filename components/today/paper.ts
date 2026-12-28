/**
 * How the sheet bends, drawn on a 2D canvas. Two shapes of paper, both cylinders seen from straight above:
 *
 * - `drawPeel`: a corner is pulled back. The sheet lies flat up to a fold line, rolls over a cylinder of radius `r` and
 *   lies flat again on its back. Pulling the corner to a point sets the fold (`foldFor`).
 * - `drawFree`: a loose sheet, tilted and bent across its height. At a quarter turn it is edge on: one line, which is
 *   how it joins the pile.
 *
 * A strip of the sheet is moved by an affine map, so the whole of it is `drawImage` and a few flat fills: no WebGL, no
 * filter, no blurred shadow. The strips are drawn only where the paper bends.
 */

export interface Point {
  x: number;
  y: number;
}

/** The fold: a line at distance `s` along the unit normal (nx, ny), the paper beyond it rolled over radius `r`. */
export interface Fold {
  nx: number;
  ny: number;
  s: number;
  r: number;
}

/** The two faces of the sheet, already drawn at device pixels, and the ink its shadows are mixed from. */
export interface Paper {
  front: CanvasImageSource & { width: number; height: number };
  back: CanvasImageSource & { width: number; height: number };
  w: number;
  h: number;
  /** The colour of the sheet's edge, seen side on: what the pile draws it in. */
  edge: string;
  /** The hairline along the cut edge of a turned corner. */
  rim: string;
}

/** The tightest roll a pulled corner takes, in CSS pixels. */
export const MAX_ROLL = 26;

/**
 * The fold that carries the sheet's point `corner` to `hand`. Along the pull the paper goes out to the fold, round half
 * the cylinder and back, so the fold sits at half the pull and half a roll. A short pull rolls tighter than a long one.
 */
export function foldFor(corner: Point, hand: Point): Fold | null {
  const dx = corner.x - hand.x;
  const dy = corner.y - hand.y;
  const pull = Math.hypot(dx, dy);
  if (pull < 0.5) return null;
  const nx = dx / pull;
  const ny = dy / pull;
  const r = Math.min(MAX_ROLL, pull / Math.PI);
  const beyond = (pull + Math.PI * r) / 2;
  return { nx, ny, s: corner.x * nx + corner.y * ny - beyond, r };
}

/** How far along the bound (top) edge the fold has crossed, 0 to 1: the share of the perforation that has given. */
export function tornShare(fold: Fold, w: number): number {
  const lifted = (x: number) => x * fold.nx > fold.s;
  if (lifted(0) && lifted(w)) return 1;
  if (!lifted(0) && !lifted(w)) return 0;
  const cross = fold.s / fold.nx;
  return fold.nx > 0 ? (w - cross) / w : cross / w;
}

/** Keep the hand where a sheet bound along its top can follow: up, and away from the corner it holds. */
export function reachable(corner: Point, hand: Point): Point {
  const side = corner.x > 0 ? 1 : -1;
  const across = Math.max(2, (corner.x - hand.x) * side);
  const up = Math.max(across * 0.22, corner.y - hand.y);
  return { x: corner.x - across * side, y: corner.y - up };
}

type Ctx = CanvasRenderingContext2D;

const BIG = 2000;
const STRIPS = 9;

/** Draw `img` through the map x' -> m x' + b along the fold's normal, inside the band from x0 to x1. */
function strip(ctx: Ctx, img: CanvasImageSource, p: Paper, turn: number, x0: number, x1: number, m: number, b: number) {
  ctx.save();
  ctx.rotate(turn);
  ctx.beginPath();
  ctx.rect(x0, -BIG, x1 - x0, 2 * BIG);
  ctx.clip();
  ctx.transform(m, 0, 0, 1, b, 0);
  ctx.rotate(-turn);
  ctx.drawImage(img, 0, 0, p.w, p.h);
  ctx.restore();
}

/** The part of the sheet past the fold's crest, as it lies on screen. */
function flapOutline(p: Paper, f: Fold): Point[] {
  const crest = f.s + (Math.PI * f.r) / 2;
  const corners: Point[] = [
    { x: 0, y: 0 },
    { x: p.w, y: 0 },
    { x: p.w, y: p.h },
    { x: 0, y: p.h },
  ];
  const along = (q: Point) => q.x * f.nx + q.y * f.ny;
  const kept: Point[] = [];
  corners.forEach((a, i) => {
    const c = corners[(i + 1) % 4]!;
    const da = along(a) - crest;
    const dc = along(c) - crest;
    if (da >= 0) kept.push(a);
    if (da >= 0 !== dc >= 0) {
      const k = da / (da - dc);
      kept.push({ x: a.x + (c.x - a.x) * k, y: a.y + (c.y - a.y) * k });
    }
  });
  // The paper is curved between the crest and the flat of its back, so each side is followed in short steps.
  const sides = kept.flatMap((q, i) => {
    const to = kept[(i + 1) % kept.length]!;
    return Array.from({ length: 16 }, (_, k) => ({ x: q.x + ((to.x - q.x) * k) / 16, y: q.y + ((to.y - q.y) * k) / 16 }));
  });
  return sides.map((q) => {
    const d = along(q) - f.s;
    const to = d > Math.PI * f.r ? Math.PI * f.r - d : f.r * Math.sin(d / f.r);
    return { x: q.x + (to - d) * f.nx, y: q.y + (to - d) * f.ny };
  });
}

function trace(ctx: Ctx, points: Point[]) {
  ctx.beginPath();
  points.forEach((q, i) => (i ? ctx.lineTo(q.x, q.y) : ctx.moveTo(q.x, q.y)));
  ctx.closePath();
}

const ink = (a: number) => `rgba(8, 9, 12, ${a})`;

/** The sheet with a corner pulled back. The context's origin is the sheet's top left, one unit a CSS pixel. */
export function drawPeel(ctx: Ctx, p: Paper, f: Fold | null) {
  if (!f) {
    ctx.drawImage(p.front, 0, 0, p.w, p.h);
    return;
  }
  const turn = Math.atan2(f.ny, f.nx);
  const reach = Math.max(0, p.w * f.nx, p.h * f.ny, p.w * f.nx + p.h * f.ny) - f.s;
  const half = Math.PI * f.r;

  // Flat, up to the fold.
  strip(ctx, p.front, p, turn, -BIG, f.s, 1, 0);

  // The roll's shade on the sheet under it, only over the pad.
  const height = Math.min(1, reach / 60);
  ctx.save();
  ctx.beginPath();
  ctx.rect(0, 0, p.w, p.h);
  ctx.clip();
  ctx.rotate(turn);
  const under = ctx.createLinearGradient(f.s, 0, f.s + f.r * 2.6, 0);
  under.addColorStop(0, ink(0.26 * height));
  under.addColorStop(0.35, ink(0.16 * height));
  under.addColorStop(1, ink(0));
  ctx.fillStyle = under;
  ctx.globalCompositeOperation = 'destination-over';
  ctx.fillRect(f.s, -BIG, f.r * 2.6, 2 * BIG);
  ctx.restore();

  // Round the cylinder: the rising quarter shows its face, the falling quarter its back.
  const bend = (from: number, to: number, img: CanvasImageSource) => {
    const end = Math.min(to, reach);
    if (end <= from) return;
    const n = Math.max(1, Math.ceil(((end - from) / (half / 2)) * STRIPS));
    for (let i = 0; i < n; i++) {
      const d0 = from + ((end - from) * i) / n;
      const d1 = from + ((end - from) * (i + 1)) / n;
      const x0 = f.s + f.r * Math.sin(d0 / f.r);
      const x1 = f.s + f.r * Math.sin(d1 / f.r);
      if (Math.abs(x1 - x0) < 0.02) continue;
      const m = (x1 - x0) / (d1 - d0);
      strip(ctx, img, p, turn, Math.min(x0, x1) - 0.35, Math.max(x0, x1) + 0.35, m, x0 - m * (f.s + d0));
    }
  };
  const shade = (x0: number, x1: number, a0: number, a1: number) => {
    ctx.save();
    ctx.rotate(turn);
    ctx.globalCompositeOperation = 'source-atop';
    const g = ctx.createLinearGradient(x0, 0, x1, 0);
    g.addColorStop(0, ink(a0));
    g.addColorStop(1, ink(a1));
    ctx.fillStyle = g;
    ctx.fillRect(Math.min(x0, x1), -BIG, Math.abs(x1 - x0), 2 * BIG);
    ctx.restore();
  };
  bend(0, half / 2, p.front);
  shade(f.s, f.s + f.r, 0, 0.3);

  if (reach <= half / 2) return;
  const flap = flapOutline(p, f);
  // The flap's shade on the sheet it lies over: strokes a step wider each, never a blur.
  ctx.save();
  ctx.beginPath();
  ctx.rect(0, 0, p.w, p.h);
  ctx.clip();
  ctx.translate(-f.nx * f.r * 0.25, -f.ny * f.r * 0.25 + 3);
  ctx.lineJoin = 'round';
  trace(ctx, flap);
  ctx.strokeStyle = ink(0.013);
  for (let width = 3; width <= 39; width += 3) {
    ctx.lineWidth = width * height;
    ctx.stroke();
  }
  ctx.restore();

  bend(half / 2, half, p.back);
  if (reach > half) strip(ctx, p.back, p, turn, f.s - (reach - half) - 1, f.s + 0.35, -1, 2 * f.s + half);
  // The light along the crest, inside the flap alone.
  ctx.save();
  trace(ctx, flap);
  ctx.clip();
  ctx.rotate(turn);
  const crest = ctx.createLinearGradient(f.s + f.r, 0, f.s - f.r * 1.4, 0);
  crest.addColorStop(0, ink(0.3));
  crest.addColorStop(0.32, ink(0.07));
  crest.addColorStop(0.55, ink(0));
  crest.addColorStop(1, ink(0.05));
  ctx.fillStyle = crest;
  ctx.fillRect(f.s - reach, -BIG, reach + f.r, 2 * BIG);
  ctx.restore();
  trace(ctx, flap);
  ctx.lineWidth = 0.75;
  ctx.strokeStyle = p.rim;
  ctx.stroke();
}

/** A loose sheet: tilted `tilt` radians about its middle (a quarter turn is edge on), bent by `bend` across its height. */
export interface Loose {
  tilt: number;
  bend: number;
}

const ROWS = 26;

/** A loose sheet about the context's origin. */
export function drawFree(ctx: Ctx, p: Paper, { tilt, bend }: Loose) {
  const step = p.h / ROWS;
  const ys = [0];
  const zs = [0];
  for (let i = 0; i < ROWS; i++) {
    const a = tilt + bend * ((i + 0.5) / ROWS - 0.5);
    ys.push(ys[i]! + Math.cos(a) * step);
    zs.push(zs[i]! + Math.sin(a) * step);
  }
  const midY = (ys[0]! + ys[ROWS]!) / 2;
  const midZ = (zs[0]! + zs[ROWS]!) / 2;
  const rows = Array.from({ length: ROWS }, (_, i) => i).sort((a, b) => zs[a]! - zs[b]!);
  const srcH = p.front.height / ROWS;
  for (const i of rows) {
    const a = tilt + bend * ((i + 0.5) / ROWS - 0.5);
    const m = Math.cos(a);
    const y0 = ys[i]! - midY;
    const y1 = ys[i + 1]! - midY;
    const w = p.w * (1 + (zs[i]! - midZ) / 1600);
    const img = m >= 0 ? p.front : p.back;
    const h = Math.abs(y1 - y0);
    if (h < 0.01) continue;
    // Each row runs a pixel into its neighbours, on its own print, so no seam shows between two of them.
    const lap = Math.min(srcH, srcH / h);
    const top = Math.max(0, i * srcH - lap);
    const end = Math.min(p.front.height, (i + 1) * srcH + lap);
    const at = ((top - i * srcH) * h) / srcH;
    const tall = ((end - top) * h) / srcH;
    ctx.save();
    ctx.translate(-w / 2, y0);
    ctx.scale(1, m >= 0 ? 1 : -1);
    ctx.drawImage(img, 0, top, p.front.width, end - top, 0, at, w, tall);
    ctx.fillStyle = ink(0.3 * (1 - Math.abs(m)));
    ctx.fillRect(0, at, w, tall);
    ctx.restore();
  }
  // Edge on, the sheet is still as thick as paper.
  const flat = 1 - Math.min(1, Math.abs(ys[ROWS]! - ys[0]!) / 14);
  if (flat > 0) {
    ctx.globalAlpha = flat;
    ctx.fillStyle = p.edge;
    ctx.fillRect(-p.w / 2, -1, p.w, 2);
    ctx.globalAlpha = 1;
  }
}
