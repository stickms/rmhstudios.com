/**
 * Rigid-body arithmetic for the momentum field, kept pure (no three.js, no DOM) so it is testable.
 *
 * Bodies are spheres for collision (each mesh is drawn inside its sphere), with a position, a velocity, an
 * orientation quaternion and an angular velocity. A step:
 *   1. forces: gravity, a soft tether pulling each body back toward its home, and drag
 *   2. a dragged body is steered toward the hand by a critically damped spring
 *   3. semi-implicit Euler integration (velocity, then position; quaternion from angular velocity)
 *   4. sphere-sphere contacts: positional correction split by inverse mass, then a restitution impulse along the
 *      normal and a friction impulse along the tangent that also spins both bodies
 *   5. the pointer, when given, is an immovable moving sphere that shoves what it meets
 *   6. the box walls bounce bodies back with restitution
 * Steps are substepped at <= 1/120 s, so a hard throw does not tunnel. Nothing allocates per step.
 */
import { clamp } from '@/lib/core/math';

/**
 * Closing speed (units/s) below which a contact is resting, not a bounce. About two substeps of gravity at g = 19.6:
 * without it a body on the floor (or on another) re-bounces a little every substep and never comes to rest.
 */
export const REST_SPEED = 0.35;

export interface Body {
  x: number;
  y: number;
  z: number;
  vx: number;
  vy: number;
  vz: number;
  /** Orientation quaternion (x, y, z, w). */
  qx: number;
  qy: number;
  qz: number;
  qw: number;
  /** Angular velocity, rad/s. */
  wx: number;
  wy: number;
  wz: number;
  /** Collision radius. */
  r: number;
  /** Mass (> 0). */
  m: number;
  /** Where the tether pulls it. */
  hx: number;
  hy: number;
  hz: number;
  /** Seconds it has been (nearly) still; at SLEEP_AFTER it sleeps and is skipped until woken. */
  idle: number;
  /** Position at the start of the current substep (scratch, for measuring how far it really moved). */
  ox: number;
  oy: number;
  oz: number;
}

/** Squared speed (how far it actually moved in a substep, per second) plus squared spin under which it is still. */
export const SLEEP_EPS = 0.05;
/** Seconds of stillness before a body sleeps. */
export const SLEEP_AFTER = 0.5;

export const isAsleep = (b: Body): boolean => b.idle >= SLEEP_AFTER;

/** Wakes a body (a tap, a throw, a hard hit). */
export function wakeBody(b: Body): void {
  b.idle = 0;
}

/** Wakes every body: something moved that others may have been resting on. */
export function wakeAll(bodies: readonly Body[]): void {
  for (const b of bodies) b.idle = 0;
}

export interface Bounds {
  /** Half extents of the box, centred on the origin. */
  x: number;
  y: number;
  z: number;
}

export interface WorldOptions {
  /** Acceleration, units/s^2 (y up). */
  gravity: { x: number; y: number; z: number };
  /** Spring constant pulling bodies home, 1/s^2. 0 = free. */
  tether: number;
  /** Linear drag per second (velocity multiplied by exp(-drag * dt)). */
  drag: number;
  /** Angular drag per second. */
  spinDrag: number;
  /** Bounciness of contacts, 0..1. */
  restitution: number;
  /** Tangential friction at contacts, 0..1 (also what turns glancing blows into spin). */
  friction: number;
  bounds: Bounds;
}

export const DEFAULT_WORLD: WorldOptions = {
  gravity: { x: 0, y: 0, z: 0 },
  tether: 1.6,
  drag: 1.1,
  spinDrag: 0.9,
  restitution: 0.62,
  friction: 0.25,
  bounds: { x: 5, y: 3, z: 1.5 },
};

export interface Drag {
  /** Index of the body in hand, or -1. */
  index: number;
  /** Where the hand wants it. */
  tx: number;
  ty: number;
  tz: number;
}

export interface Pointer {
  active: boolean;
  x: number;
  y: number;
  z: number;
  vx: number;
  vy: number;
  vz: number;
  r: number;
}

export function makeBody(x: number, y: number, z: number, r: number, m = r * r * r): Body {
  return { x, y, z, vx: 0, vy: 0, vz: 0, qx: 0, qy: 0, qz: 0, qw: 1, wx: 0, wy: 0, wz: 0, r, m: Math.max(1e-6, m), hx: x, hy: y, hz: z, idle: 0, ox: x, oy: y, oz: z };
}

/** Moment of inertia of a solid sphere. */
export function inertia(b: Body): number {
  return 0.4 * b.m * b.r * b.r;
}

/**
 * Applies impulse `(ix, iy, iz)` at world point `(px, py, pz)` (default: the centre, which only pushes). Off-centre
 * impulses also spin the body: dw = (r x J) / I.
 */
