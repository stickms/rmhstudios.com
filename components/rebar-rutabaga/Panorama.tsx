/**
 * The lit hall: a fabrication hall under crane rails, drawn as a live panorama by one WebGL2 fragment shader (a
 * full-screen triangle, one texture fetch, a candle term). No library.
 *
 * The page paints a graded still (`hall-1600.webp`) first and a CSS candle pool over it, so the scene reads on first
 * paint with no pointer and no script. The canvas fades in over the still after the texture is uploaded. The still
 * stays for: reduced motion, a weak device (`lib/low-end.ts`), no WebGL2, a lost context.
 *
 * Cost: one context, one draw call per frame, a texture fetch and a `pow` per pixel at a device ratio of 1.5 at most.
 * Where the browser can (OffscreenCanvas and module workers), all of it runs in motion/panorama.worker.ts: the fetch,
 * the decode, the upload and every frame, so the hall costs the page's main thread nothing but forwarding input.
 * Elsewhere the texture is uploaded in eight strips, one task each, so no single task on the page's load is long.
 * The loop runs only while something moves (the first 20 s after load or after the last input), only while the
 * scene is on screen and the tab is visible, and then stops for good until the next input.
 */
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { isLowEndCapability } from '@/lib/low-end';
import { registerCanvasRedraw } from '@/lib/render/canvas-redraw';
import { prefersReducedMotion } from './motion/prefers';
import { ACTIVE_MS, CANDLE_REST, DRIFT_RAD_PER_S, FOV, PITCH_LIMIT, START_PITCH, START_YAW, TEX_2K, TEX_4K, makeHall, type FromHall, type ToHall } from './motion/panorama-gl';
import { stripWorkerSupported } from './motion/useStripWorker';

/**
 * The still and the candle pool are the page's own markup; this mounts the live canvas beside them. `host` is the
 * element whose pointer and key events steer the view (the scene section).
 */
