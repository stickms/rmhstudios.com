/**
 * The globe itself, drawn by the space's worker (../space/worker.ts): a ball of clear glass in the page's own colours with
 * the page's own space in it. Its skin is water: it swells toward the place on screen and toward the hand, and a press
 * sends a wave round it.
 */
import { COUNT, FAMILY, MOST, PARTS, VIEW, ellipses, ribbon, width } from '../space/fibres';
import type { Inks } from '../space/worker';

export interface Ball {
  x: number;
  y: number;
  r: number;
}
type Ctx = OffscreenCanvasRenderingContext2D;
type Swell = { at: number; high: number; wide: number };

const TURN = 2 * Math.PI;
const X = VIEW.indexOf('x');
const SIZE = VIEW.indexOf('size');
/** How long a wave runs round the skin, ms. */
export const WAVE = 1100;

/** The skin, `grow` px further out. */
function skin(ctx: Ctx, { x, y, r }: Ball, swells: readonly Swell[], time: number, grow = 0): void {
  ctx.beginPath();
  const many = r > 90 ? 144 : 72;
  for (let i = 0; i <= many; i++) {
    const a = (i / many) * TURN;
    let out = r + grow;
    for (const { at, high, wide } of swells) {
      const d = Math.atan2(Math.sin(a - at), Math.cos(a - at)) / wide;
      if (d * d < 18) out += high * Math.exp(-d * d * 0.5);
    }
    out += r * 0.0035 * (Math.sin(3 * a + time) + 0.6 * Math.sin(5 * a - 1.3 * time));
    ctx.lineTo(x + Math.cos(a) * out, y + Math.sin(a) * out);
  }
  ctx.closePath();
}

const white = (a: number) => `rgb(255 255 255 / ${a})`;
/** Never 0: a colour of no share at all is a transparent black, and a fade to it is grey on the way. */
const clear = (ink: string, share: number) => `color-mix(in oklab, ${ink} ${share}%, transparent)`;
const mix = (a: string, b: string, share: number) => `color-mix(in oklab, ${a} ${share}%, ${b})`;

const shape = new Float64Array(COUNT * PARTS);
/** The space of a view, filling the ball. */
export function inside(ctx: Ctx, ball: Ball, view: ArrayLike<number>, inks: Inks): void {
  const seen = Float64Array.from(view);
  seen[SIZE] = 330;
  seen[X] = seen[X + 1] = 0;
  ellipses(seen, shape);
  ctx.save();
  ctx.translate(ball.x + ball.r * 0.12, ball.y);
  const scale = (ball.r / 330) * 0.7;
  ctx.scale(scale, scale);
  // A small ball shows fewer and stronger threads.
  const small = ball.r < 90;
  const thick = small ? 0.9 / scale / 2 : 1;
  for (const broad of [true, false]) {
    for (let k = 0; k < COUNT; k++) {
      if (ribbon(k) !== broad || (small && !broad && k % 3 !== 1)) continue;
      const at = k * PARTS;
      const rx = shape[at + 2]!;
      if (rx <= 0) continue;
      const family = k < FAMILY[0] ? 0 : 1;
      const line = width(family, broad, shape[at + 5]!) * (broad ? 1 : thick);
      ctx.beginPath();
      ctx.ellipse(shape[at]!, shape[at + 1]!, rx, Math.min(rx, shape[at + 3]!), shape[at + 4]!, 0, TURN);
      ctx.globalAlpha = (broad ? (family === 0 ? 0.5 : 0.62) : 0.85) * Math.min(1, (MOST - rx) / 1200);
      ctx.strokeStyle = broad && family === 0 ? inks.set : inks.lit;
      ctx.lineWidth = line;
      ctx.stroke();
      if (broad) {
        // A ribbon is a band of glass: lit along its middle.
        ctx.globalAlpha *= inks.night ? 0.35 : 0.8;
        ctx.strokeStyle = inks.night ? inks.lit : white(1);
        ctx.lineWidth = line * 0.12;
        ctx.stroke();
      }
    }
  }
  ctx.restore();
  ctx.globalAlpha = 1;
}

export interface Seen {
  ball: Ball;
  /** It stands where it lives, and does not grow or move. */
  home: boolean;
  /** Which way the names stand: the light comes from there. */
  flip: boolean;
  here: { at: number; high: number } | null;
  hand: { at: number; high: number } | null;
  waves: readonly { at: number; age: number }[];
  time: number;
  /** What is in it, the oldest first: the ones after it are drops that open from the hand, `grown` 0 to 1. */
  worlds: readonly { inks: Inks; grown: number; from: [number, number] }[];
  view: ArrayLike<number>;
}

