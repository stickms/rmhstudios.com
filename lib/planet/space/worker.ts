/**
 * Draws the globe (../globe/glass.ts) on canvases of its own thread, so that nothing a page does holds it up: while one
 * page takes another's place, it goes on turning. It is drawn while something in it moves and stops with the last frame
 * on screen.
 */
import { WAVE, globe, type Ball } from '../globe/glass';
import { VIEW } from './fibres';

export type Inks = {
  ground: string;
  set: string;
  lit: string;
  /** The shade of a ball of it. */
  deep: string;
  /** The place on screen. */
  signal: string;
  /** What glass splits the light into. */
  dyes: string[];
  night: boolean;
};
export type Point = [number, number];
/** The globe's two canvases: `rest` where it lives, `wide` the window it opens into on a phone. */
export type Pane = 'rest' | 'wide';
export type Told =
  | { to: 'scroll'; top: number }
  | { to: 'hide'; hidden: boolean }
  | { to: 'pane'; name: Pane; canvas?: OffscreenCanvas; box: Box; flip: boolean; still: boolean }
  /** Where the globe is to be, px of the window, and on which canvas. */
  | { to: 'ball'; ball: Ball; on: Pane; snap?: boolean }
  /** What its skin swells toward: angles from its middle. */
  | { to: 'swell'; here: number | null; hand: number | null }
  | { to: 'wave'; at: number }
  /** What is seen in it: another place's space, opening from the hand. */
  | { to: 'world'; view: number[] | null; inks: Inks; from: Point; snap?: boolean }
  | { to: 'roll'; by: number };
export type Box = { left: number; top: number; width: number; height: number; dpr: number };

type Layer = { inks: Inks; from: Point; at: number };
type Ctx = OffscreenCanvasRenderingContext2D;

const PHASE = VIEW.indexOf('phase');
/** How long another place's colour takes to fill the globe, ms. */
const FILL = 460;
let level = 1;
let cost = 0;
let slow = 0;
let last = 0;
let asked = false;
let hidden = false;
/** It has something to draw. */
let due = false;

/** Numbers on springs, so that a move begun on the way of another goes on from its speed. */
class Springs {
  now: Float64Array;
  speed: Float64Array;
  aim: number[];
  constructor(
    aim: ArrayLike<number>,
    private pull: number,
    private drag: number,
  ) {
    this.aim = Array.from(aim);
    this.now = Float64Array.from(aim);
    this.speed = new Float64Array(aim.length);
  }
  set(aim: ArrayLike<number>): void {
    this.aim = Array.from(aim);
    this.now.set(this.aim);
    this.speed.fill(0);
  }
  /** Takes a step of `dt` seconds and says whether anything still moves. */
  step(dt: number): boolean {
    const many = Math.max(1, Math.ceil(dt / 0.006));
    const h = dt / many;
    let left = 0;
    for (let i = 0; i < this.now.length; i++) {
      for (let n = 0; n < many; n++) {
        this.speed[i]! += (this.pull * (this.aim[i]! - this.now[i]!) - this.drag * this.speed[i]!) * h;
        this.now[i]! += this.speed[i]! * h;
      }
      const whole = Math.max(1, Math.abs(this.aim[i]!));
      left = Math.max(left, Math.abs(this.aim[i]! - this.now[i]!) / whole, Math.abs(this.speed[i]!) / whole / 4);
    }
    if (left > 0.0006) return true;
    this.set(this.aim);
    return false;
  }
}

/** The way to another view: along the shorter way round, and on by a turn, so that two pages that look alike still turn. */
const onward = (view: number[], from: ArrayLike<number>, by: number) =>
  view.map((n, i) =>
    i >= 2 && i <= 6
      ? n + Math.round((from[i]! - n) / (2 * Math.PI)) * 2 * Math.PI
      : i === PHASE
        ? n + Math.round(from[i]! - n) + by
        : n,
  );

const plain: number[] = VIEW.map((name) => (name === 'size' ? 330 : name === 'span' ? 1 : name === 'tilt' ? 0.5 : 0));
plain[0] = 1.15;
plain[1] = 0.6;

// ── The globe ───────────────────────────────────────────────────────────────────────────────────────────────────

type Drawn = { canvas: OffscreenCanvas; ctx: Ctx; box: Box; wet: boolean };
const panes: Partial<Record<Pane, Drawn>> = {};
let on: Pane = 'rest';
let flip = false;
let still = false;
const ball = new Springs([0, 0, 0], 210, 25);
const heart = new Springs(plain, 60, 14);
/** Its two swells: where, and how high as a share of the radius. */
const here = new Springs([0, 0], 240, 24);
const hand = new Springs([0, 0], 420, 34);
/** How much its insides are turned: by a hand, by scrolling. */
const roll = new Springs([0], 90, 15);
let worlds: Layer[] = [];
let waves: { at: number; from: number }[] = [];
let time = 0;

const ask = (run: (at: number) => void) =>
  'requestAnimationFrame' in self ? self.requestAnimationFrame(run) : setTimeout(() => run(performance.now()), 16);

function wake(): void {
  due = true;
  if (asked || hidden) return;
  asked = true;
  last = 0;
  ask(frame);
}

