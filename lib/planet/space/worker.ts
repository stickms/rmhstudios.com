/**
 * Draws the space (./fibres.ts) and the globe (../globe/glass.ts) on canvases of its own thread, so that nothing a page
 * does holds them up: while one page takes another's place, both go on turning. Each is drawn while something in it moves
 * and stops with the last frame on screen.
 */
import { WAVE, globe, layered, type Ball } from '../globe/glass';
import { COUNT, FAMILY, MOST, PARTS, VIEW, ellipses, ribbon, width } from './fibres';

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
  /** The canvas comes with the first; after that it says how a page stands that is not to move. */
  | { to: 'start'; canvas?: OffscreenCanvas; size: Size; view: number[]; inks: Inks }
  | { to: 'size'; size: Size }
  /** Another page: its view, its inks and where they come in, px of the window. */
  | { to: 'turn'; view: number[]; inks: Inks; from: Point; way: number }
  /** The same page in other colours. */
  | { to: 'inks'; inks: Inks }
  /** It is being left: the space starts to move before the next page is here. */
  | { to: 'leave'; way: number }
  | { to: 'scroll'; top: number; space: boolean }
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
export type Size = { width: number; height: number; dpr: number; flip: boolean; foot: number };
export type Box = { left: number; top: number; width: number; height: number; dpr: number };

type Layer = { inks: Inks; from: Point; at: number };
type Ctx = OffscreenCanvasRenderingContext2D;

const PHASE = VIEW.indexOf('phase');
/** How long a page's colour takes to fill the window, and another place's to fill the globe, ms. */
const FLOOD = 720;
const FILL = 460;
/** How far a page's px turn the space, in its two planes. */
const SCROLLED = [0.00016, 0.00011] as const;

let canvas: OffscreenCanvas | undefined;
let ctx: Ctx;
let size: Size;
let layers: Layer[] = [];
let level = 1;
let cost = 0;
let slow = 0;
let last = 0;
let asked = false;
let hidden = false;
/** Which of the two have something to draw. */
const due = { space: false, globe: false };
const shape = new Float64Array(COUNT * PARTS);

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
let view = new Springs(plain, 30, 10.4);
const scroll = { top: 0, now: 0 };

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

function wake(what: keyof typeof due): void {
  due[what] = true;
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
  if (due.space && canvas) {
    due.space = move(dt);
    // A machine that is slow at this draws fewer pixels while it moves, and the last frame in full.
    draw(due.space ? level : 1);
  }
  if (due.globe && panes.rest) {
    due.globe = turn(dt);
    drawGlobe(due.globe ? level : 1);
  }
  if (!due.space && !due.globe) return;
  cost += (performance.now() - began - cost) * 0.2;
  // One slow frame is somebody else's; three are its own.
  slow = performance.now() - began > 9 ? slow + 1 : 0;
  if ((cost > 7 || slow > 2) && level > 0.5) [level, cost, slow] = [level - 0.25, 4, 0];
  asked = true;
  ask(frame);
}

function move(dt: number): boolean {
  const turning = view.step(dt);
  scroll.now += (scroll.top - scroll.now) * (1 - Math.exp(-dt * 14));
  const now = performance.now();
  while (layers.length > 1 && now - layers[1]!.at > FLOOD) layers.shift();
  return turning || layers.length > 1 || Math.abs(scroll.top - scroll.now) > 0.5;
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
  } else if (other?.wet) wake('globe');
  if (!pane.wet) self.postMessage(on);
  pane.wet = true;
}

// ── The space ───────────────────────────────────────────────────────────────────────────────────────────────────

function draw(share: number): void {
  const off = canvas!;
  const scale = Math.min(size.dpr, 1.5) * share;
  const [w, h] = [Math.round(size.width * scale), Math.round(size.height * scale)];
  if (off.width !== w || off.height !== h) [off.width, off.height] = [w, h];
  // The page of 1600 by 1000 covers the window and keeps its end side.
  const fit = Math.max(size.width / 1600, size.height / 1000) * scale;
  const now = performance.now();
  const seen = Float64Array.from(view.now);
  seen[2]! += scroll.now * SCROLLED[0];
  seen[4]! += scroll.now * SCROLLED[1];
  ellipses(seen, shape);
  const put = () => {
    const side = size.flip ? -1 : 1;
    ctx.setTransform(side * fit, 0, 0, fit, size.flip ? 1600 * fit : w - 1600 * fit, (h - 1000 * fit) / 2);
  };
  const worlds = layers.map(({ inks, from, at }, n) => ({
    inks,
    from,
    grown: n === 0 ? 1 : Math.min(1, (now - at) / FLOOD),
  }));
  const plain = () => ctx.setTransform(1, 0, 0, 1, 0, 0);
  const outline = ({ from, grown: t }: (typeof worlds)[number]) => {
    plain();
    const [x, y] = [from[0] * scale, from[1] * scale];
    const whole = Math.hypot(Math.max(x, w - x), Math.max(y, h - y)) * 1.12;
    drop(x, y, whole * (1 - (1 - t) ** 3), (1 - t) * 0.09, t);
  };
  layered(
    ctx,
    worlds,
    ({ inks }, under) => {
      const ground = () => {
        plain();
        ctx.fillStyle = inks.ground;
        ctx.fillRect(0, 0, w, h);
      };
      if (!under) ground();
      put();
      lines(inks);
      if (under) ground();
    },
    outline,
  );
  const top = worlds.at(-1)!;
  if (top.grown < 1) {
    // The rim: a drop is brightest where it curves away.
    outline(top);
    ctx.strokeStyle = top.inks.lit;
    ctx.lineWidth = (1 - top.grown) * 13 * scale;
    ctx.stroke();
  }
  if (size.foot) {
    // On a phone it goes along with the page, and ends in the page's colour.
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    const from = h - size.foot * scale;
    const fade = ctx.createLinearGradient(0, from, 0, h);
    const { ground } = top.inks;
    for (const [at, part] of [
      // Not 0: that is a transparent black, and grey on the way.
      [0, 0.1],
      [1, 100],
    ] as const)
      fade.addColorStop(at, `color-mix(in oklab, ${ground} ${part}%, transparent)`);
    ctx.fillStyle = fade;
    ctx.fillRect(0, from, w, h - from);
  }
}

