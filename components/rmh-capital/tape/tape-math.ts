/**
 * The tape's arithmetic, kept pure so it is tested without a browser (`__tests__/tape-math.test.ts`).
 *
 * Positions are LOGICAL: pixels from the track's inline start, growing toward its inline end, whatever the writing
 * direction. A right-to-left scroller reports `scrollLeft` as 0 at the start and negative toward the end, so
 * `logical = scrollLeft * sign` and `scrollLeft = logical * sign`, with `sign` -1 under RTL.
 */

export type DirSign = 1 | -1;

/**
 * `v` held inside `min..max`. Unlike the core `clamp`, an empty range (`max < min`, a tape shorter than its screen)
 * answers `min`, so a move on a tape that cannot travel stays at its start.
 */
export function clampTravel(v: number, min: number, max: number): number {
  if (max < min) return min;
  return v < min ? min : v > max ? max : v;
}

/** 1 for `ltr`, -1 for `rtl` (the computed `direction` of the scroller). */
export function dirSign(direction: string | null | undefined): DirSign {
  return direction === 'rtl' ? -1 : 1;
}

/** The scroller's `scrollLeft` as a logical position. */
export function toLogical(scrollLeft: number, sign: DirSign): number {
  return Math.max(0, scrollLeft * sign);
}

/** A logical position as the scroller's `scrollLeft`. */
export function toPhysical(pos: number, sign: DirSign): number {
  return pos * sign;
}

/** How far the scroller can travel. */
export function maxScroll(scrollWidth: number, clientWidth: number): number {
  return Math.max(0, scrollWidth - clientWidth);
}

/** How far along the tape is, 0 to 1. A tape that does not scroll is at 0. */
export function progress(pos: number, max: number): number {
  return max > 0 ? clampTravel(pos / max, 0, 1) : 0;
}

/** One panel as the rail sees it. `anchor` is where its tick sits (logical px), `width` its inline size. */
export interface PanelMark {
  anchor: number;
  start: number;
  width: number;
  tick?: string;
  x?: number;
  stop: boolean;
}

/**
 * The scroll position that puts a panel at the marker: its tick under the marker when the whole panel then fits
 * on screen; otherwise as far toward the inline start as it needs so it does fit; a panel wider than the screen
 * starts at the screen's edge. The marker is always inside the panel afterwards, so the readout names it.
 */
export function stopTarget(start: number, width: number, viewport: number, mark: number, pad: number): number {
  const lead = clampTravel(viewport - width, 0, Math.max(0, mark - pad));
  return Math.max(0, start - lead);
}

/** The scroll positions of the stops, in order, clamped to the travel. Non-decreasing by construction. */
export function stopTargets(panels: PanelMark[], viewport: number, mark: number, max: number): number[] {
  const out: number[] = [];
  for (const p of panels) {
    if (!p.stop) continue;
    const pad = p.anchor - p.start;
    out.push(clampTravel(stopTarget(p.start, p.width, viewport, mark, pad), 0, max));
  }
  return out;
}

/** Slack, in px, so a position a hair short of a stop still counts as at it. */
export const STOP_EPS = 4;

/**
 * The next stop after `pos`, or the end. `reach` caps the move, so a panel wider than the screen is read a screen
 * at a time instead of skipped.
 */
export function nextStop(stops: number[], pos: number, max: number, reach = Infinity, eps = STOP_EPS): number {
  let to = max;
  for (const s of stops)
    if (s > pos + eps) {
      to = s;
      break;
    }
  return Math.min(to, pos + reach, max);
}

/** The stop before `pos`, or the start; `reach` caps the move as for {@link nextStop}. */
export function previousStop(stops: number[], pos: number, reach = Infinity, eps = STOP_EPS): number {
  let to = 0;
  for (let i = stops.length - 1; i >= 0; i -= 1)
    if (stops[i]! < pos - eps) {
      to = stops[i]!;
      break;
    }
  return Math.max(to, pos - reach, 0);
}

/** How far one Back/Forward or page key may move: most of a screen, so the last lines stay in view. */
export function pageReach(viewport: number): number {
  return Math.max(1, viewport * 0.8);
}

/** Which stop the tape is at, counted from 1: the stops at or before the position. Never below 1. */
export function stopIndex(stops: number[], pos: number, eps = STOP_EPS): number {
  let n = 0;
  for (const s of stops) if (s <= pos + eps) n += 1;
  return Math.max(1, n);
}

/** The panel under the marker: the last one whose tick is at or before it. -1 for an empty tape. */
export function panelAt(panels: PanelMark[], m: number): number {
  if (!panels.length) return -1;
  let i = 0;
  for (let k = 0; k < panels.length; k += 1) if (panels[k]!.anchor <= m) i = k;
  return i;
}

/**
 * The axis value at the marker: `x` of the panel under it, moved toward the next panel's `x` in proportion to how
 * far the marker has travelled between their ticks. Held at the panel's own value when the next panel has none.
 */
