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
  /** The panel's stop puts its start at the screen's edge, not its tick at the marker (`data-rc-rest="edge"`). */
  edge?: boolean;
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
  /** Each item's top in the column, and its height where measured (so the item before can clear the window). */
  items: { top: number; h?: number; tick?: string; x?: number }[];
  /** `cards`: one item at a time, switched at the midpoints between item stops. */
  cards?: boolean;
  /** A stack that scrolls natively (no run): the item its own vertical scroll shows. */
  at?: number;
  /** Each item's column shift at its stop ({@link stackShifts}); without it, {@link headShift} held inside the run. */
  shifts?: number[];
  /**
   * Tape px at the end of the run over which the frame stays pinned and the column stays put, so the last stage
   * finishes before the page moves on. The column moves over `run - hold` ({@link stackTravel}).
   */
  hold?: number;
  /** How many trailing items share the column's last shift with the item before them ({@link stackTail}). */
  tail?: number;
  /** Tape px between the stops of those trailing items, which the column does not move over. */
  gap?: number;
  /**
   * The frame shows something besides the column that follows the current item (a drawing in the aside). Only then
   * does each trailing item keep a stop of its own; without one, the screen at a later stop would be the screen
   * before it ({@link itemStops}).
   */
  stage?: boolean;
  /**
   * Which items head a stop of their own ({@link stackKeeps}): an item that is whole at the stop before it gives none,
   * so no press moves the column by one row. Without it every item has one.
   */
  keep?: boolean[];
}

/** How long a pinned stack stays pinned after its last item is current, in screens. */
export const HOLD_SCREENS = 0.5;
/**
 * The tape distance between the stops of items that share one column position, in screens: the later item becomes
 * current halfway, so it has half a screen with the frame still pinned, and the last such stop is the run's end.
 */
export const TAIL_GAP_SCREENS = 1;
/** The least tape distance between two such stops where the stack paces them by its rows (`pace="rows"`), px. */
export const TAIL_ROW_MIN = 48;

/** The tape px over which a stack's column moves: its run less the hold at the end. */
export function stackTravel(s: Pick<StackMark, 'run' | 'hold'>): number {
  return Math.max(0, s.run - (s.hold ?? 0));
}

/** How many items at the column's end share the last shift with the one before them (0 when none do). */
export function stackTail(shifts: number[]): number {
  if (!stackHeld(shifts)) return 0;
  const last = shifts[shifts.length - 1]!;
  let n = 0;
  for (let i = shifts.length - 1; i > 0 && shifts[i - 1] === last; i -= 1) n += 1;
  return n;
}

/**
 * The pinned tail of a run on a screen `viewport` px wide: the frame stays pinned half a screen after the column's last
 * place, and that is all the run adds to the column's own travel. Where the stack has a stage (a drawing that follows
 * the current item) and `tail` items share the column's last place, each of them gets a stop of its own `gap` px after
 * the one before, the last at the run's end, and each is current for half the gap before its stop. Without a stage
 * those items are all whole at once, so they are current one after another inside the half screen (no stop, no
 * screens of wheel with nothing moving).
 *
 * `pitch` (px) is for a stage over a list of short rows (`<Stack pace="rows">`): the trailing rows' stops are one row
 * apart, never a screen, so the wheel passes the last rows at the pace the column gave the ones before them.
 *
 * `none` (`<Stack hold="none">`): the run is the column's travel and nothing more. No hold, no gap: the trailing items
 * share the one stop at the run's end, where the last of them is current ({@link currentAt}).
 */
export function stackHold(
  tail: number,
  viewport: number,
  stage = false,
  pitch = 0,
  none = false,
): { hold: number; gap: number } {
  if (none) return { hold: 0, gap: 0 };
  if (tail > 0 && stage) {
    const gap = pitch > 0 ? Math.max(TAIL_ROW_MIN, Math.round(pitch)) : Math.round(viewport * TAIL_GAP_SCREENS);
    return { hold: tail * gap, gap };
  }
  const half = Math.round(viewport * HOLD_SCREENS);
  if (tail > 0) {
    const gap = Math.max(1, Math.floor(half / tail));
    return { hold: gap * tail, gap };
  }
  return { hold: half, gap: 0 };
}

/** The room above an item in the window, so a stop never rests with the item's first line under the top fade. */
export const ITEM_LEAD = 28;