export function applyImpulse(b: Body, ix: number, iy: number, iz: number, px = b.x, py = b.y, pz = b.z): void {
  b.vx += ix / b.m;
  b.vy += iy / b.m;
  b.vz += iz / b.m;
  const rx = px - b.x;
  const ry = py - b.y;
  const rz = pz - b.z;
  const I = inertia(b);
  b.wx += (ry * iz - rz * iy) / I;
  b.wy += (rz * ix - rx * iz) / I;
  b.wz += (rx * iy - ry * ix) / I;
}

/** Advances the orientation by angular velocity over `dt`: q += 0.5 * (w, 0) * q * dt, then normalises. */
export function integrateRotation(b: Body, dt: number): void {
  const { wx, wy, wz, qx, qy, qz, qw } = b;
  const h = 0.5 * dt;
  const nx = qx + h * (wx * qw + wy * qz - wz * qy);
  const ny = qy + h * (wy * qw + wz * qx - wx * qz);
  const nz = qz + h * (wz * qw + wx * qy - wy * qx);
  const nw = qw + h * (-wx * qx - wy * qy - wz * qz);
  const len = Math.hypot(nx, ny, nz, nw) || 1;
  b.qx = nx / len;
  b.qy = ny / len;
  b.qz = nz / len;
  b.qw = nw / len;
}

/** Resolves one sphere-sphere contact between `a` and `b`. Returns true when they touched. */
export function collide(a: Body, b: Body, restitution: number, friction: number): boolean {
  let nx = b.x - a.x;
  let ny = b.y - a.y;
  let nz = b.z - a.z;
  const dist2 = nx * nx + ny * ny + nz * nz;
  const reach = a.r + b.r;
  if (dist2 >= reach * reach) return false;
  let dist = Math.sqrt(dist2);
  if (dist < 1e-9) {
    // Exactly coincident: push apart along x.
    nx = 1;
    ny = 0;
    nz = 0;
    dist = 0;
  } else {
    nx /= dist;
    ny /= dist;
    nz /= dist;
  }
  const ia = 1 / a.m;
  const ib = 1 / b.m;
  const sum = ia + ib;
  // Positional correction, split by inverse mass, so they no longer overlap.
  const pen = reach - dist;
  a.x -= nx * pen * (ia / sum);
  a.y -= ny * pen * (ia / sum);
  a.z -= nz * pen * (ia / sum);
  b.x += nx * pen * (ib / sum);
  b.y += ny * pen * (ib / sum);
  b.z += nz * pen * (ib / sum);
  const vn = (b.vx - a.vx) * nx + (b.vy - a.vy) * ny + (b.vz - a.vz) * nz;
  if (vn >= 0) return true; // already separating
  // A contact closing slower than REST_SPEED is resting, not a bounce: no restitution, so stacks settle. A real hit
  // wakes both bodies.
  const resting = vn > -REST_SPEED;
  if (!resting) {
    a.idle = 0;
    b.idle = 0;
  }
  const j = (-(1 + (resting ? 0 : restitution)) * vn) / sum;
  if (resting) {
    // Rolling resistance: bodies resting on each other stop spinning instead of trading spin for ever.
    damp(a.wx, a.wy, a.wz, a);
    damp(b.wx, b.wy, b.wz, b);
  }
  // Contact point on a's surface; the normal impulse passes through both centres, so it only pushes.
  const cx = a.x + nx * a.r;
  const cy = a.y + ny * a.r;
  const cz = a.z + nz * a.r;
  applyImpulse(a, -nx * j, -ny * j, -nz * j, cx, cy, cz);
  applyImpulse(b, nx * j, ny * j, nz * j, cx, cy, cz);
  if (friction <= 0) return true;
  // Friction against the slip of the two surfaces at the contact, spin included (v + w x r). Including the spin is
  // what keeps resting contacts from pumping spin forever: once the surfaces roll on each other there is no slip.
  const rax = nx * a.r;
  const ray = ny * a.r;
  const raz = nz * a.r;
  const rbx = cx - b.x;
  const rby = cy - b.y;
  const rbz = cz - b.z;
  const rx = b.vx + (b.wy * rbz - b.wz * rby) - (a.vx + (a.wy * raz - a.wz * ray));
  const ry = b.vy + (b.wz * rbx - b.wx * rbz) - (a.vy + (a.wz * rax - a.wx * raz));
  const rz = b.vz + (b.wx * rby - b.wy * rbx) - (a.vz + (a.wx * ray - a.wy * rax));
  const rn = rx * nx + ry * ny + rz * nz;
  const tx = rx - rn * nx;
  const ty = ry - rn * ny;
  const tz = rz - rn * nz;
  const tl = Math.hypot(tx, ty, tz);
  if (tl > 1e-6) {
    // Effective tangential mass of two solid spheres: 1/m + r^2/I for each, which is 3.5/m.
    const jt = Math.min(friction * j, tl / (3.5 * sum));
    const ux = tx / tl;
    const uy = ty / tl;
    const uz = tz / tl;
    applyImpulse(a, ux * jt, uy * jt, uz * jt, cx, cy, cz);
    applyImpulse(b, -ux * jt, -uy * jt, -uz * jt, cx, cy, cz);
  }
  return true;
}

