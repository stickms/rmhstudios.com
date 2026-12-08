/**
 * The Cooling page's thermal camera: one raw WebGL2 context and one full-canvas triangle.
 *
 * The hall's 72 rack inlet temperatures (12 x 6) go up as a tiny R8 texture that the GPU upsamples bilinearly, and a
 * fragment shader paints the field through the iron palette (`lib/datacenter/iron.ts`, mirrored here). Outside the hall
 * rectangle the field falls off to ambient. A simplex-noise shimmer (Ashima / Gustavson `webgl-noise`, MIT, notice
 * below) is advected upward over it, like heat haze, and faint dark lines mark the rack grid. A mode switch cross-fades
 * the data on the CPU over 600 ms and re-uploads 72 bytes a frame.
 *
 * It draws only while something changes: after the last wake (a mode change, the pointer, a resize) the shimmer runs
 * for five seconds and the loop stops on a still frame; it also stops while the canvas is off screen or the tab is
 * hidden. With `still` (reduced motion) there is no shimmer and no cross-fade: each change draws one frame.
 *
 * webgl-noise: Copyright (C) 2011 Ashima Arts. All rights reserved. Authors: Ian McEwan, Ashima Arts; Stefan Gustavson.
 * Distributed under the MIT License. https://github.com/ashima/webgl-noise
 */
import { HALL_RACKS, HALL_ROWS } from '@/lib/datacenter/thermal';
import { IRON_MAX_C, IRON_MIN_C, IRON_STOPS } from '@/lib/datacenter/iron';
import { registerCanvasRedraw } from '@/lib/render/canvas-redraw';

const VERT = `#version 300 es
void main() {
  vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
  gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}`;

const stop = (i: number) => `vec3(${IRON_STOPS[i]!.map((v) => (v / 255).toFixed(4)).join(',')})`;

