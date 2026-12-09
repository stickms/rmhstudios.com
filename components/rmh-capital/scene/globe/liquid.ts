/**
 * The liquid globe's behaviour, as pure functions for RMH Capital's line-drawn globe. Three-free.
 *
 * "The liquid globe" is this site's own ball (`lib/globe/engine.ts`, `lib/fluid.ts`): you take hold of it and turn it,
 * it coasts when let go, a poke sends a Ricker wave over its surface from the spot you touched, it rocks like jelly
 * after a poke, and a held press sinks into a soft dimple. Every number here is that globe's own; the spring and
 * the wave come from `lib/fluid`, and `__tests__/scene-globe.test.ts` pins the copies of the engine's constants to
 * the engine's own values.
 *
 * Coordinates: the globe's own (`toVec`) for anything stored on the surface, so a mark stays stuck to the ground while
 * the globe turns; view coordinates (x right, y up, z toward the reader) for the pointer. Angles in degrees unless a
 * name says radians; speeds in degrees a second.
 */
import { RIPPLE, RUBBER_BAND_C, rippleWave, rubberBandClamp, spring, springSettled, springStep } from '@/lib/fluid';
import type { SpringState } from '@/lib/fluid';
import { GLOBE_TILT, nearestTurn, wrap180 } from './globe-math';
import type { Vec3 } from './globe-math';

const DEG = Math.PI / 180;

/** `SETTLE_SPRING` of `lib/globe/engine.ts`: the one interruptible spring every turn rides (throw, page, scroll). */
export const SETTLE = spring(0.62, 0.1);
/**
 * The turn while its target comes from the tape (a stack's current item moving with the wheel): critically damped,
 * about a quarter of a second to answer, so a steady wheel turns the ball at an even pace a few frames behind it and
 * nothing rings. `SETTLE` stays for the coast home after a drag.
 */
export const FOLLOW = spring(0.25, 0);
/** How long the lit city must stay the same before its drop wave lands, seconds. */
export const DROP_DWELL = 0.3;
/** `WOBBLE_SPRING` of the engine: the under-damped spring the ball rocks on. */
export const WOBBLE = spring(0.78, 0.62);
/** `MAX_SPIN` of the engine: the fastest a release may throw the globe, degrees a second. */
export const MAX_SPIN = 900;
/** `MAX_RIPPLES` of the engine: live waves at once; a fourth replaces the oldest. */
export const MAX_RIPPLES = 3;
/** The rocking of a poke at the very edge, at most (the engine's is 5.5; this is a bank's globe). */
export const WOBBLE_MAX_DEG = 4;
/** The rocking a release at `MAX_SPIN` kicks. */
export const RELEASE_WOBBLE_DEG = 3;
/** How far from the resting tilt a drag turns the globe freely before the rubber band takes it, degrees. */
export const TILT_BAND = 50;
/** The rubber band's dimension, in degrees of tilt. */
const BAND_SPAN = 60;
/** A city's drop is this share of a poke's wave. */
export const DROP_SCALE = 0.5;
/** The held press: a Gaussian dimple, in radians of arc and in globe radii, easing in and out in seconds. */
export const DIMPLE = { width: 0.3, depth: 0.05, easeIn: 0.18, easeOut: 0.26 } as const;
/** A press that has moved further than this many pixels is a drag, not a held press. */
export const STILL_PX = 8;
/** The globe snaps to its target within this many degrees and degrees a second. */
export const SNAP_DEG = 0.01;
export const SNAP_SPEED = 0.4;

// ── taking hold ─────────────────────────────────────────────────────────────────────────────────────────────

/**
 * A drag of `dx`, `dy` pixels as a turn in degrees. A point at the middle of the ball moves a radius for each
 * radian turned, so with `radiusPx` the outline's radius in pixels the point grabbed stays under the pointer
 * there. Dragging right brings the west into view, dragging down the north.
 */
export function dragDegrees(dx: number, dy: number, radiusPx: number): { lon: number; lat: number } {
  if (!(radiusPx > 0)) return { lon: 0, lat: 0 };
  return { lon: -dx / radiusPx / DEG || 0, lat: dy / radiusPx / DEG };
}

/** A tilt as the drag shows it: free within `TILT_BAND` of the resting tilt, rubber-banded past it. */
export function bandTilt(rawLat: number): number {
  return rubberBandClamp(rawLat, GLOBE_TILT - TILT_BAND, GLOBE_TILT + TILT_BAND, BAND_SPAN);
}

