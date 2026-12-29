/** What moves the planet (lib/planet/planet.ts): drops on springs, and a skin that carries a touch along itself. */

export interface Drop {
  x: number;
  y: number;
  r: number;
  vx: number;
  vy: number;
  vr: number;
  /** Where it is heading. */
  tx: number;
  ty: number;
  tr: number;
}

export const drop = (): Drop => ({ x: 0, y: 0, r: 0, vx: 0, vy: 0, vr: 0, tx: 0, ty: 0, tr: 0 });

export function aim(d: Drop, x: number, y: number, r: number): void {
  d.tx = x;
  d.ty = y;
  d.tr = r;
}

/** What is left of a distance closed at `rate` a second, after `dt`: the same path however long the frames are. */
export const ease = (dt: number, rate: number): number => 1 - Math.exp(-dt * rate);

/** The longest step the springs take, s: one frame of a 240 Hz display. A longer frame is several of these. */
export const STEP = 1 / 240;
/** The most time one frame makes up for, s: after a longer stall the water goes on from where it was seen. */
export const CATCH_UP = 0.1;

/**
 * How long a frame lasts. Browsers round the time they give a frame (a whole millisecond in Firefox and Safari), which
 * shows as a tremble, so a frame about as long as the ones before it counts as exactly that long.
 */
export class Beat {
  private usual = 1 / 60;
  /** The shortest frame this display has kept up, s: its own rate, once something light enough has moved on it. */
  best = 1 / 60;
  private run = 0;
  private length = 1;

  /** `gap` is the time since the last frame, s, or `null` for the first one after a rest. */
  next(gap: number | null): number {
    if (gap === null || gap <= 0) return this.usual;
    // Eight alike in a row: after a held-up frame one or two come early, and those say nothing.
    if (Math.abs(gap - this.length) < this.length * 0.3) this.run++;
    else [this.run, this.length] = [0, gap];
    this.length += (gap - this.length) * 0.2;
    if (this.run > 8 && this.length < this.best) this.best = Math.max(1 / 360, this.length);
    if (gap < this.usual * 0.7) this.usual = Math.max(1 / 360, gap);
    else if (gap < this.usual * 1.45) this.usual += (gap - this.usual) * 0.08;
    else return Math.min(CATCH_UP, gap);
    return this.usual;
  }

  /** Whether a frame came late. `keen` asks for the display's own rate, and otherwise 60 a second is enough. */
  late(gap: number, keen: boolean): boolean {
    return gap > (keen ? this.best : Math.max(this.best, 1 / 75)) * 1.6;
  }
}

/** A drop as six numbers, to a hundredth, and back. */
export const pack = (d: Drop): number[] => [d.x, d.y, d.r, d.vx, d.vy, d.vr].map((n) => Math.round(n * 100) / 100);
export function unpack(d: Drop, kept: readonly number[] | undefined): void {
  if (kept?.length !== 6 || !kept.every(Number.isFinite)) return;
  [d.x, d.y, d.r, d.vx, d.vy, d.vr] = kept as [number, number, number, number, number, number];
}

/** Carries a drop along with what it stands on, speed and all: it does not trail it. */
export function carry(d: Drop, dx: number, dy: number): void {
  d.x += dx;
  d.y += dy;
}

/** The most the globe rolls with the page, radians a second: faster, its dots seem to run backwards. */
const ROLL_MOST = 3.6;
/** How fast it rolls while the page moves at `speed`, px a second: one to one at reading speed, less and less past it. */
export const rollSpeed = (speed: number): number => ROLL_MOST * Math.tanh(speed / 60 / ROLL_MOST);

/** `n` held within `most` either way, softly. */
export const within = (n: number, most: number): number => most * Math.tanh(n / most);

/** How long the open planet's ring takes to wind in on its way home, s. */
export const CLOSING = 0.55;
/** How much of the ring is left `t` seconds into that, 1 to 0: it holds for a moment, and lands softly. */
export function winding(t: number): number {
  const s = Math.min(1, Math.max(0, t / CLOSING));
  return 1 - s * s * (3 - 2 * s);
}
/** How far it has turned by then, radians: pushed off within a few frames, and running down from there. */
const SPIN = 13;
const DOWN = 2.6;
const PUSH = 26;
export const whirl = (t: number): number =>
  SPIN * ((1 - Math.exp(-DOWN * t)) / DOWN - (1 - Math.exp(-(DOWN + PUSH) * t)) / (DOWN + PUSH));

