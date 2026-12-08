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

/**
 * One panel as the rail sees it. `anchor` is where its tick sits (logical px), `width` its inline size. `xEnd` is
 * the axis value at the panel's inline end, for a panel that stands for a span of the axis (an axis break): the
 * readout runs from `x` to `xEnd` across it. `stack` is the index of the stack this panel is, in the stack list.
 */
export interface PanelMark {
  anchor: number;
  start: number;
  width: number;
  tick?: string;
  x?: number;
  xEnd?: number;
  stop: boolean;
  stack?: number;
}

/**
 * One pinned stack as the tape sees it (all px, logical). The stack's frame is pinned while the tape is between
 * `start` and `start + run`; over that run its column moves up by `over`. `win` is the window's height, and each item's
 * `top` is its offset in the column (unaffected by the column's translate).
 */
export interface StackMark {
  start: number;
  run: number;
  over: number;
  win: number;
  items: { top: number; tick?: string; x?: number }[];
  /** `cards`: one item at a time, switched at the midpoints between item stops. */
  cards?: boolean;
}

/** The room above an item in the window, so a stop never rests with the item's first line under the top fade. */
export const ITEM_LEAD = 28;

/** How far through a stack's run the tape is at `pos`, 0 to 1 (0 for a stack that does not pin). */
export function stackProgress(pos: number, s: Pick<StackMark, 'start' | 'run'>): number {
  if (!(s.run > 0)) return 0;
  return clampTravel((pos - s.start) / s.run, 0, 1);
}

/** The run fraction at which an item at `top` reaches the window's top (less the lead). Clamped: late items share 1. */
export function itemFraction(top: number, over: number, lead = ITEM_LEAD): number {
  if (!(over > 0)) return 0;
  return clampTravel((top - lead) / over, 0, 1);
}

/** The tape position at which item `i` of a stack is at the window's top. */
export function itemStop(s: StackMark, i: number): number {
  const it = s.items[i];
  if (!it || i === 0) return s.start;
  return s.start + itemFraction(it.top, s.over) * s.run;
}

/** The stops a stack's items add, after the stack's own (item 0 is at the stack's start). */
export function itemStops(s: StackMark): number[] {
  if (!(s.run > 0)) return [];
  const out: number[] = [];
  for (let i = 1; i < s.items.length; i += 1) out.push(itemStop(s, i));
  return out;
}

/**
 * The item on the reading line: the last one whose top, moved up by the run's progress, is at or above `readLine`
 * (a third of the way down the window by default). One rule for the readout, the index, the y-axis and the column.
 */
export function currentItem(tops: number[], p: number, over: number, readLine: number): number {
  let cur = 0;
  for (let i = 0; i < tops.length; i += 1) if (tops[i]! - p * over <= readLine) cur = i;
  return cur;
}

/** The reading line of a stack: a third down its window; for cards, halfway between two card stops. */
export function readLineOf(s: StackMark): number {
  if (s.cards && s.items.length > 1) return ITEM_LEAD + (0.5 * s.over) / (s.items.length - 1);
  return s.win / 3;
}

/**
 * The item of stack `s` on its reading line at tape position `pos`. Over the last fifth of a column's run the line
 * slides down to the window's foot, so the last items (which share the end of the run and never rise to a third of
 * the way down) become current in turn, the last one at the end.
 */
export function stackCurrent(s: StackMark, pos: number): number {
  const p = stackProgress(pos, s);
  let line = readLineOf(s);
  if (!s.cards) line += clampTravel((p - 0.8) / 0.2, 0, 1) * Math.max(0, s.win - 56 - line);
  return currentItem(
    s.items.map((it) => it.top),
    p,
    s.over,
    line,
  );
}

/**
 * The tape position that shows the column span `top..bottom` inside the window with `margin` to spare, starting from
 * the tape at `pos`. An element taller than the room shows its top. Always inside the stack's run, so the frame is
 * pinned on screen afterwards.
 */