export function Panorama({ hostRef }: { hostRef: React.RefObject<HTMLElement | null> }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const box = useRef<HTMLDivElement>(null);
  const [live, setLive] = useState(false);

  useEffect(() => {
    const el = box.current;
    const host = hostRef.current;
    if (!el || !host) return;
    if (prefersReducedMotion() || isLowEndCapability()) return;

    const canvas = document.createElement('canvas');
    canvas.className = 'rp-hall-canvas';
    canvas.setAttribute('aria-hidden', 'true');
    const small = isLowEndCapability() || (window.devicePixelRatio || 1) >= 3;
    const src = small ? TEX_2K : TEX_4K;
    if (stripWorkerSupported()) return inWorker(canvas, el, host, src, setLive);

    const gl = canvas.getContext('webgl2', { antialias: false, alpha: false, powerPreference: 'low-power' });
    if (!gl) return;
    const hall = makeHall(gl);
    if (!hall) return;
    const tex = hall.tex;

    let dead = false;
    let ready = false;
    let yaw = START_YAW;
    let pitch = START_PITCH;
    let candle: [number, number] = [...CANDLE_REST];
    let touched = false;
    let activeUntil = performance.now() + ACTIVE_MS;
    let raf = 0;
    let last = 0;
    let onScreen = true;
    let drag: { x: number; y: number; id: number } | null = null;
    const t0 = performance.now();

    const size = () => {
      const dpr = Math.min(window.devicePixelRatio || 1, 1.5);
      const r = el.getBoundingClientRect();
      const w = Math.max(2, Math.round(r.width * dpr));
      const h = Math.max(2, Math.round(r.height * dpr));
      if (canvas.width !== w || canvas.height !== h) {
        canvas.width = w;
        canvas.height = h;
      }
    };

    const draw = (now: number) => {
      if (!ready || dead) return;
      hall.draw(canvas.width, canvas.height, yaw, pitch, candle, (now - t0) / 1000);
    };

    const running = () => !dead && ready && onScreen && !document.hidden;
    const frame = (now: number) => {
      raf = 0;
      if (!running()) return;
      const dt = last ? Math.min(0.1, (now - last) / 1000) : 0;
      last = now;
      if (!touched) yaw += DRIFT_RAD_PER_S * dt;
      draw(now);
      if (now < activeUntil) raf = requestAnimationFrame(frame);
      else last = 0;
    };
    const wake = () => {
      activeUntil = performance.now() + ACTIVE_MS;
      if (!raf && running()) raf = requestAnimationFrame(frame);
    };

    const toClip = (e: PointerEvent): [number, number] => {
      const r = el.getBoundingClientRect();
      return [((e.clientX - r.left) / r.width) * 2 - 1, 1 - ((e.clientY - r.top) / r.height) * 2];
    };
    const interactive = (target: EventTarget | null) =>
      !!(target as Element | null)?.closest?.('a, button, input, select, textarea');
    const onMove = (e: PointerEvent) => {
      if (e.pointerType === 'touch' && !drag) return;
      candle = toClip(e);
      if (drag && drag.id === e.pointerId) {
        const r = el.getBoundingClientRect();
        yaw -= ((e.clientX - drag.x) / r.height) * FOV;
        pitch = Math.max(-PITCH_LIMIT, Math.min(PITCH_LIMIT, pitch + ((e.clientY - drag.y) / r.height) * FOV));
        drag.x = e.clientX;
        drag.y = e.clientY;
        touched = true;
      }
      wake();
    };
    const onDown = (e: PointerEvent) => {
      if (e.button !== 0 || interactive(e.target)) return;
      drag = { x: e.clientX, y: e.clientY, id: e.pointerId };
      touched = true;
      candle = toClip(e);
      el.dataset.dragging = 'true';
      wake();
    };
    const onUp = () => {
      drag = null;
      delete el.dataset.dragging;
    };
    const onKey = (e: KeyboardEvent) => {
      const step = (5 * Math.PI) / 180;
      if (e.key === 'ArrowLeft') yaw -= step;
      else if (e.key === 'ArrowRight') yaw += step;
      else if (e.key === 'ArrowUp') pitch = Math.min(PITCH_LIMIT, pitch + step);
      else if (e.key === 'ArrowDown') pitch = Math.max(-PITCH_LIMIT, pitch - step);
      else if (e.key === 'Home') {
        yaw = START_YAW;
        pitch = START_PITCH;
      } else return;
      e.preventDefault();
      touched = true;
      candle = [0, 0];
      wake();
    };
    const onLost = (e: Event) => {
      e.preventDefault();
      dead = true;
      cancelAnimationFrame(raf);
      canvas.remove();
      setLive(false);
    };
    const onVisible = () => wake();
    const io = new IntersectionObserver((entries) => {
      onScreen = entries.some((en) => en.isIntersecting);
      if (onScreen) wake();
    });
    const ro = new ResizeObserver(() => {
      size();
      draw(performance.now());
    });

    canvas.addEventListener('webglcontextlost', onLost);
    // The idle takeover's capture reads the canvas, which keeps no picture between frames.
    const releaseRedraw = registerCanvasRedraw(canvas, () => draw(performance.now()));
    host.addEventListener('pointermove', onMove);
    host.addEventListener('pointerdown', onDown);
    window.addEventListener('pointerup', onUp);
    window.addEventListener('pointercancel', onUp);
    el.addEventListener('keydown', onKey);
    document.addEventListener('visibilitychange', onVisible);
    io.observe(el);
    ro.observe(el);
    el.appendChild(canvas);
    size();

    // The texture is decoded off the main thread and goes up in strips, one per task. In one `texImage2D` from an
    // <img> the 4096 x 2048 picture (32 MB once unpacked) was converted and uploaded in a single main-thread task of
    // about 170 ms on the home page's load (measured on the production build), which held up everything else on the
    // page. `createImageBitmap` on the fetched file decodes it on a worker thread; the strips cut from that bitmap are
    // the same pixels, and each upload is a plain copy of about 4 MB. (Strips cut from an <img> instead were decoded
    // again on the main thread, one whole picture per strip.) The canvas shows only once the last strip is in.
    const STRIPS = 8;
    const nextTask = () => new Promise<void>((done) => window.setTimeout(done, 0));
    const whole = async (): Promise<void> => {
      const img = new Image();
      img.decoding = 'async';
      img.src = src;
      await img.decode();
      if (dead) return;
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img);
    };
    const upload = async (): Promise<void> => {
      if (typeof createImageBitmap !== 'function' || typeof gl.texStorage2D !== 'function') return whole();
      const blob = await (await fetch(src)).blob();
      const bmp = await createImageBitmap(blob, { premultiplyAlpha: 'none', imageOrientation: 'none' });
      try {
        if (dead) return;
        const w = bmp.width;
        const h = bmp.height;
        gl.bindTexture(gl.TEXTURE_2D, tex);
        gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA8, w, h);
        const rows = Math.ceil(h / STRIPS);
        for (let y = 0; y < h; y += rows) {
          const sh = Math.min(rows, h - y);
          const strip = await createImageBitmap(bmp, 0, y, w, sh, { premultiplyAlpha: 'none' });
          if (dead) {
            strip.close();
            return;
          }
          gl.bindTexture(gl.TEXTURE_2D, tex);
          gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, y, w, sh, gl.RGBA, gl.UNSIGNED_BYTE, strip);
          strip.close();
          await nextTask();
        }
      } finally {
        bmp.close();
      }
    };
    upload()
      .then(() => {
        if (dead) return;
        ready = true;
        draw(performance.now());
        setLive(true);
        wake();
      })
      .catch(() => {
        dead = true;
        canvas.remove();
      });

    return () => {
      dead = true;
      releaseRedraw();
      cancelAnimationFrame(raf);
      io.disconnect();
      ro.disconnect();
      canvas.removeEventListener('webglcontextlost', onLost);
      host.removeEventListener('pointermove', onMove);
      host.removeEventListener('pointerdown', onDown);
      window.removeEventListener('pointerup', onUp);
      window.removeEventListener('pointercancel', onUp);
      el.removeEventListener('keydown', onKey);
      document.removeEventListener('visibilitychange', onVisible);
      canvas.remove();
      gl.getExtension('WEBGL_lose_context')?.loseContext();
    };
  }, [hostRef]);

  return (
    <div
      ref={box}
      className="rp-hall-live"
      data-live={live ? 'true' : 'false'}
      role="img"
      tabIndex={0}
      aria-label={t('home.hallLabel', { defaultValue: 'The hall, lit by one candle. Arrow keys turn the view.' })}
    />
  );
}