/** A drop's outline: nearly a circle, and trembling as it grows. */
function drop(x: number, y: number, r: number, tremble: number, t: number): void {
  ctx.beginPath();
  for (let k = 0; k <= 72; k++) {
    const a = (k / 72) * 2 * Math.PI;
    const wave = Math.sin(3 * a + t * 9) * 0.6 + Math.sin(5 * a - t * 13) * 0.4;
    const at = r * (1 + tremble * wave);
    ctx.lineTo(x + Math.cos(a) * at, y + Math.sin(a) * at);
  }
  ctx.closePath();
}

function lines(inks: Inks): void {
  // Ribbons first and threads over them.
  for (const wide of [true, false]) {
    for (let k = 0; k < COUNT; k++) {
      if (ribbon(k) !== wide) continue;
      const at = k * PARTS;
      const rx = shape[at + 2]!;
      if (rx <= 0) continue;
      const family = k < FAMILY[0] ? 0 : 1;
      const near = shape[at + 5]!;
      // One that grows past the window fades before it is let go.
      const far = Math.min(1, (MOST - rx) / 1200);
      ctx.globalAlpha = (wide ? (family === 0 ? 0.3 : 0.45) : 0.9) * far;
      ctx.strokeStyle = wide && family === 0 ? inks.set : inks.lit;
      ctx.lineWidth = width(family, wide, near);
      ctx.beginPath();
      ctx.ellipse(shape[at]!, shape[at + 1]!, rx, Math.min(rx, shape[at + 3]!), shape[at + 4]!, 0, 2 * Math.PI);
      ctx.stroke();
    }
  }
  ctx.globalAlpha = 1;
}

self.onmessage = ({ data }: MessageEvent<Told>) => {
  switch (data.to) {
    case 'start':
      size = data.size;
      if (data.canvas) {
        canvas = data.canvas;
        ctx = canvas.getContext('2d')!;
      }
      view = new Springs(data.view, 30, 10.4);
      layers = [{ inks: data.inks, from: [0, 0], at: 0 }];
      draw(1);
      self.postMessage('ready');
      return;
    case 'size':
      size = data.size;
      return wake('space');
    case 'inks':
      layers = [{ inks: data.inks, from: [0, 0], at: 0 }];
      return wake('space');
    case 'leave':
      view.speed[PHASE]! += data.way * 0.5;
      view.speed[2]! += data.way * 0.9;
      return wake('space');
    case 'turn':
      // As far as scrolling had turned it, it has turned.
      view.now[2]! += scroll.now * SCROLLED[0];
      view.now[4]! += scroll.now * SCROLLED[1];
      view.aim = onward(data.view, view.now, data.way * 0.25);
      layers = [layers.at(-1)!, { inks: data.inks, from: data.from, at: performance.now() }];
      scroll.top = scroll.now = 0;
      return wake('space');
    case 'scroll':
      roll.aim[0] = data.top * 0.0022;
      wake('globe');
      if (!data.space) return;
      scroll.top = data.top;
      if (level < 1) return;
      return wake('space');
    case 'hide':
      hidden = data.hidden;
      return void (hidden || (due.space || due.globe ? wake(due.space ? 'space' : 'globe') : 0));

    case 'pane': {
      const { name, box } = data;
      [flip, still] = [data.flip, data.still];
      if (data.canvas) panes[name] = { canvas: data.canvas, ctx: data.canvas.getContext('2d')!, box, wet: false };
      else if (panes[name]) panes[name].box = box;
      return wake('globe');
    }
    case 'ball':
      on = data.on;
      ball.aim = [data.ball.x, data.ball.y, data.ball.r];
      if (data.snap || still || !ball.now[2]) ball.set(ball.aim);
      return wake('globe');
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
      return wake('globe');
    case 'wave':
      if (still) return;
      waves.push({ at: data.at, from: performance.now() });
      heart.speed[PHASE]! += 0.4;
      heart.speed[2]! += 1.4;
      return wake('globe');
    case 'world': {
      const next = { inks: data.inks, from: data.from, at: performance.now() };
      const same = worlds.at(-1)?.inks.ground === next.inks.ground;
      if (data.snap || still || !worlds.length) worlds = [next];
      else if (!same) worlds = [worlds.at(-1)!, next];
      if (data.view) {
        heart.aim = onward(data.view, heart.now, same ? 0 : 0.12);
        if (data.snap || still) heart.set(heart.aim);
      }
      return wake('globe');
    }
    case 'roll':
      if (still) return;
      roll.speed[0]! += data.by;
      return wake('globe');
  }
};
