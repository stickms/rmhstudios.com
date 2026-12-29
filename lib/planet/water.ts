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

  rest(): void {
    this.height.fill(0);
    this.speed.fill(0);
  }
}
