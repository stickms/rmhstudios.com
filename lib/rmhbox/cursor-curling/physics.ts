/**
 * RMHbox — Cursor Curling physics.
 *
 * Pure and fixed-step: the same throw and the same sweep ticks always end in the same place. The hub runs it (it is
 * the only authority on where a stone is); the client imports it for the aim preview and for interpolating between the
 * hub's position broadcasts, never to decide a result.
 *
 * Rink: 400 x 600, the house at (200, 100), stones launched from (200, 550). Per tick (33 ms) a moving stone loses
 * speed to friction (0.98, or 0.995 while its sweepers are keeping up), then moves; it stops under 0.1 px a tick.
 * Stones are equal circles and collide with a coefficient of restitution of 0.7. The side walls bounce; a stone whose
 * centre passes the top edge is out of play, and so is one that rests in the launch zone (y > 500).
 */

import { clamp } from '@/lib/core/math';

// ─── Constants (docs/rmhbox/design-spec/minigames-3.md §3.12) ───

export const CU_WIDTH = 400;
export const CU_HEIGHT = 600;
export const CU_HOUSE_CENTER = { x: 200, y: 100 } as const;
export const CU_BULLSEYE_RADIUS = 15;
export const CU_INNER_RADIUS = 40;
export const CU_OUTER_RADIUS = 70;
export const CU_HOUSE_RADIUS = 100;
export const CU_STONE_RADIUS = 12;
export const CU_LAUNCH_X = 200;
export const CU_LAUNCH_Y = 550;
/** A stone that rests below this line did not reach the playing area. */
export const CU_LAUNCH_ZONE_Y = 500;

export const CU_BASE_FRICTION = 0.98;
export const CU_SWEPT_FRICTION = 0.995;
export const CU_MAX_LAUNCH_SPEED = 15;
export const CU_TICK_MS = 33;
export const CU_STOP_THRESHOLD = 0.1;
export const CU_RESTITUTION = 0.7;
/** The widest throw, either side of straight up (30 degrees): a wider one only meets the side walls. */
export const CU_MAX_ANGLE = Math.PI / 6;
/** No slide lasts longer than this many ticks (about 20 s); whatever still moves is stopped where it is. */
export const CU_MAX_SLIDE_TICKS = 600;

export const CU_SWEEP_ZONE_RADIUS = 60;
export const CU_SWEEP_WINDOW_MS = 500;
export const CU_SWEEP_THRESHOLD = 6;

/** A position broadcast goes out every this many ticks (about 15 a second). */
export const CU_BROADCAST_EVERY_TICKS = 2;
/** The aim preview draws this share of the distance an unswept stone would travel. */
export const CU_PREVIEW_SHARE = 0.4;

// ─── Types ───

/** One stone. `moving` is false once it has stopped (or left the rink). */
export interface Stone {
  x: number;
  y: number;
  vx: number;
  vy: number;
  moving: boolean;
  inPlay: boolean;
}

export type Point = readonly [number, number];

export interface StepResult {
  /** Pairs of stone indexes that collided this tick. */
  collisions: Array<[number, number]>;
  /** Stones that left the rink over the top edge this tick. */
  leftRink: number[];
}

/** One throw's simulation: the stones on the rink (the thrown one last) and how far it has run. */
export interface Slide {
  stones: Stone[];
  /** Index of the thrown stone in `stones`. */
  thrown: number;
  tick: number;
  done: boolean;
}

/** An inclusive range of ticks during which the thrown stone was swept. */
export type SweepRun = readonly [number, number];

// ─── Helpers ───

/** Round to a tenth of a pixel, the precision the hub puts on the wire. */
export function round1(value: number): number {
  return Math.round(value * 10) / 10;
}

export function distanceToButton(x: number, y: number): number {
  return Math.hypot(x - CU_HOUSE_CENTER.x, y - CU_HOUSE_CENTER.y);
}

export function cloneStones(stones: readonly Stone[]): Stone[] {
  return stones.map((s) => ({ ...s }));
}

/** A stone at rest. */
export function restingStone(x: number, y: number): Stone {
  return { x, y, vx: 0, vy: 0, moving: false, inPlay: true };
}

/** The stone a throw launches: angle clamped to 30 degrees either side of straight up, power to 0..1. */
export function launchStone(angle: number, power: number): Stone {
  const a = clamp(Number.isFinite(angle) ? angle : 0, -CU_MAX_ANGLE, CU_MAX_ANGLE);
  const p = clamp(Number.isFinite(power) ? power : 0, 0, 1);
  const speed = p * CU_MAX_LAUNCH_SPEED;
  const vx = Math.sin(a) * speed;
  const vy = -Math.cos(a) * speed;
  const moving = Math.hypot(vx, vy) >= CU_STOP_THRESHOLD;
  return {
    x: CU_LAUNCH_X,
    y: CU_LAUNCH_Y,
    vx: moving ? vx : 0,
    vy: moving ? vy : 0,
    moving,
    inPlay: true,
  };
}

