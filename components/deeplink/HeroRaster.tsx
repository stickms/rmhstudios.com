/**
 * The front page's strip chart: 64 channels of a synthetic recording (`math/raster.ts`), one tick per spike, running
 * behind the headline. The headline is the silence between the spikes: ticks are never drawn within 10px of any element
 * marked `data-mask`, so the DOM text always sits on bare paper and keeps its full contrast.
 *
 * Cost: the field is built once on idle and painted once to an offscreen canvas; a frame is one `drawImage`, a few
 * `clearRect`s and, while the pointer is near, a few hundred ticks in vermilion. The strip scrolls for at most 20 s while
 * the hero is on screen and the tab is visible, then rests; at rest a frame is drawn only when the pointer moves.
 * Under reduced motion it is one painted frame and nothing moves.
 */
import { useEffect, useRef } from 'react';
import { spikeField } from './math/raster';
import type { SpikeField } from './math/raster';
import { motionStill } from '@/lib/appearance/prefs';

const SEED = 7;
const CHANNELS = 64;
const TRAVEL_S = 20;
const SPEED = 24; // px per second
const REVEAL_MS = 900;
const PAD = 10;
const NEAR = 96;

interface Hole {
  x: number;
  y: number;
  w: number;
  h: number;
}

export function HeroRaster({ hero }: { hero: React.RefObject<HTMLElement | null> }) {
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const host = hero.current;
    const canvas = canvasRef.current;
    if (!host || !canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    const reduced = motionStill();
    const coarse = window.matchMedia('(pointer: coarse)').matches || window.innerWidth < 700;
    const ink = getComputedStyle(host).getPropertyValue('--ix-tick').trim() || '#8a8374';
    const hot = getComputedStyle(host).getPropertyValue('--ix-hot').trim() || '#b92d14';

    let field: SpikeField | null = null;
    let off: HTMLCanvasElement | null = null;
    let w = 0;
    let h = 0;
    let dpr = 1;
    let pxPerS = 100;
    let holes: Hole[] = [];
    let offset = 0;
    let reveal = reduced ? 1 : 0;
    let pointer: { x: number; y: number } | null = null;
    let frame = 0;
    let start = 0;
    let lastT = 0;
    let travelled = 0;
    let running = false;
    let inView = true;
    let disposed = false;

    const measure = () => {
      const r = host.getBoundingClientRect();
      w = Math.round(r.width);
      h = Math.round(r.height);
      dpr = Math.min(window.devicePixelRatio || 1, coarse ? 1 : 1.5);
      pxPerS = w < 700 ? 70 : 100;
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
      holes = Array.from(host.querySelectorAll<HTMLElement>('[data-mask]')).flatMap((el) =>
        Array.from(el.getClientRects()).map((c) => ({ x: c.left - r.left - PAD, y: c.top - r.top - PAD, w: c.width + 2 * PAD, h: c.height + 2 * PAD })),
      );
    };

    const paintField = () => {
      if (!field) return;
      const travelPx = TRAVEL_S * SPEED;
      off = document.createElement('canvas');
      off.width = Math.round((w + travelPx) * dpr);
      off.height = Math.round(h * dpr);
      const o = off.getContext('2d')!;
      o.scale(dpr, dpr);
      o.fillStyle = ink;
      const pitch = h / field.channels;
      const tickH = Math.max(3, Math.min(14, pitch - 3));
      for (let c = 0; c < field.channels; c++) {
        const y = c * pitch + (pitch - tickH) / 2;
        const ts = field.times[c]!;
        for (let i = 0; i < ts.length; i++) {
          const x = ts[i]! * pxPerS;
          if (x > w + travelPx) break;
          o.fillRect(Math.round(x), y, 1, tickH);
        }
      }
    };

    const draw = () => {
      frame = 0;
      if (!off || !field) return;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, w, h);
      const shownW = Math.max(1, Math.round(w * reveal));
      ctx.drawImage(off, Math.round(offset * dpr), 0, Math.round(shownW * dpr), off.height, 0, 0, shownW, h);
      if (pointer && !reduced) {
        const pitch = h / field.channels;
        const tickH = Math.max(3, Math.min(14, pitch - 3));
        ctx.fillStyle = hot;
        const c0 = Math.max(0, Math.floor((pointer.y - NEAR) / pitch));
        const c1 = Math.min(field.channels - 1, Math.ceil((pointer.y + NEAR) / pitch));
        for (let c = c0; c <= c1; c++) {
          const y = c * pitch + (pitch - tickH) / 2;
          const ts = field.times[c]!;
          const tLo = (offset + pointer.x - NEAR) / pxPerS;
          const tHi = (offset + pointer.x + NEAR) / pxPerS;
          let lo = 0;
          let hi = ts.length;
          while (lo < hi) {
            const m = (lo + hi) >> 1;
            if (ts[m]! < tLo) lo = m + 1;
            else hi = m;
          }
          for (let i = lo; i < ts.length && ts[i]! <= tHi; i++) {
            const x = Math.round(ts[i]! * pxPerS - offset);
            if (x >= shownW) continue;
            if (Math.hypot(x - pointer.x, y + tickH / 2 - pointer.y) <= NEAR) ctx.fillRect(x, y, 1, tickH);
          }
        }
      }
      for (const hole of holes) ctx.clearRect(hole.x, hole.y, hole.w, hole.h);
    };
    const request = () => {
      if (!frame && !disposed) frame = requestAnimationFrame(draw);
    };

    const tick = (now: number) => {
      if (!running) return;
      if (!start) {
        start = now;
        lastT = now;
      }
      const dt = Math.min(64, now - lastT);
      lastT = now;
      reveal = Math.min(1, (now - start) / REVEAL_MS);
      // ease-out: the ticks fill in from the inline start
      reveal = 1 - (1 - reveal) ** 3;
      if (reveal >= 1) {
        travelled += (dt / 1000) * SPEED;
        offset = Math.min(travelled, TRAVEL_S * SPEED);
      }
      draw();
      if (offset >= TRAVEL_S * SPEED) {
        running = false;
        return;
      }
      requestAnimationFrame(tick);
    };
    const go = () => {
      if (reduced || running || disposed || !inView || document.hidden || offset >= TRAVEL_S * SPEED) return;
      running = true;
      lastT = performance.now();
      requestAnimationFrame(tick);
    };
    const stop = () => {
      running = false;
    };

    const build = () => {
      if (disposed) return;
      measure();
      field = spikeField(SEED, CHANNELS, Math.ceil((w + TRAVEL_S * SPEED) / pxPerS) + 1);
      paintField();
      if (reduced) {
        draw();
      } else {
        start = 0;
        go();
      }
    };
    const idle = (cb: () => void) =>
      typeof window.requestIdleCallback === 'function' ? window.requestIdleCallback(cb) : setTimeout(cb, 50);
    idle(build);

    const onMove = (e: PointerEvent) => {
      const r = host.getBoundingClientRect();
      pointer = { x: e.clientX - r.left, y: e.clientY - r.top };
      if (!running) request();
    };
    const onLeave = () => {
      pointer = null;
      if (!running) request();
    };
    const onVisibility = () => (document.hidden ? stop() : go());
    const io = new IntersectionObserver((list) => {
      inView = list[0]?.isIntersecting ?? true;
      if (inView) go();
      else stop();
    });
    io.observe(host);
    let resizeT = 0;
    const ro = new ResizeObserver(() => {
      window.clearTimeout(resizeT);
      resizeT = window.setTimeout(() => {
        if (!field) return;
        const prevW = w;
        measure();
        if (Math.abs(w - prevW) > 1) {
          field = spikeField(SEED, CHANNELS, Math.ceil((w + TRAVEL_S * SPEED) / pxPerS) + 1);
          paintField();
        }
        reveal = 1;
        request();
      }, 120);
    });
    ro.observe(host);
    if (!reduced) {
      host.addEventListener('pointermove', onMove, { passive: true });
      host.addEventListener('pointerleave', onLeave);
    }
    document.addEventListener('visibilitychange', onVisibility);
    return () => {
      disposed = true;
      running = false;
      if (frame) cancelAnimationFrame(frame);
      window.clearTimeout(resizeT);
      io.disconnect();
      ro.disconnect();
      host.removeEventListener('pointermove', onMove);
      host.removeEventListener('pointerleave', onLeave);
      document.removeEventListener('visibilitychange', onVisibility);
    };
  }, [hero]);

  return <canvas ref={canvasRef} className="ix-raster" aria-hidden="true" />;
}