/**
 * The worker path: the canvas goes to panorama.worker.ts, which draws and moves the hall on its own thread. The page
 * keeps the input: pointer and key events become look deltas, and visibility and size are passed on. Returns the
 * effect's cleanup.
 */
function inWorker(
  canvas: HTMLCanvasElement,
  el: HTMLDivElement,
  host: HTMLElement,
  src: string,
  setLive: (v: boolean) => void,
): () => void {
  let worker: Worker;
  const sizeOf = (): [number, number] => {
    const dpr = Math.min(window.devicePixelRatio || 1, 1.5);
    const r = el.getBoundingClientRect();
    return [Math.max(2, Math.round(r.width * dpr)), Math.max(2, Math.round(r.height * dpr))];
  };
  el.appendChild(canvas);
  try {
    const off = canvas.transferControlToOffscreen();
    worker = new Worker(new URL('./motion/panorama.worker.ts', import.meta.url), { type: 'module', name: 'rr-hall' });
    const [w, h] = sizeOf();
    const init: ToHall = { type: 'init', canvas: off, src: new URL(src, location.href).href, w, h };
    worker.postMessage(init, [off]);
  } catch {
    canvas.remove();
    return () => {};
  }
  const post = (m: ToHall) => worker.postMessage(m);
  let dead = false;
  const stop = () => {
    dead = true;
    canvas.remove();
    setLive(false);
  };
  worker.onmessage = (e: MessageEvent<FromHall>) => {
    if (e.data.type === 'ready') setLive(true);
    else stop();
  };
  worker.onerror = stop;

  let drag: { x: number; y: number; id: number } | null = null;
  const toClip = (e: PointerEvent): [number, number] => {
    const r = el.getBoundingClientRect();
    return [((e.clientX - r.left) / r.width) * 2 - 1, 1 - ((e.clientY - r.top) / r.height) * 2];
  };
  const interactive = (target: EventTarget | null) => !!(target as Element | null)?.closest?.('a, button, input, select, textarea');
  const onMove = (e: PointerEvent) => {
    if (dead || (e.pointerType === 'touch' && !drag)) return;
    const candle = toClip(e);
    if (drag && drag.id === e.pointerId) {
      const r = el.getBoundingClientRect();
      const dyaw = -((e.clientX - drag.x) / r.height) * FOV;
      const dpitch = ((e.clientY - drag.y) / r.height) * FOV;
      drag.x = e.clientX;
      drag.y = e.clientY;
      post({ type: 'look', dyaw, dpitch, candle, touched: true });
      return;
    }
    post({ type: 'look', dyaw: 0, dpitch: 0, candle });
  };
  const onDown = (e: PointerEvent) => {
    if (dead || e.button !== 0 || interactive(e.target)) return;
    drag = { x: e.clientX, y: e.clientY, id: e.pointerId };
    el.dataset.dragging = 'true';
    post({ type: 'look', dyaw: 0, dpitch: 0, candle: toClip(e), touched: true });
  };
  const onUp = () => {
    drag = null;
    delete el.dataset.dragging;
  };
  const onKey = (e: KeyboardEvent) => {
    const step = (5 * Math.PI) / 180;
    let dyaw = 0;
    let dpitch = 0;
    let reset = false;
    if (e.key === 'ArrowLeft') dyaw = -step;
    else if (e.key === 'ArrowRight') dyaw = step;
    else if (e.key === 'ArrowUp') dpitch = step;
    else if (e.key === 'ArrowDown') dpitch = -step;
    else if (e.key === 'Home') reset = true;
    else return;
    e.preventDefault();
    post({ type: 'look', dyaw, dpitch, candle: [0, 0], touched: true, reset });
  };
  let onScreen = true;
  const sync = () => post({ type: 'run', on: onScreen && !document.hidden });
  const io = new IntersectionObserver((entries) => {
    onScreen = entries.some((en) => en.isIntersecting);
    sync();
  });
  let lastSize = '';
  const ro = new ResizeObserver(() => {
    const [w, h] = sizeOf();
    const k = `${w}x${h}`;
    if (k === lastSize) return;
    lastSize = k;
    post({ type: 'size', w, h });
  });
  host.addEventListener('pointermove', onMove);
  host.addEventListener('pointerdown', onDown);
  window.addEventListener('pointerup', onUp);
  window.addEventListener('pointercancel', onUp);
  el.addEventListener('keydown', onKey);
  document.addEventListener('visibilitychange', sync);
  io.observe(el);
  ro.observe(el);
  return () => {
    dead = true;
    worker.terminate();
    io.disconnect();
    ro.disconnect();
    host.removeEventListener('pointermove', onMove);
    host.removeEventListener('pointerdown', onDown);
    window.removeEventListener('pointerup', onUp);
    window.removeEventListener('pointercancel', onUp);
    el.removeEventListener('keydown', onKey);
    document.removeEventListener('visibilitychange', sync);
    canvas.remove();
  };
}
