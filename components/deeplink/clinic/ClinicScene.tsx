/**
 * The clinic walk's canvas and its frame loop. One full-screen WebGL triangle raymarches the corridor (`shader.ts`); the
 * document scroll is the walk (`uP`); the words of each room are fixed layers (`[data-layer]`, written in
 * `ClinicPage.tsx`) that this file scales, fades and blurs as the walk passes them. The React tree owns every node here:
 * the loop only writes styles, `data-on` and `data-live` on the layers, and tells the page when the room or the metres
 * change (a few dozen times for the whole walk), so nothing is rendered per frame.
 *
 * Cost: while the loop runs a frame is one full-screen march of up to 96 steps per pixel at `devicePixelRatio` capped at
 * 1.5 and a starting scale of 0.85; when more than 20 frames run over 30 ms the scale drops by 0.12 (to 0.4 at the
 * lowest), so a weak GPU gets a softer picture, not a slower page. The text layers move by transform, opacity and a
 * blur that is on only while a layer is crossing.
 *
 * One `requestAnimationFrame` loop, started and stopped by `sync()`: it runs only while the canvas is on screen, the tab
 * is visible and the Globe motion setting is not Still (`motionStill()`). Under
 * Still there is no loop: one frame is drawn whenever the scroll settles, and the words switch without scale or blur.
 * Without a WebGL context, or on a weak device (`lib/low-end.ts`), the canvas stays a plain gradient and the words work
 * the same way as under Still.
 */
import { useEffect, useRef } from 'react';
import { motionStill } from '@/lib/appearance/prefs';
import { clamp, lerp } from '@/lib/core/math';
import { isLowEndCapability } from '@/lib/low-end';
import { ROOM_SPACING } from './rooms';
import { CLINIC_FRAGMENT, CLINIC_VERTEX } from './shader';

export interface ClinicProgress {
  /** The room the walk is nearest to. */
  at: number;
  /** Whole metres walked from the lobby. */
  metres: number;
  /** True until the first sliver of the walk, while the hint is shown. */
  start: boolean;
}

/** `pending` before the effect has run (server HTML), then `gl` for a picture or `flat` for the gradient ground. */
export type ClinicMode = 'pending' | 'gl' | 'flat';

const MAX_DPR = 1.5;
const START_SCALE = 0.85;
const MIN_SCALE = 0.4;
const SLOW_FRAME_MS = 30;
const SLOW_FRAMES = 20;
const SETTLE_MS = 90;
const WIDE_PX = 760;

const smooth = (a: number, b: number, x: number) => {
  const k = clamp((x - a) / (b - a), 0, 1);
  return k * k * (3 - 2 * k);
};
const side = (i: number) => (i % 2 === 0 ? 1 : -1);

function stillWanted(): boolean {
  return motionStill();
}

interface Gpu {
  gl: WebGLRenderingContext;
  program: WebGLProgram;
  buffer: WebGLBuffer;
  u: Record<'uR' | 'uT' | 'uP' | 'uN' | 'uSh' | 'uUp' | 'uM', WebGLUniformLocation | null>;
}

function compile(gl: WebGLRenderingContext, type: number, source: string): WebGLShader | null {
  const shader = gl.createShader(type);
  if (!shader) return null;
  gl.shaderSource(shader, source);
  gl.compileShader(shader);
  if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
    gl.deleteShader(shader);
    return null;
  }
  return shader;
}

function build(canvas: HTMLCanvasElement): Gpu | null {
  const gl = canvas.getContext('webgl', { antialias: false, alpha: false, powerPreference: 'high-performance' });
  if (!gl) return null;
  const vs = compile(gl, gl.VERTEX_SHADER, CLINIC_VERTEX);
  const fs = compile(gl, gl.FRAGMENT_SHADER, CLINIC_FRAGMENT);
  const program = gl.createProgram();
  const buffer = gl.createBuffer();
  if (!vs || !fs || !program || !buffer) return null;
  gl.attachShader(program, vs);
  gl.attachShader(program, fs);
  gl.linkProgram(program);
  gl.deleteShader(vs);
  gl.deleteShader(fs);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    gl.deleteProgram(program);
    return null;
  }
  gl.useProgram(program);
  gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  const loc = gl.getAttribLocation(program, 'a');
  gl.enableVertexAttribArray(loc);
  gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);
  const u = {
    uR: gl.getUniformLocation(program, 'uR'),
    uT: gl.getUniformLocation(program, 'uT'),
    uP: gl.getUniformLocation(program, 'uP'),
    uN: gl.getUniformLocation(program, 'uN'),
    uSh: gl.getUniformLocation(program, 'uSh'),
    uUp: gl.getUniformLocation(program, 'uUp'),
    uM: gl.getUniformLocation(program, 'uM'),
  };
  return { gl, program, buffer, u };
}

