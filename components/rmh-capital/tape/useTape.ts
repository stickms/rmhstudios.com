/**
 * The tape's behaviour. The document never scrolls; the tape's scroller does, sideways, and this hook makes every
 * ordinary input move it:
 *
 * - a vertical wheel (that nothing inside can take) moves it by the wheel's delta, eased by one GSAP tween;
 *   horizontal wheels, trackpad swipes, touch and the scrollbar stay with the browser;
 * - arrows step 160px, PageDown/Space and PageUp/Shift+Space go to the next and previous stop, Home and End to the
 *   ends (mirrored under RTL; never inside a field, a dialog or with a modifier). The keys are heard on the
 *   document, so they work from a fresh load, after a click on blank space and after a client-side navigation,
 *   when focus is on `<body>`. Stop moves, like the rail's Back and Forward, go at most `pageReach` (80% of the
 *   screen), so a panel wider than the screen is never skipped;
 * - keyboard focus that lands on something clipped at either side of the screen brings it into view, with a margin;
 * - a panel whose content is taller than the screen is marked `data-rc-tall`; on a short screen (a phone on its
 *   side, 200% zoom) styles/core.css lets it scroll down. The wheel scrolls it first and the up and down arrows
 *   scroll the panel under the marker; both move the tape again once the panel is at its end;
 * - on every native `scroll` (passive; no frame loop anywhere) it writes the rail: the readout under the marker,
 *   the stop count, the Back/Forward state and `--rc-progress` (on the rail, so a scroll restyles only the rail),
 *   and hides the tick label that sits under the readout's flag;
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
 * - every update writes `tapeStore` (tape/store.ts) for the ink, scenes, minimap and crosshair; unmount resets it;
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
  ITEM_LEAD,
  canScrollBy,
  chapterAt,
  chapterTarget,
  clampTravel,
  cleanEnd,
  dirSign,
  engineScrolled,
  hashId,
  keyMove,
  keyTarget,
  maxScroll,
  nextStop,
  pageReach,
  panelAt,
  panelUnder,
  previousStop,
  progress,
  readoutAt,
  revealBy,
  revealInStack,
  stackCurrent,
  stackProgress,
  itemStop,
  stopIndex,
  stopTarget,
  stopTargets,
  takesWheel,
  toLogical,
  toPhysical,
  travelDuration,
  wheelPixels,
} from './tape-math';
import type { ChapterMark, DirSign, PanelMark, StackMark } from './tape-math';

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
   * minimap, which then follows the pointer exactly).
   */
  to: (pos: number, instant?: boolean) => void;
  /** One stop on or back, or to an end, as the rail's buttons and the keys do (the minimap's keys). */
  step: (kind: 'next' | 'previous' | 'start' | 'end') => void;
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
/** Room kept between a focused element and a stack window's edges: past its 56px foot fade. */
const STACK_FOCUS_MARGIN = 72;
/** Tape px per px of column movement in a `column` or `scenes` stack: one wheel pixel moves the text one pixel. */
const STACK_K = 1;
/** Run per card in a `cards` stack: at least 480px, or half a screen. */
const CARD_RUN = (viewport: number) => Math.max(480, viewport * 0.5);
/** Reading blocks the reading-edge rule keeps whole at a stop's inline end. */
const READING_BLOCKS = ':is(p, h1, h2, h3, h4, li, blockquote, dd, dt, figure)';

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
  sp: number;
  current: number;
}

