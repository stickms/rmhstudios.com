/**
 * The lit hall: a fabrication hall under crane rails, drawn as a live panorama by one WebGL2 fragment shader (a
 * full-screen triangle, one texture fetch, a candle term). No library.
 *
 * The page paints a graded still (`hall-1600.webp`) first and a CSS candle pool over it, so the scene reads on first
 * paint with no pointer and no script. The canvas fades in over the still after the texture is uploaded. The still
 * stays for: reduced motion, a weak device (`lib/low-end.ts`), no WebGL2, a lost context.
 *
 * Cost: one context, one draw call per frame, a texture fetch and a `pow` per pixel at a device ratio of 1.5 at most.
 * The texture is uploaded in eight strips, one task each, so no single task on the page's load is long.
 * The loop runs only while something moves (the first 20 s after load or after the last input), only while the
 * scene is on screen and the tab is visible, and then stops for good until the next input.
 */
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { isLowEndCapability } from '@/lib/low-end';
import { registerCanvasRedraw } from '@/lib/render/canvas-redraw';
import { prefersReducedMotion } from './motion/prefers';

const TEX_4K = '/images/rebar-rutabaga/hall-4096.webp';
const TEX_2K = '/images/rebar-rutabaga/hall-2048.webp';

/** Base exposure of the hall: the nine per cent of the copy, lifted by the grade baked into the texture. */
const EXPOSURE = 0.62;
/** How long a burst of movement lasts before the loop rests, in ms. */
const ACTIVE_MS = 20_000;
const DRIFT_RAD_PER_S = (0.6 * Math.PI) / 180;
const PITCH_LIMIT = (35 * Math.PI) / 180;
const FOV = (78 * Math.PI) / 180;
/** Start looking toward the crane. */
const START_YAW = -0.4;
const START_PITCH = 0.26;
/** Where the candle sits before any input, in clip space. */
const CANDLE_REST: [number, number] = [0.34, -0.08];

const VERT = `#version 300 es
void main(){ vec2 p = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2); gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0); }`;

const FRAG = `#version 300 es
precision highp float;
uniform sampler2D uTex;
uniform vec2 uRes;
uniform vec2 uCandle;
uniform float uYaw, uPitch, uFov, uTime, uExposure;
out vec4 o;
float hash(vec2 p){ return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }
float noise(float x){ float i = floor(x); float f = fract(x); return mix(hash(vec2(i, 1.0)), hash(vec2(i + 1.0, 1.0)), f * f * (3.0 - 2.0 * f)); }
vec3 rayAt(vec2 ndc){
  float t = tan(uFov * 0.5);
  vec3 d = normalize(vec3(ndc.x * t * uRes.x / uRes.y, ndc.y * t, -1.0));
  float cp = cos(uPitch), sp = sin(uPitch);
  d = vec3(d.x, d.y * cp - d.z * sp, d.y * sp + d.z * cp);
  float cy = cos(uYaw), sy = sin(uYaw);
  return vec3(d.x * cy + d.z * sy, d.y, -d.x * sy + d.z * cy);
}
void main(){
  vec2 ndc = gl_FragCoord.xy / uRes * 2.0 - 1.0;
  vec3 ray = rayAt(ndc);
  vec2 uv = vec2(atan(ray.x, -ray.z) / 6.2831853 + 0.5, 0.5 - asin(clamp(ray.y, -1.0, 1.0)) / 3.14159265);
  vec3 tex = texture(uTex, uv).rgb;
  float flick = 1.0 + 0.04 * (noise(uTime * 8.0) - 0.5) * 2.0;
  // a portrait frame sees a narrow slice of the hall, so the same pool would fill it: tighten it by 1/aspect so the candle stays a point of light
  float tight = 18.0 * max(1.0, 2.2 * uRes.y / uRes.x);
  float pool = pow(max(dot(ray, rayAt(uCandle)), 0.0), tight) * 0.9 * flick;
  vec3 light = vec3(uExposure) + pool * vec3(1.0, 0.66, 0.35) * 1.5;
  vec3 col = tex * light;
  col = col / (1.0 + col * 0.35);
  vec2 v = ndc * vec2(0.8, 1.0);
  col *= 1.0 - 0.38 * dot(v, v);
  col += (hash(gl_FragCoord.xy + fract(uTime) * 91.0) - 0.5) * 0.03;
  o = vec4(col, 1.0);
}`;

function compile(gl: WebGL2RenderingContext, type: number, src: string) {
  const s = gl.createShader(type)!;
  gl.shaderSource(s, src);
  gl.compileShader(s);
  if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s) ?? 'shader');
  return s;
}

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
    const gl = canvas.getContext('webgl2', { antialias: false, alpha: false, powerPreference: 'low-power' });
    if (!gl) return;

    let program: WebGLProgram;
    try {
      program = gl.createProgram()!;
      gl.attachShader(program, compile(gl, gl.VERTEX_SHADER, VERT));
      gl.attachShader(program, compile(gl, gl.FRAGMENT_SHADER, FRAG));
      gl.linkProgram(program);
      if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return;
    } catch {
      return;
    }
    gl.useProgram(program);
    const u = (n: string) => gl.getUniformLocation(program, n);
    const uRes = u('uRes'),
      uCandle = u('uCandle'),
      uYaw = u('uYaw'),
      uPitch = u('uPitch'),
      uFov = u('uFov'),
      uTime = u('uTime'),
      uExp = u('uExposure');
    const vao = gl.createVertexArray();
    gl.bindVertexArray(vao);
    const tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);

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
        gl.viewport(0, 0, w, h);
      }
    };

    const draw = (now: number) => {
      if (!ready || dead) return;
      gl.uniform2f(uRes, canvas.width, canvas.height);
      gl.uniform2f(uCandle, candle[0], candle[1]);
      gl.uniform1f(uYaw, yaw);
      gl.uniform1f(uPitch, pitch);
      gl.uniform1f(uFov, FOV);
      gl.uniform1f(uTime, (now - t0) / 1000);
      gl.uniform1f(uExp, EXPOSURE);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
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

    const small = isLowEndCapability() || (window.devicePixelRatio || 1) >= 3;
    const src = small ? TEX_2K : TEX_4K;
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