/*
 * THE STOP MODEL
 *
 * A stop is a tape position the tape rests at: after Back, Forward, PageUp, PageDown or Space, an index link, a hash
 * or keyboard focus. Every stop keeps one invariant: no text is cut by either screen edge, and every stack item can
 * be seen whole at a stop of its own.
 *
 * - A panel's stop puts its tick at the marker when the panel then fits ({@link stopTarget}; on touch its start at the
 *   screen's edge), and is then moved, never so far that the marker leaves the panel, to the nearest place where no
 *   reading block straddles either screen edge ({@link cleanStop}). On touch the panel's snap point is moved with it.
 * - A pinned stack's items each have a stop of their own ({@link stackShifts}): an item's top at the window's top less
 *   `ITEM_LEAD`, the items above it wholly above the window, until the items left all fit the window: they are read
 *   together, whole, at that item's stop, which ends the run. No stop rests with an item cut by the window's top, no
 *   two stops of a stack are a few px apart, and the last stop never leaves one short item over an empty window. An
 *   item cut by the window's foot at a stop is hidden there (useTape's foot cut).
 * - A pinned run ends with a hold ({@link stackHold}): the frame stays pinned half a screen after the last item's stop, or,
 *   where the last items shared a column place, each of them has a stop a screen after the one before and the later is
 *   current for the last half of it. The last stage finishes before the page moves on.
 * - The count is one per place the tape rests at (the stops, merged within `STOP_EPS`): every Forward adds one, and
 *   the total is the number of Forward moves from the start to the end plus one. The server prints one per stop panel
 *   and stack item; the two agree wherever no two panels rest at one place.
 * - Inside paginated columns (an article, {@link pageHop}) Back and Forward rest on whole columns.
 * - A page move goes straight to the next stop unless it would pass over a reading block the reader never sees whole
 *   ({@link skipsBlocks}); only then is it capped at `pageReach`, on a clean place.
 * - The current item at a run position switches halfway between two item stops ({@link stackCurrent}), so at every
 *   item stop the item at the window's top is the current one, the one the index marks and the rail names.
 */

/**
 * How far the column moves for item `i` to head the window: its top at the window's top less the lead, or, where the
 * gap above it is narrower than the lead, just far enough that the item before it has wholly left the window (no
 * line of it rests under the top fade). Never past the item's own top. Unclamped by the run.
 */
export function headShift(items: StackMark['items'], i: number): number {
  const it = items[i];
  if (!it || i === 0) return 0;
  // Items side by side (a grid row) head the window together: the row's first item decides.
  let j = i;
  while (j > 0 && Math.abs(items[j - 1]!.top - it.top) < 2) j -= 1;
  if (j === 0) return 0;
  const row = items[j]!;
  // What lies above the row: the lowest end of every item before it.
  let clear = -Infinity;
  for (let k = 0; k < j; k += 1) {
    const prev = items[k]!;
    if (prev.h !== undefined) clear = Math.max(clear, prev.top + prev.h + 1);
  }
  return Math.max(0, Math.min(row.top, Math.max(row.top - ITEM_LEAD, clear)));
}

/**
 * How far a pinned stack's column moves over its run: nothing when the column fits its window; else enough to show
 * the column's foot, and at least enough for the last item to head the window ({@link headShift}).
 */
export function stackOver(colHeight: number, winHeight: number, lastShift: number, held = false): number {
  if (!(colHeight - winHeight > 1)) return 0;
  // The last items read together at one stop (stackShifts): the run ends there, not at the column's padding.
  if (held) return Math.max(0, Math.round(lastShift));
  return Math.max(0, Math.round(Math.max(colHeight - winHeight, lastShift)));
}

/**
 * How far a pinned column moves for each item's stop: each item heads the window ({@link headShift}), so every stop
 * starts the window on an item's first line and two items never share a stop a few px apart. Once the items from one
 * on to the column's last all fit the window above its foot band (`foot` px), that item's stop is the last: the
 * trailing items are read there together, whole, rather than the last one alone over an empty window. 0 throughout
 * for a column that fits its window.
 */
export function stackShifts(items: StackMark['items'], colHeight: number, winHeight: number, foot = 0): number[] {
  if (!(colHeight - winHeight > 1)) return items.map(() => 0);
  const out: number[] = [];
  for (let i = 0; i < items.length; i += 1) {
    out.push(i === 0 ? 0 : Math.max(Math.round(headShift(items, i)), out[i - 1]!));
  }
  // The column's lowest end: the last item's, or, where items sit side by side, the lowest of the last row.
  if (items.every((it) => it.h !== undefined)) {
    const end = items.reduce((m, it) => Math.max(m, it.top + it.h!), 0);
    const k = out.findIndex((s) => end - s <= winHeight - foot);
    if (k >= 0) for (let j = k + 1; j < out.length; j += 1) out[j] = out[k]!;
  }
  return out;
}

/** Whether a column's last items share their stop ({@link stackShifts}): its run then ends at that stop. */
export function stackHeld(shifts: number[]): boolean {
  return shifts.length > 1 && shifts[shifts.length - 1] === shifts[shifts.length - 2];
}