// ─── One tick ───

function collide(stones: Stone[], i: number, j: number): boolean {
  const a = stones[i]!;
  const b = stones[j]!;
  if (!a.inPlay || !b.inPlay || (!a.moving && !b.moving)) return false;
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const reach = CU_STONE_RADIUS * 2;
  const d2 = dx * dx + dy * dy;
  if (d2 >= reach * reach) return false;

  const d = Math.sqrt(d2);
  // Exactly on top of each other has no direction: push along the rink's length
  const nx = d > 1e-9 ? dx / d : 0;
  const ny = d > 1e-9 ? dy / d : -1;

  // Separate the overlap evenly
  const push = (reach - d) / 2;
  a.x -= nx * push;
  a.y -= ny * push;
  b.x += nx * push;
  b.y += ny * push;

  // Equal masses: the normal part of the relative velocity is exchanged, less the restitution
  const approach = (a.vx - b.vx) * nx + (a.vy - b.vy) * ny;
  if (approach > 0) {
    const share = ((1 + CU_RESTITUTION) / 2) * approach;
    a.vx -= share * nx;
    a.vy -= share * ny;
    b.vx += share * nx;
    b.vy += share * ny;
  }
  for (const s of [a, b]) {
    s.moving = Math.hypot(s.vx, s.vy) >= CU_STOP_THRESHOLD;
    if (!s.moving) {
      s.vx = 0;
      s.vy = 0;
    }
  }
  return true;
}

/**
 * Advance every moving stone by one tick, in place. `sweptIndex` is the stone whose sweepers are keeping up this tick
 * (friction 0.995), or -1.
 */
export function stepWorld(stones: Stone[], sweptIndex: number): StepResult {
  const result: StepResult = { collisions: [], leftRink: [] };

  for (let i = 0; i < stones.length; i++) {
    const s = stones[i]!;
    if (!s.inPlay || !s.moving) continue;
    const friction = i === sweptIndex ? CU_SWEPT_FRICTION : CU_BASE_FRICTION;
    s.vx *= friction;
    s.vy *= friction;
    if (Math.hypot(s.vx, s.vy) < CU_STOP_THRESHOLD) {
      s.vx = 0;
      s.vy = 0;
      s.moving = false;
      continue;
    }
    s.x += s.vx;
    s.y += s.vy;

    // The side walls bounce; the bottom keeps a recoiling stone on the rink
    if (s.x < CU_STONE_RADIUS) {
      s.x = CU_STONE_RADIUS;
      s.vx = Math.abs(s.vx);
    } else if (s.x > CU_WIDTH - CU_STONE_RADIUS) {
      s.x = CU_WIDTH - CU_STONE_RADIUS;
      s.vx = -Math.abs(s.vx);
    }
    if (s.y > CU_HEIGHT - CU_STONE_RADIUS) {
      s.y = CU_HEIGHT - CU_STONE_RADIUS;
      s.vy = -Math.abs(s.vy);
    }
    // Past the top edge it slides off and is out of play
    if (s.y < 0) {
      s.inPlay = false;
      s.moving = false;
      s.vx = 0;
      s.vy = 0;
      result.leftRink.push(i);
    }
  }

  for (let i = 0; i < stones.length; i++) {
    for (let j = i + 1; j < stones.length; j++) {
      if (collide(stones, i, j)) result.collisions.push([i, j]);
    }
  }
  return result;
}

/** True while any stone is still moving. */
export function anyMoving(stones: readonly Stone[]): boolean {
  return stones.some((s) => s.inPlay && s.moving);
}

/** A stone at rest in the launch zone did not make it onto the ice. Applied once a slide is over. */
export function settleStones(stones: Stone[]): void {
  for (const s of stones) {
    if (s.inPlay && s.y > CU_LAUNCH_ZONE_Y) s.inPlay = false;
    s.vx = 0;
    s.vy = 0;
    s.moving = false;
  }
}

// ─── A whole slide ───

/** Start a throw: the rink's resting stones plus the launched one (the input is not changed). */
export function startSlide(resting: readonly Stone[], angle: number, power: number): Slide {
  const stones = cloneStones(resting);
  stones.push(launchStone(angle, power));
  const slide: Slide = { stones, thrown: stones.length - 1, tick: 0, done: false };
  if (!anyMoving(stones)) finishSlide(slide);
  return slide;
}

