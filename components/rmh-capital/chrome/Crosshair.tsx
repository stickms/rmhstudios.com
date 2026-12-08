/**
 * The crosshair: on a fine pointer, a hairline follows the pointer across the tape and a small flag on the axis
 * reads the value under it, as the rail's flag reads the value at the marker: "$3.2 million" over Deals, a year over
 * History, a longitude over Contact; on a page whose x is not a quantity, the name of the panel under the pointer
 * (`controls.valueAt`, the same arithmetic as the readout). Keyboard focus on something in the tape shows the same
 * value at its start.
 *
 * One write per pointer event and per tape update (a transform, the text only when it changes); no frame loop and
 * no motion, so it stays under reduced motion and Still. It never takes the pointer (`pointer-events: none`), and its
 * flag sits in the foot band under the panels' content, above the axis. Hidden on coarse pointers and while nothing
 * is pointed at. Decorative to assistive tech: the minimap's slider carries the readout.
 */
import { useEffect, useRef } from 'react';
import type { RefObject } from 'react';
import { tapeStore } from '../tape/store';
import type { TapeControls } from '../tape/useTape';

const FINE = '(pointer: fine)';
/** Past this many px from the screen's inline end the flag turns to the other side of the hairline. */
const FLIP = 220;

export function Crosshair({ controls }: { controls: RefObject<TapeControls | null> }) {
  const ref = useRef<HTMLDivElement>(null);
  const flag = useRef<HTMLSpanElement>(null);

  useEffect(() => {
    const el = ref.current;
    const label = flag.current;
    const tape = el?.parentElement;
    const scroller = tape?.querySelector<HTMLElement>('[data-rc-scroller]');
    if (!el || !label || !tape || !scroller || typeof window.matchMedia !== 'function') return;
    const fine = window.matchMedia(FINE);
    /** What the hairline follows: a pointer's x on screen, or a focused element; null when hidden. */
    let pointerX: number | null = null;
    let focused: HTMLElement | null = null;
    let shown = false;
    let text = '';
    let flip = false;

    const hide = () => {
      if (!shown) return;
      shown = false;
      el.removeAttribute('data-on');
    };

    /** Puts the hairline at `x` (px from the scroller's left edge, physical) and reads the value there. */
    const show = (x: number) => {
      const sr = scroller.getBoundingClientRect();
      const rtl = getComputedStyle(scroller).direction === 'rtl';
      const offset = rtl ? sr.width - x : x;
      if (x < 0 || x > sr.width) return hide();
      const v = controls.current?.valueAt(offset) ?? '';
      if (!v) return hide();
      el.style.transform = `translateX(${Math.round(x)}px)`;
      if (v !== text) label.textContent = text = v;
      const nf = rtl ? x < FLIP : x > sr.width - FLIP;
      if (nf !== flip) el.toggleAttribute('data-flip', (flip = nf));
      if (!shown) {
        shown = true;
        el.setAttribute('data-on', '');
      }
    };

    const fromFocus = () => {
      if (!focused || !focused.isConnected) return hide();
      const r = focused.getBoundingClientRect();
      const sr = scroller.getBoundingClientRect();
      const rtl = getComputedStyle(scroller).direction === 'rtl';
      show(rtl ? r.right - sr.left : r.left - sr.left);
    };

    const onMove = (e: PointerEvent) => {
      if (e.pointerType === 'touch' || !fine.matches) return hide();
      focused = null;
      pointerX = e.clientX;
      show(e.clientX - scroller.getBoundingClientRect().left);
    };
    const onLeave = () => {
      pointerX = null;
      if (!focused) hide();
    };
    const onFocusIn = (e: FocusEvent) => {
      const t = e.target instanceof HTMLElement ? e.target : null;
      if (!t || !fine.matches) return;
      let keyboard = true;
      try {
        keyboard = t.matches(':focus-visible');
      } catch {
        // No :focus-visible: count it as the keyboard's.
      }
      if (!keyboard) return;
      focused = t;
      pointerX = null;
      fromFocus();
    };
    const onFocusOut = () => {
      focused = null;
      if (pointerX === null) hide();
    };
    // The tape moves under a still pointer (the wheel) or a focused element (its reveal): read again.
    const unsubscribe = tapeStore.subscribe(() => {
      if (focused) fromFocus();
      else if (pointerX !== null) show(pointerX - scroller.getBoundingClientRect().left);
    });

    scroller.addEventListener('pointermove', onMove, { passive: true });
    scroller.addEventListener('pointerleave', onLeave, { passive: true });
    scroller.addEventListener('focusin', onFocusIn);
    scroller.addEventListener('focusout', onFocusOut);
    return () => {
      unsubscribe();
      scroller.removeEventListener('pointermove', onMove);
      scroller.removeEventListener('pointerleave', onLeave);
      scroller.removeEventListener('focusin', onFocusIn);
      scroller.removeEventListener('focusout', onFocusOut);
    };
  }, [controls]);

  return (
    <div ref={ref} className="rc-cross" aria-hidden="true">
      <span ref={flag} className="rc-cross-flag rc-t-axis" />
    </div>
  );
}