/**
 * Which items head a stop of their own. The window pages through the column: the first stop shows what fits, and each
 * next stop heads the first item the one before it cut at the foot, so every item is whole at one stop and the column
 * never moves by one row. The items from the first that leaves them all in the window on are one stop (their shifts are
 * equal). Items without a measured height, or a column that fits, keep every stop.
 */
export function stackKeeps(items: StackMark['items'], shifts: number[], winHeight: number, foot = 0): boolean[] {
  const keep = items.map(() => true);
  if (items.length < 2 || items.some((it) => it.h === undefined) || shifts.every((v) => v === 0)) return keep;
  keep.fill(false);
  keep[0] = true;
  const room = winHeight - foot + 1;
  let shift = 0;
  for (let n = 0; n < items.length; n += 1) {
    const u = items.findIndex((it, i) => i > 0 && !keep[i] && it.top + it.h! - shift > room && shifts[i]! > shift);
    if (u < 0) break;
    keep[u] = true;
    shift = shifts[u]!;
  }
  return keep;
}

/**
 * Where the window cuts off the column at its foot when the column has moved `shown` px: the window-relative top of
 * the first item that the foot band (`foot` px, the fade) or the window's end cuts, so the item can be hidden whole
 * rather than read as half a line; `null` when no item is cut there. An item too tall for the window is never hidden.
 */
export function footCut(items: { top: number; h: number }[], shown: number, win: number, foot: number, lead = ITEM_LEAD): number | null {
  for (const it of items) {
    const top = it.top - shown;
    const bottom = top + it.h;
    if (bottom <= win - foot + 1 || top >= win) continue;
    // An item that fills the room the window leaves is as tall as it gets: it enters whole or not at all, never hidden.
    if (it.h >= win - foot - lead) continue;
    if (top < lead - 1) continue;
    return Math.round(top);
  }
  return null;
}

/** How far the column has moved when item `i` heads the window (0 for the first), held inside the run. */
export function itemTranslate(s: Pick<StackMark, 'over' | 'items' | 'shifts'>, i: number): number {
  if (!s.items[i] || i === 0 || !(s.over > 0)) return 0;
  return clampTravel(s.shifts?.[i] ?? headShift(s.items, i), 0, s.over);
}

/**
 * Whether a move from `from` straight to `to` would pass over something the reader never sees whole: a reading block
 * that fits a screen, lies between the two screens' starts, and is whole on neither. A page move is capped at a
 * screen only when it would.
 */
export function skipsBlocks(blocks: Block[], from: number, to: number, viewport: number): boolean {
  const lo = Math.min(from, to);
  const hi = Math.max(from, to);
  for (const [a, b] of blocks) {
    if (b - a > viewport - 2 * EDGE_GUTTER) continue;
    if (b <= lo + viewport || a >= hi) continue;
    const seen = (at: number) => a >= at - 0.5 && b <= at + viewport + 0.5;
    if (!seen(lo) && !seen(hi)) return true;
  }
  return false;
}

/** How far through a stack's run the tape is at `pos`, 0 to 1 (0 for a stack that does not pin). */
export function stackProgress(pos: number, s: Pick<StackMark, 'start' | 'run' | 'hold'>): number {
  const travel = stackTravel(s);
  if (!(travel > 0)) return 0;
  return clampTravel((pos - s.start) / travel, 0, 1);
}

/** The run fraction at which an item at `top` reaches the window's top (less the lead), 0 to 1. */
export function itemFraction(top: number, over: number, lead = ITEM_LEAD): number {
  if (!(over > 0)) return 0;
  return clampTravel((top - lead) / over, 0, 1);
}

/** The tape position at which item `i` of a stack is at the window's top. */
export function itemStop(s: StackMark, i: number): number {
  const it = s.items[i];
  if (!it || i === 0 || !(s.over > 0)) return s.start;
  const travel = stackTravel(s);
  const first = s.items.length - 1 - (s.tail ?? 0);
  // Items that share the column's last place stop one after the other in the hold, the first at the travel's end.
  if ((s.tail ?? 0) > 0 && i > first) return s.start + travel + (i - first) * (s.gap ?? 0);
  return s.start + (itemTranslate(s, i) / s.over) * travel;
}

/**
 * The stops a stack's items add, after the stack's own (item 0 is at the stack's start). Items that share the column's
 * last place with the item before them are all whole at that item's stop: each has a stop of its own only where the
 * stack has a stage that follows the current item; otherwise a stop there is the screen already shown, and Forward
 * goes straight on past the hold (the later items are still current in it, {@link itemStop}).
 */
