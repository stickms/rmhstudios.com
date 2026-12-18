/**
 * Hands the nav strip's boil to a worker (strip.worker.ts) where the browser can draw a canvas off the main thread.
 *
 * The page renders the strip as SVG on the server and on every tier. On the full tier, where `OffscreenCanvas` and
 * module workers exist, it adds two canvases laid out in the strip's user units, gives them to the worker, and shows
 * them in place of the SVG once the worker has drawn its first frame. If anything fails, the SVG and its main-thread
 * loop stay. The canvases carry `.rrx-strip-back` / `.rrx-strip-front`, so the back one peels on scroll as the SVG
 * path did (the `rrx-peel` scroll timeline, on the compositor).
 */
import { useEffect, useState, type RefObject } from 'react';
import { STRIP_BACK_H, STRIP_FRONT_H, STRIP_MARGIN, STRIP_W, type FromStrip, type ToStrip } from './strip-geometry';
import type { MotionTier } from './useLiveLoop';

/** The strip's viewBox height in user units (`0 -24 1200 104`). */
export const STRIP_VIEW_H = 104;

/** Whether this browser can draw the strip in a worker. */
export function stripWorkerSupported(): boolean {
  return (
    typeof Worker !== 'undefined' &&
    typeof OffscreenCanvas !== 'undefined' &&
    typeof HTMLCanvasElement !== 'undefined' &&
    'transferControlToOffscreen' in HTMLCanvasElement.prototype
  );
}

export interface StripWorkerRefs {
  box: RefObject<HTMLDivElement | null>;
  frame: RefObject<HTMLDivElement | null>;
  back: RefObject<HTMLCanvasElement | null>;
  front: RefObject<HTMLCanvasElement | null>;
  /** The SVG paths, read once for their computed fills. */
  backPath: RefObject<SVGPathElement | null>;
  frontPath: RefObject<SVGPathElement | null>;
}

/**
 * `use`: whether to try the worker (the full tier, in a browser that can). `live`: the worker has drawn, so the page
 * shows the canvases. `failed`: it could not start, so the page keeps its own loop.
 */
export function useStripWorker(tier: MotionTier, refs: StripWorkerRefs): { use: boolean; live: boolean } {
  const [supported, setSupported] = useState(false);
  const [failed, setFailed] = useState(false);
  const [live, setLive] = useState(false);
  const use = tier === 'full' && supported && !failed;

  useEffect(() => setSupported(stripWorkerSupported()), []);

  useEffect(() => {
    if (!use) {
      setLive(false);
      return;
    }
    const box = refs.box.current;
    const frame = refs.frame.current;
    const back = refs.back.current;
    const front = refs.front.current;
    if (!box || !frame || !back || !front) return;

    let worker: Worker;
    try {
      const offBack = back.transferControlToOffscreen();
      const offFront = front.transferControlToOffscreen();
      worker = new Worker(new URL('./strip.worker.ts', import.meta.url), { type: 'module', name: 'rr-strip' });
      const fill = (p: SVGPathElement | null, fallback: string) => (p ? getComputedStyle(p).fill : '') || fallback;
      const init: ToStrip = {
        type: 'init',
        back: offBack,
        front: offFront,
        backFill: fill(refs.backPath.current, '#ff1f8f'),
        frontFill: fill(refs.frontPath.current, '#d7ff1f'),
      };
      worker.postMessage(init, [offBack, offFront]);
    } catch {
      setFailed(true);
      return;
    }
    const post = (m: ToStrip) => worker.postMessage(m);
    worker.onmessage = (e: MessageEvent<FromStrip>) => {
      if (e.data.type === 'drawn') setLive(true);
    };
    worker.onerror = () => setFailed(true);

    // The frame is the viewBox: 1200 by 104 user units, scaled to the box as `preserveAspectRatio="none"` would.
    let lastKey = '';
    const resize = (w: number, h: number) => {
      if (!w || !h) return;
      const sx = w / STRIP_W;
      const sy = h / STRIP_VIEW_H;
      const dpr = Math.min(2, window.devicePixelRatio || 1);
      const px = (u: number, s: number) => Math.max(1, Math.round(u * s * dpr));
      const msg: ToStrip = {
        type: 'size',
        back: [px(STRIP_W + 2 * STRIP_MARGIN, sx), px(STRIP_BACK_H + 2 * STRIP_MARGIN, sy)],
        front: [px(STRIP_W + 2 * STRIP_MARGIN, sx), px(STRIP_FRONT_H + 2 * STRIP_MARGIN, sy)],
      };
      const key = `${msg.back}|${msg.front}`;
      frame.style.transform = `scale(${sx}, ${sy})`;
      if (key === lastKey) return;
      lastKey = key;
      post(msg);
    };
    const ro = new ResizeObserver((entries) => {
      const r = entries[entries.length - 1]?.contentRect;
      if (r) resize(r.width, r.height);
    });
    ro.observe(box);
    resize(box.clientWidth, box.clientHeight);

    // Boil only while the strip can be seen.
    let onScreen = true;
    let running = false;
    const sync = () => {
      const want = onScreen && document.visibilityState === 'visible';
      if (want === running) return;
      running = want;
      post({ type: want ? 'run' : 'stop' });
    };
    const io = new IntersectionObserver(
      (entries) => {
        onScreen = entries[entries.length - 1]?.isIntersecting ?? onScreen;
        sync();
      },
      { rootMargin: '120px' },
    );
    io.observe(box);
    document.addEventListener('visibilitychange', sync);
    sync();

    return () => {
      ro.disconnect();
      io.disconnect();
      document.removeEventListener('visibilitychange', sync);
      worker.terminate();
      setLive(false);
    };
    // The canvases were handed over: a new run needs new ones, which the page mounts with `use`.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [use]);

  return { use, live };
}
