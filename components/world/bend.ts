/**
 * The scroll that bends the page into the world (docs/world.md, owner 2026-12-06: "i want the feed to start 2d, and
 * smoothly become 3d as the user begins to scroll"). Pure numbers, shared by the engine and its tests.
 *
 * The world keeps one track for scroll input, in px from where the world took the page over. Going down, the first
 * `BEND_RANGE` px bend the flat page into the world (`bendOf`), and the page itself starts to move over the bend's last
 * part and then moves one for one (`rowOf`); going up retraces the same track, so the bend comes undone with the page
 * back where it was taken, flat again exactly there.
 */
import { clamp } from '@/lib/core/math';

/** How far the reader scrolls to bend the page from flat to full: five wheel notches, or a short trackpad stroke. */
export const BEND_RANGE = 500;

/**
 * The part of the bend over which the world fades in over the flat page (and out again as it closes), with its faces
 * blank: tiles and the sheet only, so the page's text goes out under it and nothing of the world's text is there yet.
 * The sheet is flat there (`easeInOutCubic(0.06)` is 0.0009).
 */
export const FADE_TO = 0.06;

/** How long the reader must have stopped inside the fade before the bend settles out of it (`settleDelta`). */
export const SETTLE_IDLE_MS = 250;

/**
 * Where a bend left inside the fade settles once the reader stops (`SETTLE_IDLE_MS`): there the world is a see-through
 * layer of blank tiles over the page, neither page nor world. From under half the fade it goes back to flat, from
 * there on to the full bend. The move along the track, in px; 0 outside the fade (flat, or past `FADE_TO`).
 */
export function settleDelta(track: number, range = BEND_RANGE): number {
  const fade = FADE_TO * range;
  if (!(track > 0) || track >= fade) return 0;
  return track < fade / 2 ? -track : range - track;
}

/**
 * Then the faces' text and pictures come in, from `FADE_TO` to `INK_TO`, as the sheet starts to move
 * (`easeInOutCubic(0.2)` is 0.032). The page's text and the world's are never seen together: a dip, never a cross.
 */
export const INK_TO = 0.2;

/**
 * Where the page starts to move along with the bend, as a share of `BEND_RANGE`. Over the bend's last part the page's
 * own movement eases in as the bend eases out, so a steady scroll never stalls as the bend completes and then lurches
 * into the page.
 */
export const MOVE_FROM = 0.6;

/** The bend, 0 (flat) to 1 (full), at `v` px along the track. */
export const bendOf = (v: number, range = BEND_RANGE): number => clamp(v / range, 0, 1);

/**
 * How far the page has moved from where the world took over, in px, at `v` px along the track: nothing until
 * `MOVE_FROM` of the bend, then at a speed that eases from 0 to the scroll's own (a smoothstep) by the end of the bend,
 * and one for one after it. Its slope never jumps, so neither does the page.
 *
 * A world opened on the clock (`glide` false) opened with the page where it was, so its page moves only past the full
 * bend, and the bend comes undone with the page standing still: scrolling back to flat ends at the row it opened at.
 */
export function rowOf(v: number, range = BEND_RANGE, glide = true): number {
  if (!glide) return Math.max(0, v - range);
  const v0 = MOVE_FROM * range;
  const span = range - v0;
  if (v <= v0) return 0;
  if (v >= range) return span / 2 + (v - range);
  const t = (v - v0) / span;
  return span * (t * t * t - (t * t * t * t) / 2);
}

/** The farthest along the track that moves the page `offset` px (the inverse of `rowOf` past `MOVE_FROM`). */
export function trackOf(offset: number, range = BEND_RANGE, glide = true): number {
  if (!glide) return range + Math.max(0, offset);
  const v0 = MOVE_FROM * range;
  if (offset <= 0) return v0;
  const full = rowOf(range, range);
  if (offset >= full) return range + offset - full;
  let a = v0;
  let b = range;
  for (let i = 0; i < 40; i++) {
    const m = (a + b) / 2;
    if (rowOf(m, range) < offset) a = m;
    else b = m;
  }
  return (a + b) / 2;
}

/**
 * One scroll input of `delta` px (positive is down) along the track, from `v`: never before its start (flat, where the
 * world took over) nor past `max`, where the page ends.
 */
export function travel(v: number, delta: number, max: number): number {
  return clamp(v + delta, 0, Math.max(0, max));
}

/**
 * A critically damped spring toward `to`, solved exactly for a step of `dt` seconds, so it is stable at any frame rate
 * and never overshoots. `w` is its speed: it trails a steady input by `2 / w` seconds.
 */
export function spring(x: number, v: number, to: number, w: number, dt: number): [number, number] {
  const d = x - to;
  const k = Math.exp(-w * dt);
  const c = v + w * d;
  return [to + (d + c * dt) * k, (v - w * c * dt) * k];
}

/** Hermite smoothstep of `x` between `a` and `b`. */
export function smooth(a: number, b: number, x: number): number {
  const f = clamp((x - a) / (b - a), 0, 1);
  return f * f * (3 - 2 * f);
}

/** How opaque the world is over the flat page at bend progress `p`: 0 at flat, 1 from `FADE_TO`. */
export const fadeOf = (p: number): number => smooth(0, FADE_TO, p);

/** How much of the faces' text and pictures shows at bend progress `p`: none until `FADE_TO`, all from `INK_TO`. */
export const inkOf = (p: number): number => smooth(FADE_TO, INK_TO, p);

/**
 * The same dip for an opening with no bend (reduced motion), by its fade `f`, 0 to 1: the blank world comes in over
 * the first 40%, its text over the rest.
 */
export const stillFadeOf = (f: number): [number, number] => [smooth(0, 0.4, f), smooth(0.4, 1, f)];

/** The share of the rise each tile waits for by its nearness to the reader: the nearest waits longest and lands last. */
export const STAGGER = 0.3;

/**
 * A tile's rise, 0 to 1, at the opening's rise `q` (0 to 1), by `near` (0 far up the bend, 1 under the reader): it
 * waits `STAGGER · near` of the rise, then settles with a soft spring-like ease-out (about 1% over), ending at 1.
 */
export function settle(q: number, near: number): number {
  const delay = STAGGER * clamp(near, 0, 1);
  const f = clamp((q - delay) / (1 - STAGGER), 0, 1);
  if (f <= 0) return 0;
  const c1 = 0.6;
  const g = f - 1;
  return 1 + (c1 + 1) * g * g * g + c1 * g * g;
}