function frame(at: number): void {
  asked = false;
  if (hidden) return;
  const dt = last ? Math.min(0.05, (at - last) / 1000) : 1 / 120;
  last = at;
  const began = performance.now();
  if (due && panes.rest) {
    // A machine that is slow at this draws fewer pixels while it moves, and the last frame in full.
    due = turn(dt);
    drawGlobe(due ? level : 1);
  }
  if (!due) return;
  cost += (performance.now() - began - cost) * 0.2;
  // One slow frame is somebody else's; three are its own.
  slow = performance.now() - began > 9 ? slow + 1 : 0;
  if ((cost > 7 || slow > 2) && level > 0.5) [level, cost, slow] = [level - 0.25, 4, 0];
  asked = true;
  ask(frame);
}

function turn(dt: number): boolean {
  const now = performance.now();
  const moves = [ball, heart, here, hand, roll].map((springs) => springs.step(dt)).some(Boolean);
  while (worlds.length > 1 && now - worlds[1]!.at > FILL) worlds.shift();
  waves = waves.filter(({ from }) => now - from < WAVE);
  const going = moves || worlds.length > 1 || waves.length > 0;
  if (going) time += dt * 2.2;
  return going && !still;
}

function drawGlobe(share: number): void {
  const pane = panes[on] ?? panes.rest!;
  if (!worlds.length || ball.now[2]! < 1) return;
  const { box } = pane;
  const scale = Math.min(box.dpr, on === 'wide' ? 1.75 : 2) * share;
  const [w, h] = [Math.round(box.width * scale), Math.round(box.height * scale)];
  if (!w || !h) return;
  if (pane.canvas.width !== w || pane.canvas.height !== h) [pane.canvas.width, pane.canvas.height] = [w, h];
  const now = performance.now();
  pane.ctx.setTransform(1, 0, 0, 1, 0, 0);
  pane.ctx.clearRect(0, 0, w, h);
  pane.ctx.setTransform(scale, 0, 0, scale, -box.left * scale, -box.top * scale);
  const seen = Float64Array.from(heart.now);
  seen[2]! += roll.now[0]!;
  seen[4]! += roll.now[0]! * 0.7;
  const [x, y, r] = ball.now as unknown as [number, number, number];
  const swell = ([at, high]: ArrayLike<number> & Iterable<number>) => (high! > 0.002 ? { at: at!, high: high! } : null);
  globe(pane.ctx, {
    ball: { x, y, r },
    home: ball.speed.every((n) => n === 0),
    flip,
    here: swell(here.now),
    hand: swell(hand.now),
    waves: waves.map(({ at, from }) => ({ at, age: now - from })),
    time,
    worlds: worlds.map(({ inks, from, at }, n) => ({
      inks,
      from,
      grown: n === 0 ? 1 : 1 - (1 - Math.min(1, (now - at) / FILL)) ** 3,
    })),
    view: seen,
  });
  // The other canvas lets go only once this one has it: for a frame the same ball is on both.
  const other = panes[on === 'wide' ? 'rest' : 'wide'];
  if (other?.wet && pane.wet) {
    other.ctx.setTransform(1, 0, 0, 1, 0, 0);
    other.ctx.clearRect(0, 0, other.canvas.width, other.canvas.height);
    other.wet = false;
    if (on === 'rest') self.postMessage('home');
  } else if (other?.wet) wake();
  if (!pane.wet) self.postMessage(on);
  pane.wet = true;
}

self.onmessage = ({ data }: MessageEvent<Told>) => {
  switch (data.to) {
    case 'scroll':
      roll.aim[0] = data.top * 0.0022;
      return wake();
    case 'hide':
      hidden = data.hidden;
      return void (hidden || (due ? wake() : 0));

    case 'pane': {
      const { name, box } = data;
      [flip, still] = [data.flip, data.still];
      if (data.canvas) panes[name] = { canvas: data.canvas, ctx: data.canvas.getContext('2d')!, box, wet: false };
      else if (panes[name]) panes[name].box = box;
      return wake();
    }
    case 'ball':
      on = data.on;
      ball.aim = [data.ball.x, data.ball.y, data.ball.r];
      if (data.snap || still || !ball.now[2]) ball.set(ball.aim);
      return wake();
    case 'swell':
      for (const [spring, at, high] of [
        [here, data.here, 0.045],
        [hand, data.hand, 0.04],
      ] as const) {
        // One that was not there comes up where it is, and one that goes sinks where it was.
        if (at !== null && spring.aim[1] === 0 && Math.abs(spring.now[1]!) < 0.004) spring.now[0] = at;
        spring.aim = at === null ? [spring.now[0]!, 0] : [at, high];
        if (still) spring.set(spring.aim);
      }
      return wake();
    case 'wave':
      if (still) return;
      waves.push({ at: data.at, from: performance.now() });
      heart.speed[PHASE]! += 0.4;
      heart.speed[2]! += 1.4;
      return wake();
    case 'world': {
      const next = { inks: data.inks, from: data.from, at: performance.now() };
      const same = worlds.at(-1)?.inks.ground === next.inks.ground;
      if (data.snap || still || !worlds.length) worlds = [next];
      else if (!same) worlds = [worlds.at(-1)!, next];
      if (data.view) {
        heart.aim = onward(data.view, heart.now, same ? 0 : 0.12);
        if (data.snap || still) heart.set(heart.aim);
      }
      return wake();
    }
    case 'roll':
      if (still) return;
      roll.speed[0]! += data.by;
      return wake();
  }
};