export function xAt(a: { anchor: number; x: number }, b: { anchor: number; x?: number } | undefined, m: number): number {
  if (!b || b.x === undefined || b.anchor <= a.anchor) return a.x;
  const f = clampTravel((m - a.anchor) / (b.anchor - a.anchor), 0, 1);
  return a.x + (b.x - a.x) * f;
}

/**
 * What the rail prints at marker position `m`: `readout(x)` for a panel with an `x` (when the page gave a readout),
 * else its tick, else the nearest earlier tick. Empty when there is nothing to say.
 */
export function readoutAt(panels: PanelMark[], m: number, readout?: (x: number) => string): string {
  const i = panelAt(panels, m);
  if (i < 0) return '';
  const p = panels[i]!;
  if (p.x !== undefined && readout) return readout(xAt({ anchor: p.anchor, x: p.x }, panels[i + 1], m));
  for (let k = i; k >= 0; k -= 1) {
    const tick = panels[k]!.tick;
    if (tick) return tick;
  }
  return '';
}

/** Wheel deltas arrive in pixels, lines or pages (`deltaMode` 0, 1, 2). */
export function wheelPixels(delta: number, deltaMode: number, page: number): number {
  if (deltaMode === 1) return delta * 16;
  if (deltaMode === 2) return delta * page;
  return delta;
}

/**
 * Whether the tape takes a wheel event: a mostly vertical turn that nothing inside can scroll vertically, and
 * never a pinch (`ctrlKey`). Horizontal wheels and trackpad swipes stay with the browser.
 */
export function takesWheel(e: { deltaX: number; deltaY: number; ctrlKey: boolean }, innerCanScroll: boolean): boolean {
  if (e.ctrlKey) return false;
  if (Math.abs(e.deltaY) <= Math.abs(e.deltaX)) return false;
  return !innerCanScroll;
}

/** Whether a vertically scrollable box can still move by `dy` (it is not at that end). */
export function canScrollBy(scrollTop: number, clientHeight: number, scrollHeight: number, dy: number): boolean {
  if (scrollHeight - clientHeight <= 1) return false;
  if (dy > 0) return scrollTop + clientHeight < scrollHeight - 1;
  if (dy < 0) return scrollTop > 0;
  return false;
}

export type KeyMove =
  | { kind: 'by'; px: number }
  | { kind: 'next' }
  | { kind: 'previous' }
  | { kind: 'start' }
  | { kind: 'end' };

/** The arrow step, in px. */
export const KEY_STEP = 160;

/**
 * What a key does to the tape, or null when it is not the tape's. Logical: under RTL the left arrow moves forward,
 * because forward is leftward there.
 */
export function keyMove(key: string, shift: boolean, sign: DirSign): KeyMove | null {
  switch (key) {
    case 'ArrowRight':
      return { kind: 'by', px: KEY_STEP * sign };
    case 'ArrowLeft':
      return { kind: 'by', px: -KEY_STEP * sign };
    case 'ArrowDown':
      return { kind: 'by', px: KEY_STEP };
    case 'ArrowUp':
      return { kind: 'by', px: -KEY_STEP };
    case 'PageDown':
      return { kind: 'next' };
    case 'PageUp':
      return { kind: 'previous' };
    case ' ':
    case 'Spacebar':
      return shift ? { kind: 'previous' } : { kind: 'next' };
    case 'Home':
      return { kind: 'start' };
    case 'End':
      return { kind: 'end' };
    default:
      return null;
  }
}

/** Where a key move lands, clamped to the travel. */
export function keyTarget(move: KeyMove, pos: number, stops: number[], max: number, reach = Infinity): number {
  switch (move.kind) {
    case 'by':
      return clampTravel(pos + move.px, 0, max);
    case 'next':
      return nextStop(stops, pos, max, reach);
    case 'previous':
      return previousStop(stops, pos, reach);
    case 'start':
      return 0;
    case 'end':
      return max;
  }
}

/**
 * The fragment of an address as an element id: percent-decoded when it decodes, the raw text when it does not
 * (a stray `%` must never throw), without the leading `#`.
 */
export function hashId(hash: string): string {
  const raw = hash.startsWith('#') ? hash.slice(1) : hash;
  try {
    return decodeURIComponent(raw);
  } catch {
    return raw;
  }
}

/**
 * How far the tape must move so a focused element is on screen with `margin` to spare at each side, or 0 when it
 * already is. `start` and `end` are the element's logical edges relative to the screen's inline start. An element
 * wider than the room shows its start.
 */
export function revealBy(start: number, end: number, viewport: number, margin: number): number {
  const m = Math.max(0, Math.min(margin, viewport / 4));
  if (start >= m && end <= viewport - m) return 0;
  if (start < m || end - start > viewport - 2 * m) return start - m;
  return end - (viewport - m);
}
