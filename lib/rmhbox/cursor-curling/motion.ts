/**
 * RMHbox — Cursor Curling client motion rules.
 *
 * Nothing runs at rest (R5): the client's one animation frame loop exists only between a stone's launch and the hub's
 * word that everything has stopped. These are the pure rules the component follows, so a test can hold them without a
 * browser.
 */

import { clamp } from '@/lib/core/math';

/** A hub that says nothing for this long while a stone is "moving" has gone quiet: the loop gives up. */
export const CU_STALE_MS = 3000;
/** The least and most a position broadcast is stretched over, in ms (the hub sends about every 66 ms). */
export const CU_MIN_FRAME_MS = 40;
export const CU_MAX_FRAME_MS = 120;
export const CU_DEFAULT_FRAME_MS = 66;

/**
 * Whether the animation loop should be running after an action of `type`.
 * Only a launched stone that really moves starts it; the hub's stop, a new end or a new thrower ends it.
 */
export function movingAfter(moving: boolean, type: string, pass = false): boolean {
  switch (type) {
    case 'CU_STONE_LAUNCHED':
      return !pass;
    case 'CU_STONE_STOPPED':
    case 'CU_END_START':
    case 'CU_THROWER_ACTIVE':
    case 'CU_END_RESULTS':
      return false;
    default:
      return moving;
  }
}

/** How long to stretch a position broadcast over: the time since the last one, kept to a sane range. */
export function frameDuration(lastAt: number, now: number): number {
  if (lastAt <= 0) return CU_DEFAULT_FRAME_MS;
  return clamp(now - lastAt, CU_MIN_FRAME_MS, CU_MAX_FRAME_MS);
}

/** The loop stops itself when the hub has gone quiet. */
export function isStale(lastMessageAt: number, now: number): boolean {
  return now - lastMessageAt > CU_STALE_MS;
}

/** The aim from a drag-back: pulling the pointer down and aside throws up and the other way. Angle in radians. */
export function aimFromPull(pullX: number, pullY: number, maxPull: number): { angle: number; power: number } {
  if (pullY <= 0) return { angle: 0, power: 0 };
  const power = clamp(Math.hypot(pullX, pullY) / maxPull, 0, 1);
  return { angle: Math.atan2(-pullX, pullY), power };
}
