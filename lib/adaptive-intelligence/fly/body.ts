/**
 * The body and its controller. None of this is the connectome: it is a stated controller in the manner of the 2026
 * embodied fly work, which joined the same brain model to a simulated body. It does three things, all in brain time:
 *
 *   reads    descending-neuron rates (protocol.ts READOUTS) and turns them into a behaviour, a speed and a turn;
 *   moves    a point fly in a round arena, with a tripod gait whose step rate follows its speed, a proboscis that
 *            extends with MN9, front legs that sweep the head while the grooming neurons fire, and a jump on a
 *            giant-fiber spike;
 *   senses   the world back into Poisson input: sugar under the mouth drives the sugar GRNs, a touch drives the
 *            Johnston's organ neurons, a looming shadow drives LC4 and LPLC2. The walk itself is commanded by driving
 *            P9 (DNp09) on both sides, harder on the side of the goal (Bidaye et al. 2020: P9 drives forward walking
 *            with a turn to its own side), softer while the goal is off to one side, and not at all while the fly
 *            tastes sugar, grooms or jumps; the turn the body makes is read back from DNa01 and DNa02.
 *
 * Units: mm, ms of brain time, radians (heading 0 = +x, counter-clockwise; "left" is the fly's left).
 * Sides are as the FlyWire annotations name them.
 */
import { clamp01 } from '@/lib/core/math';
import { R } from './protocol';

export const CONTROLLER = {
  /** forward speed at full P9 rate, mm/s */
  maxSpeed: 12,
  /** P9 rate (mean of both sides) taken as full speed, Hz */
  p9Full: 120,
  /** backward speed at full MDN rate, mm/s */
  backSpeed: 6,
  mdnFull: 40,
  /** turn rate per Hz of left-minus-right DNa01 + DNa02, rad/s */
  turnGain: 0.09,
  maxTurn: 3,
  /** P9 drive while walking, Hz per side, and how far the goal's side may push it (fraction) */
  walkDrive: 80,
  steer: 0.9,
  /** MN9 rate (higher side) that starts and ends feeding, Hz */
  feedOn: 15,
  feedOff: 8,
  /** grooming-neuron rate (highest of aDN1, aBN1, aDN2) that starts and ends grooming, Hz */
  groomOn: 4,
  groomOff: 2,
  /** stimulus rates, Hz: sugar at the rate the paper calibrates W_syn on; the code's default rate for the others */
  sugarRate: 100,
  jonRate: 150,
  loomRate: 150,
  /** how long a touch lasts and how long the shadow takes to expand, ms */
  touchMs: 1200,
  loomMs: 1000,
  jumpMs: 400,
  jumpHeight: 3,
  jumpSpeed: 16,
  arenaRadius: 24,
  dropRadius: 1.6,
  /** fraction of a full drop drunk per second at 60 Hz MN9 */
  drinkRate: 0.2,
} as const;

export type Behaviour = 'stand' | 'walk' | 'feed' | 'groom' | 'jump';

export interface FlyState {
  x: number;
  y: number;
  heading: number;
  z: number;
  speed: number;
  turn: number;
  behaviour: Behaviour;
  /** gait cycles, cumulative (not wrapped), so it can be interpolated */
  phase: number;
  groomPhase: number;
  proboscis: number;
  jumpT: number;
  jumpDir: number;
}

export interface World {
  t: number;
  fly: FlyState;
  drop: { x: number; y: number; amount: number } | null;
  touchUntil: number;
  loomStart: number | null;
  walking: boolean;
}

export interface Drives {
  p9L: number;
  p9R: number;
  sugar: number;
  jon: number;
  loom: number;
}

export function createWorld(): World {
  return {
    t: 0,
    fly: {
      x: -6,
      y: -4,
      heading: 0.4,
      z: 0,
      speed: 0,
      turn: 0,
      behaviour: 'stand',
      phase: 0,
      groomPhase: 0,
      proboscis: 0,
      jumpT: 0,
      jumpDir: 0,
    },
    drop: null,
    touchUntil: -1,
    loomStart: null,
    walking: true,
  };
}

const wrap = (a: number) => Math.atan2(Math.sin(a), Math.cos(a));

export function mouth(f: FlyState): { x: number; y: number } {
  return { x: f.x + Math.cos(f.heading) * 1.35, y: f.y + Math.sin(f.heading) * 1.35 };
}

export function tasting(w: World): boolean {
  if (!w.drop || w.drop.amount <= 0 || w.fly.behaviour === 'jump') return false;
  const m = mouth(w.fly);
  const r = CONTROLLER.dropRadius * Math.sqrt(w.drop.amount) + 0.5;
  return Math.hypot(m.x - w.drop.x, m.y - w.drop.y) < r;
}

/** The goal's bearing relative to the heading, or null: the drop while there is sugar, else the centre near the wall. */
export function goalBearing(w: World): number | null {
  const f = w.fly;
  let gx: number | null = null;
  let gy = 0;
  if (w.drop && w.drop.amount > 0) {
    gx = w.drop.x;
    gy = w.drop.y;
  } else if (Math.hypot(f.x, f.y) > CONTROLLER.arenaRadius * 0.7) {
    gx = 0;
    gy = 0;
  }
  if (gx === null) return null;
  return wrap(Math.atan2(gy - f.y, gx - f.x) - f.heading);
}

