/**
 * The tape's behaviour. The document never scrolls; the tape's scroller does, sideways, and this hook makes every
 * ordinary input move it:
 *
 * - a vertical wheel (that nothing inside can take) moves it by the wheel's delta, eased by one GSAP tween;
 *   horizontal wheels, trackpad swipes, touch and the scrollbar stay with the browser;
 * - arrows step 160px, PageDown/Space and PageUp/Shift+Space go to the next and previous stop, Home and End to the
 *   ends (mirrored under RTL; never inside a field, a dialog or with a modifier). The keys are heard on the
 *   document, so they work from a fresh load, after a click on blank space and after a client-side navigation,
 *   when focus is on `<body>`. Stop moves, like the rail's Back and Forward, go straight to the next stop unless that
 *   would pass over something never seen whole; then they go at most `pageReach` (80% of the screen, a whole screen
 *   where only that lands clean), so a panel wider than the screen is never skipped. On touch a wide panel's own snap
 *   points come between its stops, and a stop moved off its panel's start moves the panel's snap point with it;
 * - every stop keeps the stop model's invariant (tape-math.ts, "THE STOP MODEL"): no text cut by either screen edge,
 *   every stack item whole at a stop of its own. The reading blocks are measured with the geometry;
 * - keyboard focus goes to the nearest stop that shows the focused element whole (in its own chapter), else brings
 *   it into view with a margin;
 * - a panel whose content runs past its content box (into the rail's band) is marked `data-rc-tall`; on a phone or a
 *   short screen (a phone on its side, 200% zoom) styles/core.css lets it scroll down. The wheel scrolls it first and
 *   the up and down arrows scroll the panel under the marker; both move the tape again once the panel is at its end;
 * - a stack that does not pin scrolls down inside itself: its own scroll names the current item on the rail and in
 *   the count, and Back, Forward and the page keys step through its items before the tape moves;
 * - a resize keeps the reader's place: the same stack item, the same stop, or the same share of the same panel;
 * - on every native `scroll` (passive; no frame loop anywhere) it writes the rail: the readout under the marker,
 *   the stop count, the Back/Forward state and `--rc-progress` (on the rail, so a scroll restyles only the rail). It
 *   reads no layout after it writes (the geometry is measured on resize), so a scroll forces no extra layout;
 * - on mount, a `#hash` that names something in the track is scrolled to the marker (inside a stack: to the run
 *   position that shows it in the stack's window);
 * - stacks (tape/Stack.tsx): each pinned stack's run is measured (`--rc-over`, `--rc-run` on the stack) BEFORE the
 *   panels, the hash and any restored position are read, because a run moves every later panel. On scroll the stack
 *   under the tape gets `--rc-sp` (its run progress, written on the stack only), `data-rc-current` on the item on
 *   its reading line, `aria-current="step"` on that item's index link, and `data-rc-seen` on items that have shown
 *   in its window. Its items are stops; keyboard focus inside its column and its index links move the tape to the
 *   run position that shows the target;
 * - the tape carries `data-rc-pinned` while any stack is mid-run and `data-rc-end` once the marker is over the end
 *   panel (logical positions, so RTL is right), and `data-moving` while a move eases;
 * - every update writes `tapeStore` (tape/store.ts) for the ink, scenes and the bottom bar; unmount resets it;
 * - the company arc and anything with `.rc-draw` get `data-rc-seen` once 30% in view, so their drawing is a timed
 *   transition (styles/motion.css), never a scrub that can rest half-drawn;
 * - on a tape of chapters (tape/Chapter.tsx) it measures each chapter, finds the one under the marker, reads that
 *   chapter's axis (the rail's label crossfades to it, instantly under reduced motion or Still; the readout uses its
 *   `readout`), gives the tape the chapter's tone (`data-tone`, so the rail turns deep over a deep chapter), writes
 *   `chapter` and `chapters` to the store, and opens at the chapter the tape was given;
 * - it runs before the first paint (a layout effect): the stacks are measured, then the tape is put where it opens
 *   (the `#hash`, else the restored position, else the chapter), so a chapter address never shows the opening first.
 *
 * Under reduced motion every move is instant. The server HTML already carries the first readout, so nothing
 * changes on hydration unless the reader has moved.
 */
import { useLayoutEffect, useRef } from 'react';
import { gsap } from './gsap';
import { matches, prefersReducedMotion } from './prefers';
import { tapeStore } from './store';
import type { ChapterState, MapBlock, StackState, TapeMap } from './store';
import type { ChapterRegistry } from './Chapter';
import {
  EDGE_GUTTER,
  STOP_EPS,
  canScrollBy,
  chapterAt,
  chapterTarget,
  clampTravel,
  cleanStop,
  edgeCost,
  panelStop,
  pageHop,
  dirSign,
  engineScrolled,
  hashId,
  keyMove,
  keyTarget,
  maxScroll,
  pageReach,
  panelAt,
  panelUnder,
  progress,
  readoutAt,
  revealBy,
  revealInStack,
  stackCurrent,
  stackOver,
  stackProgress,
  itemStop,
  itemTranslate,
  skipsBlocks,
  stackShifts,
  stackHeld,
  stackTail,
  groundEdges,
  endSettle,
  groundSnaps,
  stackHold,
  stackAt,
  stackKeeps,
  mergeStops,
  restPadding,
  nearestStop,
  itemStops,
  stackTravel,
  footCut,
  ITEM_LEAD,
  currentAt,
  stopIndex,
  stopTarget,
  stopTargets,
  takesWheel,
  toLogical,
  toPhysical,
  travelDuration,
  wheelPixels,
} from './tape-math';
import type { Block, ChapterMark, DirSign, PanelMark, Pages, Settle, StackMark } from './tape-math';

export interface UseTapeOptions {
  /** Prints the axis value at the marker for panels that carry an `x`. */
  readout?: (x: number) => string;
  /** Formats the stop count ("3 / 11"); an empty string leaves the count blank. */
  count: (n: number, total: number) => string;
  /** A tape of chapters: their axes, and the chapter it opens at (`initial`). */
  chapters?: ChapterRegistry;
  /** Where to open (a physical `scrollLeft`), restored from history; re-applied once the stacks are measured. */
  restore?: number;
}

/** Where a link's travel goes: a chapter's start, or the element `hash` names inside it. */
export interface TravelTarget {
  chapter: string;
  hash?: string;
}

export interface TapeControls {
  forward: () => void;
  back: () => void;
  /**
   * Eases the tape to a chapter (power3.inOut, about 0.9s scaled by distance; instant under reduced motion) and then
   * calls `done`. False when the tape has no such chapter. A wheel, key or pointer press on the way cancels it, and
   * `done` is not called.
   */
  travel: (to: TravelTarget, done?: () => void) => boolean;
  /** True while a travel is easing. */
  travelling: () => boolean;
  /** The id of the chapter under the marker now, measured from the scroller (not the last scroll event). */
  chapterNow: () => string;
  /** The scroller's `scrollLeft`. */
  position: () => number;
  /** Puts the tape at a `scrollLeft` at once (Back and Forward). */
  jump: (scrollLeft: number) => void;
  /**
   * Moves the tape to a logical position: eased like a wheel move, or at once with `instant` (a drag on the
   * bar's dot, which then follows the pointer exactly).
   */
  to: (pos: number, instant?: boolean) => void;
  /** One stop on or back, or to an end, as the bar's buttons and the keys do. */
  step: (kind: 'next' | 'previous' | 'start' | 'end') => void;
  /**
   * The rest nearest to a logical position (the places Forward visits, the same list `tapeStore.get().rests` holds):
   * where a press or the release of a drag on the bar's track settles.
   */
  nearest: (pos: number) => number;
  /**
   * What the rail would read if the marker stood `offset` px from the screen's inline start: the axis value there, or
   * the name of the panel there (the crosshair).
   */
  valueAt: (offset: number) => string;
}

/**
 * A chapter as measured in the track. `start` and `end` are the chapter's edges; `mark` the tick of its first panel,
 * where the marker enters it (so the chapter and the readout change together).
 */
interface ChapterRef extends ChapterMark {
  mark: number;
  el: HTMLElement;
  id: string;
  path: string;
  label: string;
  axis: string;
  tone: string;
}

const FIELD = 'input, textarea, select, [contenteditable=""], [contenteditable="true"], [role="dialog"]';
/** Widgets that own their arrow keys. */
const ARROW_OWNERS = '[role="tablist"], [role="listbox"], [role="radiogroup"], [role="slider"], [role="menu"], [role="grid"]';
const COARSE = '(pointer: coarse)';
/** How far an up or down arrow scrolls a tall panel. */
const PANEL_STEP = 64;
/** Room kept between a focused element and the screen's sides. */
const FOCUS_MARGIN = 32;
/** Room kept between a focused element and a stack window's edges: past its 32px foot fade. */
const STACK_FOCUS_MARGIN = 72;
/** Tape px per px of column movement in a `column` or `scenes` stack: one wheel pixel moves the text one pixel. */
const STACK_K = 1;
/** Run per card in a `cards` stack: at least 480px, or half a screen. */
const CARD_RUN = (viewport: number) => Math.max(480, viewport * 0.5);
/** The fade at the foot of a pinned stack's window, px (styles/stack.css: the column's foot padding). */
const STACK_FOOT = 32;
/** How long without a wheel event counts as the reader having stopped, ms. */
const WHEEL_IDLE = 150;
/** Text the reading-edge rule skips: hidden from everyone, or a tick label the live tape does not print. */
const NOT_READ = '[aria-hidden="true"], .rc-tick, .rc-visually-hidden, script, style';
/** Things kept whole as one box: pictures, figures, 3D scenes, tickets, and anything a page marks `data-rc-block`. */
const READING_BOXES = ':is(img, figure, [data-rc-scene], [data-rc-block], .rc-deals-slip)';
/** A transaction's ticket: kept whole with the page's padding to spare. */
const TICKET = '.rc-deals-slip';
/** Lines closer than this along the tape belong to one block (the same column). */
const BLOCK_JOIN = 12;

/** A stack's elements and its measured geometry. */
interface StackRef {
  el: HTMLElement;
  id: string;
  win: HTMLElement | null;
  col: HTMLElement | null;
  items: HTMLElement[];
  links: HTMLElement[];
  marks: HTMLElement[];
  ylabel: string;
  cards: boolean;
  /** Index into the stack list passed to tape-math (only pinned stacks with a run). */
  mark: StackMark;
  /** Pinned (a sticky frame and a run) or native (the stack scrolls down inside itself). */
  pinned: boolean;
  /** The items' heights, read with the geometry so a scroll never reads layout. */
  heights: number[];
  /** Native mode: each item's top in the stack's own scroll box, and the room above the first line. */
  ntops: number[];
  npad: number;
  /** Native mode: each item's own blocks (its children), as [top, bottom] from the item's top. */
  nparts: [number, number][][];
  /** Native mode: the room an item may move up into under the top bar, and where the box's clear view ends. */
  nslack: number;
  nroom: number;
  /** Native mode: the scroll the box was last sent to. */
  wantTop: number;
  /** Native mode: the item the box was last sent to (-1 for none). */
  want: number;
  sp: number;
  current: number;
  /** The window-relative top of the item the window's foot cuts (hidden whole), or -1 for none. */
  cut: number;
  /** Native mode: where the box is masked from at a rest (above the item's top rule), or -1 for none. */
  headCut: number;
}

/** Native mode: a rest of a stack's own box (its scroll) and the item read there. */
interface NativeRest {
  top: number;
  item: number;
  /** The first item after the ones this rest shows (the next rest's head): the box hides it, so no item shows twice. */
  until?: number;
}

/**
 * Whether something between `el` and `stop` can scroll vertically by `dy`. `skip` passes over a box that could but
 * should not (a tall panel whose overflow is off screen).
 */
function innerScrolls(el: Element | null, stop: Element, dy: number, skip?: (n: HTMLElement) => boolean): boolean {
  for (let n: Element | null = el; n && n !== stop; n = n.parentElement) {
    if (!(n instanceof HTMLElement) || skip?.(n)) continue;
    const oy = getComputedStyle(n).overflowY;
    if ((oy === 'auto' || oy === 'scroll') && canScrollBy(n.scrollTop, n.clientHeight, n.scrollHeight, dy)) return true;
  }
  return false;
}

/** Whether a panel scrolls vertically (a tall panel on a short screen) and can still move by `dy`. */
function panelScrolls(panel: HTMLElement | null | undefined, dy: number): panel is HTMLElement {
  if (!panel) return false;
  const oy = getComputedStyle(panel).overflowY;
  return (oy === 'auto' || oy === 'scroll') && canScrollBy(panel.scrollTop, panel.clientHeight, panel.scrollHeight, dy);
}

