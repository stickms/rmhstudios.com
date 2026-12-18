/**
 * The page side of the boil worker (boil.worker.ts): one worker per page draws every boiling blob into its own canvas.
 *
 * Each blob renders its SVG as before (the server's and the Still pose, and the fallback). On the full tier, in a browser
 * with `OffscreenCanvas`, it also renders a box with the SVG's class holding a canvas, hands the canvas to the worker,
 * and once the worker has drawn it, hides the SVG (`data-boil="off"`) and shows the box (`data-boil="live"`). The box
 * takes the SVG's place, size and CSS motion, so the drift, sway and scroll stretch carry on as they were.
 */
import { createContext, useContext, useEffect, useMemo, useRef, type RefObject } from 'react';
import type { BoilSpec, FromBoil, ToBoil } from './boil-geometry';
import type { MotionTier } from './useLiveLoop';
import { stripWorkerSupported } from './useStripWorker';

export interface Boil {
  /**
   * `src` is what the canvas replaces (an SVG, or a box whose `::before` is the shape); `read` gives the spec from it,
   * and is read again when focus moves, as focus can recolour a blob.
   */
  attach<E extends Element>(box: HTMLElement, canvas: HTMLCanvasElement, src: E, read: (src: E) => BoilSpec | null): BoilHandle;
}

export interface BoilHandle {
  release(): void;
  /** Pass the shape's live parameter (a line's bend) to the worker. */
  bend(v: number): void;
  /** Read the spec again and send it, when the page has changed what the shape is. */
  respec(): void;
  /** Read the colours again and send them if they changed (hover or an open state recolours the shape). */
  repaint(): void;
}

const NO_HANDLE: BoilHandle = { release() {}, bend() {}, respec() {}, repaint() {} };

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

/**
 * Hand one shape to the page's boil worker. `spec` is read from the SVG once it is on the page. Returns a ref to the
 * handle while the worker has it (null otherwise), for a shape with a live parameter.
 */
export function useBoilItem<E extends Element>(
  boil: Boil | null,
  box: RefObject<HTMLElement | null>,
  canvas: RefObject<HTMLCanvasElement | null>,
  svg: RefObject<E | null>,
  spec: (svg: E) => BoilSpec | null,
): RefObject<BoilHandle | null> {
  const handle = useRef<BoilHandle | null>(null);
  useEffect(() => {
    const b = box.current;
    const c = canvas.current;
    const s = svg.current;
    if (!boil || !b || !c || !s) return;
    const h = boil.attach(b, c, s, spec);
    handle.current = h;
    return () => {
      handle.current = null;
      h.release();
    };
    // the spec is read once per worker; the canvas cannot be handed over twice
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [boil]);
  return handle;
}

/** The context value for a page: null until the page needs one. */
export const useBoil = () => useContext(BoilContext);

function createBoil(): Boil & { destroy(): void } {
  let worker: Worker | null = null;
  let dead = false;
  let next = 1;
  const byBox = new Map<Element, { id: number; kx: number; ky: number; key: string }>();
  const byId = new Map<number, { box: HTMLElement; svg: Element; read: (svg: Element) => BoilSpec | null; paint: string }>();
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
      el.svg.setAttribute('data-boil', 'off');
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
      for (const id of byId.keys()) repaintOne(id);
    });
  };
  const repaintOne = (id: number) => {
    const rec = byId.get(id);
    const sp = rec?.read(rec.svg);
    if (!rec || !sp) return;
    const paint = `${sp.fill}|${sp.stroke?.color ?? ''}`;
    if (paint === rec.paint) return;
    rec.paint = paint;
    post({ type: 'paint', id, fill: sp.fill, stroke: sp.stroke?.color });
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
    // Bitmap pixels per CSS pixel: the device ratio, held to 2, and never more than four million pixels a canvas (a
    // blob is a flat colour under a 480-pixel paper scan; past that it gains nothing but memory).
    const cw = w * rec.kx;
    const ch = h * rec.ky;
    const scale = Math.min(Math.min(2, window.devicePixelRatio || 1), Math.sqrt(4e6 / (cw * ch)));
    const bw = Math.max(1, Math.round(cw * scale));
    const bh = Math.max(1, Math.round(ch * scale));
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
    attach<E extends Element>(box: HTMLElement, canvas: HTMLCanvasElement, svg: E, read: (src: E) => BoilSpec | null) {
      const spec = read(svg);
      if (!spec || !ensure()) return NO_HANDLE;
      let off: OffscreenCanvas;
      try {
        off = canvas.transferControlToOffscreen();
      } catch {
        return NO_HANDLE;
      }
      const id = next++;
      const rec = { id, kx: 1, ky: 1, key: '' };
      byBox.set(box, rec);
      byId.set(id, { box, svg, read: read as (src: Element) => BoilSpec | null, paint: `${spec.fill}|${spec.stroke?.color ?? ''}` });
      const place = (sp: BoilSpec) => {
        const [vw, vh] = sp.view ?? [100, 100];
        rec.kx = (vw + 2 * sp.margin) / vw;
        rec.ky = (vh + 2 * sp.margin) / vh;
        const pc = (n: number) => `${(n * 100).toFixed(4)}%`;
        Object.assign(canvas.style, {
          left: pc(-sp.margin / vw),
          top: pc(-sp.margin / vh),
          width: pc(rec.kx),
          height: pc(rec.ky),
        });
      };
      place(spec);
      post({ type: 'add', id, canvas: off, spec }, [off]);
      ro.observe(box);
      io.observe(box);
      size(box, box.clientWidth, box.clientHeight);
      let lastBend = 0;
      return {
        release() {
          ro.unobserve(box);
          io.unobserve(box);
          byBox.delete(box);
          byId.delete(id);
          svg.removeAttribute('data-boil');
          post({ type: 'remove', id });
        },
        respec() {
          const sp = read(svg);
          if (!sp || !byId.has(id)) return;
          place(sp);
          byId.get(id)!.paint = `${sp.fill}|${sp.stroke?.color ?? ''}`;
          post({ type: 'spec', id, spec: sp });
          rec.key = '';
          size(box, box.clientWidth, box.clientHeight);
        },
        repaint() {
          repaintOne(id);
        },
        bend(v) {
          if (Math.abs(v - lastBend) < 0.01) return;
          lastBend = v;
          post({ type: 'param', id, bend: v });
        },
      };
    },
    destroy() {
      ro.disconnect();
      io.disconnect();
      document.removeEventListener('visibilitychange', sync);
      document.removeEventListener('focusin', repaint);
      document.removeEventListener('focusout', repaint);
      for (const { svg } of byId.values()) svg.removeAttribute('data-boil');
      byBox.clear();
      byId.clear();
      worker?.terminate();
      worker = null;
      dead = true;
    },
  };
}