function finishSlide(slide: Slide): void {
  settleStones(slide.stones);
  slide.done = true;
}

/**
 * Run one tick of a slide. `swept` is whether the thrown stone's sweepers kept up this tick. When nothing moves any
 * more, or the tick limit is reached, the slide is over and its stones are settled.
 */
export function advanceSlide(slide: Slide, swept: boolean): StepResult {
  if (slide.done) return { collisions: [], leftRink: [] };
  slide.tick += 1;
  const result = stepWorld(slide.stones, swept ? slide.thrown : -1);
  if (!anyMoving(slide.stones) || slide.tick >= CU_MAX_SLIDE_TICKS) finishSlide(slide);
  return result;
}

/** Whether tick `tick` falls in any of the runs. */
export function sweptAt(runs: readonly SweepRun[], tick: number): boolean {
  return runs.some(([from, to]) => tick >= from && tick <= to);
}

/** Replay a whole throw from its log: where the stones end up. The same inputs always give the same answer. */
export function replaySlide(
  resting: readonly Stone[],
  angle: number,
  power: number,
  sweepRuns: readonly SweepRun[] = [],
): Slide {
  const slide = startSlide(resting, angle, power);
  while (!slide.done) advanceSlide(slide, sweptAt(sweepRuns, slide.tick + 1));
  return slide;
}

// ─── Sweeping ───

/**
 * Whether a sweep stroke at (x, y) is in the zone: within 60 px of the moving stone and ahead of it (the half-plane
 * its velocity points into).
 */
export function inSweepZone(stone: Pick<Stone, 'x' | 'y' | 'vx' | 'vy'>, x: number, y: number): boolean {
  const speed = Math.hypot(stone.vx, stone.vy);
  if (speed === 0) return false;
  const dx = x - stone.x;
  const dy = y - stone.y;
  if (Math.hypot(dx, dy) > CU_SWEEP_ZONE_RADIUS) return false;
  return dx * stone.vx + dy * stone.vy >= 0;
}

/** Strokes (in simulation milliseconds) still inside the window that ends at `nowMs`. */
export function pruneStrokes(strokes: readonly number[], nowMs: number): number[] {
  return strokes.filter((at) => at > nowMs - CU_SWEEP_WINDOW_MS && at <= nowMs);
}

/** A sweeper keeps the stone swept while at least six strokes landed in the last 500 ms. */
export function isSweeping(strokes: readonly number[], nowMs: number): boolean {
  return pruneStrokes(strokes, nowMs).length >= CU_SWEEP_THRESHOLD;
}

// ─── The client's helpers ───

/**
 * The first share of the path an unswept stone would take from the launch point with nothing else on the rink: the
 * aim preview. Returns the sampled points (every few ticks) and where the whole path would end.
 */
export function previewPath(angle: number, power: number): { points: Point[]; stop: Point } {
  const slide = startSlide([], angle, power);
  const path: Point[] = [[slide.stones[0]!.x, slide.stones[0]!.y]];
  let travelled = 0;
  let prev: Point = path[0]!;
  while (!slide.done) {
    advanceSlide(slide, false);
    const s = slide.stones[0]!;
    travelled += Math.hypot(s.x - prev[0], s.y - prev[1]);
    prev = [s.x, s.y];
    if (slide.tick % 3 === 0 || slide.done) path.push(prev);
  }
  const stop = path[path.length - 1]!;
  const limit = travelled * CU_PREVIEW_SHARE;
  const points: Point[] = [path[0]!];
  let run = 0;
  for (let i = 1; i < path.length; i++) {
    const a = path[i - 1]!;
    const b = path[i]!;
    run += Math.hypot(b[0] - a[0], b[1] - a[1]);
    if (run > limit) break;
    points.push(b);
  }
  return { points, stop };
}

/** How far between two broadcasts `now` is, 0 at the earlier one and 1 at the later (clamped). */
export function interpolationFactor(prevAt: number, nextAt: number, now: number): number {
  if (nextAt <= prevAt) return 1;
  return clamp((now - prevAt) / (nextAt - prevAt), 0, 1);
}

/** Positions between two broadcasts of the same stones, linearly. A stone missing from `from` is taken from `to`. */
export function interpolateStones(from: readonly Point[], to: readonly Point[], t: number): Point[] {
  const f = clamp(t, 0, 1);
  return to.map((end, i) => {
    const start = from[i] ?? end;
    return [start[0] + (end[0] - start[0]) * f, start[1] + (end[1] - start[1]) * f] as const;
  });
}
