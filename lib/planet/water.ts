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

/** The longest step the springs take, s. A long frame is several of these, so it lands where short ones would have. */
export const STEP = 1 / 120;
/** The most time one frame makes up for, s: after a longer stall the water goes on from where it was seen. */
export const CATCH_UP = 0.1;

/**
 * How long a frame lasts. Browsers round the time they give a frame (a whole millisecond in Firefox and Safari), which
 * shows as a tremble, so a frame about as long as the ones before it counts as exactly that long.
 */
export class Beat {
  private usual = 1 / 60;

  /** `gap` is the time since the last frame, s, or `null` for the first one after a rest. */
  next(gap: number | null): number {
    if (gap === null || gap <= 0) return this.usual;
    if (gap < this.usual * 0.7) this.usual = Math.max(1 / 360, gap);
    else if (gap < this.usual * 1.45) this.usual += (gap - this.usual) * 0.08;
    else return Math.min(CATCH_UP, gap);
    return this.usual;
  }

  /** Whether a frame came late: this display has shown more in the time. */
  late(gap: number): boolean {
    return gap > Math.max(0.022, this.usual * 1.45);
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

/** Puts a drop where it is heading, at rest. */
export function settle(d: Drop): void {
  d.x = d.tx;
  d.y = d.ty;
  d.r = d.tr;
  d.vx = d.vy = d.vr = 0;
}

/** One step toward where it is heading. Says how far from rest it is: px, and px a second. */
export function spring(d: Drop, dt: number, stiffness: number, damping: number): number {
  d.vx += ((d.tx - d.x) * stiffness - d.vx * damping) * dt;
  d.vy += ((d.ty - d.y) * stiffness - d.vy * damping) * dt;
  d.vr += ((d.tr - d.r) * stiffness - d.vr * damping) * dt;
  d.x += d.vx * dt;
  d.y += d.vy * dt;
  d.r += d.vr * dt;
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
