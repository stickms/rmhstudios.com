/**
 * Particle disintegration: a lazily imported three.js effect (see mount.ts), generalised from RMH PMC.
 *
 * One `Points` cloud on a fixed grid. Every picture is sampled once (same-origin URLs drawn to a small canvas) into a
 * colour array; the cloud carries two of them as attributes (`aFrom`, `aTo`), rewritten only when the scroll moves to
 * a different pair, so any number of pictures costs no texture work. As the mix rises a wave sweeps across (plus
 * per-particle jitter): each particle lifts off on value noise, swaps colour at the top of its flight and settles
 * into the next picture. The component writes `params.state` from scroll; `frame` copies it into uniforms.
 */
import {
  BufferAttribute,
  BufferGeometry,
  PerspectiveCamera,
  Points,
  Scene,
  ShaderMaterial,
  WebGLRenderer,
} from 'three';
import { loadImage } from './load-image';
import { FallbackError } from './mount';
import type { EffectContext, WebglEffect } from './mount';
import { coverCrop, particleCount, particleGrid, sampleColors } from './particles-math';
import type { Morph } from './particles-math';

export interface ParticleParams {
  /** Same-origin picture URLs, in order (two or more). */
  sources: readonly string[];
  /** Written by the component from scroll, read each frame. */
  state: Morph;
  /** Grid aspect (width / height) the pictures are cropped to. */
  aspect: number;
  /** Clear colour, display-space rgb. */
  background: [number, number, number];
  density: number;
  /** Point size multiplier. */
  size: number;
  /** How far particles fly, multiplier. */
  scatter: number;
  /** Shift the picture toward the inline end on wide screens (room for copy at the start). +1 right, -1 left, 0 centre. */
  shift: number;
}

const FOV = 32;

const VERT = /* glsl */ `
uniform float uMix;
uniform float uTime;
uniform float uSize;
uniform float uAmp;
uniform float uAspect;
uniform float uDir;
attribute vec4 aSeed;
attribute vec3 aFrom;
attribute vec3 aTo;
varying vec3 vCol;
varying float vAlpha;

float h31(vec3 p) {
  p = fract(p * 0.3183099 + 0.1);
  p *= 17.0;
  return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}
float vnoise(vec3 x) {
  vec3 i = floor(x);
  vec3 f = fract(x);
  f = f * f * (3.0 - 2.0 * f);
  return mix(
    mix(mix(h31(i), h31(i + vec3(1, 0, 0)), f.x), mix(h31(i + vec3(0, 1, 0)), h31(i + vec3(1, 1, 0)), f.x), f.y),
    mix(mix(h31(i + vec3(0, 0, 1)), h31(i + vec3(1, 0, 1)), f.x), mix(h31(i + vec3(0, 1, 1)), h31(i + vec3(1, 1, 1)), f.x), f.y),
    f.z);
}

void main() {
  float x01 = position.x / (2.0 * uAspect) + 0.5;
  // The wave runs from the inline start: left to right, or right to left in RTL.
  x01 = uDir > 0.0 ? x01 : 1.0 - x01;
  float d = x01 * 0.55 + aSeed.x * 0.45;
  float t = clamp((uMix - d * 0.5) / 0.5, 0.0, 1.0);
  float bell = sin(t * 3.14159265);
  float swap = smoothstep(0.44, 0.56, t);
  vec3 col = mix(aFrom, aTo, swap);

  vec3 q = position * 1.7 + vec3(uTime * 0.12, 0.0, uTime * 0.08) + aSeed.yzw * 5.0;
  vec3 n = vec3(vnoise(q), vnoise(q + 31.4), vnoise(q + 67.8)) * 2.0 - 1.0;
  vec3 p = position;
  p += vec3((n.x * 0.9 + 0.6) * uDir, n.y * 0.7, n.z * 1.3) * uAmp * bell * (0.45 + aSeed.y);
  p.xy += (vec2(vnoise(q * 2.0 + uTime * 0.3), vnoise(q * 2.0 + 9.0 + uTime * 0.3)) - 0.5) * 0.006;

  vec4 mv = modelViewMatrix * vec4(p, 1.0);
  gl_Position = projectionMatrix * mv;
  float luma = dot(col, vec3(0.299, 0.587, 0.114));
  vAlpha = (0.35 + 0.65 * smoothstep(0.03, 0.2, luma)) * (1.0 - 0.3 * bell);
  vCol = col * (1.0 + 0.5 * bell);
  gl_PointSize = uSize / -mv.z * (1.0 + bell * 0.5 + aSeed.z * 0.25 * bell);
}`;

const FRAG = /* glsl */ `
precision highp float;
varying vec3 vCol;
varying float vAlpha;
void main() {
  vec2 c = gl_PointCoord - 0.5;
  float r = dot(c, c);
  if (r > 0.25) discard;
  gl_FragColor = vec4(vCol, vAlpha * (1.0 - smoothstep(0.12, 0.25, r)));
}`;