export function ClinicScene({
  rootRef,
  onProgress,
  onMode,
}: {
  rootRef: React.RefObject<HTMLElement | null>;
  onProgress: (p: ClinicProgress) => void;
  onMode: (m: ClinicMode) => void;
}) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  // The latest callbacks, so the effect below runs once and the loop never restarts for a re-render.
  const callbacks = useRef({ onProgress, onMode });
  callbacks.current = { onProgress, onMode };

  useEffect(() => {
    const root = rootRef.current;
    const canvas = canvasRef.current;
    if (!root || !canvas) return;
    const layers = Array.from(root.querySelectorAll<HTMLElement>('[data-layer]'));
    const rooms = layers.length;
    if (rooms === 0) return;

    let gpu = isLowEndCapability() ? null : build(canvas);
    let still = stillWanted();
    let rtl = false;
    let roomPx = window.innerHeight;
    let scale = START_SCALE;
    let slow = 0;
    let target = 0;
    let walk = 0;
    let lookX = 0;
    let lookY = 0;
    let smoothX = 0;
    let smoothY = 0;
    let frame = 0;
    let prev = 0;
    let started = 0;
    let inView = true;
    let disposed = false;
    let settleTimer = 0;
    let last: ClinicProgress = { at: -1, metres: -1, start: true };
    const lastLayer: string[] = layers.map(() => '');

    callbacks.current.onMode(gpu ? 'gl' : 'flat');

    const animated = () => gpu !== null && !still;

    const measure = () => {
      rtl = getComputedStyle(canvas).direction === 'rtl';
      roomPx = Math.max(1, root.querySelector<HTMLElement>('[data-room]')?.offsetHeight ?? window.innerHeight);
      const d = Math.min(window.devicePixelRatio || 1, MAX_DPR) * scale;
      const w = Math.max(2, Math.round(window.innerWidth * d));
      const h = Math.max(2, Math.round(window.innerHeight * d));
      if (canvas.width !== w || canvas.height !== h) {
        canvas.width = w;
        canvas.height = h;
        gpu?.gl.viewport(0, 0, w, h);
      }
    };
    const read = () => {
      target = clamp(window.scrollY / roomPx, 0, rooms - 1);
    };

    /** The words: up out of the distance, held, and passed behind you. Under Still, only the current room, flat. */
    const place = (p: number) => {
      const here = Math.round(p);
      for (let k = 0; k < rooms; k++) {
        const layer = layers[k]!;
        const d = p - k;
        let key: string;
        let opacity: number;
        if (animated()) {
          opacity = clamp(1 - Math.abs(d) * 2.6, 0, 1);
          const blur = Math.abs(d) > 0.02 ? `blur(${(Math.abs(d) * 14).toFixed(1)}px)` : 'none';
          key = `${opacity.toFixed(3)}|${d.toFixed(4)}|${blur}`;
          if (key !== lastLayer[k]) {
            lastLayer[k] = key;
            layer.style.opacity = opacity.toFixed(3);
            layer.style.visibility = opacity <= 0 ? 'hidden' : 'visible';
            layer.style.transform = `scale(${(1 + d * 0.7).toFixed(4)}) translate3d(0,${(-d * 5).toFixed(2)}vh,0)`;
            layer.style.filter = blur;
          }
          layer.toggleAttribute('data-on', Math.abs(d) < 0.3);
          layer.toggleAttribute('data-live', opacity > 0.7);
        } else {
          const current = k === here;
          opacity = current ? 1 : 0;
          key = String(opacity);
          if (key !== lastLayer[k]) {
            lastLayer[k] = key;
            layer.style.opacity = key;
            layer.style.visibility = current ? 'visible' : 'hidden';
            layer.style.transform = 'none';
            layer.style.filter = 'none';
          }
          layer.toggleAttribute('data-on', current);
          layer.toggleAttribute('data-live', current);
        }
      }
      const next: ClinicProgress = { at: here, metres: Math.round(p * ROOM_SPACING), start: p < 0.15 };
      if (next.at !== last.at || next.metres !== last.metres || next.start !== last.start) {
        last = next;
        callbacks.current.onProgress(next);
      }
    };

    const draw = (seconds: number) => {
      if (!gpu) return;
      const { gl, u } = gpu;
      const wide = window.innerWidth > WIDE_PX;
      const i = Math.min(Math.floor(walk), rooms - 1);
      const f = walk - i;
      const j = Math.min(i + 1, rooms - 1);
      const shift = lerp(side(i), side(j), smooth(0.18, 0.7, f)) * (wide ? 0.36 : 0);
      gl.uniform2f(u.uR, canvas.width, canvas.height);
      gl.uniform1f(u.uT, seconds);
      gl.uniform1f(u.uP, walk);
      gl.uniform1f(u.uN, rooms);
      gl.uniform1f(u.uSh, shift);
      gl.uniform1f(u.uUp, wide ? 0 : 0.3);
      gl.uniform2f(u.uM, rtl ? -smoothX : smoothX, smoothY);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    };

    /** One frame at the settled position: what Still and the no-WebGL ground use. */
    const paintOnce = () => {
      if (disposed) return;
      read();
      walk = target;
      smoothX = 0;
      smoothY = 0;
      place(walk);
      draw(0);
    };

    const tick = (now: number) => {
      frame = 0;
      if (disposed || !animated() || !inView || document.hidden) return;
      const dt = now - prev;
      prev = now;
      walk = Math.abs(target - walk) < 0.0005 ? target : lerp(walk, target, 0.075);
      smoothX = lerp(smoothX, lookX, 0.05);
      smoothY = lerp(smoothY, lookY, 0.05);
      place(walk);
      draw((now - started) / 1000);
      if (dt > SLOW_FRAME_MS) slow++;
      else slow = Math.max(0, slow - 1);
      if (slow > SLOW_FRAMES && scale > MIN_SCALE) {
        scale = Math.max(MIN_SCALE, scale - 0.12);
        slow = 0;
        measure();
      }
      frame = requestAnimationFrame(tick);
    };

    /** Starts or stops the one loop to match what can be seen and what the reader asked for. */
    const sync = () => {
      const run = !disposed && animated() && inView && !document.hidden;
      if (run && !frame) {
        prev = performance.now();
        if (!started) started = prev;
        frame = requestAnimationFrame(tick);
      } else if (!run && frame) {
        cancelAnimationFrame(frame);
        frame = 0;
      }
    };

    const onScroll = () => {
      read();
      if (animated()) {
        sync();
        return;
      }
      window.clearTimeout(settleTimer);
      settleTimer = window.setTimeout(paintOnce, SETTLE_MS);
    };
    const onResize = () => {
      measure();
      read();
      if (!animated()) paintOnce();
    };
    const onPointer = (e: PointerEvent) => {
      if (e.pointerType === 'touch' || !animated()) return;
      lookX = (e.clientX / window.innerWidth) * 2 - 1;
      lookY = -((e.clientY / window.innerHeight) * 2 - 1);
    };
    const onVisibility = () => {
      sync();
    };
    const onMotion = () => {
      still = stillWanted();
      sync();
      if (!animated()) {
        lookX = 0;
        lookY = 0;
        paintOnce();
      }
    };
    const onLost = (e: Event) => {
      e.preventDefault();
      gpu = null;
      sync();
      callbacks.current.onMode('flat');
      paintOnce();
    };

    measure();
    read();
    walk = target;
    place(walk);
    draw(0);
    sync();

    const io = new IntersectionObserver((entries) => {
      inView = entries[entries.length - 1]?.isIntersecting ?? true;
      sync();
    });
    io.observe(canvas);
    const motionWatch = new MutationObserver(onMotion);
    motionWatch.observe(document.documentElement, { attributes: true, attributeFilter: ['data-jelly-motion'] });
    window.addEventListener('scroll', onScroll, { passive: true });
    window.addEventListener('resize', onResize);
    window.addEventListener('pointermove', onPointer, { passive: true });
    document.addEventListener('visibilitychange', onVisibility);
    canvas.addEventListener('webglcontextlost', onLost);

    return () => {
      disposed = true;
      if (frame) cancelAnimationFrame(frame);
      frame = 0;
      window.clearTimeout(settleTimer);
      io.disconnect();
      motionWatch.disconnect();
      window.removeEventListener('scroll', onScroll);
      window.removeEventListener('resize', onResize);
      window.removeEventListener('pointermove', onPointer);
      document.removeEventListener('visibilitychange', onVisibility);
      canvas.removeEventListener('webglcontextlost', onLost);
      if (gpu) {
        gpu.gl.deleteProgram(gpu.program);
        gpu.gl.deleteBuffer(gpu.buffer);
      }
    };
  }, [rootRef]);

  return <canvas ref={canvasRef} className="dlc-gl" aria-hidden="true" />;
}
