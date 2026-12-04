/**
 * Spine Run's physics (Sprint 16, feature 22, FR-1; reference REF-F40, E26 to E29). Pure: the bead's integration with no
 * DOM and no clock, so the product suite can run it in node.
 *
 * The bead rolls up the page (document `y` decreasing) on the sheet. Along the page it has a forward `speed` that eases
 * to the cruise value, climbs to the maximum while "faster" is held and drops to the minimum while "brake" is; across the
 * page it is steered with a sideways acceleration, limited in speed, bouncing off the strip's edges. Above the page it has
 * a height `z` (px) under gravity: a hop lifts it, a landing rebounds with the bounce factor until the rebound is too
 * small to see. A hole (05's funnel) takes the bead that touches the ground inside its disc; a bead in the air over it
 * flies on. Every number is the reference's (`GAME`, `constants.ts`).
 *
 * `advance` runs a step in sub-steps of at most `SUB_STEP` seconds, so a fast bead cannot skip across a hole's disc between
 * two samples, and a long frame (the scheduler clamps `dt`, this clamps it again) cannot tunnel through anything.
 */
import { DT_MAX, GAME } from '../constants';

/** The bead's radius at the start of a run, px: the resting bead's (19), a 12 px node. */
export const BEAD_R0 = 6;
/** A hole's radius in bead radii (REF-F40). */
export const HOLE_K = 2.5;
/** The shortest a hop stays in the air, s; a hop carries the bead `GAME.hop` hole-widths at the current speed. */
export const HOP_AIR_MIN = 0.14;
export const HOP_AIR_MAX = 0.6;
/** A rebound slower than this, px/s, settles instead of bouncing again. */
export const REBOUND_MIN = 60;
/** Within this of the ground the bead counts as touching it, px. */
export const GROUND_EPS = 0.5;
/** The largest sub-step, s. */
export const SUB_STEP = 1 / 120;

export interface Bead {
  x: number;
  y: number;
  /** Sideways velocity, px/s (positive to the physical right). */
  vx: number;
  /** Forward speed up the page, px/s. */
  speed: number;
  /** Height above the sheet and its vertical velocity (px, px/s). */
  z: number;
  vz: number;
  r: number;
  /** Roll angle, rad (the satellites turn with it). */
  roll: number;
  /** The bead is on the ground now (including the instant of a landing). */
  contact: boolean;
}
export interface Input {
  left: boolean;
  right: boolean;
  faster: boolean;
  brake: boolean;
  /** A hop is wanted now; it takes only while the bead is on the ground. */
  hop: boolean;
}
export interface Bounds {
  left: number;
  right: number;
}
export interface Hole {
  x: number;
  y: number;
  r: number;
}
export interface Crossing {
  hole: Hole;
  /** The bead was in the air over the disc as it crossed the hole's row. */
  cleared: boolean;
}
export interface Advance {
  bead: Bead;
  /** The hole that took the bead, or null. */
  captured: Hole | null;
  /** The holes whose row the bead crossed in this step. */
  crossings: Crossing[];
  /** A hop took off in this step. */
  hopped: boolean;
  /** The bead landed in this step (a rebound counts once). */
  landed: boolean;
}

export const NO_INPUT: Readonly<Input> = { left: false, right: false, faster: false, brake: false, hop: false };

/** `dt` limited to the scheduler's own ceiling; NaN and negatives are no time. */
export function clampDt(dt: number): number {
  if (!(dt > 0)) return 0;
  return Math.min(dt, DT_MAX);
}

/** `value` moved toward `target` by at most `delta`, never past it. */
export function approach(value: number, target: number, delta: number): number {
  if (value < target) return Math.min(target, value + delta);
  if (value > target) return Math.max(target, value - delta);
  return value;
}

export function holeRadius(beadRadius: number): number {
  return HOLE_K * beadRadius;
}

/** How long a hop stays up: long enough to carry the bead `GAME.hop` hole-widths at `speed`, never less than the minimum. */
export function hopAirtime(r: number, speed: number): number {
  const need = speed > 0 ? (GAME.hop * 2 * holeRadius(r)) / speed : HOP_AIR_MAX;
  return Math.min(HOP_AIR_MAX, Math.max(HOP_AIR_MIN, need));
}

/** The take-off velocity of a hop, px/s: up and down again in `hopAirtime`. */
export function hopVelocity(r: number, speed: number): number {
  return (GAME.gravity * hopAirtime(r, speed)) / 2;
}

