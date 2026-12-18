/**
 * The page side of the boil worker (boil.worker.ts): one worker per page draws every boiling blob into its own canvas.
 *
 * Each blob renders its SVG as before (the server's and the Still pose, and the fallback). On the full tier, in a browser
 * with `OffscreenCanvas`, it also renders a box with the SVG's class holding a canvas, hands the canvas to the worker,
 * and once the worker has drawn it, hides the SVG (`data-boil="off"`) and shows the box (`data-boil="live"`). The box
 * takes the SVG's place, size and CSS motion, so the drift, sway and scroll stretch carry on as they were.
 */
import { createContext, useContext, useEffect, useMemo, type RefObject } from 'react';
import type { BoilSpec, FromBoil, ToBoil } from './boil-geometry';
import type { MotionTier } from './useLiveLoop';
import { stripWorkerSupported } from './useStripWorker';

export interface Boil {
  /** `read` gives the spec from the SVG; it is read again when focus moves, as focus can recolour a blob. */
  attach(box: HTMLElement, canvas: HTMLCanvasElement, svg: SVGSVGElement, read: (svg: SVGSVGElement) => BoilSpec | null): () => void;
}

export const BoilContext = createContext<Boil | null>(null);

/** The page's boil worker on the full tier where the browser can draw off the main thread; null otherwise. */
export function useBoilWorker(tier: MotionTier): Boil | null {
  const boil = useMemo<(Boil & { destroy(): void }) | null>(
    () => (tier === 'full' && stripWorkerSupported() ? createBoil() : null),
    [tier],
  );
  useEffect(() => () => boil?.destroy(), [boil]);
  return boil;
}

/** Hand one blob to the page's boil worker. `spec` is read from the SVG once it is on the page. */
export function useBoilItem(
  boil: Boil | null,
  box: RefObject<HTMLElement | null>,
  canvas: RefObject<HTMLCanvasElement | null>,
  svg: RefObject<SVGSVGElement | null>,
  spec: (svg: SVGSVGElement) => BoilSpec | null,
): void {
  useEffect(() => {
    const b = box.current;
    const c = canvas.current;
    const s = svg.current;
    if (!boil || !b || !c || !s) return;
    return boil.attach(b, c, s, spec);
    // the spec is read once per worker; the canvas cannot be handed over twice
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [boil]);
}

/** The context value for a page: null until the page needs one. */
export const useBoil = () => useContext(BoilContext);

function createBoil(): Boil & { destroy(): void } {
  let worker: Worker | null = null;
  let dead = false;
  let next = 1;
  const byBox = new Map<Element, { id: number; margin: number; key: string }>();
  const byId = new Map<number, { box: HTMLElement; svg: SVGSVGElement; read: (svg: SVGSVGElement) => BoilSpec | null; paint: string }>();
  let running = false;
  const post = (m: ToBoil, t?: Transferable[]) => worker?.postMessage(m, t ?? []);

  const ensure = () => {
    if (worker || dead) return worker;
    try {
      worker = new Worker(new URL('./boil.worker.ts', import.meta.url), { type: 'module', name: 'rr-boil' });
    } catch {
      dead = true;
      return null;
    }
    worker.onmessage = (e: MessageEvent<FromBoil>) => {
      const el = byId.get(e.data.id);
      if (!el) return;
      el.box.dataset.boil = 'live';
      el.svg.dataset.boil = 'off';
    };
    document.addEventListener('visibilitychange', sync);
    document.addEventListener('focusin', repaint);
    document.addEventListener('focusout', repaint);
    sync();
    return worker;
  };

  // Focus can recolour a blob (the hall's rim takes the focus colour): read the colours again when it moves. A hidden
  // SVG still has its computed style, so it is read as it stands.
  let repaintQueued = false;
  const repaint = () => {
    if (repaintQueued) return;
    repaintQueued = true;
    queueMicrotask(() => {
      repaintQueued = false;
      for (const [id, rec] of byId) {
        const sp = rec.read(rec.svg);
        if (!sp) continue;
        const paint = `${sp.fill}|${sp.stroke?.color ?? ''}`;
        if (paint === rec.paint) continue;
        rec.paint = paint;
        post({ type: 'paint', id, fill: sp.fill, stroke: sp.stroke?.color });
      }
    });
  };

  const sync = () => {
    const want = document.visibilityState === 'visible';
    if (want === running) return;
    running = want;
    post({ type: want ? 'run' : 'stop' });
  };

  const size = (box: Element, w: number, h: number) => {
    const rec = byBox.get(box);
    if (!rec || !w || !h) return;
    const k = (100 + 2 * rec.margin) / 100;
    // Bitmap pixels per CSS pixel: the device ratio, held to 2, and never more than 2048 pixels a side (a blob is a
    // flat colour under a 480-pixel paper scan; past that size it gains nothing but memory).
    const scale = Math.min(Math.min(2, window.devicePixelRatio || 1), 2048 / (w * k), 2048 / (h * k));
    const bw = Math.max(1, Math.round(w * k * scale));
    const bh = Math.max(1, Math.round(h * k * scale));
    const key = `${bw}x${bh}`;
    if (key === rec.key) return;
    rec.key = key;
    post({ type: 'size', id: rec.id, w: bw, h: bh, scale });
  };

  const ro = new ResizeObserver((entries) => {
    for (const e of entries) size(e.target, e.contentRect.width, e.contentRect.height);
  });
  const io = new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        const rec = byBox.get(e.target);
        if (rec) post({ type: 'show', id: rec.id, on: e.isIntersecting });
      }
    },
    { rootMargin: '120px' },
  );

  return {
    attach(box, canvas, svg, read) {
      const spec = read(svg);
      if (!spec || !ensure()) return () => {};
      let off: OffscreenCanvas;
      try {
        off = canvas.transferControlToOffscreen();
      } catch {
        return () => {};
      }
      const id = next++;
      byBox.set(box, { id, margin: spec.margin, key: '' });
      byId.set(id, { box, svg, read, paint: `${spec.fill}|${spec.stroke?.color ?? ''}` });
      const m = `${-spec.margin}%`;
      const wh = `${100 + 2 * spec.margin}%`;
      Object.assign(canvas.style, { left: m, top: m, width: wh, height: wh });
      post({ type: 'add', id, canvas: off, spec }, [off]);
      ro.observe(box);
      io.observe(box);
      size(box, box.clientWidth, box.clientHeight);
      return () => {
        ro.unobserve(box);
        io.unobserve(box);
        byBox.delete(box);
        byId.delete(id);
        delete svg.dataset.boil;
        post({ type: 'remove', id });
      };
    },
    destroy() {
      ro.disconnect();
      io.disconnect();
      document.removeEventListener('visibilitychange', sync);
      document.removeEventListener('focusin', repaint);
      document.removeEventListener('focusout', repaint);
      for (const { svg } of byId.values()) delete svg.dataset.boil;
      byBox.clear();
      byId.clear();
      worker?.terminate();
      worker = null;
      dead = true;
    },
  };
}