export function itemStops(s: StackMark): number[] {
  if (!(s.run > 0)) return [];
  const out: number[] = [];
  const first = s.items.length - 1 - (s.tail ?? 0);
  for (let i = 1; i < s.items.length; i += 1) {
    if (s.keep && !s.keep[i]) continue;
    if ((s.tail ?? 0) > 0 && i > first) {
      // Items that share the column's last place: a stop each with a stage, else the one place they are all whole at.
      const at = s.stage ? itemStop(s, i) : itemStop(s, first);
      // Items that share one stop (no gap, `hold="none"`) count it once.
      const prev = out[out.length - 1];
      if (prev === undefined || Math.abs(prev - at) > 0.5) out.push(at);
      continue;
    }
    out.push(itemStop(s, i));
  }
  return out;
}

/**
 * The current item when the column has moved `shift` px: the last item whose stop the column has passed by more than
 * half the way from the item before it. At every item's own stop that item is current.
 */
export function currentAt(translates: number[], shift: number): number {
  let cur = 0;
  for (let i = 1; i < translates.length; i += 1) {
    const a = translates[i - 1]!;
    const b = translates[i]!;
    if (shift >= a + (b - a) / 2 - 0.5) cur = i;
  }
  return cur;
}

/**
 * The item index on the reading line as a fraction: `i` at `itemStop(s, i)`, linear between neighbouring stops, clamped
 * to `[0, n - 1]`. Where two neighbouring stops are equal it steps: the later item from the shared stop on, as
 * {@link currentAt} does. What a scene that follows the current item (the globe) reads, so it moves with the tape.
 */
export function stackAt(s: StackMark, pos: number): number {
  const n = s.items.length;
  if (n < 2) return 0;
  const stops = s.items.map((_, i) => itemStop(s, i));
  // The last item whose stop the tape has reached (equal stops: the later one), then on toward the next.
  let i = -1;
  for (let k = 0; k < n; k += 1) if (stops[k]! <= pos + 0.5) i = k;
  if (i < 0) return 0;
  if (i >= n - 1) return n - 1;
  const a = stops[i]!;
  const b = stops[i + 1]!;
  return i + (b > a ? clampTravel((pos - a) / (b - a), 0, 1) : 0);
}