/** Pushes a body off an immovable moving sphere (the pointer). Returns true when they touched. */
export function shove(b: Body, p: Pointer, restitution: number): boolean {
  let nx = b.x - p.x;
  let ny = b.y - p.y;
  let nz = b.z - p.z;
  const reach = b.r + p.r;
  const d2 = nx * nx + ny * ny + nz * nz;
  if (d2 >= reach * reach) return false;
  const d = Math.sqrt(d2) || 1e-9;
  nx /= d;
  ny /= d;
  nz /= d;
  const pen = reach - d;
  b.x += nx * pen;
  b.y += ny * pen;
  b.z += nz * pen;
  const vn = (b.vx - p.vx) * nx + (b.vy - p.vy) * ny + (b.vz - p.vz) * nz;
  if (vn < 0) {
    b.idle = 0;
    const j = -(1 + restitution) * vn * b.m;
    applyImpulse(b, nx * j, ny * j, nz * j, b.x - nx * b.r, b.y - ny * b.r, b.z - nz * b.r);
  }
  return true;
}

/** Per-substep spin multiplier at a resting contact (about e^-3.6 per second at 120 Hz). */
const ROLL = 0.97;
function damp(wx: number, wy: number, wz: number, b: Body): void {
  b.wx = wx * ROLL;
  b.wy = wy * ROLL;
  b.wz = wz * ROLL;
}

function walls(b: Body, bounds: Bounds, restitution: number): void {
  const lim = (pos: 'x' | 'y' | 'z', vel: 'vx' | 'vy' | 'vz', half: number) => {
    const max = Math.max(0, half - b.r);
    let touched = false;
    if (b[pos] > max) {
      b[pos] = max;
      touched = true;
      if (b[vel] > 0) b[vel] = b[vel] < REST_SPEED ? 0 : -b[vel] * restitution;
    } else if (b[pos] < -max) {
      b[pos] = -max;
      touched = true;
      if (b[vel] < 0) b[vel] = b[vel] > -REST_SPEED ? 0 : -b[vel] * restitution;
    }
    if (touched && b[vel] === 0) damp(b.wx, b.wy, b.wz, b);
  };
  lim('x', 'vx', bounds.x);
  lim('y', 'vy', bounds.y);
  lim('z', 'vz', bounds.z);
}

/** Stiffness of the hand's spring, 1/s. Critically damped: the body catches up without wobbling. */
export const DRAG_STIFFNESS = 22;
/** Fastest a throw may leave the hand, units/s. */
export const MAX_SPEED = 30;

function substep(bodies: Body[], dt: number, o: WorldOptions, drag: Drag | null, pointer: Pointer | null): void {
  const lin = Math.exp(-o.drag * dt);
  const ang = Math.exp(-o.spinDrag * dt);
  for (let i = 0; i < bodies.length; i++) {
    const b = bodies[i]!;
    const held = drag !== null && drag.index === i;
    if (!held && isAsleep(b)) {
      b.vx = b.vy = b.vz = 0;
      b.wx = b.wy = b.wz = 0;
      continue;
    }
    if (held) {
      b.idle = 0;
      // Steer toward the hand: velocity is what closes the gap in 1/stiffness seconds.
      b.vx = clamp((drag.tx - b.x) * DRAG_STIFFNESS, -MAX_SPEED, MAX_SPEED);
      b.vy = clamp((drag.ty - b.y) * DRAG_STIFFNESS, -MAX_SPEED, MAX_SPEED);
      b.vz = clamp((drag.tz - b.z) * DRAG_STIFFNESS, -MAX_SPEED, MAX_SPEED);
    } else {
      b.vx = (b.vx + (o.gravity.x + (b.hx - b.x) * o.tether) * dt) * lin;
      b.vy = (b.vy + (o.gravity.y + (b.hy - b.y) * o.tether) * dt) * lin;
      b.vz = (b.vz + (o.gravity.z + (b.hz - b.z) * o.tether) * dt) * lin;
    }
    b.wx *= ang;
    b.wy *= ang;
    b.wz *= ang;
    b.ox = b.x;
    b.oy = b.y;
    b.oz = b.z;
    b.x += b.vx * dt;
    b.y += b.vy * dt;
    b.z += b.vz * dt;
    integrateRotation(b, dt);
  }
  for (let i = 0; i < bodies.length; i++) {
    for (let j = i + 1; j < bodies.length; j++) collide(bodies[i]!, bodies[j]!, o.restitution, o.friction);
  }
  if (pointer?.active) {
    for (let i = 0; i < bodies.length; i++) if (!drag || drag.index !== i) shove(bodies[i]!, pointer, o.restitution);
  }
  for (let i = 0; i < bodies.length; i++) {
    const b = bodies[i]!;
    walls(b, o.bounds, o.restitution);
    if (isAsleep(b)) continue;
    // How far it really moved this substep: a body nestled in a pile is pulled down by gravity and pushed back up
    // by its contacts every substep, so its velocity never reads zero although it does not move.
    const mx = (b.x - b.ox) / dt;
    const my = (b.y - b.oy) / dt;
    const mz = (b.z - b.oz) / dt;
    const e = mx * mx + my * my + mz * mz + b.wx * b.wx + b.wy * b.wy + b.wz * b.wz;
    // A tethered body is only still once it is home (it is also slow at the far end of a swing).
    const away = o.tether > 0 ? (b.hx - b.x) ** 2 + (b.hy - b.y) ** 2 + (b.hz - b.z) ** 2 : 0;
    b.idle = e < SLEEP_EPS && away < 1e-3 ? b.idle + dt : 0;
  }
}