/** Draws a picture to a cols x rows canvas (centre-cropped to the grid's aspect) and returns its pixels. */
async function samplePicture(src: string, cols: number, rows: number): Promise<Uint8ClampedArray> {
  const img = await loadImage(src);
  const c = document.createElement('canvas');
  c.width = cols;
  c.height = rows;
  const g = c.getContext('2d', { willReadFrequently: true });
  if (!g) throw new FallbackError('No 2d canvas');
  const crop = coverCrop(img.naturalWidth, img.naturalHeight, cols / rows);
  g.drawImage(img, crop.x, crop.y, crop.w, crop.h, 0, 0, cols, rows);
  try {
    return g.getImageData(0, 0, cols, rows).data;
  } catch {
    throw new FallbackError(`Picture is cross-origin: ${src}`);
  }
}

export async function create(ctx: EffectContext<ParticleParams>): Promise<WebglEffect> {
  const { canvas, host, params, phone } = ctx;
  if (params.sources.length < 2) throw new FallbackError('Two pictures are needed');
  const { cols, rows } = particleGrid(particleCount(phone, params.density), params.aspect);
  const count = cols * rows;
  const pictures = await Promise.all(params.sources.map((s) => samplePicture(s, cols, rows)));
  const colours = pictures.map((px) => sampleColors(px, count));

  const aspect = cols / rows;
  const position = new Float32Array(count * 3);
  const seed = new Float32Array(count * 4);
  for (let i = 0; i < count; i++) {
    const col = i % cols;
    const row = (i / cols) | 0;
    position[i * 3] = ((col + 0.5) / cols - 0.5) * 2 * aspect;
    position[i * 3 + 1] = 1 - ((row + 0.5) / rows) * 2;
    seed[i * 4] = Math.random();
    seed[i * 4 + 1] = Math.random();
    seed[i * 4 + 2] = Math.random();
    seed[i * 4 + 3] = Math.random();
  }

  const renderer = new WebGLRenderer({ canvas, antialias: false, alpha: false, powerPreference: 'high-performance' });
  const [br, bg, bb] = params.background;
  renderer.setClearColor((Math.round(br * 255) << 16) | (Math.round(bg * 255) << 8) | Math.round(bb * 255), 1);
  const geometry = new BufferGeometry();
  const fromAttr = new BufferAttribute(new Uint8Array(colours[0]!), 3, true);
  const toAttr = new BufferAttribute(new Uint8Array(colours[1]!), 3, true);
  geometry.setAttribute('position', new BufferAttribute(position, 3));
  geometry.setAttribute('aSeed', new BufferAttribute(seed, 4));
  geometry.setAttribute('aFrom', fromAttr);
  geometry.setAttribute('aTo', toAttr);
  const dir = getComputedStyle(host).direction === 'rtl' ? -1 : 1;
  const material = new ShaderMaterial({
    vertexShader: VERT,
    fragmentShader: FRAG,
    transparent: true,
    depthTest: false,
    depthWrite: false,
    uniforms: {
      uMix: { value: 0 },
      uTime: { value: 0 },
      uSize: { value: 4 },
      uAmp: { value: 0.62 * params.scatter },
      uAspect: { value: aspect },
      uDir: { value: dir },
    },
  });
  const points = new Points(geometry, material);
  points.frustumCulled = false;
  const scene = new Scene();
  scene.add(points);
  const camera = new PerspectiveCamera(FOV, 1, 0.1, 50);
  const tanHalf = Math.tan((FOV * Math.PI) / 360);
  const u = material.uniforms;
  let pairFrom = 0;
  let pairTo = 1;

  const applyPair = (from: number, to: number) => {
    const a = colours[Math.min(colours.length - 1, Math.max(0, from))]!;
    const b = colours[Math.min(colours.length - 1, Math.max(0, to))]!;
    (fromAttr.array as Uint8Array).set(a);
    (toAttr.array as Uint8Array).set(b);
    fromAttr.needsUpdate = true;
    toAttr.needsUpdate = true;
    pairFrom = from;
    pairTo = to;
  };

  return {
    renderer,
    resize(width, height, pixelRatio) {
      renderer.setPixelRatio(pixelRatio);
      renderer.setSize(width, height, false);
      const va = width / height;
      // Cover the viewport with the picture; on wide screens optionally push it toward the inline end, but never
      // further than the picture overhangs the frame, or a bar of background shows at the inline start.
      const visibleH = Math.min(2, (2 * aspect) / va);
      const overhang = Math.max(0, (2 * aspect - visibleH * va) / 2);
      const push = va > 1.2 ? Math.min(0.09 * visibleH * va, overhang) * params.shift : 0;
      camera.aspect = va;
      camera.position.set(-push * dir, 0, visibleH / (2 * tanHalf));
      camera.updateProjectionMatrix();
      const pxPerUnit = (height * pixelRatio) / (2 * tanHalf);
      u.uSize!.value = (2 / rows) * 1.5 * pxPerUnit * params.size;
    },
    frame(time) {
      const s = params.state;
      if (s.from !== pairFrom || s.to !== pairTo) applyPair(s.from, s.to);
      u.uMix!.value = s.mix;
      u.uTime!.value = time;
      renderer.render(scene, camera);
    },
    dispose() {
      geometry.dispose();
      material.dispose();
    },
  };
}