/** The item of stack `s` current at tape position `pos` (see {@link currentAt}). */
export function stackCurrent(s: StackMark, pos: number): number {
  // Judged on the tape position, so items that share one column place switch one after the other in the hold.
  const at = clampTravel(pos, s.start, s.start + Math.max(0, s.run));
  return currentAt(
    s.items.map((_, i) => itemStop(s, i)),
    at,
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
  return s.start + clampTravel(off / s.over, 0, 1) * stackTravel(s);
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
  adjust?: (target: number, panel: PanelMark, index: number) => number,
): number[] {
  const all: number[] = [];
  panels.forEach((p, i) => {
    if (!p.stop) return;
    const pad = p.anchor - p.start;
    let at = stopTarget(p.start, p.width, viewport, mark, pad);
    if (adjust && p.stack === undefined) at = adjust(at, p, i);
    all.push(clampTravel(at, 0, max));
  });
  for (const s of stacks) for (const at of itemStops(s)) all.push(clampTravel(at, 0, max));
  all.sort((a, b) => a - b);
  const out: number[] = [];
  for (const v of all) if (!out.length || v - out[out.length - 1]! > STOP_EPS) out.push(v);
  return out;
}

/** Stops closer than this share of a screen are one place for the reader: Forward must always change the screen. */
export const MERGE_SCREENS = 0.25;

/**
 * The stops with those closer than `MERGE_SCREENS` of a screen to the one before merged into one: the one whose screen
 * cuts no text stays (of two equals, the one that shows more blocks whole, then the earlier). A `fixed` stop (a pinned stack's) is never merged away, and a merge is
 * made only where every box (`boxes`: a picture, a ticket) that is whole at the stop given up is also whole at the
 * one kept, so nothing the reader could see whole is lost to it. A line of text is not one: a note beside a ticket is
 * read at that ticket's stop.
 */
export function mergeStops(
  stops: number[],
  fixed: number[],
  viewport: number,
  blocks: Block[],
  boxes: Block[] = blocks,
): number[] {
  const gap = viewport * MERGE_SCREENS;
  const isFixed = (x: number) => fixed.some((f) => Math.abs(f - x) <= STOP_EPS);
  const whole = (a: number, b: number, at: number) => a >= at - 0.5 && b <= at + viewport + 0.5;
  const showsAll = (keep: number, drop: number) =>
    boxes.every(([a, b]) => b - a > viewport - 2 * EDGE_GUTTER || !whole(a, b, drop) || whole(a, b, keep));
  const out: number[] = [];
  for (const s of stops) {
    const last = out[out.length - 1];
    if (last === undefined || s - last >= gap || (isFixed(last) && isFixed(s))) {
      out.push(s);
      continue;
    }
    // The one that cuts nothing; of two that do not, the one that shows more whole (a note beside a ticket), then the earlier.
    const shown = (at: number) => blocks.reduce((n, [a, b]) => n + (whole(a, b, at) ? 1 : 0), 0);
    const better = (x: number, y: number) =>
      edgeCost(x, viewport, blocks) < edgeCost(y, viewport, blocks) ||
      (edgeCost(x, viewport, blocks) === edgeCost(y, viewport, blocks) && shown(x) > shown(y));
    const keep = isFixed(last) ? last : isFixed(s) ? s : better(s, last) ? s : last;
    const drop = keep === last ? s : last;
    if (showsAll(keep, drop)) out[out.length - 1] = keep;
    else out.push(s);
  }
  return out;
}

/**
 * Stops moved so that a ticket on the screen sits its page's padding (`pad`, the third of its entry) from the inline
 * start, not a gutter's width: a ticket whole at a stop with its start nearer the edge than that moves the stop toward
 * the inline start by the shortfall, unless that would cut more text, lose a box that was whole, or come within a
 * quarter of a screen of the stop before. A `fixed` stop stays. Same length and order as `stops`.
 */
export function restPadding(
  stops: number[],
  fixed: number[],
  viewport: number,
  blocks: Block[],
  boxes: Block[],
  tickets: [number, number, number][],
): number[] {
  const whole = (a: number, b: number, at: number) => a >= at - 0.5 && b <= at + viewport + 0.5;
  const out = [...stops];
  for (let i = 0; i < out.length; i += 1) {
    const s = out[i]!;
    if (fixed.some((f) => Math.abs(f - s) <= STOP_EPS)) continue;
    let want = s;
    for (const [a, b, pad] of tickets) if (whole(a, b, s) && a - s < pad - 0.5) want = Math.min(want, a - pad);
    // The one ticket on a screen that rests farther in than the padding on its start side (so its end side is nearer
    // the edge than the padding): the stop moves on until the ticket stands exactly the padding in from the start.
    if (want >= s - 0.5) {
      const here = tickets.filter(([a, b]) => whole(a, b, s));
      if (here.length === 1) {
        const [a, b, pad] = here[0]!;
        if (a - s > pad + 0.5 && s + viewport - b < pad - 0.5 && whole(a, b, a - pad)) want = a - pad;
      }
    }
    if (Math.abs(want - s) <= 0.5 || want < 0) continue;
    const prev = out[i - 1];
    if (prev !== undefined && want - prev < viewport * MERGE_SCREENS) continue;
    const next = out[i + 1];
    if (next !== undefined && want > s && next - want < viewport * MERGE_SCREENS) continue;
    if (edgeCost(want, viewport, blocks) > edgeCost(s, viewport, blocks)) continue;
    if (!boxes.every(([a, b]) => b - a > viewport - 2 * EDGE_GUTTER || !whole(a, b, s) || whole(a, b, want))) continue;
    out[i] = want;
  }
  return out;
}

/** The kept stop nearest to `at`, for a panel whose own stop was merged into another's. */
export function nearestStop(stops: number[], at: number): number {
  let best = at;
  let d = Infinity;
  for (const s of stops) if (Math.abs(s - at) < d) { d = Math.abs(s - at); best = s; }
  return best;
}

/** How near a screen's edge a ground boundary must lie, in screens, to be moved onto the edge after a wheel move. */
export const GROUND_SNAP_REACH = 1 / 3;

/** Where the ground changes between paper and deep: the start of each panel whose ground differs from the one before. */
export function groundEdges(starts: number[], deep: boolean[]): number[] {
  const out: number[] = [];
  for (let i = 1; i < starts.length; i += 1) if (deep[i] !== deep[i - 1]) out.push(starts[i]!);
  return out;
}

/**
 * Whether the screen at `pos` shows a strip of one ground narrower than a third of the screen against another, at
 * either edge: a paper/deep boundary lying inside the screen, nearer than `GROUND_SNAP_REACH` of a screen to one edge.
 */
export function groundStrip(pos: number, viewport: number, edges: number[]): boolean {
  const reach = viewport * GROUND_SNAP_REACH;
  for (const b of edges) {
    if (b <= pos + 0.5 || b >= pos + viewport - 0.5) continue;
    if (b - pos < reach || pos + viewport - b < reach) return true;
  }
  return false;
}

/**
 * Where a wheel move that has gone idle at `pos` may ease to, best first, so that no strip of one ground narrower than
 * a third of the screen stays at either edge. The strip may be the ground the reader left (at the edge they came from)
 * or the one they are entering (at the edge they head for). Either way the first place carries them in the direction
 * they were moving (`dir`, 1 toward the inline end): the boundary exactly at the inline start of the screen moving
 * on, at the inline end moving back, so the whole screen shows the ground being entered and a reader who steps one
 * wheel notch at a time always goes on. Only where that place is outside the tape (or leaves a strip at another
 * boundary) does the second, the other whole place, come next. Empty when no boundary is that near an edge.
 */
export function groundSnaps(pos: number, viewport: number, edges: number[], max: number, dir: 1 | -1 = 1): number[] {
  const reach = viewport * GROUND_SNAP_REACH;
  let worst: number | null = null;
  let worstStrip = Infinity;
  for (const b of edges) {
    if (b <= pos + 0.5 || b >= pos + viewport - 0.5) continue;
    const strip = Math.min(b - pos, pos + viewport - b);
    if (strip < reach && strip < worstStrip) {
      worst = b;
      worstStrip = strip;
    }
  }
  if (worst === null) return [];
  const along = dir > 0 ? worst : worst - viewport;
  const other = dir > 0 ? worst - viewport : worst;
  return [along, other].filter(
    (to) => to >= 0 && to <= max && Math.abs(to - pos) > 0.5 && !groundStrip(to, viewport, edges),
  );
}

/** The first place {@link groundSnaps} gives, or null. */
export function groundSnap(pos: number, viewport: number, edges: number[], max: number, dir: 1 | -1 = 1): number | null {
  return groundSnaps(pos, viewport, edges, max, dir)[0] ?? null;
}

/**
 * Where a wheel move that has gone idle at `pos` goes when part of the end panel is on the screen: the panel is one
 * destination, whole or not at all, so any idle with a share of it showing, after a flick of any length either way,
 * settles to a whole rest. Moving toward the end that is the end panel's own start; moving back, the last rest that
 * shows none of it (`stops`, else the place just short of it). Null when none of it shows or the tape is at a rest.
 */
export function endSettle(
  pos: number,
  viewport: number,
  endStart: number,
  stops: number[],
  dir: 1 | -1 = 1,
  eps = STOP_EPS,
): number | null {
  if (!Number.isFinite(endStart)) return null;
  const cap = Math.max(0, endStart - viewport);
  if (pos <= cap + eps || pos >= endStart - eps) return null;
  if (dir > 0) return endStart;
  let back = -Infinity;
  for (const x of stops) if (x <= cap + eps && x > back) back = x;
  return back === -Infinity ? cap : Math.min(back, cap);
}

/** A reading block: the logical `[start, end]` of a run of text, a picture or a ticket that must never be cut. */
export type Block = [number, number];

/** The gap kept between a screen edge and a block it leaves whole. */
export const EDGE_GUTTER = 8;

/**
 * How badly the screen at `at` cuts the blocks: 2 for a block cut by its inline start (the reader starts mid-line),
 * 1 for one cut by its inline end, 3 for both, 0 for neither. A block wider than the room is never counted: no
 * place could show it whole.
 */
export function edgeCost(at: number, viewport: number, blocks: Block[]): number {
  let cost = 0;
  const end = at + viewport;
  for (const [a, b] of blocks) {
    if (b - a > viewport - 2 * EDGE_GUTTER) continue;
    // Half a pixel of slack only (sub-pixel layout): a block one pixel past an edge already loses its first glyph.
    if (a < at - 0.5 && b > at + 0.5) cost |= 2;
    if (a < end - 0.5 && b > end + 0.5) cost |= 1;
    if (cost === 3) break;
  }
  return cost;
}

/**
 * The reading-edge rule: the place between `lo` and `hi` nearest to `target` where no block straddles either
 * screen edge. Where there is none, the nearest place that at least keeps the inline start clean, else `target`.
 * Candidates are the target, the range's ends, and each block's edges with `EDGE_GUTTER` to spare at either screen
 * edge (the block whole, or wholly off the screen).
 */
export function cleanStop(target: number, lo: number, hi: number, viewport: number, blocks: Block[]): number {
  if (!blocks.length || hi < lo) return target;
  const t = clampTravel(target, lo, hi);
  if (edgeCost(t, viewport, blocks) === 0) return t;
  const best = nearestClean(t, lo, hi, viewport, blocks, EDGE_GUTTER);
  // Two blocks closer than two gutters (tickets side by side): failing a place with a gutter, the edge in the gap.
  const cost = edgeCost(best, viewport, blocks);
  if (cost === 0) return best;
  const tight = nearestClean(t, lo, hi, viewport, blocks, 1);
  const tc = edgeCost(tight, viewport, blocks);
  if (tc < cost) return tight;
  // Equally cut: the gap's edge only where it hides clearly less (more than the gutter it gives up, twice over).
  return tc === cost && hiddenPx(tight, viewport, blocks) + 2 * EDGE_GUTTER < hiddenPx(best, viewport, blocks) ? tight : best;
}

/** {@link cleanStop}'s search with gutter `g`: the cleanest candidate, the nearest to `t` among equals. */
function nearestClean(t: number, lo: number, hi: number, viewport: number, blocks: Block[], g: number): number {
  const cands = [t, lo, hi];
  for (const [a, b] of blocks) {
    if (b < lo - g || a > hi + viewport + g) continue;
    cands.push(a - g, b + g, a - g - viewport, b + g - viewport);
  }
  let best = t;
  let bestCost = edgeCost(t, viewport, blocks);
  let bestHid = bestCost ? hiddenPx(t, viewport, blocks) : 0;
  let bestD = 0;
  for (const c of cands) {
    if (c < lo - 0.5 || c > hi + 0.5) continue;
    const cost = edgeCost(c, viewport, blocks);
    const hid = cost ? hiddenPx(c, viewport, blocks) : 0;
    const d = Math.abs(c - t);
    // Cleaner first (a start cut, 2, is worse than an end cut, 1); where every place cuts, the one that hides least
    // of what it cuts; among the equal, the nearest.
    if (cost < bestCost || (cost === bestCost && (hid < bestHid - 0.5 || (Math.abs(hid - bestHid) <= 0.5 && d < bestD)))) {
      best = c;
      bestCost = cost;
      bestHid = hid;
      bestD = d;
    }
  }
  return best;
}

/** How much of the blocks the screen at `at` cuts is off it (px, summed), for blocks that fit a screen. */
function hiddenPx(at: number, viewport: number, blocks: Block[]): number {
  const end = at + viewport;
  let n = 0;
  for (const [a, b] of blocks) {
    if (b - a > viewport - 2 * EDGE_GUTTER) continue;
    if (a < at - 0.5 && b > at + 0.5) n += at - a;
    if (a < end - 0.5 && b > end + 0.5) n += b - end;
  }
  return n;
}

/**
 * A panel's stop under the reading-edge rule: the clean place in `lo..hi` (where the marker stays inside the panel)
 * nearest `want`. Where that range has none (a screen-wide panel just after it, columns that do not divide the screen),
 * the clean place nearest `want` in `wideLo..wideHi`, the places that show the panel whole: the marker may then rest
 * on the panel before, and such a stop may fall on the stop before it (the two merge, and the panel is read there).
 * Where neither has one, the place in `lo..hi` that cuts least ({@link cleanStop}). Given `edge` (the panel's start),
 * a wanted place that cuts gives way first to `edge` when that is in `lo..hi` and clean.
 */
export function panelStop(
  want: number,
  lo: number,
  hi: number,
  wideLo: number,
  wideHi: number,
  viewport: number,
  blocks: Block[],
  edge?: number,
): number {
  // Where the wanted place cuts, the panel's own start at the screen's edge comes next, when it is clean: its text then
  // sits the page's padding in from the edge, not a gutter's width.
  const t = clampTravel(want, lo, hi);
  if (
    edge !== undefined &&
    edgeCost(t, viewport, blocks) !== 0 &&
    edge >= lo - 0.5 &&
    edge <= hi + 0.5 &&
    edgeCost(edge, viewport, blocks) === 0
  )
    return edge;
  const near = cleanStop(want, lo, hi, viewport, blocks);
  if (edgeCost(near, viewport, blocks) === 0 || !(wideHi >= wideLo)) return near;
  const wide = cleanStop(want, wideLo, wideHi, viewport, blocks);
  return edgeCost(wide, viewport, blocks) === 0 ? wide : near;
}

/** The part of a capped move left over; a remainder under this share of the reach is taken in the same move. */
export const SLIVER = 0.3;

/**
 * Where a page move that the reach cuts short lands: given the capped place `at` and the range it may use (`lo` to
 * `hi`, both short of the next stop), the clean place there ({@link cleanStop}). Without one, `at` itself; or, given
 * `far` (a whole screen on, still short of the next stop), a clean place between the reach and `far`.
 */
export type Settle = (at: number, lo: number, hi: number, far?: number) => number;

/** The share of a screen a page move may go (pageReach); a capped move may still go a whole screen to a clean place. */
export const PAGE_SHARE = 0.8;

/**
 * The next stop after `pos`, or the end. `reach` caps the move, so a panel wider than the screen is read a screen
 * at a time instead of skipped; `settle` moves such a capped move onto a place that cuts no text.
 */
export function nextStop(
  stops: number[],
  pos: number,
  max: number,
  reach = Infinity,
  eps = STOP_EPS,
  settle?: Settle,
): number {
  let to = max;
  for (const s of stops)
    if (s > pos + eps) {
      to = s;
      break;
    }
  to = Math.min(to, max);
  // No sliver: a remainder after the cap smaller than a third of a reach is taken now, not as a hop of its own.
  if (to - (pos + reach) < SLIVER * reach) return to;
  const at = pos + reach;
  if (!settle) return at;
  // At least 40% of a reach, at most the reach (a page move always moves, and never past what the reader just saw);
  // where that has no clean place, at most a whole screen, still short of the next stop.
  const far = Math.max(at, Math.min(to - eps, pos + reach / PAGE_SHARE));
  return clampTravel(settle(at, pos + 0.4 * reach, at, far), pos + 0.4 * reach, far);
}

/** The stop before `pos`, or the start; `reach` and `settle` as for {@link nextStop}. */
export function previousStop(
  stops: number[],
  pos: number,
  reach = Infinity,
  eps = STOP_EPS,
  settle?: Settle,
): number {
  let to = 0;
  for (let i = stops.length - 1; i >= 0; i -= 1)
    if (stops[i]! < pos - eps) {
      to = stops[i]!;
      break;
    }
  to = Math.max(to, 0);
  if (pos - reach - to < SLIVER * reach) return to;
  const at = pos - reach;
  if (!settle) return at;
  const far = Math.min(at, Math.max(to + eps, pos - reach / PAGE_SHARE));
  return clampTravel(settle(at, at, pos - 0.4 * reach, far), far, pos - 0.4 * reach);
}

/**
 * A panel paginated into columns (an article): column k sits at the page's padding from the screen's edge when the
 * tape is at `origin + k * pitch`. `end` is where the panel ends (the next panel, the end panel, starts there).
 */
export interface Pages {
  origin: number;
  pitch: number;
  end: number;
}

/**
 * One Back or Forward move inside paginated columns: the place `origin + k * pitch` furthest along within `reach`
 * (at least one column on), so the last column on screen is whole; never a place that shows part of the panel after
 * (`origin + k * pitch + viewport` past `end`). Null where no such place lies ahead (forward) or behind (back): the move
 * then goes to the next or previous stop as usual.
 */
export function pageHop(dir: 1 | -1, pos: number, reach: number, viewport: number, pages: Pages, eps = STOP_EPS): number | null {
  const { origin, pitch, end } = pages;
  if (!(pitch > 0)) return null;
  const kMax = Math.floor((end - viewport - origin + 0.5) / pitch);
  if (kMax < 0) return null;
  if (dir > 0) {
    const kLo = Math.max(0, Math.floor((pos + eps - origin) / pitch) + 1);
    if (kLo > kMax) return null;
    const kReach = Math.floor((pos + reach - origin) / pitch);
    return origin + clampTravel(kReach, kLo, kMax) * pitch;
  }
  const kHi = Math.min(kMax, Math.ceil((pos - eps - origin) / pitch) - 1);
  if (kHi < 0) return null;
  const kReach = Math.ceil((pos - reach - origin) / pitch);
  return origin + clampTravel(kReach, 0, kHi) * pitch;
}

/** How far one Back/Forward or page key may move: most of a screen, so the last lines stay in view. */
export function pageReach(viewport: number): number {
  return Math.max(1, viewport * PAGE_SHARE);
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
  const cur = s.items[stackCurrent(s, pos)]!;
  if (cur.x !== undefined && readout) {
    // Interpolated from the last item whose stop the tape has reached toward the next one's.
    let i = 0;
    for (let k = 1; k < s.items.length; k += 1) if (itemStop(s, k) <= pos + 0.5) i = k;
    const it = s.items[i]!;
    if (it.x === undefined) return readout(cur.x);
    const nx = s.items[i + 1];
    if (!nx || nx.x === undefined || !(s.run > 0)) return readout(it.x);
    const a = itemStop(s, i);
    // Two items that share a column place (the later is current from halfway): the value arrives by then.
    const far = itemStop(s, i + 1);
    const b = itemTranslate(s, i) === itemTranslate(s, i + 1) ? a + (far - a) / 2 : far;
    const f = b > a ? clampTravel((pos - a) / (b - a), 0, 1) : 0;
    return readout(it.x + (nx.x - it.x) * f);
  }
  return cur.tick || fallback;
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
  // A stack that scrolls natively names the item its own scroll shows.
  if (s && s.items.length && s.at !== undefined) {
    const it = s.items[clampTravel(s.at, 0, s.items.length - 1)]!;
    if (it.x !== undefined && readout) return readout(it.x);
    if (it.tick) return it.tick;
  }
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
export function keyTarget(
  move: KeyMove,
  pos: number,
  stops: number[],
  max: number,
  reach = Infinity,
  settle?: Settle,
): number {
  switch (move.kind) {
    case 'by':
      return clampTravel(pos + move.px, 0, max);
    case 'next':
      return nextStop(stops, pos, max, reach, STOP_EPS, settle);
    case 'previous':
      return previousStop(stops, pos, reach, STOP_EPS, settle);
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