export function revealInStack(top: number, bottom: number, s: StackMark, pos: number, margin = 32): number {
  if (!(s.run > 0) || !(s.over > 0)) return clampTravel(pos, s.start, s.start);
  const m = Math.max(0, Math.min(margin, s.win / 4));
  const shown = stackProgress(pos, s) * s.over;
  let off = shown;
  if (bottom - top > s.win - 2 * m || top - shown < m) off = top - m;
  else if (bottom - shown > s.win - m) off = bottom - (s.win - m);
  if (Math.abs(off - shown) < 0.5 && pos >= s.start && pos <= s.start + s.run) return pos;
  return s.start + clampTravel(off / s.over, 0, 1) * s.run;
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

/** Slack, in px, so a position a hair short of a stop still counts as at it. */
export const STOP_EPS = 4;

/**
 * The scroll positions of the stops, in order, clamped to the travel: the panels' stops and every stack item's,
 * merged, sorted and with stops closer than `STOP_EPS` counted once (two items that both clamp to the end of a run
 * are one stop). `adjust` may move a panel's stop (a reading-edge rule); it is not applied to stacks.
 */
export function stopTargets(
  panels: PanelMark[],
  viewport: number,
  mark: number,
  max: number,
  stacks: StackMark[] = [],
  adjust?: (target: number, panel: PanelMark) => number,
): number[] {
  const all: number[] = [];
  for (const p of panels) {
    if (!p.stop) continue;
    const pad = p.anchor - p.start;
    let at = stopTarget(p.start, p.width, viewport, mark, pad);
    if (adjust && p.stack === undefined) at = adjust(at, p);
    all.push(clampTravel(at, 0, max));
  }
  for (const s of stacks) for (const at of itemStops(s)) all.push(clampTravel(at, 0, max));
  all.sort((a, b) => a - b);
  const out: number[] = [];
  for (const v of all) if (!out.length || v - out[out.length - 1]! > STOP_EPS) out.push(v);
  return out;
}

/**
 * A reading-edge rule for a stop: when the screen's inline end (`target + viewport`) would cut a reading block
 * narrower than half a screen, pull the target back (by at most `maxBack`, never below `floor`) so the edge falls in
 * the gutter before that block. `blocks` are the logical `[start, end]` of reading columns. Otherwise unchanged.
 */
export function cleanEnd(
  target: number,
  viewport: number,
  blocks: [number, number][],
  maxBack: number,
  floor = 0,
  gutter = 8,
): number {
  let at = target;
  for (let pass = 0; pass < 4; pass += 1) {
    const edge = at + viewport;
    const cut = blocks.find(([a, b]) => a < edge - 1 && b > edge + 1 && b - a < viewport / 2);
    if (!cut) return at;
    const next = cut[0] - gutter - viewport;
    if (target - next > maxBack || next < floor) return at;
    at = next;
  }
  return at;
}

/** The part of a capped move left over; a remainder under this share of the reach is taken in the same move. */
export const SLIVER = 0.3;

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
  to = Math.min(to, max);
  // No sliver: a remainder after the cap smaller than a third of a reach is taken now, not as a hop of its own.
  if (to - (pos + reach) < SLIVER * reach) return to;
  return pos + reach;
}

