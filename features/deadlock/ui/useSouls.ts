/**
 * Adds a canvas to `layer` (an empty element React renders and never fills, so the canvas is not React's to reconcile),
 * starts the souls worker (./souls.worker.ts) on
 * it and keeps it to the IDLE-WHEN-UNSEEN rule: it runs only while
 * the canvas is on screen, the tab is visible and focused, and motion is not Still or reduced. Without `Worker`,
 * `OffscreenCanvas` or `transferControlToOffscreen` nothing starts and no canvas is added; the lead is complete
 * without it. No frame is requested on the main thread: the worker keeps its own 30 Hz timer, and the page only posts
 * state changes and, at most every 33 ms, where the pointer is.
 */
import { useEffect, type RefObject } from 'react';
import { motionStill } from '@/lib/appearance/prefs';
import type { SoulsMessage } from './souls.worker';

const MAX_DPR = 1.5;
const POINTER_MS = 33;

function canRun(): boolean {
  return (
    typeof Worker !== 'undefined' &&
    typeof OffscreenCanvas !== 'undefined' &&
    typeof HTMLCanvasElement !== 'undefined' &&
    'transferControlToOffscreen' in HTMLCanvasElement.prototype
  );
}

export function useSouls(hostRef: RefObject<HTMLElement | null>, layerRef: RefObject<HTMLElement | null>): void {
  useEffect(() => {
    const host = hostRef.current;
    const layer = layerRef.current;
    if (!host || !layer || !canRun()) return;
    // Made here, not rendered: a canvas handed to a worker cannot be handed over again, and each run of this effect
    // (React runs it twice in development) needs its own.
    const canvas = document.createElement('canvas');
    layer.append(canvas);

    const reduced = window.matchMedia('(prefers-reduced-motion: reduce)');
    let worker: Worker | null = null;
    let seen = false;
    let running = false;
    let lastPointer = 0;

    const post = (message: SoulsMessage, transfer: Transferable[] = []) => worker?.postMessage(message, transfer);
    const dpr = () => Math.min(window.devicePixelRatio || 1, MAX_DPR);
    const quiet = () => motionStill() || reduced.matches;

    const start = () => {
      if (worker || quiet()) return;
      try {
        worker = new Worker(new URL('./souls.worker.ts', import.meta.url), { type: 'module', name: 'deadlock-souls' });
        const offscreen = canvas.transferControlToOffscreen();
        const colour = getComputedStyle(host).getPropertyValue('--dl-souls').trim() || '#70f8c1';
        post({ type: 'init', canvas: offscreen, w: canvas.clientWidth, h: canvas.clientHeight, dpr: dpr(), colour }, [
          offscreen,
        ]);
        layer.dataset.live = '';
      } catch {
        worker?.terminate();
        worker = null;
      }
    };

    const sync = () => {
      const want = seen && !document.hidden && document.hasFocus() && !quiet();
      if (want) start();
      if (want !== running && worker) {
        running = want;
        post({ type: 'run', on: want });
      }
      // Still or reduced: the motes leave with the motion, not frozen mid-air.
      canvas.style.visibility = quiet() ? 'hidden' : '';
    };

    const io = new IntersectionObserver(([entry]) => {
      seen = Boolean(entry?.isIntersecting);
      sync();
    });
    io.observe(canvas);

    const ro = new ResizeObserver(() => {
      post({ type: 'size', w: canvas.clientWidth, h: canvas.clientHeight, dpr: dpr() });
    });
    ro.observe(canvas);

    // The Still switch is an attribute on <html>; follow it while the page is open.
    const mo = new MutationObserver(sync);
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ['data-jelly-motion'] });

    const onMove = (e: PointerEvent) => {
      if (!running || e.pointerType === 'touch' || e.timeStamp - lastPointer < POINTER_MS) return;
      lastPointer = e.timeStamp;
      const box = canvas.getBoundingClientRect();
      post({ type: 'pointer', x: e.clientX - box.left, y: e.clientY - box.top });
    };
    const onLeave = () => post({ type: 'pointer-out' });

    document.addEventListener('visibilitychange', sync);
    window.addEventListener('focus', sync);
    window.addEventListener('blur', sync);
    reduced.addEventListener('change', sync);
    host.addEventListener('pointermove', onMove);
    host.addEventListener('pointerleave', onLeave);

    return () => {
      io.disconnect();
      ro.disconnect();
      mo.disconnect();
      document.removeEventListener('visibilitychange', sync);
      window.removeEventListener('focus', sync);
      window.removeEventListener('blur', sync);
      reduced.removeEventListener('change', sync);
      host.removeEventListener('pointermove', onMove);
      host.removeEventListener('pointerleave', onLeave);
      worker?.terminate();
      worker = null;
      canvas.remove();
      delete layer.dataset.live;
    };
  }, [hostRef, layerRef]);
}