/** The inverse of `bandTilt`: the raw tilt that shows as `lat`, so taking hold mid-stretch does not jump. */
export function unbandTilt(lat: number): number {
  const lo = GLOBE_TILT - TILT_BAND;
  const hi = GLOBE_TILT + TILT_BAND;
  const back = (excess: number) => {
    const e = Math.min(Math.abs(excess), BAND_SPAN * 0.98);
    return (Math.sign(excess) * (e * BAND_SPAN)) / (RUBBER_BAND_C * (BAND_SPAN - e));
  };
  if (lat < lo) return lo + back(lat - lo);
  if (lat > hi) return hi + back(lat - hi);
  return lat;
}

/** The turn a drag of `dx`, `dy` pixels gives a globe that faced `base` when it was taken hold of. */
export function dragTurn(
  base: { lon: number; rawLat: number },
  dx: number,
  dy: number,
  radiusPx: number,
): { lon: number; lat: number } {
  const d = dragDegrees(dx, dy, radiusPx);
  return { lon: base.lon + d.lon, lat: bandTilt(base.rawLat + d.lat) };
}

/** A release velocity capped at `MAX_SPIN` as a vector (`lon` and `lat` in degrees a second). */
export function capSpin(vLon: number, vLat: number): { lon: number; lat: number } {
  const s = Math.hypot(vLon, vLat);
  if (!(s > MAX_SPIN)) return { lon: vLon || 0, lat: vLat || 0 };
  return { lon: (vLon * MAX_SPIN) / s, lat: (vLat * MAX_SPIN) / s };
}

// ── settling ────────────────────────────────────────────────────────────────────────────────────────────────

/** The turn's two springs: longitude and latitude, in degrees. */
export interface Turn {
  lon: SpringState;
  lat: SpringState;
}

/**
 * One step of the settle: both springs ride `SETTLE` toward the meridian and tilt the page asks for, longitude by
 * the shortest way from where it is. A new target mid-flight keeps the position and the speed, so there is no jump.
 * With `follow` the longitude rides `FOLLOW` (a target that moves with the tape) instead. It snaps within 0.01 degree
 * when nearly still. Returns true while it is still moving.
 */
export function settleStep(turn: Turn, faceLon: number, faceLat: number, dt: number, follow = false): boolean {
  const toLon = nearestTurn(turn.lon.value, faceLon);
  turn.lon = springStep(turn.lon, toLon, follow ? FOLLOW : SETTLE, dt);
  turn.lat = springStep(turn.lat, faceLat, SETTLE, dt);
  let moving = false;
  if (springSettled(turn.lon, toLon, SNAP_DEG, SNAP_SPEED)) turn.lon = { value: wrap180(toLon), velocity: 0 };
  else moving = true;
  if (springSettled(turn.lat, faceLat, SNAP_DEG, SNAP_SPEED)) turn.lat = { value: faceLat, velocity: 0 };
  else moving = true;
  return moving;
}

// ── the pointer and the sphere ──────────────────────────────────────────────────────────────────────────────

/**
 * The point on the near side of the unit sphere under the pointer, in view coordinates, found by intersecting the
 * pointer's ray with the sphere. The camera stands `distance` from the centre on the z axis with vertical field of
 * view `fovDeg`; `ox`, `oy` are pixels from the centre of a host `heightPx` tall (x right, y up). Null off the ball.
 */
export function unprojectToSphere(ox: number, oy: number, heightPx: number, fovDeg: number, distance: number): Vec3 | null {
  if (!(heightPx > 0) || !(distance > 1)) return null;
  const t = Math.tan((fovDeg / 2) * DEG) / (heightPx / 2);
  const dx = ox * t;
  const dy = oy * t;
  const k = 1 / Math.hypot(dx, dy, 1);
  const rx = dx * k;
  const ry = dy * k;
  const rz = -k;
  const b = distance * rz;
  const disc = b * b - (distance * distance - 1);
  if (disc < 0) return null;
  const s = -b - Math.sqrt(disc);
  const z = distance + s * rz;
  const x = s * rx;
  const y = s * ry;
  const m = Math.hypot(x, y, z);
  return [x / m, y / m, z / m];
}

/** The inverse of `toView`: a view direction as a point of the globe's own, when the view faces `lon`, `lat`. */
export function fromView(v: Vec3, lon: number, lat: number): Vec3 {
  const a = -lat * DEG;
  const y1 = v[1] * Math.cos(a) - v[2] * Math.sin(a);
  const z1 = v[1] * Math.sin(a) + v[2] * Math.cos(a);
  const b = lon * DEG;
  return [v[0] * Math.cos(b) + z1 * Math.sin(b), y1, -v[0] * Math.sin(b) + z1 * Math.cos(b)];
}

// ── ripples ─────────────────────────────────────────────────────────────────────────────────────────────────

/** A live wave: where it was struck (a unit vector of the globe's own), when (seconds on the scene's clock), and its share of full strength. */
export interface RippleSlot {
  b: Vec3;
  t0: number;
  k: number;
}