/** The stop before `pos`, or the start; `reach` caps the move as for {@link nextStop}. */
export function previousStop(stops: number[], pos: number, reach = Infinity, eps = STOP_EPS): number {
  let to = 0;
  for (let i = stops.length - 1; i >= 0; i -= 1)
    if (stops[i]! < pos - eps) {
      to = stops[i]!;
      break;
    }
  to = Math.max(to, 0);
  if (pos - reach - to < SLIVER * reach) return to;
  return pos - reach;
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

/**
 * Slack, in px, for a tick that sits exactly at the marker: a tape placed on a panel lands with its tick at the marker
 * give or take the scroller's rounding, and that panel (not the one before it) is the one being read.
 */
export const TICK_EPS = 1;

/** The panel under the marker: the last one whose tick is at or before it (within `TICK_EPS`). -1 for an empty tape. */
export function panelAt(panels: PanelMark[], m: number): number {
  if (!panels.length) return -1;
  let i = 0;
  for (let k = 0; k < panels.length; k += 1) if (panels[k]!.anchor <= m + TICK_EPS) i = k;
  return i;
}

/** The panel whose box holds logical position `at` (the last one starting at or before it). -1 for an empty tape. */
export function panelUnder(panels: Pick<PanelMark, 'start'>[], at: number): number {
  if (!panels.length) return -1;
  let i = 0;
  for (let k = 0; k < panels.length; k += 1) if (panels[k]!.start <= at) i = k;
  return i;
}

/**
 * The axis value at the marker: `x` of the panel under it, moved toward the next panel's `x` in proportion to how
 * far the marker has travelled between their ticks. Held at the panel's own value when the next panel has none.
 */
export function xAt(
  a: { anchor: number; x: number; xEnd?: number; start?: number; width?: number },
  b: { anchor: number; x?: number } | undefined,
  m: number,
): number {
  // A panel that stands for a span (an axis break) runs from x to xEnd across its own width, then on to the next.
  if (a.xEnd !== undefined && a.start !== undefined && a.width !== undefined) {
    const end = a.start + a.width;
    if (m <= end) return a.x + (a.xEnd - a.x) * clampTravel((m - a.anchor) / Math.max(1, end - a.anchor), 0, 1);
    if (!b || b.x === undefined || b.anchor <= end) return a.xEnd;
    return a.xEnd + (b.x - a.xEnd) * clampTravel((m - end) / (b.anchor - end), 0, 1);
  }
  if (!b || b.x === undefined || b.anchor <= a.anchor) return a.x;
  const f = clampTravel((m - a.anchor) / (b.anchor - a.anchor), 0, 1);
  return a.x + (b.x - a.x) * f;
}

/**
 * The readout inside a stack at tape position `pos`: the current item's `x` moved toward the next item's by how far
 * the run has gone between their stops (when the items carry x and the page has a readout), else the current item's
 * tick, else `fallback` (the stack's own tick).
 */
export function stackReadout(s: StackMark, pos: number, readout?: (x: number) => string, fallback = ''): string {
  if (!s.items.length) return fallback;
  const i = stackCurrent(s, pos);
  const it = s.items[i]!;
  if (it.x !== undefined && readout) {
    const nx = s.items[i + 1];
    if (!nx || nx.x === undefined || !(s.run > 0)) return readout(it.x);
    const a = itemStop(s, i);
    const b = itemStop(s, i + 1);
    const f = b > a ? clampTravel((pos - a) / (b - a), 0, 1) : 0;
    return readout(it.x + (nx.x - it.x) * f);
  }
  return it.tick || fallback;
}

/**
 * What the rail prints at marker position `m`: `readout(x)` for a panel with an `x` (when the page gave a readout),
 * else its tick, else the nearest earlier tick. Empty when there is nothing to say.
 */
export function readoutAt(
  panels: PanelMark[],
  m: number,
  readout?: (x: number) => string,
  stacks: StackMark[] = [],
  mark = 0,
): string {
  const i = panelAt(panels, m);
  if (i < 0) return '';
  const p = panels[i]!;
  // Inside a stack the readout is its items': the stack's progress comes from the tape position (marker less mark).
  const s = p.stack !== undefined ? stacks[p.stack] : undefined;
  if (s && s.items.length && s.run > 0) return stackReadout(s, m - mark, readout, p.tick ?? '');
  if (p.x !== undefined && readout) return readout(xAt({ ...p, x: p.x }, panels[i + 1], m));
  for (let k = i; k >= 0; k -= 1) {
    const tick = panels[k]!.tick;
    if (tick) return tick;
  }
  return '';
}

/** One chapter of a tape as the tape sees it: where it begins and ends (logical px). */
export interface ChapterMark {
  start: number;
  end: number;
}

/**
 * The chapter under the marker `m`: the last one that begins at or before it. The first chapter before the first
 * begins (a gap at the track's start), the last one past the last's end (the end panel belongs to the last chapter).
 * -1 for a tape without chapters.
 */
export function chapterAt(chapters: ChapterMark[], m: number): number {
  if (!chapters.length) return -1;
  let i = 0;
  for (let k = 0; k < chapters.length; k += 1) if (chapters[k]!.start <= m + 0.5) i = k;
  return i;
}

/** Where travel to a chapter lands: its start at the screen's inline start, held inside the travel. */
export function chapterTarget(c: ChapterMark, max: number): number {
  return clampTravel(c.start, 0, max);
}

/**
 * How long a link's travel along the tape takes, in seconds: about `base` for three screens, growing with the
 * square root of the distance (a long trip is quicker per screen), between 0.45 and 1.5. 0 for no distance.
 */
export function travelDuration(distance: number, viewport: number, base = 0.9): number {
  if (!(Math.abs(distance) > 0.5)) return 0;
  const screens = Math.abs(distance) / Math.max(1, viewport);
  return clampTravel(base * Math.sqrt(screens / 3), 0.45, 1.5);
}

/**
 * The stop count's first number on the server for a tape opened at chapter `i`: every stop of the chapters before
 * it, plus its own first stop when its first panel is one. `stops[k]` is chapter k's stop count, `leads[k]` whether
 * its first panel is a stop. Never below 1.
 */
export function chapterStopIndex(stops: number[], leads: boolean[], i: number): number {
  let n = 0;
  for (let k = 0; k < i && k < stops.length; k += 1) n += stops[k]!;
  if (leads[i]) n += 1;
  return Math.max(1, n);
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

/**
 * Whether a scroll event at `scrollLeft` was the engine's own: it lands where the engine last wrote (`wrote`, NaN
 * before the first write), give or take the browser's rounding. Any other scroll (a script, the scrollbar, the
 * browser bringing focus into view, scroll restoration) is the reader's place now, and releases the opening hold.
 */
export function engineScrolled(scrollLeft: number, wrote: number): boolean {
  return Math.abs(scrollLeft - wrote) <= 1.5;
}

/**
 * The part of the tape on screen, as fractions of the track's `length` (for the minimap's window): where it starts
 * and how wide it is. An empty or unmeasured tape shows the whole of itself.
 */
export function mapWindow(pos: number, viewport: number, length: number): { start: number; size: number } {
  if (!(length > 0) || !(viewport > 0)) return { start: 0, size: 1 };
  const size = clampTravel(viewport / length, 0, 1);
  return { start: clampTravel(pos / length, 0, 1 - size), size };
}

/**
 * The tape position for a point of the minimap: `f` is the point as a fraction of the map's width (logical), `grab`
 * the fraction of the window left of the point (a drag keeps the window where it was taken; a click centres it).
 */
export function posFromMap(f: number, grab: number, length: number, max: number): number {
  return clampTravel((f - grab) * length, 0, max);
}

/** A point of the minimap as a fraction of its width, logical (0 at the inline start, under RTL too). */
export function mapFractionAt(clientX: number, left: number, width: number, sign: DirSign): number {
  if (!(width > 0)) return 0;
  return clampTravel(sign > 0 ? (clientX - left) / width : (left + width - clientX) / width, 0, 1);
}

/**
 * What a key does to the minimap's slider, or null when it is not the slider's (PageUp and PageDown keep the tape's
 * own meaning): one stop on (the forward arrow, up), one stop back (the other arrow, down), or an end. Forward is
 * right in a left-to-right page and left in a right-to-left one.
 */
export function sliderMove(key: string, sign: DirSign): KeyMove | null {
  switch (key) {
    case 'ArrowRight':
      return sign > 0 ? { kind: 'next' } : { kind: 'previous' };
    case 'ArrowLeft':
      return sign > 0 ? { kind: 'previous' } : { kind: 'next' };
    case 'ArrowUp':
      return { kind: 'next' };
    case 'ArrowDown':
      return { kind: 'previous' };
    case 'Home':
      return { kind: 'start' };
    case 'End':
      return { kind: 'end' };
    default:
      return null;
  }
}
