/**
 * The cylinder's arithmetic, kept pure so it can be tested without a DOM.
 *
 * Angles are degrees about the Y axis; the ring is `rotateY(angle)` and face `i`
 * sits at `dir * i * step` (dir is +1, or -1 in RTL). A face is in front when the
 * ring's angle is `-dir * i * step` (mod 360).
 */

/** Degrees between neighbouring faces. */
export function faceStep(count: number): number {
  return 360 / count;
}

/** Wraps any angle into (-180, 180]. */
export function normalise(angle: number): number {
  const a = ((((angle + 180) % 360) + 360) % 360) - 180;
  return a === -180 ? 180 : a;
}

/** Ring radius at which `count` faces `width` px wide touch edge to edge, plus `gap` px. */
export function ringRadius(width: number, count: number, gap = 0): number {
  return width / 2 / Math.tan(Math.PI / count) + gap;
}

/** The index of the face nearest the front at ring angle `angle`. */
export function frontFace(angle: number, count: number, dir: 1 | -1): number {
  const i = Math.round((-dir * angle) / faceStep(count));
  return ((i % count) + count) % count;
}

/** The ring angle nearest `angle` that puts a face exactly in front. Keeps the turn count. */
export function snapAngle(angle: number, count: number): number {
  const step = faceStep(count);
  // + 0 turns -0 into 0
  return Math.round(angle / step) * step + 0;
}

/** The ring angle that brings face `index` to the front by the shortest way from `angle`. */
export function angleForFace(angle: number, index: number, count: number, dir: 1 | -1): number {
  const home = -dir * index * faceStep(count);
  return home + 360 * Math.round((angle - home) / 360);
}

/**
 * Where a throw comes to rest. Velocity `v` (deg/s) decays exponentially at
 * `decay` per second, so it carries on for `v / decay` degrees; the ring then
 * snaps to the nearest face. Velocity is capped so one flick cannot spin the
 * ring for ever.
 */
export function throwTarget(angle: number, v: number, count: number, decay = 4, maxV = 900): number {
  const capped = Math.max(-maxV, Math.min(maxV, v));
  return snapAngle(angle + capped / decay, count);
}

/**
 * How long the throw takes, in seconds. For a `power3.out` ease the opening speed
 * is 3 * distance / duration; matching it to the release velocity makes the ring
 * carry on at the speed the hand left it, then settle. Clamped so a slow nudge
 * is not sluggish and a hard flick does not drag.
 */
export function throwDuration(from: number, to: number, v: number, min = 0.55, max = 2.2): number {
  const distance = Math.abs(to - from);
  const speed = Math.max(Math.abs(v), 1);
  return Math.max(min, Math.min(max, (3 * distance) / speed));
}

/** A face is never dimmer than this while it can be seen. */
export const FACE_LIGHT_FLOOR = 0.6;

/** How squarely a face looks at the reader: 1 in front, 0 edge-on and behind. */
export function faceFacing(angle: number, index: number, count: number, dir: 1 | -1): number {
  const rel = angle + dir * index * faceStep(count);
  return Math.max(0, Math.cos((rel * Math.PI) / 180));
}

/** Opacity for a face at ring angle `angle`: full in front, dimmer to the sides, never below the floor. */
export function faceLight(angle: number, index: number, count: number, dir: 1 | -1): number {
  return FACE_LIGHT_FLOOR + (1 - FACE_LIGHT_FLOOR) * faceFacing(angle, index, count, dir);
}