const FRAG = `#version 300 es
precision highp float;
uniform sampler2D uT;
uniform vec2 uRes;
uniform vec4 uRect;      // hall rectangle in canvas uv, y down: x0 y0 x1 y1
uniform float uTime;
uniform float uShimmer;
uniform float uTranspose;
out vec4 o;

// --- webgl-noise: 2D simplex noise (Ashima Arts, Stefan Gustavson; MIT) ---
vec3 mod289(vec3 x) { return x - floor(x * (1.0 / 289.0)) * 289.0; }
vec2 mod289(vec2 x) { return x - floor(x * (1.0 / 289.0)) * 289.0; }
vec3 permute(vec3 x) { return mod289(((x * 34.0) + 1.0) * x); }
float snoise(vec2 v) {
  const vec4 C = vec4(0.211324865405187, 0.366025403784439, -0.577350269189626, 0.024390243902439);
  vec2 i = floor(v + dot(v, C.yy));
  vec2 x0 = v - i + dot(i, C.xx);
  vec2 i1 = (x0.x > x0.y) ? vec2(1.0, 0.0) : vec2(0.0, 1.0);
  vec4 x12 = x0.xyxy + C.xxzz;
  x12.xy -= i1;
  i = mod289(i);
  vec3 p = permute(permute(i.y + vec3(0.0, i1.y, 1.0)) + i.x + vec3(0.0, i1.x, 1.0));
  vec3 m = max(0.5 - vec3(dot(x0, x0), dot(x12.xy, x12.xy), dot(x12.zw, x12.zw)), 0.0);
  m = m * m; m = m * m;
  vec3 x = 2.0 * fract(p * C.www) - 1.0;
  vec3 h = abs(x) - 0.5;
  vec3 ox = floor(x + 0.5);
  vec3 a0 = x - ox;
  m *= 1.79284291400159 - 0.85373472095314 * (a0 * a0 + h * h);
  vec3 g;
  g.x = a0.x * x0.x + h.x * x0.y;
  g.yz = a0.yz * x12.xz + h.yz * x12.yw;
  return 130.0 * dot(m, g);
}

// the iron palette, mirrored from lib/datacenter/iron.ts
vec3 iron(float t) {
  float x = clamp((t - ${IRON_MIN_C.toFixed(1)}) / ${(IRON_MAX_C - IRON_MIN_C).toFixed(1)}, 0.0, 1.0) * 4.0;
  vec3 s0 = ${stop(0)}; vec3 s1 = ${stop(1)}; vec3 s2 = ${stop(2)}; vec3 s3 = ${stop(3)}; vec3 s4 = ${stop(4)};
  if (x < 1.0) return mix(s0, s1, x);
  if (x < 2.0) return mix(s1, s2, x - 1.0);
  if (x < 3.0) return mix(s2, s3, x - 2.0);
  return mix(s3, s4, x - 3.0);
}

void main() {
  vec2 uv = gl_FragCoord.xy / uRes;
  uv.y = 1.0 - uv.y;
  vec2 hp = (uv - uRect.xy) / (uRect.zw - uRect.xy);
  vec2 q = max(max(uRect.xy - uv, uv - uRect.zw), 0.0);
  float dist = length(q * vec2(uRes.x / uRes.y, 1.0));
  vec2 tc = clamp(hp, 0.0, 1.0);
  vec2 sc = uTranspose > 0.5 ? vec2(tc.y, tc.x) : tc;
  float t = ${IRON_MIN_C.toFixed(1)} + texture(uT, sc).r * ${(IRON_MAX_C - IRON_MIN_C).toFixed(1)};
  float ambient = 16.6;
  t = ambient + (t - ambient) * exp(-dist * 7.0);
  float n = snoise(vec2(uv.x * 7.0, uv.y * 5.0 + uTime * 0.28)) + 0.5 * snoise(vec2(uv.x * 15.0, uv.y * 11.0 + uTime * 0.5));
  t += n * 0.55 * uShimmer * (0.4 + 0.6 * smoothstep(18.0, 36.0, t));
  vec3 col = iron(t);
  float inside = step(0.0, hp.x) * step(hp.x, 1.0) * step(0.0, hp.y) * step(hp.y, 1.0);
  vec2 cells = uTranspose > 0.5 ? vec2(${HALL_ROWS}.0, ${HALL_RACKS}.0) : vec2(${HALL_RACKS}.0, ${HALL_ROWS}.0);
  vec2 f = abs(fract(hp * cells) - 0.5) * 2.0;
  float grid = smoothstep(0.93, 0.99, max(f.x, f.y)) * inside;
  col *= 1.0 - 0.42 * grid;
  col *= 0.94 + 0.06 * sin(gl_FragCoord.y * 1.4);
  col *= 1.0 - 0.35 * length(uv - 0.5) * length(uv - 0.5);
  o = vec4(col, 1.0);
}`;

export interface ThermalField {
  /** Aim the field at these inlet temperatures (row-major, HALL_ROWS x HALL_RACKS); `instant` skips the cross-fade. */
  setTarget(values: number[], instant?: boolean): void;
  /** Where the hall sits in the canvas, in CSS pixels relative to it, and whether the layout is transposed. */
  setLayout(rect: { x0: number; y0: number; x1: number; y1: number }, transposed: boolean): void;
  /** Draw (and keep drawing for five seconds). */
  wake(): void;
  destroy(): void;
}