/** A new bead at rest on the ground at `(x, y)`. */
export function newBead(x: number, y: number, ground: number, r: number = BEAD_R0): Bead {
  return { x, y, vx: 0, speed: GAME.cruise, z: ground, vz: 0, r, roll: 0, contact: true };
}

/** Forward speed after `dt` of the held keys. */
export function nextSpeed(speed: number, input: Pick<Input, 'faster' | 'brake'>, dt: number): number {
  if (input.brake) return approach(speed, GAME.min, GAME.brake * dt);
  if (input.faster) return approach(speed, GAME.max, GAME.accel * dt);
  return approach(speed, GAME.cruise, GAME.accel * dt);
}

/** Sideways velocity after `dt`: steering accelerates, no steering lets it die away at the same rate; the side limit caps it. */
export function nextSide(vx: number, input: Pick<Input, 'left' | 'right'>, dt: number): number {
  const dir = (input.right ? 1 : 0) - (input.left ? 1 : 0);
  if (dir === 0) return approach(vx, 0, GAME.steer * dt);
  return Math.max(-GAME.side, Math.min(GAME.side, vx + dir * GAME.steer * dt));
}

/** One sub-step: no more than `SUB_STEP` of `dt`. `ground` is the height the bead rests at (the reading surface's). */
function substep(
  b: Bead,
  input: Input,
  dt: number,
  bounds: Bounds,
  ground: number,
): { bead: Bead; hopped: boolean; landed: boolean } {
  let { x, y, vx, speed, z, vz, roll } = b;
  const r = b.r;
  speed = nextSpeed(speed, input, dt);
  vx = nextSide(vx, input, dt);
  x += vx * dt;
  const lo = bounds.left + r;
  const hi = bounds.right - r;
  if (hi >= lo) {
    if (x < lo) {
      x = lo;
      vx = Math.abs(vx) * GAME.bounce;
    } else if (x > hi) {
      x = hi;
      vx = -Math.abs(vx) * GAME.bounce;
    }
  } else {
    x = (bounds.left + bounds.right) / 2;
    vx = 0;
  }
  y -= speed * dt;
  roll += (speed * dt) / r;

  let hopped = false;
  let landed = false;
  if (input.hop && z <= ground + GROUND_EPS && vz <= 0) {
    vz = hopVelocity(r, speed);
    hopped = true;
  }
  let contact = false;
  if (z > ground || vz !== 0) {
    vz -= GAME.gravity * dt;
    z += vz * dt;
    if (z <= ground) {
      z = ground;
      contact = true;
      landed = true;
      vz = vz < -REBOUND_MIN ? -vz * GAME.bounce : 0;
    }
  } else {
    z = ground;
    vz = 0;
    contact = true;
  }
  return { bead: { x, y, vx, speed, z, vz, r, roll, contact }, hopped, landed };
}

/**
 * One frame of the bead's life: `dt` clamped, run in sub-steps, with the hole checks inside every sub-step. A hole takes
 * the bead when it is on the ground inside the disc; it is `cleared` when the bead crosses its row in the air over the disc.
 */
export function advance(
  bead: Bead,
  input: Input,
  dt: number,
  bounds: Bounds,
  ground: number,
  holes: readonly Hole[],
): Advance {
  const total = clampDt(dt);
  const n = Math.max(1, Math.ceil(total / SUB_STEP));
  const h = total / n;
  const crossings: Crossing[] = [];
  let b = bead;
  let hopped = false;
  let landed = false;
  let wantHop = input.hop;
  if (total === 0) return { bead, captured: null, crossings, hopped, landed };
  for (let i = 0; i < n; i += 1) {
    const prevY = b.y;
    const step = substep(b, { ...input, hop: wantHop }, h, bounds, ground);
    b = step.bead;
    if (step.hopped) {
      hopped = true;
      wantHop = false;
    }
    if (step.landed) landed = true;
    for (const hole of holes) {
      if (prevY > hole.y && b.y <= hole.y)
        crossings.push({ hole, cleared: !b.contact && Math.abs(b.x - hole.x) < hole.r });
    }
    if (b.contact) {
      for (const hole of holes) {
        if (Math.hypot(b.x - hole.x, b.y - hole.y) < hole.r)
          return { bead: b, captured: hole, crossings, hopped, landed };
      }
    }
  }
  return { bead: b, captured: null, crossings, hopped, landed };
}

/** The bead's radius after eating: `by` is the share it grows by, capped at `GAME.maxGrow` times the start and at a third of the view. */
export function grow(r: number, by: number, viewH: number): number {
  const cap = Math.max(BEAD_R0, Math.min(GAME.maxGrow * BEAD_R0, viewH / 6));
  return Math.min(cap, r * (1 + by));
}