export function loomProgress(w: World): number {
  if (w.loomStart === null) return 0;
  return clamp01((w.t - w.loomStart) / CONTROLLER.loomMs);
}

/** What the world puts into the brain now. */
export function drives(w: World): Drives {
  const c = CONTROLLER;
  const f = w.fly;
  let p9L = 0;
  let p9R = 0;
  const tastes = tasting(w);
  if (w.walking && !tastes && (f.behaviour === 'walk' || f.behaviour === 'stand')) {
    const b = goalBearing(w);
    const s = b === null ? 0 : Math.abs(b) > Math.PI / 2 ? Math.sign(b) : Math.sin(b);
    p9L = c.walkDrive * (1 + c.steer * s);
    p9R = c.walkDrive * (1 - c.steer * s);
    // near the drop the walk drive eases off, so the turn can bring the drop ahead before the fly passes it
    if (w.drop && w.drop.amount > 0) {
      const m = mouth(f);
      const ease = Math.min(1, 0.4 + Math.hypot(m.x - w.drop.x, m.y - w.drop.y) / 10);
      if (s >= 0) p9R *= ease;
      else p9L *= ease;
    }
  }
  const looming = w.loomStart !== null && w.t - w.loomStart < c.loomMs + 300;
  return {
    p9L,
    p9R,
    sugar: tastes ? c.sugarRate : 0,
    jon: w.t < w.touchUntil ? c.jonRate : 0,
    loom: looming ? c.loomRate * loomProgress(w) : 0,
  };
}

/** The behaviour the descending neurons call for, with hysteresis. `gfSpikes` is giant-fiber spikes since last call. */
export function chooseBehaviour(f: FlyState, rates: ArrayLike<number>, gfSpikes: number): Behaviour {
  const c = CONTROLLER;
  if (f.behaviour === 'jump' && f.jumpT < c.jumpMs) return 'jump';
  if (gfSpikes > 0) return 'jump';
  const mn9 = Math.max(rates[R.mn9L]!, rates[R.mn9R]!);
  const groom = Math.max(
    rates[R.adn1L]!,
    rates[R.adn1R]!,
    rates[R.abn1L]!,
    rates[R.abn1R]!,
    rates[R.adn2L]!,
    rates[R.adn2R]!,
  );
  if (mn9 > c.feedOn || (f.behaviour === 'feed' && mn9 > c.feedOff)) return 'feed';
  if (groom > c.groomOn || (f.behaviour === 'groom' && groom > c.groomOff)) return 'groom';
  const p9 = (rates[R.p9L]! + rates[R.p9R]!) / 2;
  const mdn = (rates[R.mdnL]! + rates[R.mdnR]!) / 2;
  return p9 > 15 || mdn > 10 ? 'walk' : 'stand';
}

/** Advance the world by `dtMs` of brain time with the latest readout rates. */
export function stepWorld(w: World, dtMs: number, rates: ArrayLike<number>, gfSpikes = 0): void {
  const c = CONTROLLER;
  const f = w.fly;
  const dt = dtMs / 1000;
  w.t += dtMs;
  const next = chooseBehaviour(f, rates, gfSpikes);
  if (next === 'jump' && f.behaviour !== 'jump') {
    f.jumpT = 0;
    f.jumpDir = f.heading;
  }
  f.behaviour = next;

  if (f.behaviour === 'jump') {
    f.jumpT += dtMs;
    const u = clamp01(f.jumpT / c.jumpMs);
    f.z = 4 * c.jumpHeight * u * (1 - u);
    f.speed = c.jumpSpeed;
    f.turn = 0;
    f.x += Math.cos(f.jumpDir) * c.jumpSpeed * dt;
    f.y += Math.sin(f.jumpDir) * c.jumpSpeed * dt;
    if (u >= 1) {
      f.z = 0;
      f.behaviour = 'stand';
      w.loomStart = null;
    }
  } else {
    f.z = 0;
    if (f.behaviour === 'walk') {
      const p9 = (rates[R.p9L]! + rates[R.p9R]!) / 2;
      const mdn = (rates[R.mdnL]! + rates[R.mdnR]!) / 2;
      f.speed = c.maxSpeed * clamp01(p9 / c.p9Full) - c.backSpeed * clamp01(mdn / c.mdnFull);
      const left = rates[R.dna01L]! + rates[R.dna02L]!;
      const right = rates[R.dna01R]! + rates[R.dna02R]!;
      f.turn = Math.max(-c.maxTurn, Math.min(c.maxTurn, c.turnGain * (left - right)));
    } else {
      f.speed = 0;
      f.turn = 0;
    }
    f.heading = wrap(f.heading + f.turn * dt);
    f.x += Math.cos(f.heading) * f.speed * dt;
    f.y += Math.sin(f.heading) * f.speed * dt;
    const stepHz = 3 + 9 * clamp01(Math.abs(f.speed) / c.maxSpeed);
    if (Math.abs(f.speed) > 0.2) f.phase += stepHz * dt * Math.sign(f.speed);
  }

  // the arena wall
  const rMax = c.arenaRadius - 1.5;
  const r = Math.hypot(f.x, f.y);
  if (r > rMax) {
    f.x *= rMax / r;
    f.y *= rMax / r;
  }

  if (f.behaviour === 'groom') f.groomPhase += 5 * dt;
  const mn9 = Math.max(rates[R.mn9L]!, rates[R.mn9R]!);
  const target = f.behaviour === 'feed' ? clamp01(mn9 / 60) : 0;
  f.proboscis += (target - f.proboscis) * (1 - Math.exp(-dtMs / 120));

  if (w.drop && f.behaviour === 'feed' && tasting(w)) {
    w.drop.amount = Math.max(0, w.drop.amount - c.drinkRate * clamp01(mn9 / 60) * dt);
    if (w.drop.amount < 0.06) w.drop = null;
  }
}