export function useTape({ readout, count, chapters: registry, restore }: UseTapeOptions) {
  const tapeRef = useRef<HTMLDivElement>(null);
  const controls = useRef<TapeControls | null>(null);
  const readoutRef = useRef(readout);
  const countRef = useRef(count);
  readoutRef.current = readout;
  countRef.current = count;
  const restoreRef = useRef(restore);
  const registryRef = useRef(registry);

  // A layout effect: the tape is measured and placed before the first paint after hydration.
  useLayoutEffect(() => {
    const tape = tapeRef.current;
    const registry = registryRef.current;
    const scroller = tape?.querySelector<HTMLElement>('[data-rc-scroller]');
    const track = tape?.querySelector<HTMLElement>('[data-rc-track]');
    if (!tape || !scroller || !track) return;
    const root = tape.closest<HTMLElement>('.rmhc-root') ?? document.documentElement;
    const rail = tape.querySelector<HTMLElement>('.rc-rail');
    const markEl = tape.querySelector<HTMLElement>('[data-rc-mark]');
    const out = tape.querySelector<HTMLElement>('[data-rc-readout]');
    const countEl = tape.querySelector<HTMLElement>('[data-rc-count]');
    const backEl = tape.querySelector<HTMLElement>('[data-rc-back]');
    const fwdEl = tape.querySelector<HTMLElement>('[data-rc-forward]');

    let sign: DirSign = 1;
    let panelEls: HTMLElement[] = [];
    let panels: PanelMark[] = [];
    let stops: number[] = [];
    let max = 0;
    let markPx = 0;
    let viewport = 0;
    let trackRect: DOMRect = track.getBoundingClientRect();
    let tween: gsap.core.Tween | null = null;
    /** Where the current move is heading; equal to the position when nothing is moving. */
    let target = 0;
    const proxy = { pos: 0 };

    const pos = () => toLogical(scroller.scrollLeft, sign);
    const logicalStart = (r: DOMRect) => (sign > 0 ? r.left - trackRect.left : trackRect.right - r.right);

    /** The stacks in the track, in order. Rebuilt on every measure (cheap: a handful per page). */
    let stacks: StackRef[] = [];
    let endEl: HTMLElement | null = null;
    /** Where the end panel starts (logical px), Infinity without one: it rests whole on screen or not at all. */
    let endStart = Number.POSITIVE_INFINITY;
    /** The chapters in the track, in order, and the same for the store (a new array only when one moves). */
    let chapters: ChapterRef[] = [];
    let chapterStates: ChapterState[] = [];
    /** Where the marker enters each chapter, for `chapterAt`. */
    let entries: ChapterMark[] = [];
    /** True while a link's travel is easing. */
    let travelling = false;
    /**
     * Where keyboard focus sent the tape, for a moment: the browser's own focus scroll (which comes after `focusin`)
     * must not take over from it, so a scroll by something else in that moment is answered by the same move again.
     */
    let focusAim: { to: number; until: number } | null = null;
    /**
     * The chapter the tape opened at, held at the screen's start through late layout (a face arriving, an image) until
     * the reader first moves the tape.
     */
    let hold: string | null = null;
    /**
     * The `scrollLeft` the engine last wrote. A scroll event at any other place was made by something else (a script,
     * the scrollbar, the browser bringing focus into view, scroll restoration): it releases the hold.
     */
    let wrote = Number.NaN;
    const put = (left: number) => {
      scroller.scrollLeft = left;
      // The value written, held inside the travel, not read back: a read here would force a layout per frame.
      wrote = sign > 0 ? clampTravel(left, 0, max) : clampTravel(left, -max, 0);
    };
    /** Each panel's ground (its tone, or its chapter's where it paints none), in panel order. */
    let tones: MapBlock['tone'][] = [];
    let map: TapeMap | undefined;
    let mapKey = '';
    let lastGround = '';

    const readStacks = (): boolean => {
      let changed = false;
      const els = Array.from(track.querySelectorAll<HTMLElement>('[data-rc-stack]'));
      const prev = new Map(stacks.map((s) => [s.el, s]));
      stacks = els.map((el) => {
        const old = prev.get(el);
        const frame = el.querySelector<HTMLElement>(':scope > .rc-stack-frame');
        const win = el.querySelector<HTMLElement>('.rc-stack-window');
        const col = el.querySelector<HTMLElement>('.rc-stack-col');
        const items = col ? Array.from(col.querySelectorAll<HTMLElement>(':scope > [data-rc-item]')) : [];
        const links = Array.from(el.querySelectorAll<HTMLElement>('.rc-stack-index a'));
        const marks = Array.from(el.querySelectorAll<HTMLElement>('.rc-stack-y > i'));
        const cards = el.dataset.rcStack === 'cards';
        // CSS decides the mode (styles/stack.css): pinned when the frame is sticky, native vertical scroll otherwise.
        const pinned = !!frame && !!win && !!col && getComputedStyle(frame).position === 'sticky';
        let over = 0;
        let run = 0;
        let shifts: number[] | undefined;
        let tail = 0;
        let hold = 0;
        let gap = 0;
        let keep: boolean[] | undefined;
        const winH = win?.clientHeight ?? 0;
        // A drawing or scene in the aside follows the current item: each trailing item keeps a stop of its own.
        const stage = el.dataset.rcStack === 'scenes' || !!el.querySelector('.rc-stack-head :is(svg, canvas, img, picture, [data-rc-scene])');
        if (pinned && col && win) {
          if (cards) {
            over = items.length > 1 ? Math.round((items.length - 1) * CARD_RUN(viewport)) : 0;
            run = over;
          } else {
            // Every item heads the window at its stop, the last ones read together once they fit it (tape-math).
            const geo = items.map((it) => ({ top: it.offsetTop, h: it.offsetHeight }));
            shifts = stackShifts(geo, col.offsetHeight, winH, STACK_FOOT);
            over = stackOver(col.offsetHeight, winH, shifts[shifts.length - 1] ?? 0, stackHeld(shifts));
            run = Math.round(over * STACK_K);
            tail = stackTail(shifts);
            // A stage (a drawing that follows the item) shows each item in turn: every item keeps its stop.
            if (!stage) keep = stackKeeps(geo, shifts, winH, STACK_FOOT);
          }
          // The frame stays pinned after the last item is current, so its stage finishes before the page moves on.
          if (run > 0) {
            // A list of short rows under a stage (`pace="rows"`): the trailing rows stop one row apart.
            const pitch =
              el.dataset.rcPace === 'rows' && items.length > 1
                ? (items[items.length - 1]!.offsetTop - items[0]!.offsetTop) / (items.length - 1)
                : 0;
            ({ hold, gap } = stackHold(tail, viewport, stage, pitch, el.dataset.rcHold === 'none'));
            run += hold;
          }
        }
        const runPx = `${run}px`;
        const overPx = `${over}px`;
        if (run > 0) {
          if (el.style.getPropertyValue('--rc-run') !== runPx) {
            el.style.setProperty('--rc-run', runPx);
            changed = true;
          }
          if (el.style.getPropertyValue('--rc-over') !== overPx) el.style.setProperty('--rc-over', overPx);
        } else if (el.style.getPropertyValue('--rc-run')) {
          el.style.removeProperty('--rc-run');
          el.style.removeProperty('--rc-over');
          el.style.removeProperty('--rc-sp');
          changed = true;
        }
        const tops = items.map((it, i) =>
          cards ? (items.length > 1 ? (i / (items.length - 1)) * over : 0) + ITEM_LEAD : it.offsetTop,
        );
        const mark: StackMark = {
          start: 0,
          run,
          over,
          win: winH,
          cards,
          shifts,
          hold,
          tail,
          gap,
          stage,
          keep,
          items: items.map((it, i) => {
            const xs = it.dataset.x;
            return {
              top: tops[i]!,
              h: cards ? undefined : it.offsetHeight,
              tick: it.dataset.tick || undefined,
              x: xs !== undefined && xs !== '' && Number.isFinite(Number(xs)) ? Number(xs) : undefined,
            };
          }),
        };
        // The y-axis ticks sit where each item reaches the window's top.
        marks.forEach((m, i) => {
          if (!mark.items[i] || !(over > 0)) return;
          const f = (itemTranslate(mark, i) / over).toFixed(4);
          if (m.style.getPropertyValue('--f') !== f) m.style.setProperty('--f', f);
        });
        // Native mode: the items' places in the stack's own scroll box (the frame is its content, at the top).
        const frameTop = frame?.offsetTop ?? 0;
        const ntops = pinned ? [] : items.map((it) => frameTop + it.offsetTop);
        const fcs = pinned || !frame ? null : getComputedStyle(frame);
        // A stage stays pinned at the top of the box while the items change under it (styles/stack.css): every item
        // then rests where the first one sits at the box's start, directly under the stage.
        const stuck =
          !!fcs && stage && items.length > 1 && getComputedStyle(el.querySelector('.rc-stack-aside') ?? el).position === 'sticky';
        const npad = stuck ? (ntops[0] ?? 0) : fcs ? parseFloat(fcs.paddingBlockStart) || 0 : 0;
        // The box's clear view: below the top bar's fade, above the foot's (the rail and its flag; styles/stack.css).
        const nslack = fcs && !stuck ? Math.max(0, npad - (parseFloat(fcs.getPropertyValue('--rc-bt')) || 0) - 24) : 0;
        const nroom = fcs ? el.clientHeight - (parseFloat(fcs.paddingBlockEnd) || 0) - 20 : 0;
        const nparts = pinned
          ? []
          : items.map((it) => {
              const t0 = it.getBoundingClientRect().top;
              return Array.from(it.children).map((c): [number, number] => {
                const r = c.getBoundingClientRect();
                return [r.top - t0, r.bottom - t0];
              });
            });
        return {
          el,
          id: el.id,
          win,
          col,
          items,
          links,
          marks,
          ylabel: el.dataset.ylabel || el.dataset.tick || '',
          cards,
          mark,
          pinned: run > 0,
          heights: items.map((it) => it.offsetHeight),
          ntops,
          npad,
          nparts,
          nslack,
          nroom,
          wantTop: old?.wantTop ?? -1,
          want: old?.want ?? -1,
          sp: old?.sp ?? -1,
          current: old?.current ?? -1,
          cut: old?.cut ?? -1,
          headCut: old?.headCut ?? -1,
        };
      });
      // Native mode: tail room under the column (styles/stack.css) so the last rests can head the box too, rather than
      // meet at the end of what it scrolls with an item before them cut by the top bar.
      for (const s of stacks) {
        const had = parseFloat(s.el.style.getPropertyValue('--rc-tail')) || 0;
        let tail = 0;
        if (!s.pinned && s.ntops.length > 1) {
          const need = nativeRests(s, Number.POSITIVE_INFINITY).reduce((m, r) => Math.max(m, r.top), 0);
          tail = Math.max(0, Math.ceil(need - (nativeMax(s) - had)));
        }
        if (tail === had) continue;
        if (tail > 0) s.el.style.setProperty('--rc-tail', `${tail}px`);
        else s.el.style.removeProperty('--rc-tail');
      }
      // W7DEBUG
      (window as unknown as Record<string, unknown>).__rcn = stacks.map((s) => ({ id: s.id, pinned: s.pinned, ntops: s.ntops, heights: s.heights, nroom: s.nroom, npad: s.npad, nslack: s.nslack, max: nativeMax(s), rests: nativeRests(s) }));
      return changed;
    };

    /** A touch screen: its stops are the panels' starts (CSS scroll snapping), read with the geometry. */
    let coarse = false;
    /** Each panel's own stop (NaN for a panel that is not one), in panel order, for resize and focus. */
    let panelStops: number[] = [];
    /**
     * Every place Forward rests at from the start to the end (`counted`, plus the moves a screen at a time that
     * `tapeTarget` makes over a block never seen whole), so each Forward adds one to the count. Read on first use
     * after a measure.
     */
    let rests: number[] | null = null;
    /** Touch: the snap points pages set inside their panels (logical px). */
    let innerSnaps: number[] = [];
    /** The places the count numbers: the stops, and on touch the inner snap points Back and Forward rest at too. */
    let counted: number[] = [];
    /** The panels paginated into columns (`data-rc-pitch` inside them): Back and Forward rest on whole columns. */
    let pages: Pages[] = [];
    /** The reading blocks (logical px), for the reading-edge rule on stops and on page moves. */
    let blocks: Block[] = [];
    /** Of those, the boxes (pictures, tickets): a merge of two stops never loses one that was whole. */
    const boxes: Block[] = [];
    /** Of those, the tickets, each with the page's inline padding beside it: [start, end, padding]. */
    let tickets: [number, number, number][] = [];
    /** A page move cut short by the reach lands where no text is cut (tape-math `cleanStop`). */
    const settle: Settle = (at, lo, hi, far) => {
      const near = cleanStop(at, lo, hi, viewport, blocks);
      if (far === undefined || edgeCost(near, viewport, blocks) === 0) return near;
      const whole = cleanStop(at, Math.min(far, at), Math.max(far, at), viewport, blocks);
      return edgeCost(whole, viewport, blocks) === 0 ? whole : near;
    };

    /** Where the reader is, in terms that survive a re-layout: a stack item, a panel's stop, or a share of a panel. */
    type Place =
      | { kind: 'item'; el: HTMLElement; item: number; d: number; pinned: boolean }
      | { kind: 'stop'; el: HTMLElement }
      | { kind: 'share'; el: HTMLElement; f: number };
    const placeAt = (p: number): Place | null => {
      const i = panelAt(panels, p + markPx);
      const el = panelEls[i];
      if (i < 0 || !el || !el.isConnected) return null;
      const s = stacks.find((st) => st.el === el);
      if (s && s.items.length > 1) {
        const item = s.pinned ? stackCurrent(s.mark, p) : (s.mark.at ?? 0);
        // How far past the item's own stop the column is (a reader mid-way keeps that offset).
        const d = s.pinned ? stackProgress(p, s.mark) * s.mark.over - itemTranslate(s.mark, item) : 0;
        // Past the stack's run (or before it), the panel's share decides, as for any other panel.
        if (!s.pinned || (p >= s.mark.start - STOP_EPS && p <= s.mark.start + s.mark.run + STOP_EPS))
          return { kind: 'item', el, item, d, pinned: s.pinned };
      }
      const st = panelStops[i];
      if (st !== undefined && Number.isFinite(st) && Math.abs(st - p) <= STOP_EPS) return { kind: 'stop', el };
      const pm = panels[i]!;
      return { kind: 'share', el, f: (p + markPx - pm.start) / Math.max(1, pm.width) };
    };
    /** Where a place is now (logical px), and for a native stack's item the scroll its box needs. */
    const placeTarget = (place: Place): number | null => {
      const i = panelEls.indexOf(place.el);
      if (i < 0) return null;
      const pm = panels[i]!;
      if (place.kind === 'item') {
        const s = stacks.find((st) => st.el === place.el);
        if (!s) return null;
        const item = Math.min(place.item, s.items.length - 1);
        if (s.pinned && place.pinned && s.mark.over > 0)
        {
          const to =
            s.mark.start +
            clampTravel((itemTranslate(s.mark, item) + place.d) / s.mark.over, 0, 1) * stackTravel(s.mark);
          // An item that stops in the hold keeps its own stop rather than the travel's end.
          return item > 0 && itemStop(s.mark, item) > to + 0.5 && place.d <= 0.5 ? itemStop(s.mark, item) : to;
        }
        // Across the pinned/native threshold: the item itself, at its stop or at the top of the stack's own scroll.
        if (s.pinned) return itemStop(s.mark, item);
        // Native before and after: the stack's own scroll already holds the place.
        if (place.pinned) scrollNative(s, item, true);
        return panelStops[i] ?? pm.start;
      }
      if (place.kind === 'stop') {
        const st = panelStops[i];
        return st !== undefined && Number.isFinite(st) ? st : pm.start;
      }
      return pm.start + place.f * pm.width - markPx;
    };

    /**
     * Native mode: the scroll of a stack's own box that puts item `i` where the first line sits at the top (below the
     * top bar), held inside what the box can scroll.
     */
    const nativeTop = (s: StackRef, i: number): number => (i === 0 ? 0 : nativeRest(s, i));
    /**
     * The scroll that rests item `i` at the top of the box. An item whose end would sit under the foot's fade (the
     * rail and its flag) rests higher, by as much as the room under the top bar allows, so its last line clears it.
     */
    const nativeRest = (s: StackRef, i: number, cap = nativeMax(s)): number => {
      const top = s.ntops[i];
      if (top === undefined) return 0;
      const over = s.npad + (s.heights[i] ?? 0) - s.nroom;
      const lift = over > 0 ? Math.min(over, s.nslack) : 0;
      return clampTravel(top - s.npad + lift, 0, cap);
    };
    /** Native mode: what the stack's own box can scroll. */
    const nativeMax = (s: StackRef): number => Math.max(0, s.el.scrollHeight - s.el.clientHeight);
    /**
     * Native mode: every rest of the stack's own box, in order, from its start (the aside heads it, item 0 read). The
     * box pages through its items: each rest after the first heads the first item the rest before it did not show
     * whole, with its top rule under the top bar and nothing of the item before it above it; items that are whole
     * already have no rest of their own, so no press moves the box by one row. An item still too tall for the room
     * rests again where its first block the foot would cut heads the box, so all of it is read. The last rest shows two
     * items where the last two fit together, never one short item over an empty box. `cap` (Infinity) gives the rests
     * the box would need, for its tail room.
     */
    const nativeRests = (s: StackRef, cap = nativeMax(s)): NativeRest[] => {
      const out: NativeRest[] = [{ top: 0, item: 0 }];
      const clear = Math.max(0, s.npad - s.nslack);
      const n = s.ntops.length;
      const add = (to: number, item: number) => {
        const top = clampTravel(to, 0, cap);
        const last = out[out.length - 1]!;
        if (Math.abs(top - last.top) < 2) last.item = Math.max(last.item, item);
        else if (top > last.top) out.push({ top, item });
      };
      const end = (i: number) => s.ntops[i]! + (s.heights[i] ?? 0);
      if (s.mark.stage) {
        // A drawing that follows the current item (History's years): every item rests at the top in turn.
        for (let i = 0; i < n; i += 1) {
          const start = s.ntops[i]!;
          const h = s.heights[i] ?? 0;
          if (i > 0 || start + h > s.nroom + 1) add(nativeRest(s, i, cap), i);
          let at = nativeRest(s, i, Infinity);
          for (let k = 0; k < 8 && start + h - at > s.nroom + 8; k += 1) {
            const part = (s.nparts[i] ?? []).find(([t, b]) => start + t - at > clear + 1 && start + b - at > s.nroom + 1);
            if (!part) break;
            at = start + part[0] - clear;
            add(at, i);
          }
        }
        return out;
      }
      let head = 0;
      let at = 0;
      // Whether the box has been moved to put `head` at its top (the first item is read from the box's start).
      let headed = false;
      for (let guard = 0; guard < n * 8 && head < n; guard += 1) {
        // The first item from the head on that the box at `at` does not show whole.
        let u = -1;
        for (let i = head; i < n; i += 1)
          if (end(i) - at > s.nroom + 8) {
            u = i;
            break;
          }
        if (u < 0) break;
        if (u === head && headed) {
          // The head itself runs past the foot (taller than the room): its first block the foot cuts heads the box.
          const start = s.ntops[u]!;
          const part = (s.nparts[u] ?? []).find(([t, b]) => start + t - at > clear + 1 && start + b - at > s.nroom + 1);
          if (part) {
            at = start + part[0] - clear;
            add(at, u);
          } else {
            head = u + 1;
            headed = false;
          }
          continue;
        }
        at = nativeRest(s, u, Infinity);
        add(at, u);
        head = u;
        headed = true;
      }
      // The last rest alone would leave the box mostly empty: the items the rest before it ends with move to it while
      // both fill more (an item shows once, so the rest before hides them: `until`).
      const room = s.nroom - clear;
      const fill = (b: number, at: number) => (end(b) - at - clear) / room;
      for (let guard = 0; guard < n && out.length > 1; guard += 1) {
        const L = out[out.length - 1]!;
        const P = out[out.length - 2]!;
        const hd = L.item - 1;
        if (hd <= P.item || L.item === P.item) break;
        const atL = nativeRest(s, hd, Infinity);
        if (end(n - 1) - atL > s.nroom + 8 || atL <= P.top + 2) break;
        const before = Math.min(fill(L.item - 1, P.top), fill(n - 1, nativeRest(s, L.item, Infinity)));
        const after = Math.min(fill(hd - 1, P.top), fill(n - 1, atL));
        if (after <= before + 0.02) break;
        L.item = hd;
        L.top = clampTravel(atL, 0, cap);
      }
      for (let k = 0; k + 1 < out.length; k += 1) if (out[k + 1]!.item > out[k]!.item) out[k]!.until = out[k + 1]!.item;
      return out;
    };
    /**
     * The box-relative top of the first block inside `el` that ends past `limit` (descending into a cut block to its
     * first cut line, a row or a paragraph), or -1 for none.
     */
    const firstCut = (el: Element, boxTop: number, limit: number): number => {
      for (const c of Array.from(el.children)) {
        const r = c.getBoundingClientRect();
        if (r.height < 1 || r.bottom - boxTop <= limit + 1) continue;
        // Into a block that holds blocks (a row, a list), never into the inline runs of one paragraph: a paragraph the
        // foot cuts is hidden from its first line, not from a span in its middle.
        const holdsBlocks = Array.from(c.children).some((k) => !/^inline/.test(getComputedStyle(k).display));
        const inner = holdsBlocks ? firstCut(c, boxTop, limit) : -1;
        return inner >= 0 ? inner : r.top - boxTop;
      }
      return -1;
    };
    /**
     * Native mode, at rest (the box's start, or a rest Back or Forward sent it to): where the foot's fade (the rail and
     * its flag) would cut text, the box is masked from there (styles/stack.css), as the pinned window's foot cut does.
     * An item after the one read is hidden whole, or from its first cut block when it is too tall for the box. The item
     * a rest sent the box to is never cut. Cleared while the reader scrolls the box by hand.
     */
    const nativeCut = (s: StackRef) => {
      let c = -1;
      let hc = -1;
      const top = s.el.scrollTop;
      const atWant = s.want >= 0 && Math.abs(s.wantTop - top) < 2;
      // At a rest that heads an item, nothing of the item before it shows above its top rule (not a sliced last line
      // under the top bar): the box is masked down to the rule.
      if (atWant && s.want > 0 && top >= 1 && !s.mark.stage) {
        const t = s.ntops[s.want]! - top;
        if (t >= Math.max(0, s.npad - s.nslack) - 1) hc = Math.round(t) - 8;
      }
      if (hc !== s.headCut) {
        s.headCut = hc;
        if (hc < 0) s.el.style.removeProperty('--rc-head');
        else s.el.style.setProperty('--rc-head', `${hc}px`);
      }
      if (atWant || top < 1) {
        // At the box's start the first item is the one read (the aside heads the box above it).
        const read = atWant ? s.want : 0;
        const clear = Math.max(0, s.npad - s.nslack);
        let boxTop: number | null = null;
        for (let i = 0; i < s.ntops.length; i += 1) {
          const t = s.ntops[i]! - top;
          const h = s.heights[i] ?? 0;
          if (t >= s.el.clientHeight) break;
          if (t + h <= s.nroom + 8) continue;
          // The item a rest sent the box to heads it: never cut into it (one taller than the room reads on by hand).
          if (atWant && i <= read) break;
          if (i > read && h <= s.nroom - clear) c = Math.round(t);
          else {
            boxTop ??= s.el.getBoundingClientRect().top;
            const at = firstCut(s.items[i]!, boxTop, s.nroom);
            if (at > Math.max(t, clear) + 1) c = Math.round(at);
          }
          break;
        }
      }
      // An item that belongs to the next rest is not shown at this one, even where it would fit (it shows once).
      if (atWant || top < 1) {
        const own = nativeRests(s);
        const r = own.find((x) => Math.abs(x.top - top) < 2);
        if (r?.until !== undefined) {
          const t = Math.round(s.ntops[r.until]! - top);
          if (t > 0 && t < s.el.clientHeight && (c < 0 || t < c)) c = t;
        }
      }
      if (c === s.cut) return;
      s.cut = c;
      if (c < 0) s.el.style.removeProperty('--rc-cut');
      else s.el.style.setProperty('--rc-cut', `${c}px`);
    };
    const scrollNativeTo = (s: StackRef, i: number, to: number, instant = false) => {
      // The item asked for is the current one once the box is there, even where it shares that scroll with the next.
      s.want = i;
      s.wantTop = to;
      if (Math.abs(s.el.scrollTop - to) < 1) return;
      s.el.scrollTo({ top: to, behavior: instant || prefersReducedMotion() ? 'auto' : 'smooth' });
    };
    const scrollNative = (s: StackRef, i: number, instant = false) => scrollNativeTo(s, i, nativeTop(s, i), instant);

    /** The logical extents of reading blocks (text by its lines, pictures and tickets by their boxes). */
    const readBlocks = (stackIndex: Map<HTMLElement, number>): Block[] => {
      const out: Block[] = [];
      const range = document.createRange();
      // Inside a stack the frame moves with the tape (sticky), so its blocks are kept relative to the frame and put
      // where the frame is at the run's two ends: before it (at the stack's start) and after it (at start + run).
      const place = (el: Element, a: number, b: number) => {
        const st = el.closest<HTMLElement>('[data-rc-stack]');
        const si = st ? stackIndex.get(st) : undefined;
        const s = si !== undefined ? stacks[si] : undefined;
        if (!s) {
          out.push([a, b]);
          return;
        }
        const frame = s.el.querySelector<HTMLElement>(':scope > .rc-stack-frame');
        const f0 = frame ? logicalStart(frame.getBoundingClientRect()) : s.mark.start;
        const o = s.mark.start - f0;
        out.push([a + o, b + o]);
        // The frame is as whole at every stop it rests at: the column's travel end (the last item's stop), and the
        // run's end where an item stops there (a stage's last item). Not at a run's end that no stop is at (the hold after the last item).
        const t = stackTravel(s.mark);
        if (s.mark.run > 0 && ((s.mark.hold ?? 0) === 0 || ((s.mark.tail ?? 0) > 0 && s.mark.stage))) out.push([a + o + s.mark.run, b + o + s.mark.run]);
        if ((s.mark.hold ?? 0) > 0 && t > 0) out.push([a + o + t, b + o + t]);
      };
      // A box that scrolls sideways inside a panel (a row of tickets) shows only its own width: what it clips is read
      // by scrolling it, not the tape, so a block is held to the part its nearest such box shows.
      const clips = new Map<Element, Block | null>();
      const clipOf = (el: Element): Block | null => {
        const known = clips.get(el);
        if (known !== undefined) return known;
        let out: Block | null = null;
        const up = el.parentElement;
        if (up && up !== track && track.contains(up)) {
          const ox = getComputedStyle(up).overflowX;
          if (ox !== 'visible' && !up.matches('[data-rc-panel], .rc-stack-window')) {
            const r = up.getBoundingClientRect();
            const a = logicalStart(r);
            out = [a, a + r.width];
          } else out = clipOf(up);
        }
        clips.set(el, out);
        return out;
      };
      const held = (el: Element, a: number, b: number): Block | null => {
        const c = clipOf(el);
        if (!c) return [a, b];
        const lo = Math.max(a, c[0]);
        const hi = Math.min(b, c[1]);
        return hi - lo >= 2 ? [lo, hi] : null;
      };
      tickets = [];
      for (const el of track.querySelectorAll<HTMLElement>(READING_BOXES)) {
        if (el.closest('[aria-hidden="true"], .rc-tick')) continue;
        const r = el.getBoundingClientRect();
        if (r.width < 2 || r.height < 2) continue;
        const a = logicalStart(r);
        const h = held(el, a, a + r.width);
        if (h) {
          const before = out.length;
          place(el, h[0], h[1]);
          // A ticket also rests the page's inline padding from the screen's inline start (tape-math `restPadding`).
          if (el.matches(TICKET)) {
            const pad = parseFloat(getComputedStyle(el.closest('[data-rc-panel]') ?? el).paddingInlineStart) || 0;
            for (const b of out.slice(before)) tickets.push([b[0], b[1], pad]);
          }
        }
      }
      // Every run of visible text, line by line; its lines joined into columns, so a paragraph in a multi-column
      // article is one block per column.
      const skip = new Map<Element, boolean>();
      const walker = document.createTreeWalker(track, NodeFilter.SHOW_TEXT);
      for (let n = walker.nextNode(); n; n = walker.nextNode()) {
        const el = n.parentElement;
        if (!el || !n.textContent?.trim()) continue;
        let no = skip.get(el);
        if (no === undefined) skip.set(el, (no = !!el.closest(NOT_READ)));
        if (no) continue;
        range.selectNodeContents(n);
        const spans: Block[] = [];
        for (const r of range.getClientRects()) {
          if (r.width < 2 || r.height < 2) continue;
          const a = logicalStart(r);
          spans.push([a, a + r.width]);
        }
        spans.sort((x, y) => x[0] - y[0]);
        let cur: Block | null = null;
        const keep = (b: Block) => {
          const h = held(el, b[0], b[1]);
          if (h) place(el, h[0], h[1]);
        };
        for (const sp of spans) {
          if (cur && sp[0] <= cur[1] + BLOCK_JOIN) cur[1] = Math.max(cur[1], sp[1]);
          else {
            if (cur) keep(cur);
            cur = [sp[0], sp[1]];
          }
        }
        if (cur) keep(cur);
      }
      return out;
    };

    /**
     * The logical extent of a panel's own reading (its reading boxes and lines of text, wherever they sit along the
     * tape), or null where it has none or it is wider than a screen.
     */
    const ownExtent = (el: HTMLElement): Block | null => {
      let lo = Number.POSITIVE_INFINITY;
      let hi = Number.NEGATIVE_INFINITY;
      const take = (r: DOMRect) => {
        if (r.width < 2 || r.height < 2) return;
        const a = logicalStart(r);
        lo = Math.min(lo, a);
        hi = Math.max(hi, a + r.width);
      };
      for (const b of el.querySelectorAll(READING_BOXES)) if (!b.closest(NOT_READ)) take(b.getBoundingClientRect());
      const range = document.createRange();
      const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
      for (let n = walker.nextNode(); n; n = walker.nextNode()) {
        if (!n.textContent?.trim() || n.parentElement?.closest(NOT_READ)) continue;
        range.selectNodeContents(n);
        for (const r of range.getClientRects()) take(r);
      }
      if (!Number.isFinite(lo) || hi - lo > viewport - 2 * EDGE_GUTTER) return null;
      return [lo, hi];
    };

    /** The bottom of a panel's content, from the top of its padding box (scrolled content counted). */
    const contentBottom = (el: HTMLElement): number => {
      const top = el.getBoundingClientRect().top;
      let bottom = 0;
      for (const c of el.children) {
        if (!(c instanceof HTMLElement) || c.classList.contains('rc-tick')) continue;
        const pos = getComputedStyle(c).position;
        if (pos === 'absolute' || pos === 'fixed') continue;
        const r = c.getBoundingClientRect();
        if (r.height <= 0) continue;
        bottom = Math.max(bottom, r.bottom - top + el.scrollTop);
      }
      return bottom;
    };

    /** A tall panel wider than the screen: the logical spans of what runs past its foot. */
    let tallSpans = new Map<HTMLElement, Block[]>();
    const overflowSpans = (el: HTMLElement, pb: number): Block[] => {
      const top = el.getBoundingClientRect().top;
      const foot = el.clientHeight - pb + 2;
      const out: Block[] = [];
      for (const c of el.querySelectorAll<HTMLElement>('*')) {
        if (c.childElementCount && !c.matches('img, svg, canvas, figure')) continue;
        if (c.closest('svg') && !c.matches('svg')) continue;
        const r = c.getBoundingClientRect();
        if (r.width < 1 || r.height < 1 || r.bottom - top + el.scrollTop <= foot) continue;
        const a = logicalStart(r);
        out.push([a, a + r.width]);
      }
      return out;
    };
    /** Whether a tall panel's overflow is all off screen, so a downward turn is the tape's, not the panel's. */
    const overflowOff = (n: HTMLElement, dy: number): boolean => {
      if (dy <= 0) return false;
      const spans = tallSpans.get(n);
      if (!spans) return false;
      const p = pos();
      return !spans.some(([a, b]) => b > p + 8 && a < p + viewport - 8);
    };

    /** Native stacks scroll down inside themselves: each scroll updates the rail (its readout and count). */
    const nativeListened = new Set<HTMLElement>();
    const onNativeScroll = () => update();

    const measure = () => {
      // Where the reader is, read against the geometry as it was: a resize must not move them off their place.
      const before = pos();
      const place = before > 0 && panels.length ? placeAt(before) : null;
      sign = dirSign(getComputedStyle(scroller).direction);
      viewport = scroller.clientWidth;
      const sr = scroller.getBoundingClientRect();
      if (markEl) {
        const mr = markEl.getBoundingClientRect();
        markPx = sign > 0 ? mr.left - sr.left : sr.right - mr.right;
      } else markPx = viewport * 0.3;
      readStacks();
      for (const s of stacks)
        if (!s.pinned && s.ntops.length > 1 && !nativeListened.has(s.el)) {
          s.el.addEventListener('scroll', onNativeScroll, { passive: true });
          nativeListened.add(s.el);
        }
      // Stacks first, then the panels: writing --rc-run changed every later panel's start.
      max = maxScroll(scroller.scrollWidth, viewport);
      trackRect = track.getBoundingClientRect();
      // A panel with no width is a layer laid over the tape (a drawing that follows the screen), not a place on it: its
      // start moves with the scroll, so counting it would reorder every stop after it.
      panelEls = Array.from(track.querySelectorAll<HTMLElement>('[data-rc-panel]')).filter((el) => el.offsetWidth >= 1);
      endEl = track.querySelector<HTMLElement>('[data-rc-end-panel]');
      const stackIndex = new Map(stacks.map((s, i) => [s.el, i]));
      panels = panelEls.map((el) => {
        const r = el.getBoundingClientRect();
        const start = logicalStart(r);
        const pad = parseFloat(getComputedStyle(el).paddingInlineStart) || 0;
        const num = (v: string | undefined) => (v !== undefined && v !== '' && Number.isFinite(Number(v)) ? Number(v) : undefined);
        const si = stackIndex.get(el);
        if (si !== undefined) stacks[si]!.mark.start = start;
        return {
          start,
          anchor: start + pad,
          width: r.width,
          tick: el.dataset.tick || undefined,
          x: num(el.dataset.x),
          xEnd: num(el.dataset.xEnd),
          stop: el.dataset.stop === '1',
          stack: si,
          edge: el.dataset.rcRest === 'edge',
        };
      });
      const endIdx = endEl ? panelEls.indexOf(endEl) : -1;
      endStart = endIdx >= 0 ? panels[endIdx]!.start : Number.POSITIVE_INFINITY;
      chapters = Array.from(track.querySelectorAll<HTMLElement>('[data-rc-chapter]')).map((el) => {
        const r = el.getBoundingClientRect();
        const start = logicalStart(r);
        const firstPanel = panelEls.findIndex((p) => el.contains(p));
        return {
          mark: firstPanel >= 0 ? panels[firstPanel]!.anchor : start,
          el,
          id: el.dataset.rcChapter ?? '',
          path: el.dataset.path ?? '',
          label: el.dataset.label ?? '',
          axis: el.dataset.axis ?? '',
          tone: el.dataset.rcTone ?? 'paper',
          start,
          end: start + r.width,
        };
      });
      entries = chapters.map((c) => ({ start: c.mark, end: c.end }));
      const same =
        chapterStates.length === chapters.length &&
        chapters.every((c, i) => {
          const o = chapterStates[i]!;
          return o.id === c.id && Math.abs(o.start - c.start) < 0.5 && Math.abs(o.end - c.end) < 0.5 && o.label === c.label;
        });
      if (!same)
        chapterStates = chapters.map(({ id, path, label, start, end }) => ({ id, path, label, start, end }));
      // A panel whose content runs past its content box (into the band of the rail and its flag, or off the screen)
      // is marked tall; on a phone or a short screen the stylesheet lets it scroll down (styles/core.css).
      tallSpans = new Map();
      for (const el of panelEls) {
        if (stackIndex.has(el)) continue;
        const pb = parseFloat(getComputedStyle(el).paddingBlockEnd) || 0;
        const tall = el.scrollHeight > el.clientHeight + 2 || contentBottom(el) > el.clientHeight - pb + 2;
        if (tall !== el.hasAttribute('data-rc-tall')) el.toggleAttribute('data-rc-tall', tall);
        // Where along the tape its overflow is: a panel wider than the screen scrolls down only where that is on
        // screen, so a screen of it with nothing below never scrolls its own content away.
        if (tall && el.getBoundingClientRect().width > viewport + 2) tallSpans.set(el, overflowSpans(el, pb));
      }
      tones = panelEls.map(groundOf);
      blocks = readBlocks(stackIndex);
      // Touch puts a panel's start at the screen's edge (it snaps there), the pointer its tick at the marker.
      coarse = matches(COARSE);
      const lead = coarse ? 0 : markPx;
      panelStops = panels.map(() => Number.NaN);
      // Each panel's stop stays an eighth of a screen past the one before it: moving one never merges two or leaves a
      // hop too small to see (a sliver).
      let last = Number.NEGATIVE_INFINITY;
      const minHop = viewport * 0.12;
      stops = stopTargets(panels, viewport, lead, max, liveStacks(), (at, p, i) => {
        // After a panel of another ground (a stack, a deep chapter), the panel starts at the screen's edge: no strip
        // of the ground before it. Otherwise its tick at the marker. Then the reading-edge rule, never moving so far
        // that the marker leaves the panel (the readout must name it).
        const prevTone = i > 0 ? tones[i - 1] : tones[i];
        // A panel that asks for it (`rest="edge"`, list columns) rests with its start at the screen's edge too.
        const want =
          coarse || p.edge || prevTone !== tones[i] || (i > 0 && panels[i - 1]!.stack !== undefined) ? p.start : at;
        // The marker stays inside the panel (the readout names it); a panel on a continuous axis (an `x`, read out by
        // interpolation, so any place reads true) may rest up to half the marker's room either side of that. On touch
        // the readout at a stop is the panel's own tick, so the panel may rest anywhere the marker is on it.
        const slack = coarse ? viewport : p.x !== undefined ? markPx * 0.5 : 0;
        // Never so far that the marker leaves the panel: the readout names the panel at its stop.
        const sLo = Math.min(slack, Math.max(0, p.anchor - p.start - 1));
        const sHi = Math.min(slack, Math.max(0, p.width - markPx - 1));
        // On touch the panel may also start up to two fifths of a screen in, so a ticket that runs in from the panel
        // before is shown whole rather than cut.
        const touchLo = coarse ? p.start - viewport * 0.4 : Infinity;
        const lo = Math.min(max, Math.max(0, Math.min(at, p.anchor - markPx, touchLo) - sLo, last + minHop));
        const hi = Math.min(max, Math.max(lo, p.start + sHi));
        // Failing a clean place there: anywhere the panel shows whole (its reading blocks, else its box), a hop on
        // from the stop before.
        let end = Number.NEGATIVE_INFINITY;
        for (const [a, b] of blocks) if (a >= p.start - 0.5 && b <= p.start + p.width + 0.5 && b > end) end = b;
        const whole = Math.max(0, (Number.isFinite(end) ? end + EDGE_GUTTER : p.start + p.width) - viewport);
        const wideHi = Math.min(max, p.start);
        let st = panelStop(want, lo, hi, Math.max(whole, last + minHop), wideHi, viewport, blocks, p.start);
        // Touch: where the nearest clean place leaves the panel's own reading (its tickets, notes) off screen or cut,
        // a clean place that shows all of it whole, when one is a hop on from the stop before.
        if (coarse) {
          const own = ownExtent(panelEls[i]!);
          if (own && (own[0] < st + EDGE_GUTTER - 0.5 || own[1] > st + viewport - EDGE_GUTTER + 0.5)) {
            const oLo = Math.max(0, own[1] + EDGE_GUTTER - viewport, last + minHop);
            const oHi = Math.min(max, own[0] - EDGE_GUTTER);
            if (oLo <= oHi) {
              const o = cleanStop(clampTravel(want, oLo, oHi), oLo, oHi, viewport, blocks);
              if (edgeCost(o, viewport, blocks) === 0) st = o;
            }
          }
        }
        // Still cut: a shorter hop (a twentieth of a screen) to a clean place that shows the panel whole keeps the
        // panel a stop of its own.
        const nearHop = Math.max(STOP_EPS * 6, viewport * 0.05);
        if (edgeCost(st, viewport, blocks) !== 0 && last + nearHop <= wideHi) {
          const short = cleanStop(want, Math.max(whole, last + nearHop), wideHi, viewport, blocks);
          if (edgeCost(short, viewport, blocks) === 0) st = short;
        }
        // The end panel is seen whole or not at all: a stop before it never shows a part of it. Failing a clean place
        // short of it, the panel is read at the stop before (when that shows it whole), else just short of the end.
        const cap = endStart - viewport;
        if (p.start < endStart - 0.5 && st > cap + 0.5) {
          const under = cleanStop(Math.min(want, cap), Math.min(lo, cap), cap, viewport, blocks);
          if (under > last + nearHop && edgeCost(under, viewport, blocks) === 0) st = under;
          else if (Number.isFinite(last) && (last >= whole - 0.5 || cap <= last + STOP_EPS))
            return (panelStops[i] = last);
          else st = Math.max(0, cap);
        }
        // Still cut, while the stop before is clean and shows this panel whole: the panel is read there (both stops
        // rest at one place, and both are counted).
        if (
          Number.isFinite(last) &&
          edgeCost(st, viewport, blocks) !== 0 &&
          last >= whole - 0.5 &&
          last <= wideHi + 0.5 &&
          edgeCost(last, viewport, blocks) === 0
        )
          return (panelStops[i] = last);
        last = st;
        return (panelStops[i] = last);
      });
      // A stack's own stop is its start (it is a screen wide).
      panels.forEach((p, i) => {
        if (p.stop && p.stack !== undefined) panelStops[i] = clampTravel(p.start, 0, max);
      });
      // Stops a quarter of a screen apart or less are one place (Forward must always change the screen). A stack's are
      // never merged away; a panel whose stop is given up rests at the one kept.
      const fixed = [
        ...panels.flatMap((p) => (p.stop && p.stack !== undefined ? [clampTravel(p.start, 0, max)] : [])),
        ...liveStacks().flatMap((m) => itemStops(m).map((x) => clampTravel(x, 0, max))),
      ];
      const merged = mergeStops(stops, fixed, viewport, blocks, boxes);
      // A ticket at a rest sits the page's padding from the screen's inline start, not a gutter's width.
      const kept = restPadding(merged, fixed, viewport, blocks, boxes, tickets);
      if (merged.length !== stops.length || kept.some((x, i) => x !== merged[i])) {
        // A panel whose stop was merged into another's, or moved, rests at the place that stop went to.
        panelStops = panelStops.map((x) => (Number.isFinite(x) ? kept[merged.indexOf(nearestStop(merged, x))]! : x));
        stops = kept;
      }
      // Touch snaps to the stops themselves: a stop moved off its panel's start moves the panel's snap point with it.
      panelEls.forEach((el, i) => {
        const st = panelStops[i]!;
        const off = coarse && Number.isFinite(st) && panels[i]!.stack === undefined ? Math.round(panels[i]!.start - st) : 0;
        const want = off ? `${off}px` : '';
        if (el.style.scrollMarginInlineStart !== want) el.style.scrollMarginInlineStart = want;
      });
      // Touch: the snap points a page sets inside its panels (each a phone screen of a wide panel), in order.
      innerSnaps = [];
      if (coarse)
        for (const el of track.querySelectorAll<HTMLElement>('[data-rc-panel] *')) {
          const cs = getComputedStyle(el);
          if (cs.scrollSnapAlign === 'none' || !cs.scrollSnapAlign || el.closest('[data-rc-stack]')) continue;
          // A row that scrolls sideways inside a panel (a row of tickets) snaps its own items, not the tape.
          let inRow = false;
          for (let a = el.parentElement; a && a !== track && !inRow; a = a.parentElement) {
            if (a.hasAttribute('data-rc-panel')) break;
            const ox = getComputedStyle(a).overflowX;
            inRow = ox === 'auto' || ox === 'scroll';
          }
          if (inRow) continue;
          const r = el.getBoundingClientRect();
          if (r.width < 1) continue;
          const at = logicalStart(r) - (parseFloat(cs.scrollMarginInlineStart) || 0);
          // One a hair from a stop is that stop.
          if (at > 0 && at < max && !stops.some((st) => Math.abs(st - at) < minHop)) innerSnaps.push(at);
        }
      // Touch: a native panel wider than the screen rests at each of its screenfuls, whatever its page wrote (a page
      // that sets no snap point of its own inside a wide panel must not have Forward skip its second half). A rest
      // moves back to a clean place where the plain screenful would cut a block, never more than a third of a screen.
      if (coarse)
        panels.forEach((p, i) => {
          const el = panelEls[i];
          if (!el || p.stack !== undefined || el.hasAttribute('data-rc-end-panel') || p.width <= viewport * 1.2) return;
          const end = p.start + p.width;
          const own = innerSnaps.filter((x) => x > p.start && x < end);
          let from = p.start;
          for (let guard = 0; guard < 12; guard += 1) {
            // The next screenful: a whole screen on, or the panel's last screen where less than a screen is left.
            const known = own.find((x) => x > from + viewport * 0.25 && x <= from + viewport + 1);
            let at = known ?? Math.min(from + viewport, end - viewport);
            if (known === undefined) {
              if (edgeCost(at, viewport, blocks) !== 0) {
                const clean = cleanStop(at, Math.max(from + viewport * 0.4, at - viewport / 3), at, viewport, blocks);
                if (edgeCost(clean, viewport, blocks) === 0) at = clean;
              }
              at = clampTravel(at, 0, max);
              if (at <= from + viewport * 0.25) break;
              if (!stops.some((st) => Math.abs(st - at) < minHop) && !innerSnaps.some((x) => Math.abs(x - at) < minHop))
                innerSnaps.push(at);
            }
            from = at;
            if (from + viewport >= end - 1) break;
          }
        });
      innerSnaps.sort((a, b) => a - b);
      counted =innerSnaps.length ? [...stops, ...innerSnaps].sort((a, b) => a - b) : stops;
      rests = null;
      // Paginated columns: where column 0 rests at the panel's padding, and the distance between two columns.
      pages = [];
      panelEls.forEach((el, i) => {
        const pe = el.querySelector<HTMLElement>('[data-rc-pitch]');
        const pitch = Number(pe?.dataset.rcPitch);
        if (!pe || !(pitch > 0)) return;
        const p = panels[i]!;
        const origin = logicalStart(pe.getBoundingClientRect()) - (p.anchor - p.start);
        pages.push({ origin, pitch, end: p.start + p.width });
      });
      const mapBlocks: MapBlock[] = panels.map((p, i) => ({
        start: Math.round(p.start),
        width: Math.round(p.width),
        tone: tones[i]!,
        kind: p.stack !== undefined ? 'stack' : panelEls[i]!.classList.contains('rc-break') ? 'break' : 'panel',
      }));
      const length = Math.round(max + viewport);
      const key = `${length}|${viewport}|${Math.round(markPx)}|${stops.map(Math.round).join(',')}|${mapBlocks
        .map((b) => `${b.start}:${b.width}:${b.tone}:${b.kind}`)
        .join(',')}`;
      if (key !== mapKey) {
        mapKey = key;
        map = { length, viewport, mark: markPx, blocks: mapBlocks, stops: [...stops] };
      }
      // Moved by something else since the engine last wrote, even before its scroll event arrives: let go.
      if (hold && !Number.isNaN(wrote) && !engineScrolled(scroller.scrollLeft, wrote)) hold = null;
      const held = hold ? chapters.find((c) => c.id === hold) : undefined;
      if (held) {
        const to = chapterTarget(held, max);
        if (Math.abs(to - pos()) > 0.5) put(toPhysical(to, sign));
      } else if (place && !tween) {
        // Keep the reader's place: the same stack item, the same stop, or the same share of the same panel.
        const want = placeTarget(place);
        if (want !== null) {
          const to = clampTravel(want, 0, max);
          if (Math.abs(to - pos()) > 1) put(toPhysical(to, sign));
        }
      }
    };

    /**
     * The ground a panel shows: deep or tint by its own tone; a panel that paints no ground of its own shows its
     * chapter's.
     */
    function groundOf(el: HTMLElement): MapBlock['tone'] {
      if (el.classList.contains('rc-tone-deep')) return 'deep';
      if (el.classList.contains('rc-tone-tint')) return 'tint';
      const ch = el.closest<HTMLElement>('[data-rc-chapter]');
      const tone = ch?.dataset.rcTone;
      if (tone === 'deep' || tone === 'tint') {
        const bg = getComputedStyle(el).backgroundColor;
        if (bg === 'transparent' || /rgba\([^)]*,\s*0\)$/.test(bg)) return tone;
      }
      return 'paper';
    }

    /** The stacks' marks for tape-math, in panel order; a stack that does not pin is a mark with run 0. */
    const liveStacks = () => stacks.map((s) => s.mark);

    // Compared against the DOM, not a cache: React owns these nodes too and may write its server value back.
    const setFlag = (el: HTMLElement | null, off: boolean) => {
      const v = off ? 'true' : 'false';
      if (el && el.getAttribute('aria-disabled') !== v) el.setAttribute('aria-disabled', v);
    };

    let lastPinned = false;
    let lastEnd = false;
    const ylabelEl = tape.querySelector<HTMLElement>('[data-rc-ylabel]');
    const labelEl = tape.querySelector<HTMLElement>('.rc-rail-label');
    /** The rail label the chapter under the marker asks for, and the crossfade on its way. */
    let labelWant = labelEl?.textContent ?? '';
    let labelTween: gsap.core.Tween | null = null;
    let lastChapter = '';

    /** The rail's axis label, crossfaded (out 120ms, in 180ms); instant under reduced motion and Still. */
    const setLabel = (text: string) => {
      if (!labelEl || !text || text === labelWant) return;
      labelWant = text;
      labelTween?.kill();
      if (prefersReducedMotion()) {
        labelTween = null;
        labelEl.textContent = text;
        labelEl.style.removeProperty('opacity');
        return;
      }
      labelTween = gsap.to(labelEl, {
        opacity: 0,
        duration: 0.12,
        ease: 'power1.in',
        onComplete: () => {
          labelEl.textContent = labelWant;
          labelTween = gsap.to(labelEl, { opacity: 1, duration: 0.18, ease: 'power1.out', clearProps: 'opacity' });
        },
      });
    };

    /** The chapter under the marker at logical position `p`, or undefined on a tape without chapters. */
    const chapterOf = (p: number): ChapterRef | undefined => chapters[chapterAt(entries, p + markPx)];

    /** One stack's state at the tape's position: --rc-sp, the current item, the seen items, the index. */
    /** Marks item `cur` current: on the item, its index link and the stack. */
    const setCurrent = (s: StackRef, cur: number) => {
      if (cur === s.current) return;
      s.items.forEach((it, i) => it.toggleAttribute('data-rc-current', i === cur));
      s.links.forEach((a, i) => {
        if (i === cur) a.setAttribute('aria-current', 'step');
        else a.removeAttribute('aria-current');
      });
      if (cur < 0) s.el.removeAttribute('data-rc-current');
      else s.el.setAttribute('data-rc-current', String(cur));
      s.current = cur;
    };

    const updateStack = (s: StackRef, p: number): StackState => {
      const m = s.mark;
      if (!(m.run > 0)) {
        // A stack whose column fits its window has no run and never scrolls its items into view one by one, so its
        // items are all seen at once (the entrance styles hide an item until it is marked seen).
        for (const it of s.items) if (!it.hasAttribute('data-rc-seen')) it.setAttribute('data-rc-seen', '');
        // Native mode: its own vertical scroll says which item is being read (readNative, before any write).
        if (m.at !== undefined) {
          nativeCut(s);
          setCurrent(s, m.at);
          return { p: 0, current: m.at, at: m.at, pinned: false };
        }
        setCurrent(s, -1);
        return { p: 0, current: 0, at: 0, pinned: false };
      }
      m.at = undefined;
      const sp = stackProgress(p, m);
      // Written on the stack alone, and only when it changes: every other stack stays at 0 or 1 once written.
      if (Math.abs(sp - s.sp) > 0.0001) {
        s.el.style.setProperty('--rc-sp', sp.toFixed(4));
        s.sp = sp;
      }
      const cur = stackCurrent(m, p);
      setCurrent(s, cur);
      // Seen: any part inside the window while the frame is on screen. Seen stays seen.
      const onScreen = p > m.start - viewport && p < m.start + m.run + viewport;
      if (onScreen && !m.cards && s.win) {
        // The foot cut: an item the window's foot would cut mid-line is hidden whole (styles/stack.css masks the
        // window from its top), so a stop never rests on half a line of the next item.
        // Only where the tape rests at a stop: between stops (a wheel move, or still easing) an item entering at the
        // foot shows under the fade as it does anywhere else, instead of the window going empty until it fits.
        const rest = !tween && stops.some((x) => Math.abs(x - p) <= STOP_EPS);
        const geo = m.items.map((it, i) => ({ top: it.top, h: s.heights[i] ?? 0 }));
        const c = (rest ? footCut(geo, sp * m.over, m.win, STACK_FOOT) : null) ?? -1;
        if (c !== s.cut) {
          s.cut = c;
          if (c < 0) s.win.style.removeProperty('--rc-cut');
          else s.win.style.setProperty('--rc-cut', `${c}px`);
        }
      }
      if (onScreen) {
        const shown = sp * m.over;
        s.items.forEach((it, i) => {
          if (it.hasAttribute('data-rc-seen')) return;
          const top = m.cards ? (i === cur ? 0 : Infinity) : m.items[i]!.top - shown;
          if (top < m.win - 8 && top + (s.heights[i] ?? 0) > 0) it.setAttribute('data-rc-seen', '');
        });
      }
      const heldRun = p > m.start + 0.5 && p < m.start + m.run - 0.5;
      return { p: sp, current: cur, at: stackAt(m, p), pinned: heldRun };
    };

    /**
     * Native stacks: the item each one's own vertical scroll shows. Read first in an update, before anything is
     * written.
     */
    const readNative = () => {
      for (const s of stacks) {
        if (s.pinned || s.ntops.length < 2) {
          if (!s.pinned) s.mark.at = undefined;
          continue;
        }
        // The item switches halfway between the scrolls that put two items at the top (as a pinned run does); at the
        // scroll an item was sent to, that item (the last items may share the end of what the box can scroll).
        const tops = s.ntops.map((_, i) => nativeTop(s, i));
        const top = s.el.scrollTop;
        s.mark.at = s.want >= 0 && Math.abs(s.wantTop - top) < 2 ? s.want : currentAt(tops, top);
      }
    };

    /**
     * The stop count: one number per place the tape rests at (two panels read at one place share it, so every
     * Forward adds one), with a native stack's items counted as the stops they are when it pins.
     */
    const countAt = (p: number): [number, number] => {
      rests ??= forwardRests();
      let at = stopIndex(rests, p);
      let total = rests.length;
      for (const s of stacks) {
        // Halfway between two stops that share a column place, the later item is current: the count says so with the rail.
        const m = s.mark;
        if (s.pinned && m.stage && (m.tail ?? 0) > 0)
          for (let k = s.items.length - (m.tail ?? 0); k < s.items.length; k += 1) {
            const b = itemStop(m, k);
            if (p >= (itemStop(m, k - 1) + b) / 2 - 0.5 && p < b - STOP_EPS) at += 1;
          }
        if (s.pinned || s.items.length < 2) continue;
        // Each rest of its own box after its start is counted (the start is the tape's stop).
        const own = nativeRests(s);
        total += own.length - 1;
        if (p > s.mark.start + STOP_EPS) at += own.length - 1;
        else if (p >= s.mark.start - STOP_EPS) {
          const top = s.el.scrollTop;
          for (let k = 1; k < own.length; k += 1) if (own[k]!.top <= top + 2) at += 1;
        }
      }
      return [at, total];
    };

    const update = () => {
      readNative();
      const p = pos();
      const m = p + markPx;
      const live = liveStacks();
      // On a tape of chapters the chapter under the marker owns the axis: its label, its readout, its tone.
      const chapter = chapterOf(p);
      if (chapter && chapter.id !== lastChapter) {
        lastChapter = chapter.id;
        setLabel(chapter.axis);
        if (tape.dataset.tone !== chapter.tone) tape.dataset.tone = chapter.tone === 'deep' ? 'deep' : 'paper';
      }
      const read = chapter ? registry?.get(chapter.id)?.axis.readout : readoutRef.current;
      // A stop need not put the panel's tick exactly at the marker (touch puts its start at the screen's edge, the
      // reading-edge rule moves it a little): at rest on a panel's stop, with the marker over that panel, the readout
      // says the panel's own value (its tick), not the value a few px on.
      let mr = m;
      let near = Infinity;
      for (let k = 0; k < panels.length; k += 1) {
        const st = panelStops[k]!;
        const pk = panels[k]!;
        if (!Number.isFinite(st) || Math.abs(st - p) > STOP_EPS || pk.stack !== undefined) continue;
        // The panel the marker is over wins (two panels may share a stop); else the one whose tick is nearest.
        const over = m >= pk.start - 1 && m <= pk.start + pk.width + 1;
        const d = over ? -1 : Math.abs(pk.anchor - m);
        if (d < near) {
          near = d;
          mr = pk.anchor;
        }
      }
      const text = readoutAt(panels, mr, read, live, markPx);
      if (out && text && out.textContent !== text) out.textContent = text;
      const prog = progress(p, max);
      rail?.style.setProperty('--rc-progress', prog.toFixed(4));
      // The bars take the ground under the middle of the screen: they turn deep once the deep ground fills half of it.
      const ground = tones[panelUnder(panels, p + viewport / 2)] === 'deep' ? 'deep' : 'paper';
      if (ground !== lastGround) {
        lastGround = ground;
        if (rail && rail.dataset.rcGround !== ground) rail.dataset.rcGround = ground;
      }
      const [at, total] = countAt(p);
      const c = total ? countRef.current(at, total) : '';
      if (countEl && c && countEl.textContent !== c) countEl.textContent = c;
      setFlag(backEl, p <= 1);
      setFlag(fwdEl, p >= max - 1);

      const states: Record<string, StackState> = {};
      let pinnedStack: StackRef | undefined;
      for (let i = 0; i < stacks.length; i += 1) {
        const s = stacks[i]!;
        const st = updateStack(s, p);
        states[s.id || `stack-${i}`] = st;
        // The frame holds the screen from the run's first stop to its last, both included: the rail says y, and the
        // stack's own y-axis shows (styles/stack.css), never a sliver of it at a screen edge.
        const held = s.pinned && p >= s.mark.start - 1 && p <= s.mark.start + s.mark.run + 1;
        if (held !== s.el.hasAttribute('data-rc-held')) s.el.toggleAttribute('data-rc-held', held);
        if (st.pinned || held) pinnedStack = s;
      }
      const pinned = pinnedStack !== undefined;
      if (pinned !== lastPinned) {
        tape.toggleAttribute('data-rc-pinned', pinned);
        lastPinned = pinned;
      }
      if (pinnedStack && ylabelEl && ylabelEl.textContent !== pinnedStack.ylabel) {
        ylabelEl.textContent = pinnedStack.ylabel;
      }
      // The end: the marker is over the end panel (logical, so RTL is right).
      let atEnd = false;
      if (endEl) {
        const i = panelEls.indexOf(endEl);
        const endStart = i >= 0 ? panels[i]!.start : Infinity;
        atEnd = m >= endStart - 1;
      }
      if (atEnd !== lastEnd) {
        tape.toggleAttribute('data-rc-end', atEnd);
        lastEnd = atEnd;
      }
      tapeStore.set({
        pos: p,
        max,
        progress: prog,
        viewport,
        moving: tween !== null,
        atEnd,
        stacks: states,
        chapter: chapter?.id ?? '',
        chapters: chapterStates,
        map,
        readout: text,
        stop: at,
        stopCount: total,
        rests: rests ?? [],
        ground,
      });
    };

    /** Wheel idle: the timer that eases the tape onto a paper/deep boundary left near a screen edge. */
    let wheelIdle: ReturnType<typeof setTimeout> | undefined;
    const clearIdle = () => {
      if (wheelIdle !== undefined) clearTimeout(wheelIdle);
      wheelIdle = undefined;
    };

    /**
     * Touch: the scroller's CSS scroll snapping pulls every scroll write back to the nearest snap point, so a travel
     * that writes the position frame by frame never gets anywhere. It is off for the length of the travel.
     */
    const snapOff = (off: boolean) => {
      if (off) scroller.style.scrollSnapType = 'none';
      else scroller.style.removeProperty('scroll-snap-type');
    };

    const stopTween = () => {
      clearIdle();
      snapOff(false);
      hold = null;
      tween?.kill();
      tween = null;
      travelling = false;
      delete tape.dataset.moving;
    };

    const go = (to: number) => {
      clearIdle();
      // Any other move takes over from a link's travel (which then never changes the address itself).
      travelling = false;
      hold = null;
      target = clampTravel(to, 0, max);
      const reduced = prefersReducedMotion();
      if (matches(COARSE)) {
        // Native smooth scrolling keeps touch's scroll snapping intact.
        stopTween();
        scroller.scrollTo({ left: toPhysical(target, sign), behavior: reduced ? 'auto' : 'smooth' });
        return;
      }
      if (reduced) {
        stopTween();
        put(toPhysical(target, sign));
        return;
      }
      // Start from where the tape is: something else (the browser bringing focus into view) may have moved it
      // since the running tween last wrote.
      if (!tween || Math.abs(proxy.pos - pos()) > 2) proxy.pos = pos();
      tape.dataset.moving = '';
      tween = gsap.to(proxy, {
        pos: target,
        duration: 0.5,
        ease: 'power3.out',
        overwrite: true,
        onUpdate: () => {
          put(toPhysical(proxy.pos, sign));
        },
        onComplete: () => {
          tween = null;
          delete tape.dataset.moving;
          update();
        },
      });
    };

    const base = () => (tween ? target : pos());

    const onScroll = () => {
      // The scroller only ever scrolls sideways: a focus scroll must never lift the track under the top bar.
      if (scroller.scrollTop !== 0) scroller.scrollTop = 0;
      // Moved by something other than the engine (a script, the scrollbar, a restore): the reader's place now, so
      // the opening hold lets go and no later measure puts the tape back.
      if (!engineScrolled(scroller.scrollLeft, wrote)) {
        hold = null;
        // The browser bringing just-focused content into view: keep going where the focus rule sent the tape.
        const aim = focusAim;
        focusAim = null;
        if (aim && performance.now() < aim.until) {
          if (Math.abs(aim.to - pos()) > 1) go(aim.to);
          update();
          return;
        }
        // A running move would write its next frame over the reader's own scroll: the reader's scroll wins.
        if (tween) stopTween();
      }
      if (!tween) target = pos();
      update();
    };

    /** The way the last wheel move went along the tape (1 toward its end), logical. */
    let wheelDir: 1 | -1 = 1;
    const settleGround = () => {
      wheelIdle = undefined;
      if (travelling || max <= 0) return;
      const at = base();
      // A rest stop (the end panel's, say) is meant to be as it is; so is the tape's end.
      if (at >= max - 1 || stops.some((x) => Math.abs(x - at) <= STOP_EPS)) return;
      // The end panel on screen, in part: whole or not at all, after any flick either way (a rest, not the nearest ground).
      const finish = endSettle(at, viewport, endStart, stops, wheelDir);
      if (finish !== null) {
        go(finish);
        return;
      }
      const deep = tones.map((t) => t === 'deep');
      // The place that carries the reader on, else the other whole one; never at the price of more cut text.
      const cost = edgeCost(at, viewport, blocks);
      const to = groundSnaps(at, viewport, groundEdges(panels.map((q) => q.start), deep), max, wheelDir).find(
        (c) => edgeCost(c, viewport, blocks) <= cost,
      );
      if (to !== undefined) go(to);
    };

    const onWheel = (e: WheelEvent) => {
      if (e.defaultPrevented || e.ctrlKey) return;
      const el = e.target instanceof Element ? e.target : null;
      if (el?.closest('[role="dialog"]')) return;
      const dy = wheelPixels(e.deltaY, e.deltaMode, viewport);
      const dx = wheelPixels(e.deltaX, e.deltaMode, viewport);
      if (!takesWheel({ deltaX: dx, deltaY: dy, ctrlKey: e.ctrlKey }, innerScrolls(el, root, dy, (n) => overflowOff(n, dy)))) {
        if (Math.abs(dx) > Math.abs(dy)) stopTween();
        return;
      }
      if (max <= 0) return;
      e.preventDefault();
      go(base() + dy);
      wheelDir = dy < 0 ? -1 : 1;
      // No wheel event for a moment: a strip of the ground the tape left, at a screen edge, is eased away (the rest
      // stops already put such boundaries on the edge). Keyboard, rail and touch moves never come through here.
      if (!coarse) wheelIdle = setTimeout(settleGround, WHEEL_IDLE);
    };

    /** Walk Forward once over the tape (stacks' own items aside, counted apart) and keep every place it rests at. */
    const forwardRests = (): number[] => {
      if (!(max > 0)) return counted;
      const out = [...counted];
      let b = 0;
      for (let n = 0; n < 1000 && b < max - STOP_EPS; n += 1) {
        const to = tapeTarget('next', b);
        if (!(to > b + 0.5)) break;
        if (!out.some((x) => Math.abs(x - to) <= STOP_EPS)) out.push(to);
        b = to;
      }
      return out.sort((x, y) => x - y);
    };

    /**
     * Where one tape move from `b` rests (the rail's buttons, PageUp, PageDown, Space, Home, End), once any native stack
     * on screen has stepped through its own items. Pure: Forward's rests are read from it for the count.
     */
    const tapeTarget = (kind: 'next' | 'previous' | 'start' | 'end', b: number): number => {
      // Straight to the next stop, unless that passes over something never seen whole: then a screen at a time.
      const plain = keyTarget({ kind }, b, stops, max);
      // On touch a wide panel's own snap points (a phone screen of it each) come between its stops.
      if (coarse && (kind === 'next' || kind === 'previous')) {
        let inner: number | undefined;
        for (const x of innerSnaps) {
          if (kind === 'next' && x > b + STOP_EPS && x < plain - STOP_EPS) {
            inner = x;
            break;
          }
          if (kind === 'previous' && x < b - STOP_EPS && x > plain + STOP_EPS) inner = x;
        }
        if (inner !== undefined) return inner;
      }
      // Inside paginated columns: whole columns at a time, never resting with the panel after half on screen.
      if (!coarse && (kind === 'next' || kind === 'previous')) {
        const dir = kind === 'next' ? 1 : -1;
        const pg = pages.find((g) => b >= g.origin - STOP_EPS && b <= g.end + STOP_EPS);
        const hop = pg ? pageHop(dir, b, pageReach(viewport), viewport, pg) : null;
        if (hop !== null && (hop - plain) * dir < -STOP_EPS) return hop;
        if (pg) return plain;
      }
      // On touch the rests are the stops and the inner snap points (every screen of a wide panel is one): a move goes
      // from one to the next, forward and back alike, with no capped rest between two adjacent ones.
      const reach =
        !coarse && (kind === 'next' || kind === 'previous') && skipsBlocks(blocks, b, plain, viewport)
          ? pageReach(viewport)
          : Infinity;
      let to = keyTarget({ kind }, b, stops, max, reach, settle);
      // A move cut short never leaves the end panel part on screen: it stops just short of it, or goes on to it.
      const cap = endStart - viewport;
      // Not where a pinned stack's run ends there: that screen is its held frame (the last item's stop is before it).
      const heldCap = stacks.some(
        (st) => st.pinned && Math.abs(st.mark.start + st.mark.run - cap) <= STOP_EPS && b >= st.mark.start - STOP_EPS,
      );
      if (!heldCap && to > cap + STOP_EPS && to < endStart - STOP_EPS)
        to = kind === 'next' ? (b < cap - STOP_EPS ? cap : endStart) : b > endStart + STOP_EPS ? endStart : Math.max(0, cap);
      return to;
    };

    /**
     * One stop on or back, or an end: the rail's buttons, PageUp, PageDown, Space, Home, End and the minimap's keys.
     * A native stack on screen steps through its own items first (they are stops when it pins), then the tape moves.
     */
    const stepTo = (kind: 'next' | 'previous' | 'start' | 'end') => {
      if (kind === 'next' || kind === 'previous') {
        const b = base();
        const s = stacks.find(
          (st) =>
            !st.pinned && st.ntops.length > 1 && Math.abs(clampTravel(st.mark.start, 0, max) - b) <= STOP_EPS,
        );
        // One rest of its own box at a time (nativeRests), then the tape moves.
        if (s) {
          const top = s.el.scrollTop;
          const own = nativeRests(s);
          const r =
            kind === 'next' ? own.find((x) => x.top > top + 1) : own.filter((x) => x.top < top - 1).pop();
          if (r) {
            scrollNativeTo(s, r.item, r.top);
            update();
            return;
          }
        }
      }
      if (max <= 0) return;
      const from = base();
      const to = tapeTarget(kind, from);
      // Arriving at a native stack's start, its own box is set where the move leaves it: Back from after comes in at its
      // last rest and steps up through them all, Forward from before at its first. The count then runs in sequence.
      if ((kind === 'next' || kind === 'previous') && Math.abs(to - from) > STOP_EPS) {
        const arrive = stacks.find(
          (st) => !st.pinned && st.ntops.length > 1 && Math.abs(clampTravel(st.mark.start, 0, max) - to) <= STOP_EPS,
        );
        if (arrive) {
          const own = nativeRests(arrive);
          const r = kind === 'previous' ? own[own.length - 1]! : own[0]!;
          scrollNativeTo(arrive, r.item, r.top, true);
        }
      }
      go(to);
    };

    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.altKey || e.ctrlKey || e.metaKey) return;
      const el = e.target instanceof HTMLElement ? e.target : null;
      // Heard on the document: take keys aimed at nothing in particular (body) or at the microsite itself, never
      // ones meant for something outside it, and none while a dialog (the menu) is open.
      const loose = !el || el === document.body || el === document.documentElement;
      if (!loose && !root.contains(el)) return;
      if (root.querySelector('[role="dialog"]')) return;
      if (el && (el.isContentEditable || el.closest(FIELD))) return;
      const isSpace = e.key === ' ' || e.key === 'Spacebar';
      if (e.shiftKey && !isSpace) return;
      // Space presses a focused button; arrows belong to widgets that use them.
      if (isSpace && el?.closest('button, summary, [role="button"]')) return;
      if (e.key.startsWith('Arrow') && el?.closest(ARROW_OWNERS)) return;
      // Up and down read a tall panel (focus's own, else the one under the marker) before they move the tape.
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        const dy = e.key === 'ArrowDown' ? PANEL_STEP : -PANEL_STEP;
        const own = el && track.contains(el) ? el.closest<HTMLElement>('[data-rc-panel]') : null;
        const panel = own ?? panelEls[panelAt(panels, pos() + markPx)];
        if (panelScrolls(panel, dy) && !overflowOff(panel, dy)) {
          e.preventDefault();
          panel.scrollBy({ top: dy, behavior: prefersReducedMotion() ? 'auto' : 'smooth' });
          return;
        }
      }
      const move = keyMove(e.key, e.shiftKey, sign);
      if (!move || max <= 0) return;
      e.preventDefault();
      if (move.kind === 'by') go(keyTarget(move, base(), stops, max));
      else stepTo(move.kind);
    };

    // Keyboard focus that lands off screen, or on a place that is not a stop, brings the tape to the nearest stop
    // that shows it whole (in its own chapter), so focus never rests on a screen with text cut at its edges; without
    // such a stop (inside a panel wider than the screen) it is brought into view with a margin. Pointer focus is left
    // alone, so a click never moves the page under the pointer.
    const onFocusIn = (e: FocusEvent) => {
      const el = e.target instanceof HTMLElement ? e.target : null;
      // A link's travel already put the tape where its arrival focus lands (tape/Chapter.tsx focusArrival).
      if (!el || !track.contains(el) || el.hasAttribute('data-rc-arrival')) return;
      let keyboard = true;
      try {
        keyboard = el.matches(':focus-visible');
      } catch {
        // An engine without :focus-visible: treat every focus as the keyboard's.
      }
      if (!keyboard) return;
      // Every keyboard focus below aims the tape (moving it or keeping it), so the browser's focus scroll that follows
      // cannot leave it on a place that is not a stop.
      const aim = (to: number) => {
        const at = clampTravel(to, 0, max);
        focusAim = { to: at, until: performance.now() + 400 };
        go(at);
      };
      const stay = () => {
        focusAim = { to: base(), until: performance.now() + 400 };
      };
      // Inside a pinned stack's column: move the run so the element shows in the window. The window and the track
      // clip rather than scroll, so the browser's own focus scroll cannot desync the column.
      const sref = stacks.find((s) => s.col?.contains(el));
      if (sref && sref.mark.run > 0 && sref.col) {
        // Cards share one place: go to the card that holds the focus.
        if (sref.cards) {
          const i = sref.items.findIndex((it) => it.contains(el));
          if (i >= 0) aim(itemStop(sref.mark, i));
          return;
        }
        const cr = sref.col.getBoundingClientRect();
        const r = el.getBoundingClientRect();
        // Clear of the window's soft edges (28px top, 32px foot).
        aim(revealInStack(r.top - cr.top, r.bottom - cr.top, sref.mark, pos(), STACK_FOCUS_MARGIN));
        return;
      }
      // Elsewhere in a stack (its aside and index, or a native stack itself): the stack is a screen wide, so it shows
      // whole at its own stop, or anywhere in its run.
      const owner = stacks.find((s) => s.el.contains(el));
      if (owner) {
        const p = pos();
        const a = clampTravel(owner.mark.start, 0, max);
        const b = clampTravel(owner.mark.start + owner.mark.run, 0, max);
        if (p < a - 1 || p > b + 1 || tween) aim(p < a ? a : p > b ? b : p);
        else stay();
        return;
      }
      // A panel itself (a tall panel that scrolls is a keyboard stop of its own): its stop, else its start at the
      // screen's edge, never a margin short of it (a sliver of the panel before).
      const pi = panelEls.indexOf(el);
      if (pi >= 0) {
        const own = panelStops[pi];
        const to = clampTravel(own !== undefined && Number.isFinite(own) ? own : panels[pi]!.start, 0, max);
        if (tween || Math.abs(to - pos()) > 1) aim(to);
        else stay();
        return;
      }
      const panel = el.closest<HTMLElement>('[data-rc-panel]');
      if (panel && (panelScrolls(panel, 1) || panelScrolls(panel, -1))) {
        const pr = panel.getBoundingClientRect();
        const r = el.getBoundingClientRect();
        // The scrollport's foot (above the rail's band, a border on a tall panel: styles/core.css), less its padding.
        const pb = parseFloat(getComputedStyle(panel).paddingBlockEnd) || 0;
        const foot = pr.top + panel.clientTop + panel.clientHeight - pb;
        if (r.bottom > foot) panel.scrollTop += r.bottom - foot + 8;
        else if (r.top < pr.top) panel.scrollTop -= pr.top - r.top + 8;
      }
      const r = el.getBoundingClientRect();
      const sr = scroller.getBoundingClientRect();
      const start = sign > 0 ? r.left - sr.left : sr.right - r.right;
      const p = pos();
      const abs = p + start;
      const ch = chapters.find((c) => c.el.contains(el));
      let best = Number.NaN;
      if (r.width <= viewport - 2 * FOCUS_MARGIN) {
        for (const st of stops) {
          if (abs - st < FOCUS_MARGIN || abs + r.width - st > viewport - FOCUS_MARGIN) continue;
          if (ch && chapterOf(st) !== ch) continue;
          if (!Number.isFinite(best) || Math.abs(st - p) < Math.abs(best - p)) best = st;
        }
      }
      if (Number.isFinite(best)) {
        if (tween || Math.abs(best - p) > 1) aim(best);
        else stay();
        return;
      }
      const d = revealBy(start, start + r.width, viewport, FOCUS_MARGIN);
      // Measured from where the tape is now, not where a running move is heading: the rect is where it is now. A
      // running move is retargeted even when the element is already in view, or it would carry focus off screen.
      if (tween || Math.abs(d) > 1) aim(p + d);
      else stay();
    };

    // A stack's index link goes to its item: the item's run stop when pinned, the item's place in the panel in native
    // mode. Without the script it is an ordinary fragment link.
    const onClick = (e: MouseEvent) => {
      if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
      const a = e.target instanceof Element ? e.target.closest<HTMLAnchorElement>('.rc-stack-index a[href^="#"]') : null;
      if (!a) return;
      const sref = stacks.find((s) => s.links.includes(a));
      const id = hashId(a.getAttribute('href') ?? '');
      const item = sref?.items.find((it) => it.id === id);
      if (!sref || !item) return;
      e.preventDefault();
      const i = sref.items.indexOf(item);
      if (sref.mark.run > 0) go(itemStop(sref.mark, i));
      else {
        go(clampTravel(sref.mark.start, 0, max));
        scrollNative(sref, i);
      }
    };

    /** Where the tape goes to show an element: its stop in a pinned stack's run, else its panel stop. */
    const targetOf = (named: HTMLElement): number => {
      const inStack = stacks.find((s) => s.col?.contains(named) && s.mark.run > 0);
      if (inStack && inStack.col) {
        const i = inStack.items.indexOf(named);
        if (i >= 0) return clampTravel(itemStop(inStack.mark, i), 0, max);
        const cr = inStack.col.getBoundingClientRect();
        const r = named.getBoundingClientRect();
        // Measured against the column, which moves with the run: the result does not depend on the tape's place.
        const at = revealInStack(r.top - cr.top, r.bottom - cr.top, inStack.mark, inStack.mark.start, FOCUS_MARGIN);
        return clampTravel(at, 0, max);
      }
      // A native stack: its stop, with its own scroll at the item (below the top bar, where its first line sits).
      const native = stacks.find((s) => !s.pinned && s.el.contains(named));
      if (native) {
        const i = native.items.findIndex((it) => it === named || it.contains(named));
        if (i >= 0) scrollNative(native, i, true);
        return clampTravel(native.mark.start, 0, max);
      }
      // A panel with a stop of its own: that stop.
      const pi = panelEls.indexOf(named);
      const own = pi >= 0 ? panelStops[pi] : undefined;
      if (own !== undefined && Number.isFinite(own)) return own;
      // Against the track as it is now: it has moved with the tape since it was measured. The element at the marker,
      // then the reading-edge rule within a share of the marker's room, so it stays near the marker.
      const r = named.getBoundingClientRect();
      const tr = track.getBoundingClientRect();
      const start = sign > 0 ? r.left - tr.left : tr.right - r.right;
      const lead = coarse ? 0 : markPx;
      const t = clampTravel(stopTarget(start, r.width, viewport, lead, 0), 0, max);
      if (coarse) return t;
      return clampTravel(cleanStop(t, t - 0.4 * lead, t + 0.4 * lead, viewport, blocks), 0, max);
    };

    /** A link's travel: one eased move to `to` (logical px), then `done`. */
    const travelTo = (to: number, done?: () => void) => {
      stopTween();
      const dest = clampTravel(to, 0, max);
      target = dest;
      const from = pos();
      const seconds = prefersReducedMotion() ? 0 : travelDuration(dest - from, viewport);
      if (!seconds) {
        snapOff(true);
        put(toPhysical(dest, sign));
        snapOff(false);
        update();
        done?.();
        return;
      }
      proxy.pos = from;
      travelling = true;
      snapOff(true);
      tape.dataset.moving = '';
      tween = gsap.to(proxy, {
        pos: dest,
        duration: seconds,
        ease: 'power3.inOut',
        overwrite: true,
        onUpdate: () => {
          put(toPhysical(proxy.pos, sign));
        },
        onComplete: () => {
          tween = null;
          travelling = false;
          delete tape.dataset.moving;
          snapOff(false);
          update();
          done?.();
        },
      });
    };

    controls.current = {
      forward: () => stepTo('next'),
      back: () => stepTo('previous'),
      travel: ({ chapter: id, hash }, done) => {
        const c = chapters.find((ch) => ch.id === id);
        if (!c) return false;
        const named = hash ? document.getElementById(hashId(hash)) : null;
        travelTo(named && c.el.contains(named) ? targetOf(named) : chapterTarget(c, max), done);
        return true;
      },
      travelling: () => travelling,
      chapterNow: () => chapterOf(pos())?.id ?? '',
      position: () => scroller.scrollLeft,
      jump: (left) => {
        stopTween();
        put(toPhysical(clampTravel(toLogical(left, sign), 0, max), sign));
        target = pos();
        update();
      },
      to: (at, instant) => {
        if (!instant) return go(at);
        stopTween();
        put(toPhysical(clampTravel(at, 0, max), sign));
        target = pos();
      },
      step: (kind) => stepTo(kind),
      nearest: (at) => {
        rests ??= forwardRests();
        return rests.length ? nearestStop(rests, clampTravel(at, 0, max)) : clampTravel(at, 0, max);
      },
      valueAt: (offset) => {
        const m = pos() + offset;
        const ch = chapters.length ? chapters[chapterAt(entries, m)] : undefined;
        const read = ch ? registry?.get(ch.id)?.axis.readout : readoutRef.current;
        return readoutAt(panels, m, read, liveStacks(), offset);
      },
    };

    // Live first: the stylesheet pins stacks only on a live tape, and measure() reads the pin from the frame.
    tape.dataset.live = '';
    measure();
    // An address like /rmh-capital/deals#nvidiamd lands with that ticket at the marker. A malformed fragment (a
    // stray %) is read as it stands instead of throwing.
    // Stacks are already measured, so the run positions are final. Then: a #hash names the place; else the place
    // this history entry was left at (Back), re-applied now that the runs exist (the router's own restore ran before
    // they did, and the browser clamped it); else the chapter the tape opens at.
    const hash = hashId(window.location.hash);
    const named = hash ? document.getElementById(hash) : null;
    const opening = registry?.initial ? chapters.find((c) => c.id === registry.initial) : undefined;
    if (named && track.contains(named)) put(toPhysical(targetOf(named), sign));
    else if (restoreRef.current !== undefined) {
      put(toPhysical(clampTravel(toLogical(restoreRef.current, sign), 0, max), sign));
    } else if (opening) {
      put(toPhysical(chapterTarget(opening, max), sign));
      hold = opening.id;
    } else wrote = scroller.scrollLeft;
    target = pos();
    update();
    // Entrances only from now on: what the server HTML already showed stays put.
    tape.setAttribute('data-rc-entrance', '');

    const ro = new ResizeObserver(() => {
      measure();
      observeCols();
      if (!tween) target = pos();
      update();
    });
    ro.observe(scroller);
    ro.observe(track);
    // A stack's column can change height (fonts, images, a language) without the track changing size.
    const observeCols = () => {
      for (const s of stacks) if (s.col) ro.observe(s.col);
    };
    observeCols();
    // The company arc and `.rc-draw` drawings play once, timed, when 30% of them is in view (styles/motion.css).
    const io =
      typeof IntersectionObserver === 'function'
        ? new IntersectionObserver(
            (entries) => {
              for (const en of entries)
                if (en.isIntersecting) {
                  en.target.setAttribute('data-rc-seen', '');
                  io?.unobserve(en.target);
                }
            },
            { root: scroller, threshold: 0.3 },
          )
        : null;
    // `data-rc-watch="edge"`: seen as soon as any part of it is in view. A ruler a decade wide or a ticket's pin can
    // rest with less than 30% of its box on the screen, and would then stay unseen (its ticks or staff hidden) for as
    // long as the reader stays there.
    const edge =
      typeof IntersectionObserver === 'function'
        ? new IntersectionObserver(
            (entries) => {
              for (const en of entries)
                if (en.isIntersecting) {
                  en.target.setAttribute('data-rc-seen', '');
                  edge?.unobserve(en.target);
                }
            },
            { root: scroller, threshold: 0 },
          )
        : null;
    if (io)
      for (const el of track.querySelectorAll('.rc-draw, [data-rc-watch]'))
        (el.getAttribute('data-rc-watch') === 'edge' && edge ? edge : io).observe(el);
    // The writing direction can change without a resize (a language switch): re-measure, positions are logical.
    const mo = new MutationObserver(() => {
      measure();
      update();
    });
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ['dir'] });
    // A page may change which panels are stops (the Insights filter), or an article its column pitch, after mount:
    // re-measure when either really changes.
    const stopMo = new MutationObserver((records) => {
      const changed = records.some(
        (r) => r.attributeName && r.target instanceof Element && r.target.getAttribute(r.attributeName) !== r.oldValue,
      );
      if (!changed) return;
      measure();
      update();
    });
    stopMo.observe(track, {
      subtree: true,
      attributes: true,
      attributeOldValue: true,
      attributeFilter: ['data-stop', 'data-rc-rest', 'data-rc-pitch'],
    });
    let alive = true;
    void document.fonts?.ready.then(() => {
      if (!alive) return;
      measure();
      update();
    });

    scroller.addEventListener('scroll', onScroll, { passive: true });
    scroller.addEventListener('pointerdown', stopTween, { passive: true });
    scroller.addEventListener('touchstart', stopTween, { passive: true });
    track.addEventListener('focusin', onFocusIn);
    track.addEventListener('click', onClick);
    root.addEventListener('wheel', onWheel, { passive: false });
    document.addEventListener('keydown', onKey);
    return () => {
      alive = false;
      stopTween();
      for (const el of nativeListened) el.removeEventListener('scroll', onNativeScroll);
      nativeListened.clear();
      ro.disconnect();
      io?.disconnect();
      edge?.disconnect();
      mo.disconnect();
      stopMo.disconnect();
      scroller.removeEventListener('scroll', onScroll);
      scroller.removeEventListener('pointerdown', stopTween);
      scroller.removeEventListener('touchstart', stopTween);
      track.removeEventListener('focusin', onFocusIn);
      track.removeEventListener('click', onClick);
      root.removeEventListener('wheel', onWheel);
      clearIdle();
      document.removeEventListener('keydown', onKey);
      delete tape.dataset.live;
      tape.removeAttribute('data-rc-entrance');
      tape.removeAttribute('data-rc-pinned');
      tape.removeAttribute('data-rc-end');
      labelTween?.kill();
      tapeStore.reset();
      controls.current = null;
    };
    // Mounted once: the registry and the restored place are read on mount only.
  }, []);

  return { tapeRef, controls };
}
