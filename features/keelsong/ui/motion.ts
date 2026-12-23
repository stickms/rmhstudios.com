/** How a diver runs and a moth flies. Runs in the browser; the World only checks that the result is possible. */
import { DIVER, MOTH, WORLD_RADIUS } from '../engine/config';
import { PILLARS, heightAt } from '../engine/terrain';
import { wrap } from '../engine/world';
import { HULL } from './scene/models';

export interface Controls {
  /** Forward and right, -1 to 1. */
  fwd: number;
  side: number;
  run: boolean;
  sneak: boolean;
  up: boolean;
  cut: boolean;
  /** Where the camera looks. Pitch is positive upward. */
  yaw: number;
  pitch: number;
}

export interface Body {
  x: number;
  y: number;
  z: number;
  yaw: number;
  pitch: number;
  roll: number;
  /** Ground speed on foot, airspeed in a moth. */
  speed: number;
  vy: number;
  ground: boolean;
}

const HULL_POSTS = Array.from({ length: 9 }, (_, i) => {
  const k = (i / 8 - 0.5) * HULL.half * 1.8;
  return { x: HULL.x + Math.sin(HULL.yaw) * k, z: HULL.z + Math.cos(HULL.yaw) * k, r: HULL.r * (1 - 0.35 * Math.abs(i / 4 - 1)), h: 12 };
});
const VAT = { x: 9, z: -7, r: 2.6, h: 5 };
const SOLIDS = [...PILLARS, ...HULL_POSTS, VAT];

function pushOut(b: Body, pad: number): void {
  for (const s of SOLIDS) {
    const dx = b.x - s.x;
    const dz = b.z - s.z;
    const r = s.r * 0.95 + pad;
    const d2 = dx * dx + dz * dz;
    if (d2 >= r * r || b.y > heightAt(s.x, s.z) + s.h) continue;
    const d = Math.sqrt(d2) || 1e-3;
    b.x = s.x + (dx / d) * r;
    b.z = s.z + (dz / d) * r;
  }
}

function fence(b: Body): void {
  const d = Math.hypot(b.x, b.z);
  if (d <= WORLD_RADIUS) return;
  b.x *= WORLD_RADIUS / d;
  b.z *= WORLD_RADIUS / d;
}

export function walk(b: Body, c: Controls, dt: number): void {
  const push = Math.min(1, Math.hypot(c.fwd, c.side));
  let want = push * (c.cut ? 0 : c.sneak ? DIVER.sneak : c.run ? DIVER.run : DIVER.walk);
  if (push > 0.05 && !c.cut) {
    const heading = c.yaw + Math.atan2(-c.side, c.fwd);
    b.yaw = wrap(b.yaw + wrap(heading - b.yaw) * Math.min(1, dt * 11));
  } else if (c.cut) b.yaw = wrap(b.yaw + wrap(c.yaw - b.yaw) * Math.min(1, dt * 9));
  // Slip faces carry a runner; climbing them costs speed.
  const here = heightAt(b.x, b.z);
  const slope = (heightAt(b.x + Math.sin(b.yaw), b.z + Math.cos(b.yaw)) - here) / 1;
  want *= slope < 0 ? 1 + Math.min(0.2, -slope * 0.45) : Math.max(0.5, 1 - slope * 0.75);
  b.speed += (want - b.speed) * Math.min(1, dt * (want > b.speed ? 7 : 11));
  if (b.speed < 0.02) b.speed = 0;
  b.x += Math.sin(b.yaw) * b.speed * dt;
  b.z += Math.cos(b.yaw) * b.speed * dt;
  pushOut(b, 0.45);
  fence(b);
  const g = heightAt(b.x, b.z);
  if (b.ground && c.up) {
    b.vy = 6.2;
    b.ground = false;
  }
  if (b.ground) b.y = g;
  else {
    b.vy -= 17 * dt;
    b.y += b.vy * dt;
    if (b.y <= g) {
      b.y = g;
      b.vy = 0;
      b.ground = true;
    }
  }
  b.pitch = b.roll = 0;
}

export function fly(b: Body, c: Controls, dt: number, o: { charge: number; wings: boolean; storm: number; loaded: boolean }): void {
  const floor = heightAt(b.x, b.z);
  const power = o.charge > 0;
  const high = b.y - floor;
  const airborne = high > 0.6;
  const top = (c.run ? (o.wings ? MOTH.stormSpeed : MOTH.boost) : MOTH.speed) * (o.loaded ? 0.72 : 1) * 0.96;
  const want = !airborne ? 0 : power ? Math.max(0, c.fwd) * top : 16;
  b.speed += (want - b.speed) * Math.min(1, dt * (want > b.speed ? 0.85 : 1.25));
  const turn = wrap(c.yaw - b.yaw);
  if (airborne) b.yaw = wrap(b.yaw + Math.max(-1.9, Math.min(1.9, turn * 2.6)) * dt);
  const bank = airborne ? Math.max(-0.95, Math.min(0.95, turn * -1.5)) : 0;
  b.roll += (bank - b.roll) * Math.min(1, dt * 4);
  const k = b.speed / MOTH.speed;
  let climb = Math.sin(c.pitch) * b.speed;
  if (c.up && power) climb += 13;
  if (c.sneak || c.fwd < 0) climb -= 11;
  if (!power) climb = Math.min(climb, 0) - 6;
  climb -= o.storm * 5;
  b.vy += (climb - b.vy) * Math.min(1, dt * 3);
  b.pitch += ((airborne ? Math.max(-0.7, Math.min(0.7, Math.atan2(b.vy, 26))) : 0) - 0.1 * Math.min(1, k) - b.pitch) * Math.min(1, dt * 4);
  // Sideways slip lets a pilot line up over the rake.
  const slip = airborne ? c.side * 9 * (1 - Math.min(0.7, k * 0.6)) : 0;
  const back = airborne && c.fwd < 0 && power ? 4 : 0;
  b.x += (Math.sin(b.yaw) * (b.speed - back) - Math.cos(b.yaw) * slip) * dt;
  b.z += (Math.cos(b.yaw) * (b.speed - back) + Math.sin(b.yaw) * slip) * dt;
  if (airborne && high < 20) pushOut(b, 2.4);
  fence(b);
  const g = heightAt(b.x, b.z);
  b.y = Math.min(g + MOTH.ceiling, b.y + b.vy * dt);
  // Slung under the hull, the rake needs its own clearance.
  const min = g + (o.loaded && b.speed > 6 ? 10 : 0);
  if (b.y <= min) {
    b.y += (min - b.y) * (min > g ? Math.min(1, dt * 5) : 1);
    if (b.vy < 0) b.vy = 0;
    if (min === g) {
      b.speed *= Math.exp(-dt * 3.5);
      b.pitch = 0;
    }
  }
  b.ground = b.y - g < 0.6;
}