/* ── the legs ─────────────────────────────────────────────────────────────── */

export type Vec3 = [number, number, number];
/** Legs in the order L1, R1, L2, R2, L3, R3 (front, middle, hind). */
export const LEG_HIPS: readonly Vec3[] = [
  [0.32, 0.22, 0.55],
  [0.32, -0.22, 0.55],
  [0.02, 0.27, 0.5],
  [0.02, -0.27, 0.5],
  [-0.26, 0.24, 0.5],
  [-0.26, -0.24, 0.5],
];
const LEG_REST: readonly Vec3[] = [
  [0.95, 0.72, 0],
  [0.95, -0.72, 0],
  [0.05, 1.05, 0],
  [0.05, -1.05, 0],
  [-0.9, 0.85, 0],
  [-0.9, -0.85, 0],
];
/** tripods: L1, R2, L3 step together, then R1, L2, R3 */
const TRIPOD = [0, 0.5, 0.5, 0, 0, 0.5];
export const FEMUR = 0.8;
export const TIBIA = 0.9;
const DUTY = 0.6;

/** Foot position of one leg in the body frame (x forward, y left, z up). */
export function footTarget(f: FlyState, leg: number, phase: number, groomPhase: number): Vec3 {
  const rest = LEG_REST[leg]!;
  if (f.behaviour === 'groom' && leg < 2) {
    const s = Math.sin(2 * Math.PI * (groomPhase + (leg === 0 ? 0 : 0.5)));
    return [1.05 + 0.12 * s, (leg === 0 ? 0.14 : -0.14) - 0.06 * s, 0.62 + 0.1 * s];
  }
  if (f.behaviour === 'jump') return [rest[0] * 0.8, rest[1] * 0.8, -0.2];
  const stride = Math.min(1.1, Math.abs(f.speed) / (3 + 9 * clamp01(Math.abs(f.speed) / CONTROLLER.maxSpeed)));
  if (stride < 0.02) return [rest[0], rest[1], rest[2]];
  let p = (phase + TRIPOD[leg]!) % 1;
  if (p < 0) p += 1;
  let dx: number;
  let lift = 0;
  if (p < DUTY) {
    dx = stride * (0.5 - p / DUTY); // stance: the foot moves back under the body
  } else {
    const q = (p - DUTY) / (1 - DUTY);
    dx = stride * (q - 0.5); // swing: forward, lifted
    lift = Math.sin(Math.PI * q) * 0.35;
  }
  if (f.speed < 0) dx = -dx;
  return [rest[0] + dx, rest[1], lift];
}

/** Knee of a two-segment leg from hip to foot, bending upward and outward. */
export function knee(hip: Vec3, foot: Vec3, side: 1 | -1): Vec3 {
  const d: Vec3 = [foot[0] - hip[0], foot[1] - hip[1], foot[2] - hip[2]];
  const len = Math.max(1e-6, Math.hypot(d[0], d[1], d[2]));
  const reach = Math.min(len, FEMUR + TIBIA - 1e-3);
  const along = (FEMUR * FEMUR - TIBIA * TIBIA + reach * reach) / (2 * reach);
  const h = Math.sqrt(Math.max(0, FEMUR * FEMUR - along * along));
  const u: Vec3 = [d[0] / len, d[1] / len, d[2] / len];
  // bend direction: up, tilted outward to the leg's side, made perpendicular to the hip-foot line
  let b: Vec3 = [0, 0.45 * side, 1];
  const dot = b[0] * u[0] + b[1] * u[1] + b[2] * u[2];
  b = [b[0] - dot * u[0], b[1] - dot * u[1], b[2] - dot * u[2]];
  const bl = Math.max(1e-6, Math.hypot(b[0], b[1], b[2]));
  return [
    hip[0] + u[0] * along + (b[0] / bl) * h,
    hip[1] + u[1] * along + (b[1] / bl) * h,
    hip[2] + u[2] * along + (b[2] / bl) * h,
  ];
}