/**
 * Two worlds, the newer as a drop that opens over the older. The newer is drawn, cut once to its outline, and the older laid
 * under it. (To draw through a clip instead cuts every thread by itself: that was fifteen times the work.)
 * `paint` draws a world, `under` telling it that what it draws first is on top.
 */
export function layered<W extends { grown: number }>(
  ctx: Ctx,
  worlds: readonly W[],
  paint: (world: W, under: boolean) => void,
  outline: (world: W) => void,
): void {
  const [old, now] = [worlds.at(-2), worlds.at(-1)!];
  paint(now, false);
  if (!old || now.grown >= 1) return;
  ctx.globalAlpha = 1;
  ctx.globalCompositeOperation = 'destination-in';
  outline(now);
  ctx.fillStyle = '#000';
  ctx.fill();
  ctx.globalCompositeOperation = 'destination-over';
  paint(old, true);
  ctx.globalCompositeOperation = 'source-over';
}

/**
 * PLATES. What does not move in the glass (its depth, its shade, its shine) depends on the inks alone, so each is painted
 * once. While the globe stands where it lives a plate is the canvas's own size and is laid down as it is; while it grows it
 * is a drawing of the whole ball, put at any size, which costs a little more.
 */
const plates = new Map<string, OffscreenCanvas>();
/** How far a plate reaches, in the ball's radius. */
const REACH = 1.24;
/** Two worlds' plates and those of the one before, for two sizes. */
const KEPT = 12;

function plate(name: string, make: () => OffscreenCanvas): OffscreenCanvas {
  const made = plates.get(name) ?? make();
  // The one used last goes last.
  plates.delete(name);
  plates.set(name, made);
  if (plates.size > KEPT) plates.delete(plates.keys().next().value!);
  return made;
}

type Stops = readonly (readonly [number, string])[];
function round(ctx: Ctx, r: number, from: readonly [number, number, number], to: number, stops: Stops): void {
  const g = ctx.createRadialGradient(from[0] * r, from[1] * r, from[2] * r, 0, 0, to * r);
  for (const [at, ink] of stops) g.addColorStop(at, ink);
  ctx.fillStyle = g;
  ctx.fillRect(-REACH * r, -REACH * r, 2 * REACH * r, 2 * REACH * r);
}

type Paint = { name: string; draw: (ctx: Ctx, r: number) => void };

/** The light it gathers falls beside it. */
const shade = ({ deep, night }: Inks): Paint => ({
  name: `shade ${deep}`,
  draw: (ctx, r) => {
    const g = ctx.createRadialGradient(r * 0.03, r * 0.06, r * 0.82, r * 0.03, r * 0.06, r * 1.17);
    g.addColorStop(0, clear(deep, night ? 80 : 42));
    g.addColorStop(0.45, clear(deep, night ? 36 : 14));
    g.addColorStop(1, clear(deep, 0.1));
    ctx.fillStyle = g;
    ctx.fillRect(-REACH * r, -REACH * r, 2 * REACH * r, 2 * REACH * r);
  },
});

/** Thin in the middle and deep at the edge, as a ball of water is, with the light gathered low on the far side. */
const depth = ({ ground, set, lit, deep, night }: Inks, flip: boolean): Paint => ({
  name: `depth ${flip} ${ground} ${set} ${lit}`,
  draw: (ctx, r) =>
    round(ctx, r, [flip ? -0.3 : 0.3, 0.42, 0], 1.04, [
      [0, night ? mix(set, ground, 55) : mix(lit, ground, 92)],
      [0.5, ground],
      [0.84, mix(set, ground, 62)],
      [1, mix(set, deep, night ? 72 : 84)],
    ]),
});

