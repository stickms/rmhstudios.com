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
 * - on mount, a `#hash` that names something in the track is scrolled to the marker.
 *
 * Under reduced motion every move is instant. The server HTML already carries the first readout, so nothing
 * changes on hydration unless the reader has moved.
 */
import { useEffect, useRef } from 'react';
import { gsap } from './gsap';
import { matches, prefersReducedMotion } from './prefers';
import {
  canScrollBy,
  clampTravel,
  dirSign,
  hashId,
  keyMove,
  keyTarget,
  maxScroll,
  nextStop,
  pageReach,
  panelAt,
  previousStop,
  progress,
  readoutAt,
  revealBy,
  stopIndex,
  stopTarget,
  stopTargets,
  takesWheel,
  toLogical,
  toPhysical,
  wheelPixels,
} from './tape-math';
import type { DirSign, PanelMark } from './tape-math';

export interface UseTapeOptions {
  /** Prints the axis value at the marker for panels that carry an `x`. */
  readout?: (x: number) => string;
  /** Formats the stop count ("3 / 11"); an empty string leaves the count blank. */
  count: (n: number, total: number) => string;
}

export interface TapeControls {
  forward: () => void;
  back: () => void;
}

const FIELD = 'input, textarea, select, [contenteditable=""], [contenteditable="true"], [role="dialog"]';
/** Widgets that own their arrow keys. */
const ARROW_OWNERS = '[role="tablist"], [role="listbox"], [role="radiogroup"], [role="slider"], [role="menu"], [role="grid"]';
const COARSE = '(pointer: coarse)';
/** How far an up or down arrow scrolls a tall panel. */
const PANEL_STEP = 64;
/** Room kept between a focused element and the screen's sides. */
const FOCUS_MARGIN = 32;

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

export function useTape({ readout, count }: UseTapeOptions) {
  const tapeRef = useRef<HTMLDivElement>(null);
  const controls = useRef<TapeControls | null>(null);
  const readoutRef = useRef(readout);
  const countRef = useRef(count);
  readoutRef.current = readout;
  countRef.current = count;

  useEffect(() => {
    const tape = tapeRef.current;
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

    const measure = () => {
      sign = dirSign(getComputedStyle(scroller).direction);
      viewport = scroller.clientWidth;
      max = maxScroll(scroller.scrollWidth, viewport);
      trackRect = track.getBoundingClientRect();
      const sr = scroller.getBoundingClientRect();
      if (markEl) {
        const mr = markEl.getBoundingClientRect();
        markPx = sign > 0 ? mr.left - sr.left : sr.right - mr.right;
      } else markPx = viewport * 0.3;
      panelEls = Array.from(track.querySelectorAll<HTMLElement>('[data-rc-panel]'));
      panels = panelEls.map((el) => {
        const r = el.getBoundingClientRect();
        const start = logicalStart(r);
        const pad = parseFloat(getComputedStyle(el).paddingInlineStart) || 0;
        const xs = el.dataset.x;
        return {
          start,
          anchor: start + pad,
          width: r.width,
          tick: el.dataset.tick || undefined,
          x: xs !== undefined && xs !== '' && Number.isFinite(Number(xs)) ? Number(xs) : undefined,
          stop: el.dataset.stop === '1',
        };
      });
      // A panel taller than the screen; on a short screen the stylesheet lets it scroll down (styles/core.css).
      for (const el of panelEls) {
        const tall = el.scrollHeight > el.clientHeight + 2;
        if (tall !== el.hasAttribute('data-rc-tall')) el.toggleAttribute('data-rc-tall', tall);
      }
      // Touch snaps panels to the screen's edge (CSS), so its stops are the same places.
      stops = stopTargets(panels, viewport, matches(COARSE) ? 0 : markPx, max);
    };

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
          const tick = panelEls[k]?.querySelector<HTMLElement>(':scope > .rc-tick');
          if (!tick) continue;
          const tr = tick.getBoundingClientRect();
          if (tr.width && tr.right > fr.left - 8 && tr.left < fr.right + 8) next.push(tick);
        }
      }
      for (const el of covered) if (!next.includes(el)) el.removeAttribute('data-rc-covered');
      for (const el of next) if (!el.hasAttribute('data-rc-covered')) el.setAttribute('data-rc-covered', '');
      covered = next;
    };

    const update = () => {
      const p = pos();
      const m = p + markPx;
      const text = readoutAt(panels, m, readoutRef.current);
      if (out && text && out.textContent !== text) out.textContent = text;
      rail?.style.setProperty('--rc-progress', progress(p, max).toFixed(4));
      const c = stops.length ? countRef.current(stopIndex(stops, p), stops.length) : '';
      if (countEl && c && countEl.textContent !== c) countEl.textContent = c;
      setFlag(backEl, p <= 1);
      setFlag(fwdEl, p >= max - 1);
      uncover(panelAt(panels, m));
    };

    const stopTween = () => {
      tween?.kill();
      tween = null;
      delete tape.dataset.moving;
    };

    const go = (to: number) => {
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
        scroller.scrollLeft = toPhysical(target, sign);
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
          scroller.scrollLeft = toPhysical(proxy.pos, sign);
        },
        onComplete: () => {
          tween = null;
          delete tape.dataset.moving;
        },
      });
    };

    const base = () => (tween ? target : pos());

    const onScroll = () => {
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
      if (!el || !track.contains(el)) return;
      let keyboard = true;
      try {
        keyboard = el.matches(':focus-visible');
      } catch {
        // An engine without :focus-visible: treat every focus as the keyboard's.
      }
      if (!keyboard) return;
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

    controls.current = {
      forward: () => go(nextStop(stops, base(), max, pageReach(viewport))),
      back: () => go(previousStop(stops, base(), pageReach(viewport))),
    };

    measure();
    // An address like /rmh-capital/deals#nvidiamd lands with that ticket at the marker. A malformed fragment (a
    // stray %) is read as it stands instead of throwing.
    const hash = hashId(window.location.hash);
    const named = hash ? document.getElementById(hash) : null;
    if (named && track.contains(named)) {
      const r = named.getBoundingClientRect();
      const lead = matches(COARSE) ? 0 : markPx;
      scroller.scrollLeft = toPhysical(
        clampTravel(stopTarget(logicalStart(r), r.width, viewport, lead, 0), 0, max),
        sign,
      );
    }
    target = pos();
    update();
    tape.dataset.live = '';

    const ro = new ResizeObserver(() => {
      measure();
      if (!tween) target = pos();
      update();
    });
    ro.observe(scroller);
    ro.observe(track);
    let alive = true;
    void document.fonts?.ready.then(() => {
      if (!alive) return;
      measure();
      update();
    });

    scroller.addEventListener('scroll', onScroll, { passive: true });
    scroller.addEventListener('pointerdown', stopTween, { passive: true });
    track.addEventListener('focusin', onFocusIn);
    root.addEventListener('wheel', onWheel, { passive: false });
    document.addEventListener('keydown', onKey);
    return () => {
      alive = false;
      stopTween();
      ro.disconnect();
      scroller.removeEventListener('scroll', onScroll);
      scroller.removeEventListener('pointerdown', stopTween);
      track.removeEventListener('focusin', onFocusIn);
      root.removeEventListener('wheel', onWheel);
      document.removeEventListener('keydown', onKey);
      for (const el of covered) el.removeAttribute('data-rc-covered');
      delete tape.dataset.live;
      controls.current = null;
    };
  }, []);

  return { tapeRef, controls };
}