export function rippleAlive(slot: RippleSlot | null | undefined, now: number): slot is RippleSlot {
  return !!slot && now - slot.t0 < RIPPLE.life;
}

/** Put a wave in the first free slot, else over the oldest. Returns the slot's index. */
export function placeRipple(slots: (RippleSlot | null)[], ripple: RippleSlot, now: number): number {
  let at = -1;
  for (let i = 0; i < MAX_RIPPLES; i++) {
    if (!rippleAlive(slots[i], now)) {
      at = i;
      break;
    }
  }
  if (at < 0) {
    at = 0;
    for (let i = 1; i < MAX_RIPPLES; i++) if (slots[i]!.t0 < slots[at]!.t0) at = i;
  }
  slots[at] = ripple;
  return at;
}

export function ripplesAlive(slots: (RippleSlot | null)[], now: number): boolean {
  return slots.some((s) => rippleAlive(s, now));
}

const dotV = (a: Vec3, b: Vec3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
/** The arc between two unit vectors, radians. */
export function arcBetween(a: Vec3, b: Vec3): number {
  return Math.acos(Math.min(1, Math.max(-1, dotV(a, b))));
}

/** The dimple's depth (negative, in globe radii) at arc distance `d` radians from its centre, at `amount` (0 to 1) of full. */
export function dimpleHeight(d: number, amount: number): number {
  const q = d / DIMPLE.width;
  return -DIMPLE.depth * amount * Math.exp(-0.5 * q * q);
}

/** A dimple's ease in and out, shaped (smoothstep) so it starts and ends softly. */
export function dimpleShape(a: number): number {
  const x = Math.min(1, Math.max(0, a));
  return x * x * (3 - 2 * x);
}

/** One step of the dimple's easing: in over `DIMPLE.easeIn` seconds while held, out over `DIMPLE.easeOut` after. */
export function stepDimple(amount: number, held: boolean, dt: number): number {
  const next = held ? amount + dt / DIMPLE.easeIn : amount - dt / DIMPLE.easeOut;
  return Math.min(1, Math.max(0, next));
}

/**
 * How far the surface at the unit vector `n` has risen (negative: sunk), in globe radii, at `now`: the sum of the
 * live ripples (`rippleWave`, the site's own wave) and the dimple. The vertex shaders compute the same sum.
 */
export function surfaceHeight(
  n: Vec3,
  slots: (RippleSlot | null)[],
  now: number,
  dimple: { b: Vec3; amount: number },
): number {
  let h = dimple.amount > 0 ? dimpleHeight(arcBetween(n, dimple.b), dimpleShape(dimple.amount)) : 0;
  for (const s of slots) {
    if (!rippleAlive(s, now)) continue;
    h += rippleWave({ age: now - s.t0, distance: arcBetween(n, s.b) }, { amplitude: RIPPLE.amplitude * s.k });
  }
  return h;
}

// ── the wobble ──────────────────────────────────────────────────────────────────────────────────────────────

/** The ball's rocking about the view's x and y axes, in degrees. */
export interface Wobble {
  x: SpringState;
  y: SpringState;
}

export function newWobble(): Wobble {
  return { x: { value: 0, velocity: 0 }, y: { value: 0, velocity: 0 } };
}

/** The farthest an under-damped `WOBBLE` swings, per degree a second of the speed it starts at. */
export const WOBBLE_PEAK = (() => {
  const omega = Math.sqrt(WOBBLE.stiffness / WOBBLE.mass);
  const zeta = WOBBLE.damping / (2 * Math.sqrt(WOBBLE.stiffness * WOBBLE.mass));
  const wd = omega * Math.sqrt(1 - zeta * zeta);
  const t = Math.atan2(wd, zeta * omega) / wd;
  return (Math.exp(-zeta * omega * t) * Math.sin(wd * t)) / wd;
})();

/**
 * The starting speeds that rock the ball when it is poked at `hit` (a view vector): the torque `r x F` of a force
 * straight into the screen, about the axis a real poke at that spot would turn it. Dead centre rocks nothing; at
 * the edge it swings `WOBBLE_MAX_DEG` at most.
 */
export function pokeKick(hit: Vec3): { x: number; y: number } {
  const k = WOBBLE_MAX_DEG / WOBBLE_PEAK;
  return { x: -hit[1] * k, y: hit[0] * k };
}

/** The starting speeds of the rocking a release kicks, in proportion to the release speed and along the spin. */
export function releaseKick(vLon: number, vLat: number): { x: number; y: number } {
  const v = capSpin(vLon, vLat);
  const k = RELEASE_WOBBLE_DEG / (MAX_SPIN * WOBBLE_PEAK);
  // The globe turns about y by -lon and about x by lat.
  return { x: v.lat * k, y: -v.lon * k };
}

/** Add a kick to the wobble's speed, keeping the whole under what the strongest poke gives. */
export function kickWobble(w: Wobble, kick: { x: number; y: number }): void {
  const cap = WOBBLE_MAX_DEG / WOBBLE_PEAK;
  let vx = w.x.velocity + kick.x;
  let vy = w.y.velocity + kick.y;
  const m = Math.hypot(vx, vy);
  if (m > cap) {
    vx = (vx * cap) / m;
    vy = (vy * cap) / m;
  }
  w.x = { value: w.x.value, velocity: vx };
  w.y = { value: w.y.value, velocity: vy };
}

const WOBBLE_REST = 0.02;
/** One step of the rocking springing back to zero. Returns true while it is still moving. */
export function stepWobble(w: Wobble, dt: number): boolean {
  w.x = springStep(w.x, 0, WOBBLE, dt);
  w.y = springStep(w.y, 0, WOBBLE, dt);
  const still = (s: SpringState) => Math.abs(s.value) < WOBBLE_REST && Math.abs(s.velocity) < WOBBLE_REST * 20;
  if (still(w.x) && still(w.y)) {
    w.x = { value: 0, velocity: 0 };
    w.y = { value: 0, velocity: 0 };
    return false;
  }
  return true;
}

// ── the wave in GLSL ────────────────────────────────────────────────────────────────────────────────────────

/** A number as a GLSL float literal. */
const glf = (n: number) => (Number.isInteger(n) ? n.toFixed(1) : String(n));

/**
 * The scalar wave functions, written so that the test can run them as JavaScript and compare them with
 * `rippleWave` and `dimpleHeight` at sample points. The constants are interpolated from `lib/fluid` and `DIMPLE`,
 * so the shader cannot drift from them. Keep this text to plain float arithmetic.
 */
export const WAVE_SCALARS = /* glsl */ `
float rcRipple(float d, float age, float k) {
  float q = (d - ${glf(RIPPLE.speed)} * age) / ${glf(RIPPLE.width)};
  float decay = 1.0 - age / ${glf(RIPPLE.life)};
  float w = ${glf(RIPPLE.amplitude)} * k * (1.0 - q * q) * exp(-0.5 * q * q) * decay * decay;
  return (age >= 0.0 && age < ${glf(RIPPLE.life)} && abs(q) <= 4.0) ? w : 0.0;
}
float rcDimple(float d, float amount) {
  float q = d / ${glf(DIMPLE.width)};
  return -${glf(DIMPLE.depth)} * amount * exp(-0.5 * q * q);
}
`;

/** The uniforms and the height of the surface at a unit direction `n` of the globe's own. Shared by every vertex shader. */
export const WAVE_GLSL = /* glsl */ `
uniform vec4 uRip[${MAX_RIPPLES}];
uniform float uRipK[${MAX_RIPPLES}];
uniform vec4 uDimple;
${WAVE_SCALARS}
float rcArc(vec3 a, vec3 b) {
  return acos(clamp(dot(a, b), -1.0, 1.0));
}
float rcHeight(vec3 n) {
  float h = rcDimple(rcArc(n, uDimple.xyz), uDimple.w);
  for (int i = 0; i < ${MAX_RIPPLES}; i++) {
    h += rcRipple(rcArc(n, uRip[i].xyz), uRip[i].w, uRipK[i]);
  }
  return h;
}
`;

/** The outline's part: the wave at the surface point on that part of the horizon, and how far it swells the ring. */
export const LIMB_GLSL = /* glsl */ `
uniform vec2 uHorizon;
uniform float uDist;
uniform mat3 uViewToBody;
float rcLimbScale(vec2 ring) {
  vec3 nv = vec3(ring * uHorizon.x, uHorizon.y);
  float r = 1.0 + rcHeight(normalize(uViewToBody * nv));
  return r * sqrt(uDist * uDist - 1.0) / sqrt(uDist * uDist - r * r);
}
`;

/**
 * Where the outline stands, as a scale of the resting ring, when the surface at the horizon has risen by `h` seen
 * from `distance`: the apparent radius of a sphere of radius 1 + h against one of radius 1. JavaScript twin of
 * `rcLimbScale`, for the test.
 */
export function limbScale(h: number, distance: number): number {
  const r = 1 + h;
  return (r * Math.sqrt(distance * distance - 1)) / Math.sqrt(distance * distance - r * r);
}

/** The surface point on the horizon at ring angle `a`, as a view vector, seen from `distance`. */
export function horizonPoint(a: number, distance: number): Vec3 {
  const s = Math.sqrt(1 - 1 / (distance * distance));
  return [Math.cos(a) * s, Math.sin(a) * s, 1 / distance];
}