/** Largest substep, seconds. */
export const SUBSTEP = 1 / 120;

/** Advances the world by `dt` seconds (clamped to 1/20). Returns the kinetic "energy" left, for rest detection. */
export function step(bodies: Body[], dt: number, o: WorldOptions, drag: Drag | null = null, pointer: Pointer | null = null): number {
  const total = Math.min(Math.max(dt, 0), 0.05);
  const n = Math.max(1, Math.ceil(total / SUBSTEP));
  const h = total / n;
  for (let k = 0; k < n; k++) substep(bodies, h, o, drag, pointer);
  return motion(bodies);
}

/** Sum of squared speeds and squared spins of the bodies still awake: 0 once everything sleeps. */
export function motion(bodies: readonly Body[]): number {
  let e = 0;
  for (const b of bodies) {
    if (isAsleep(b)) continue;
    e += b.vx * b.vx + b.vy * b.vy + b.vz * b.vz + b.wx * b.wx + b.wy * b.wy + b.wz * b.wz;
  }
  return e;
}

/** True when every body sleeps. */
export function allAsleep(bodies: readonly Body[]): boolean {
  return bodies.every(isAsleep);
}

/**
 * Deterministic non-overlapping starting places for bodies of radius `radii` inside `bounds` (z kept near 0), from a
 * seeded `rand` (0..1). Falls back to the least-overlapping candidate after `tries` attempts.
 */
export function scatter(
  radii: readonly number[],
  bounds: Bounds,
  rand: () => number,
  tries = 40,
): Array<{ x: number; y: number; z: number }> {
  const placed: Array<{ x: number; y: number; z: number; r: number }> = [];
  for (const r of radii) {
    let best = { x: 0, y: 0, z: 0, overlap: Infinity };
    for (let t = 0; t < tries; t++) {
      const x = (rand() * 2 - 1) * Math.max(0, bounds.x - r);
      const y = (rand() * 2 - 1) * Math.max(0, bounds.y - r);
      const z = (rand() * 2 - 1) * Math.max(0, Math.min(bounds.z - r, r));
      let overlap = 0;
      for (const p of placed) overlap += Math.max(0, p.r + r - Math.hypot(p.x - x, p.y - y, p.z - z));
      if (overlap < best.overlap) best = { x, y, z, overlap };
      if (overlap === 0) break;
    }
    placed.push({ x: best.x, y: best.y, z: best.z, r });
  }
  return placed.map(({ x, y, z }) => ({ x, y, z }));
}

/**
 * Velocity of a throw from recent hand samples (time s, position): the average over the last `window` seconds, capped
 * at MAX_SPEED. A hand that stopped before letting go (no sample in the window) throws nothing.
 */
export function throwVelocity(
  samples: ReadonlyArray<{ t: number; x: number; y: number; z: number }>,
  now: number,
  window = 0.08,
): { x: number; y: number; z: number } {
  const recent = samples.filter((s) => now - s.t <= window);
  if (recent.length < 2) return { x: 0, y: 0, z: 0 };
  const a = recent[0]!;
  const b = recent[recent.length - 1]!;
  const dt = b.t - a.t;
  if (dt <= 1e-4) return { x: 0, y: 0, z: 0 };
  let vx = (b.x - a.x) / dt;
  let vy = (b.y - a.y) / dt;
  let vz = (b.z - a.z) / dt;
  const sp = Math.hypot(vx, vy, vz);
  if (sp > MAX_SPEED) {
    vx *= MAX_SPEED / sp;
    vy *= MAX_SPEED / sp;
    vz *= MAX_SPEED / sp;
  }
  return { x: vx, y: vy, z: vz };
}
