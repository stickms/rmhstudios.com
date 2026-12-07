import type { RefObject } from 'react';
import { gsap } from './gsap';
import { MAGNET_LABEL_EXTRA, magneticOffset } from './magnetic-math';
import { hasFinePointer, prefersReducedMotion } from './prefers';
import { useGsapScope } from './useGsapScope';

type Setter = (value: number) => unknown;

interface Entry {
  el: HTMLElement;
  label: HTMLElement | null;
  /** Current translation, so the layout box can be recovered from the transformed one. */
  x: number;
  y: number;
  set: { x: Setter; y: Setter; lx: Setter; ly: Setter } | null;
}

/*
 * One shared document listener for every magnetic element: it exists only while
 * at least one is mounted, does a few rect reads per pointermove (there are
 * only a handful of CTAs), and nothing runs while the pointer is still.
 */
const registry = new Set<Entry>();

function release(entry: Entry): void {
  if (!entry.set) return;
  entry.set = null;
  entry.x = 0;
  entry.y = 0;
  const targets = entry.label ? [entry.el, entry.label] : [entry.el];
  gsap.to(targets, { x: 0, y: 0, duration: 1, ease: 'elastic.out(1, 0.5)', overwrite: true });
}

function onMove(event: PointerEvent): void {
  if (event.pointerType === 'touch') return;
  for (const entry of registry) {
    const r = entry.el.getBoundingClientRect();
    if (r.width === 0) continue; // display: none at this width
    // The rect follows the transform in flight, which lags the target: subtract what is actually applied.
    const cx = Number(gsap.getProperty(entry.el, 'x')) || 0;
    const cy = Number(gsap.getProperty(entry.el, 'y')) || 0;
    const box = { left: r.left - cx, top: r.top - cy, width: r.width, height: r.height };
    const off = magneticOffset(box, event.clientX, event.clientY);
    if (!off) {
      release(entry);
      continue;
    }
    if (!entry.set) {
      const opts = { duration: 0.45, ease: 'power3.out' };
      const label = entry.label;
      const noop: Setter = () => undefined;
      entry.set = {
        x: gsap.quickTo(entry.el, 'x', opts) as Setter,
        y: gsap.quickTo(entry.el, 'y', opts) as Setter,
        lx: label ? (gsap.quickTo(label, 'x', opts) as Setter) : noop,
        ly: label ? (gsap.quickTo(label, 'y', opts) as Setter) : noop,
      };
    }
    entry.x = off.x;
    entry.y = off.y;
    entry.set.x(off.x);
    entry.set.y(off.y);
    entry.set.lx(off.x * MAGNET_LABEL_EXTRA);
    entry.set.ly(off.y * MAGNET_LABEL_EXTRA);
  }
}

function onLeaveDocument(): void {
  for (const entry of registry) release(entry);
}

function register(entry: Entry): () => void {
  if (registry.size === 0) {
    document.addEventListener('pointermove', onMove, { passive: true });
    document.documentElement.addEventListener('pointerleave', onLeaveDocument);
  }
  registry.add(entry);
  return () => {
    registry.delete(entry);
    if (registry.size === 0) {
      document.removeEventListener('pointermove', onMove);
      document.documentElement.removeEventListener('pointerleave', onLeaveDocument);
    }
  };
}

/**
 * Ref for a link or button that leans toward a nearby fine pointer. The box
 * moves up to 10px / 8px, and an inner `.cta-label` moves 40% further. Does
 * nothing on the server, under reduced motion or on touch.
 */
export function useMagnetic<T extends HTMLElement = HTMLAnchorElement>(): RefObject<T | null> {
  const ref: RefObject<T | null> = useGsapScope<T>(({ reduced }) => {
    const el = ref.current;
    if (!el || reduced || prefersReducedMotion() || !hasFinePointer()) return;
    const entry: Entry = { el, label: el.querySelector<HTMLElement>('.cta-label'), x: 0, y: 0, set: null };
    const unregister = register(entry);
    return () => {
      unregister();
      gsap.set(entry.label ? [el, entry.label] : [el], { clearProps: 'transform' });
    };
  });
  return ref;
}