const shine = ({ night, dyes }: Inks, flip: boolean, small: boolean): Paint => ({
  name: `shine ${flip} ${small} ${night} ${dyes}`,
  draw: (ctx, r) => {
    // Toward the edge glass is a mirror (Schlick).
    round(ctx, r, [0, 0, 0.7], 1.01, [
      [0, white(0)],
      [0.68, white(night ? 0.04 : 0.14)],
      [0.93, white(night ? 0.2 : 0.62)],
      [1, white(night ? 0.06 : 0.25)],
    ]);
    // And it splits the light: the theme's four colours in one sweep round the far side, gone at both ends.
    const sweep = ctx.createConicGradient(flip ? 0 : Math.PI, 0, 0);
    const inks = flip ? [...dyes].reverse() : dyes;
    sweep.addColorStop(0.16, clear(inks[0]!, 0.1));
    inks.forEach((dye, n) => sweep.addColorStop(0.26 + n * 0.16, dye));
    sweep.addColorStop(0.84, clear(inks[3]!, 0.1));
    ctx.strokeStyle = sweep;
    const lines: [number, number][] = small
      ? [[0.06, 0.5]]
      : [
          [0.07, 0.12],
          [0.036, 0.2],
          [0.011, 0.55],
        ];
    for (const [line, alpha] of lines) {
      ctx.beginPath();
      ctx.arc(0, 0, r * 0.968, 0, TURN);
      ctx.globalAlpha = alpha;
      ctx.lineWidth = r * line;
      ctx.stroke();
    }
    ctx.globalAlpha = 1;
    // A window on its shoulder.
    ctx.rotate((flip ? -1 : 1) * (small ? -0.5 : 0.36));
    const pane = ctx.createLinearGradient(0, -r * 0.93, 0, -r * 0.72);
    pane.addColorStop(0, white(night ? 0.42 : 0.95));
    pane.addColorStop(1, white(0));
    ctx.fillStyle = pane;
    ctx.beginPath();
    ctx.ellipse(0, -r * 0.8, r * 0.42, r * 0.13, 0, 0, TURN);
    ctx.fill();
  },
});

export function globe(ctx: Ctx, { ball, home, flip, here, hand, waves, time, worlds, view }: Seen): void {
  const { x, y, r } = ball;
  const last = worlds.at(-1)!.inks;
  const { night } = last;
  const swells: Swell[] = [];
  if (here) swells.push({ at: here.at, high: here.high * r, wide: 0.13 });
  if (hand) swells.push({ at: hand.at, high: hand.high * r, wide: 0.17 });
  for (const { at, age } of waves) {
    const t = age / WAVE;
    const high = r * 0.045 * (1 - t) ** 2 * Math.min(1, t * 12);
    for (const way of [1, -1]) swells.push({ at: at + way * t * 2.9, high, wide: 0.1 + 0.12 * t });
  }
  const put = ({ name, draw }: Paint) => {
    const at = ctx.getTransform();
    const { width, height } = ctx.canvas;
    if (home) {
      const made = plate(`${name} ${width} ${height} ${at.e} ${at.f} ${r}`, () => {
        const canvas = new OffscreenCanvas(width, height);
        const own = canvas.getContext('2d')!;
        own.setTransform(at);
        own.translate(x, y);
        draw(own, r);
        return canvas;
      });
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.drawImage(made, 0, 0);
      return ctx.setTransform(at);
    }
    const made = plate(name, () => {
      const canvas = new OffscreenCanvas(560, 560);
      const own = canvas.getContext('2d')!;
      own.translate(280, 280);
      draw(own, 280 / REACH);
      return canvas;
    });
    ctx.drawImage(made, x - REACH * r, y - REACH * r, 2 * REACH * r, 2 * REACH * r);
  };

  layered(
    ctx,
    worlds,
    ({ inks }, under) => {
      if (!under) put(depth(inks, flip));
      inside(ctx, ball, view, inks);
      if (under) put(depth(inks, flip));
    },
    ({ grown, from }) => {
      ctx.beginPath();
      ctx.arc(from[0], from[1], (Math.hypot(from[0] - x, from[1] - y) + r * 1.1) * grown, 0, TURN);
    },
  );
  const { inks, grown, from } = worlds.at(-1)!;
  if (grown < 1) {
    ctx.beginPath();
    ctx.arc(from[0], from[1], (Math.hypot(from[0] - x, from[1] - y) + r * 1.1) * grown, 0, TURN);
    ctx.strokeStyle = inks.lit;
    ctx.lineWidth = (1 - grown) * r * 0.05;
    ctx.stroke();
  }
  put(shine(last, flip, r < 90));
  ctx.globalCompositeOperation = 'destination-in';
  skin(ctx, ball, swells, time);
  ctx.fillStyle = '#000';
  ctx.fill();
  ctx.globalCompositeOperation = 'destination-over';
  put(shade(last));
  ctx.globalCompositeOperation = 'source-over';

  skin(ctx, ball, swells, time, -0.75);
  ctx.strokeStyle = white(night ? 0.34 : 0.85);
  ctx.lineWidth = 1.5;
  ctx.stroke();

  if (here) {
    // You are here: a drop in the signal's colour, held in the swell.
    const [dx, dy] = [Math.cos(here.at), Math.sin(here.at)];
    const far = r * (1 + here.high) - 9;
    const bead = (cx: number, cy: number, size: number, ink: string) => {
      ctx.beginPath();
      ctx.arc(x + dx * far + cx, y + dy * far + cy, size, 0, TURN);
      ctx.fillStyle = ink;
      ctx.fill();
    };
    bead(0, 0, 5.5, last.signal);
    bead(-1.6, -1.8, 1.5, white(0.9));
  }
}