/** Creates the field on `canvas`, or returns `null` when WebGL2 is unavailable. */
export function createThermalField(
  canvas: HTMLCanvasElement,
  opts: { still: boolean; dprMax: number },
): ThermalField | null {
  const gl = canvas.getContext('webgl2', { antialias: false, alpha: false, powerPreference: 'low-power' });
  if (!gl) return null;
  const compile = (type: number, src: string) => {
    const s = gl.createShader(type)!;
    gl.shaderSource(s, src);
    gl.compileShader(s);
    return gl.getShaderParameter(s, gl.COMPILE_STATUS) ? s : null;
  };
  const vs = compile(gl.VERTEX_SHADER, VERT);
  const fs = compile(gl.FRAGMENT_SHADER, FRAG);
  if (!vs || !fs) return null;
  const prog = gl.createProgram()!;
  gl.attachShader(prog, vs);
  gl.attachShader(prog, fs);
  gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return null;
  gl.useProgram(prog);
  const U = (n: string) => gl.getUniformLocation(prog, n);
  const uRes = U('uRes');
  const uRect = U('uRect');
  const uTime = U('uTime');
  const uShimmer = U('uShimmer');
  const uTranspose = U('uTranspose');

  const tex = gl.createTexture();
  gl.bindTexture(gl.TEXTURE_2D, tex);
  gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, HALL_RACKS, HALL_ROWS, 0, gl.RED, gl.UNSIGNED_BYTE, null);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  gl.uniform1i(U('uT'), 0);

  const n = HALL_RACKS * HALL_ROWS;
  let cur = new Array<number>(n).fill(IRON_MIN_C + 1);
  let from = cur.slice();
  let target = cur.slice();
  let fadeStart = -1;
  const FADE_MS = 600;
  let rect = { x0: 0.08, y0: 0.14, x1: 0.88, y1: 0.86 };
  let transposed = 0;
  let size = { w: 1, h: 1 };
  let wakeUntil = 0;
  let raf = 0;
  let visible = true;
  let destroyed = false;
  const bytes = new Uint8Array(n);

  const upload = () => {
    for (let i = 0; i < n; i++)
      bytes[i] = Math.round(Math.min(1, Math.max(0, (cur[i]! - IRON_MIN_C) / (IRON_MAX_C - IRON_MIN_C))) * 255);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, HALL_RACKS, HALL_ROWS, gl.RED, gl.UNSIGNED_BYTE, bytes);
  };

  const resize = () => {
    const dpr = Math.min(window.devicePixelRatio || 1, opts.dprMax);
    const r = canvas.getBoundingClientRect();
    const w = Math.max(1, Math.round(r.width * dpr));
    const h = Math.max(1, Math.round(r.height * dpr));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
    size = { w: r.width || 1, h: r.height || 1 };
    gl.viewport(0, 0, w, h);
  };

  const draw = (now: number) => {
    if (fadeStart >= 0) {
      const k = Math.min(1, (now - fadeStart) / FADE_MS);
      const e = k * k * (3 - 2 * k);
      cur = from.map((v, i) => v + (target[i]! - v) * e);
      if (k >= 1) fadeStart = -1;
    }
    upload();
    gl.uniform2f(uRes, canvas.width, canvas.height);
    gl.uniform4f(uRect, rect.x0 / size.w, rect.y0 / size.h, rect.x1 / size.w, rect.y1 / size.h);
    gl.uniform1f(uTime, now / 1000);
    gl.uniform1f(uShimmer, opts.still ? 0 : 1);
    gl.uniform1f(uTranspose, transposed);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  };

  const frame = (now: number) => {
    raf = 0;
    if (destroyed) return;
    draw(now);
    const active = now < wakeUntil || fadeStart >= 0;
    if (!opts.still && active && visible && !document.hidden) raf = requestAnimationFrame(frame);
  };

  const wake = () => {
    wakeUntil = performance.now() + (opts.still ? 0 : 5000);
    if (!raf && !destroyed) raf = requestAnimationFrame(frame);
  };

  const io = new IntersectionObserver((es) => {
    visible = es.some((e) => e.isIntersecting);
    if (visible) wake();
  });
  io.observe(canvas);
  const ro = new ResizeObserver(() => {
    resize();
    wake();
  });
  ro.observe(canvas);
  const onVis = () => {
    if (!document.hidden) wake();
  };
  document.addEventListener('visibilitychange', onVis);
  const onLost = (e: Event) => {
    e.preventDefault();
  };
  canvas.addEventListener('webglcontextlost', onLost);
  // The idle takeover's capture reads the canvas, which keeps no picture between frames.
  const releaseRedraw = registerCanvasRedraw(canvas, () => {
    if (!destroyed) draw(performance.now());
  });
  resize();

  return {
    setTarget(values, instant) {
      from = cur.slice();
      target = values.slice();
      if (instant || opts.still) {
        cur = target.slice();
        from = target.slice();
        fadeStart = -1;
      } else fadeStart = performance.now();
      wake();
    },
    setLayout(r, t) {
      rect = r;
      transposed = t ? 1 : 0;
      wake();
    },
    wake,
    destroy() {
      destroyed = true;
      releaseRedraw();
      if (raf) cancelAnimationFrame(raf);
      io.disconnect();
      ro.disconnect();
      document.removeEventListener('visibilitychange', onVis);
      canvas.removeEventListener('webglcontextlost', onLost);
      gl.getExtension('WEBGL_lose_context')?.loseContext();
    },
  };
}