/** Whether something between `el` and `stop` can scroll vertically by `dy`. */
function innerScrolls(el: Element | null, stop: Element, dy: number): boolean {
  for (let n: Element | null = el; n && n !== stop; n = n.parentElement) {
    if (!(n instanceof HTMLElement)) continue;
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
    /** The tick labels hidden under the readout's flag. */
    let covered: HTMLElement[] = [];

    const pos = () => toLogical(scroller.scrollLeft, sign);
    const logicalStart = (r: DOMRect) => (sign > 0 ? r.left - trackRect.left : trackRect.right - r.right);

    /** The stacks in the track, in order. Rebuilt on every measure (cheap: a handful per page). */
    let stacks: StackRef[] = [];
    let endEl: HTMLElement | null = null;
    /** The chapters in the track, in order, and the same for the store (a new array only when one moves). */
    let chapters: ChapterRef[] = [];
    let chapterStates: ChapterState[] = [];
    /** Where the marker enters each chapter, for `chapterAt`. */
    let entries: ChapterMark[] = [];
    /** True while a link's travel is easing. */
    let travelling = false;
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
      wrote = scroller.scrollLeft;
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
        const winH = win?.clientHeight ?? 0;
        if (pinned && col && win) {
          if (cards) {
            run = items.length > 1 ? Math.round((items.length - 1) * CARD_RUN(viewport)) : 0;
            over = run;
          } else {
            over = Math.max(0, Math.round(col.offsetHeight - winH));
            run = Math.round(over * STACK_K);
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
          items: items.map((it, i) => {
            const xs = it.dataset.x;
            return {
              top: tops[i]!,
              tick: it.dataset.tick || undefined,
              x: xs !== undefined && xs !== '' && Number.isFinite(Number(xs)) ? Number(xs) : undefined,
            };
          }),
        };
        // The y-axis ticks sit where each item reaches the window's top.
        marks.forEach((m, i) => {
          const it = mark.items[i];
          if (!it || !(over > 0)) return;
          const f = Math.min(1, Math.max(0, (it.top - ITEM_LEAD) / over)).toFixed(4);
          if (m.style.getPropertyValue('--f') !== f) m.style.setProperty('--f', f);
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
          sp: old?.sp ?? -1,
          current: old?.current ?? -1,
        };
      });
      return changed;
    };

    const measure = () => {
      sign = dirSign(getComputedStyle(scroller).direction);
      viewport = scroller.clientWidth;
      const sr = scroller.getBoundingClientRect();
      if (markEl) {
        const mr = markEl.getBoundingClientRect();
        markPx = sign > 0 ? mr.left - sr.left : sr.right - mr.right;
      } else markPx = viewport * 0.3;
      // A run moves every later panel: keep the panel under the tape where it is on screen across the change.
      const before = pos();
      const anchorEl = before > 0 ? panelEls[panelAt(panels, before)] : undefined;
      const anchorOff = anchorEl && anchorEl.isConnected ? before - logicalStart(anchorEl.getBoundingClientRect()) : 0;
      const changed = readStacks();
      // Stacks first, then the panels: writing --rc-run changed every later panel's start.
      max = maxScroll(scroller.scrollWidth, viewport);
      trackRect = track.getBoundingClientRect();
      panelEls = Array.from(track.querySelectorAll<HTMLElement>('[data-rc-panel]'));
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
        };
      });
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
      // A panel taller than the screen; on a short screen the stylesheet lets it scroll down (styles/core.css).
      for (const el of panelEls) {
        if (stackIndex.has(el)) continue;
        const tall = el.scrollHeight > el.clientHeight + 2;
        if (tall !== el.hasAttribute('data-rc-tall')) el.toggleAttribute('data-rc-tall', tall);
      }
      // Reading blocks for the reading-edge rule: text columns narrower than half a screen, outside stacks.
      const blocks: [number, number][] = [];
      for (const el of track.querySelectorAll<HTMLElement>(READING_BLOCKS)) {
        if (el.closest('[data-rc-stack]')) continue;
        const r = el.getBoundingClientRect();
        if (r.width < 1 || r.width >= viewport / 2) continue;
        const a = logicalStart(r);
        blocks.push([a, a + r.width]);
      }
      // Touch snaps panels to the screen's edge (CSS), so its stops are the same places.
      const lead = matches(COARSE) ? 0 : markPx;
      stops = stopTargets(panels, viewport, lead, max, liveStacks(), (at, p) =>
        // Never pull a stop back so far that the marker falls before the panel's tick: the readout must name it.
        cleanEnd(at, viewport, blocks, markPx * 0.5, Math.max(0, p.anchor - lead)),
      );
      tones = panelEls.map(groundOf);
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
      } else if (changed && anchorEl && anchorEl.isConnected && before > 0) {
        const to = clampTravel(logicalStart(anchorEl.getBoundingClientRect()) + anchorOff, 0, max);
        if (Math.abs(to - pos()) > 1) {
          stopTween();
          put(toPhysical(to, sign));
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

    /** Hides the tick labels the flag sits beside or on: the readout already says them. */
    const uncover = (i: number) => {
      const next: HTMLElement[] = [];
      if (out && out.textContent && i >= 0) {
        const fr = out.getBoundingClientRect();
        for (const k of [i, i + 1]) {
          const tick = panelEls[k]?.querySelector<HTMLElement>(':scope > .rc-tick, :scope > .rc-stack-frame > .rc-tick');
          if (!tick) continue;
          const tr = tick.getBoundingClientRect();
          if (tr.width && tr.right > fr.left - 8 && tr.left < fr.right + 8) next.push(tick);
        }
      }
      for (const el of covered) if (!next.includes(el)) el.removeAttribute('data-rc-covered');
      for (const el of next) if (!el.hasAttribute('data-rc-covered')) el.setAttribute('data-rc-covered', '');
      covered = next;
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
    const updateStack = (s: StackRef, p: number): StackState => {
      const m = s.mark;
      if (!(m.run > 0)) {
        // A stack whose column fits its window has no run and never scrolls its items into view one by one, so its
        // items are all seen at once (the entrance styles hide an item until it is marked seen).
        for (const it of s.items) if (!it.hasAttribute('data-rc-seen')) it.setAttribute('data-rc-seen', '');
        if (s.current !== -1) {
          for (const it of s.items) it.removeAttribute('data-rc-current');
          for (const a of s.links) a.removeAttribute('aria-current');
          s.el.removeAttribute('data-rc-current');
          s.current = -1;
        }
        return { p: 0, current: 0, pinned: false };
      }
      const sp = stackProgress(p, m);
      // Written on the stack alone, and only when it changes: every other stack stays at 0 or 1 once written.
      if (Math.abs(sp - s.sp) > 0.0001) {
        s.el.style.setProperty('--rc-sp', sp.toFixed(4));
        s.sp = sp;
      }
      const cur = stackCurrent(m, p);
      if (cur !== s.current) {
        s.items.forEach((it, i) => it.toggleAttribute('data-rc-current', i === cur));
        s.links.forEach((a, i) => {
          if (i === cur) a.setAttribute('aria-current', 'step');
          else a.removeAttribute('aria-current');
        });
        s.el.setAttribute('data-rc-current', String(cur));
        s.current = cur;
      }
      // Seen: any part inside the window while the frame is on screen. Seen stays seen.
      const onScreen = p > m.start - viewport && p < m.start + m.run + viewport;
      if (onScreen) {
        const shown = sp * m.over;
        s.items.forEach((it, i) => {
          if (it.hasAttribute('data-rc-seen')) return;
          const top = m.cards ? (i === cur ? 0 : Infinity) : m.items[i]!.top - shown;
          if (top < m.win - 8 && top + it.offsetHeight > 0) it.setAttribute('data-rc-seen', '');
        });
      }
      return { p: sp, current: cur, pinned: sp > 0.0005 && sp < 0.9995 };
    };

    const update = () => {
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
      const text = readoutAt(panels, m, read, live, markPx);
      if (out && text && out.textContent !== text) out.textContent = text;
      const prog = progress(p, max);
      rail?.style.setProperty('--rc-progress', prog.toFixed(4));
      // The bars take the ground under the middle of the screen: they turn deep once the deep ground fills half of it.
      const ground = tones[panelUnder(panels, p + viewport / 2)] === 'deep' ? 'deep' : 'paper';
      if (ground !== lastGround) {
        lastGround = ground;
        if (rail && rail.dataset.rcGround !== ground) rail.dataset.rcGround = ground;
      }
      const at = stopIndex(stops, p);
      const c = stops.length ? countRef.current(at, stops.length) : '';
      if (countEl && c && countEl.textContent !== c) countEl.textContent = c;
      setFlag(backEl, p <= 1);
      setFlag(fwdEl, p >= max - 1);
      uncover(panelAt(panels, m));

      const states: Record<string, StackState> = {};
      let pinnedStack: StackRef | undefined;
      for (let i = 0; i < stacks.length; i += 1) {
        const s = stacks[i]!;
        const st = updateStack(s, p);
        states[s.id || `stack-${i}`] = st;
        if (st.pinned) pinnedStack = s;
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
        stopCount: stops.length,
        ground,
      });
    };

    const stopTween = () => {
      hold = null;
      tween?.kill();
      tween = null;
      travelling = false;
      delete tape.dataset.moving;
    };

    const go = (to: number) => {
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
      if (hold && !engineScrolled(scroller.scrollLeft, wrote)) hold = null;
      if (!tween) target = pos();
      update();
    };

    const onWheel = (e: WheelEvent) => {
      if (e.defaultPrevented || e.ctrlKey) return;
      const el = e.target instanceof Element ? e.target : null;
      if (el?.closest('[role="dialog"]')) return;
      const dy = wheelPixels(e.deltaY, e.deltaMode, viewport);
      const dx = wheelPixels(e.deltaX, e.deltaMode, viewport);
      if (!takesWheel({ deltaX: dx, deltaY: dy, ctrlKey: e.ctrlKey }, innerScrolls(el, root, dy))) {
        if (Math.abs(dx) > Math.abs(dy)) stopTween();
        return;
      }
      if (max <= 0) return;
      e.preventDefault();
      go(base() + dy);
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
        if (panelScrolls(panel, dy)) {
          e.preventDefault();
          panel.scrollBy({ top: dy, behavior: prefersReducedMotion() ? 'auto' : 'smooth' });
          return;
        }
      }
      const move = keyMove(e.key, e.shiftKey, sign);
      if (!move || max <= 0) return;
      e.preventDefault();
      go(keyTarget(move, base(), stops, max, pageReach(viewport)));
    };

    // Keyboard focus that lands on something clipped at a side of the screen (or under the foot of a tall panel)
    // brings it into view. Pointer focus is left alone, so a click never moves the page under the pointer.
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
      // Inside a pinned stack's column: move the run so the element shows in the window. The window and the track
      // clip rather than scroll, so the browser's own focus scroll cannot desync the column.
      const sref = stacks.find((s) => s.col?.contains(el));
      if (sref && sref.mark.run > 0 && sref.col) {
        // Cards share one place: go to the card that holds the focus.
        if (sref.cards) {
          const i = sref.items.findIndex((it) => it.contains(el));
          if (i >= 0) go(itemStop(sref.mark, i));
          return;
        }
        const cr = sref.col.getBoundingClientRect();
        const r = el.getBoundingClientRect();
        // Clear of the window's soft edges (28px top, 56px foot).
        go(revealInStack(r.top - cr.top, r.bottom - cr.top, sref.mark, pos(), STACK_FOCUS_MARGIN));
        return;
      }
      const panel = el.closest<HTMLElement>('[data-rc-panel]');
      if (panel && (panelScrolls(panel, 1) || panelScrolls(panel, -1))) {
        const pr = panel.getBoundingClientRect();
        const r = el.getBoundingClientRect();
        const foot = parseFloat(getComputedStyle(panel).paddingBlockEnd) || 0;
        if (r.bottom > pr.bottom - foot) panel.scrollTop += r.bottom - (pr.bottom - foot) + 8;
        else if (r.top < pr.top) panel.scrollTop -= pr.top - r.top + 8;
      }
      const r = el.getBoundingClientRect();
      const sr = scroller.getBoundingClientRect();
      const start = sign > 0 ? r.left - sr.left : sr.right - r.right;
      const d = revealBy(start, start + r.width, viewport, FOCUS_MARGIN);
      // Measured from where the tape is now, not where a running move is heading: the rect is where it is now. A
      // running move is retargeted even when the element is already in view, or it would carry focus off screen.
      if (tween || Math.abs(d) > 1) go(pos() + d);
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
        go(sref.mark.start);
        const top = item.offsetTop - (sref.el.querySelector<HTMLElement>('.rc-stack-aside')?.offsetHeight ?? 0);
        sref.el.scrollTo({ top: Math.max(0, top), behavior: prefersReducedMotion() ? 'auto' : 'smooth' });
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
      // Against the track as it is now: it has moved with the tape since it was measured.
      const r = named.getBoundingClientRect();
      const tr = track.getBoundingClientRect();
      const start = sign > 0 ? r.left - tr.left : tr.right - r.right;
      const lead = matches(COARSE) ? 0 : markPx;
      return clampTravel(stopTarget(start, r.width, viewport, lead, 0), 0, max);
    };

    /** A link's travel: one eased move to `to` (logical px), then `done`. */
    const travelTo = (to: number, done?: () => void) => {
      stopTween();
      const dest = clampTravel(to, 0, max);
      target = dest;
      const from = pos();
      const seconds = prefersReducedMotion() ? 0 : travelDuration(dest - from, viewport);
      if (!seconds) {
        put(toPhysical(dest, sign));
        update();
        done?.();
        return;
      }
      proxy.pos = from;
      travelling = true;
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
          update();
          done?.();
        },
      });
    };

    controls.current = {
      forward: () => go(nextStop(stops, base(), max, pageReach(viewport))),
      back: () => go(previousStop(stops, base(), pageReach(viewport))),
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
      step: (kind) => {
        if (max <= 0) return;
        go(keyTarget({ kind }, base(), stops, max, pageReach(viewport)));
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
    if (io) for (const el of track.querySelectorAll('.rc-arc-svg, .rc-draw')) io.observe(el);
    // The writing direction can change without a resize (a language switch): re-measure, positions are logical.
    const mo = new MutationObserver(() => {
      measure();
      update();
    });
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ['dir'] });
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
      ro.disconnect();
      io?.disconnect();
      mo.disconnect();
      scroller.removeEventListener('scroll', onScroll);
      scroller.removeEventListener('pointerdown', stopTween);
      scroller.removeEventListener('touchstart', stopTween);
      track.removeEventListener('focusin', onFocusIn);
      track.removeEventListener('click', onClick);
      root.removeEventListener('wheel', onWheel);
      document.removeEventListener('keydown', onKey);
      for (const el of covered) el.removeAttribute('data-rc-covered');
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