/** Turns a drop about a point, and its speed with it. */
export function swing(d: Drop, about: { x: number; y: number }, cos: number, sin: number): void {
  const [x, y] = [d.x - about.x, d.y - about.y];
  d.x = about.x + x * cos - y * sin;
  d.y = about.y + x * sin + y * cos;
  [d.vx, d.vy] = [d.vx * cos - d.vy * sin, d.vx * sin + d.vy * cos];
}

/** Puts a drop where it is heading, at rest. */
export function settle(d: Drop): void {
  d.x = d.tx;
  d.y = d.ty;
  d.r = d.tr;
  d.vx = d.vy = d.vr = 0;
}

/**
 * One step toward where it is heading: the spring's own equation solved, not added up, so one long step lands exactly where
 * many short ones do and no frame rate can shake it. Says how far from rest it is: px, and px a second.
 */
export function spring(d: Drop, dt: number, stiffness: number, damping: number): number {
  const half = damping / 2;
  const under = stiffness - half * half;
  const w = Math.sqrt(Math.abs(under)) || 1e-3;
  const fall = Math.exp(-half * dt);
  const c = fall * (under > 0 ? Math.cos(w * dt) : Math.cosh(w * dt));
  const s = (fall * (under > 0 ? Math.sin(w * dt) : Math.sinh(w * dt))) / w;
  // From (off, speed) now to (off, speed) then.
  const [a, b, e] = [c + half * s, -stiffness * s, c - half * s];
  const [ox, oy, or] = [d.x - d.tx, d.y - d.ty, d.r - d.tr];
  d.x = d.tx + a * ox + s * d.vx;
  d.y = d.ty + a * oy + s * d.vy;
  d.r = d.tr + a * or + s * d.vr;
  d.vx = b * ox + e * d.vx;
  d.vy = b * oy + e * d.vy;
  d.vr = b * or + e * d.vr;
  return (
    Math.abs(d.vx) +
    Math.abs(d.vy) +
    Math.abs(d.vr) +
    Math.abs(d.tx - d.x) +
    Math.abs(d.ty - d.y) +
    Math.abs(d.tr - d.r)
  );
}

/** How many points the skin is held at, along the window's edge. */
export const POINTS = 96;
const TENSION = 1500;
const HOLD = 42;
const DRAG = 3.6;

/** The planet's edge as a string of water: how far it stands out at each point, px. */
export class Skin {
  readonly height = new Float32Array(POINTS);
  private readonly speed = new Float32Array(POINTS);

  /** One step. `push` is the force at a point (0 to 1 along the edge), px a second squared. */
  step(dt: number, push?: (along: number) => number): number {
    const { height, speed } = this;
    let busy = 0;
    for (let i = 0; i < POINTS; i++) {
      const here = height[i]!;
      const around = height[Math.max(0, i - 1)]! + height[Math.min(POINTS - 1, i + 1)]! - 2 * here;
      const force = around * TENSION - here * HOLD - speed[i]! * DRAG + (push ? push(i / (POINTS - 1)) : 0);
      speed[i] = speed[i]! + force * dt;
    }
    for (let i = 0; i < POINTS; i++) {
      height[i] = height[i]! + speed[i]! * dt;
      busy += Math.abs(speed[i]!);
    }
    return busy;
  }

  /** How far the skin stands out at a point, 0 to 1 along the edge. */
  at(along: number): number {
    const p = Math.min(0.9999, Math.max(0, along)) * (POINTS - 1);
    const i = Math.floor(p);
    return this.height[i]! + (this.height[i + 1]! - this.height[i]!) * (p - i);
  }

  /** A drop falls in at a point. */
  splash(along: number, force: number): void {
    const middle = Math.round(along * (POINTS - 1));
    for (let i = Math.max(0, middle - 4); i <= Math.min(POINTS - 1, middle + 4); i++) {
      this.speed[i] = this.speed[i]! + force * Math.exp(-((i - middle) ** 2) / 3);
    }
  }

  /** The whole skin, height and speed, to a tenth; and back. */
  pack(): number[] {
    return [...this.height, ...this.speed].map((n) => Math.round(n * 10) / 10);
  }
  unpack(kept: readonly number[] | undefined): void {
    if (kept?.length !== POINTS * 2 || !kept.every(Number.isFinite)) return;
    this.height.set(kept.slice(0, POINTS));
    this.speed.set(kept.slice(POINTS));
  }

  rest(): void {
    this.height.fill(0);
    this.speed.fill(0);
  }
}
