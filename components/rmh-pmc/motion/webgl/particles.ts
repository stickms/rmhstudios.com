/**
 * Particle disintegration for the Los Sueños chapters on the Newsroom page: a lazily imported three.js effect (see mount.ts).
 *
 * One `Points` cloud on a fixed grid. Each particle carries its colour from all three pictures (sampled from
 * same-origin posters drawn to a small canvas) and picks two by uniform, so a morph costs no texture work. As the
 * mix rises a wave sweeps left to right (plus per-particle jitter): each particle lifts off on curl-like value
 * noise, swaps colour at the top of its flight and settles into the next picture. The page writes `params.state`
 * from scroll; `frame` only copies it into uniforms.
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
import { FallbackError } from './mount';
import type { EffectContext, WebglEffect } from './mount';
import { PARTICLE_ASPECT, particleCount, particleGrid } from './particles-math';
import type { Morph } from './particles-math';

export interface ParticleParams {
  /** Same-origin picture URLs, in order. */
  sources: readonly string[];
  /** Written by the page from scroll, read each frame. */
  state: Morph;
}

const FOV = 32;

const VERT = /* glsl */ `
uniform float uFrom;
uniform float uTo;
uniform float uMix;
uniform float uTime;
uniform float uSize;
uniform float uAmp;
uniform float uAspect;
attribute vec4 aSeed;
attribute vec3 aA;
attribute vec3 aB;
attribute vec3 aC;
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
vec3 pick(float i) { return i < 0.5 ? aA : (i < 1.5 ? aB : aC); }

void main() {
  float x01 = position.x / (2.0 * uAspect) + 0.5;
  float d = x01 * 0.55 + aSeed.x * 0.45;
  float t = clamp((uMix - d * 0.5) / 0.5, 0.0, 1.0);
  float bell = sin(t * 3.14159265);
  float swap = smoothstep(0.44, 0.56, t);
  vec3 col = mix(pick(uFrom), pick(uTo), swap);

  vec3 q = position * 1.7 + vec3(uTime * 0.12, 0.0, uTime * 0.08) + aSeed.yzw * 5.0;
  vec3 n = vec3(vnoise(q), vnoise(q + 31.4), vnoise(q + 67.8)) * 2.0 - 1.0;
  vec3 p = position;
  p += vec3(n.x * 0.9 + 0.6, n.y * 0.7, n.z * 1.3) * uAmp * bell * (0.45 + aSeed.y);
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
  const img = new Image();
  img.decoding = 'async';
  img.src = src;
  try {
    await img.decode();
  } catch {
    throw new FallbackError(`Picture failed to load: ${src}`);
  }
  const c = document.createElement('canvas');
  c.width = cols;
  c.height = rows;
  const g = c.getContext('2d', { willReadFrequently: true });
  if (!g) throw new FallbackError('No 2d canvas');
  const want = cols / rows;
  let sw = img.naturalWidth;
  let sh = img.naturalHeight;
  if (sw / sh > want) sw = sh * want;
  else sh = sw / want;
  g.drawImage(img, (img.naturalWidth - sw) / 2, (img.naturalHeight - sh) / 2, sw, sh, 0, 0, cols, rows);
  return g.getImageData(0, 0, cols, rows).data;
}

export async function create(ctx: EffectContext<ParticleParams>): Promise<WebglEffect> {
  const { canvas, params, phone } = ctx;
  const { cols, rows } = particleGrid(particleCount(phone));
  const pictures = await Promise.all(params.sources.map((s) => samplePicture(s, cols, rows)));
  if (pictures.length < 3) throw new FallbackError('Three pictures are needed');

  const count = cols * rows;
  const aspect = cols / rows;
  const position = new Float32Array(count * 3);
  const seed = new Float32Array(count * 4);
  const colour = [0, 1, 2].map(() => new Uint8Array(count * 3));
  for (let i = 0; i < count; i++) {
    const col = i % cols;
    const row = (i / cols) | 0;
    position[i * 3] = ((col + 0.5) / cols - 0.5) * 2 * aspect;
    position[i * 3 + 1] = 1 - ((row + 0.5) / rows) * 2;
    seed[i * 4] = Math.random();
    seed[i * 4 + 1] = Math.random();
    seed[i * 4 + 2] = Math.random();
    seed[i * 4 + 3] = Math.random();
    for (let k = 0; k < 3; k++) {
      const px = pictures[k]!;
      for (let ch = 0; ch < 3; ch++) {
        // A little lift: these are night pictures, and particles read dimmer than the pixels they stand for.
        const v = px[i * 4 + ch]! / 255;
        colour[k]![i * 3 + ch] = Math.min(255, Math.round(255 * Math.pow(v, 0.82) * 1.18));
      }
    }
  }

  const renderer = new WebGLRenderer({ canvas, antialias: false, alpha: false, powerPreference: 'high-performance' });
  renderer.setClearColor(0x000000, 1);
  const geometry = new BufferGeometry();
  geometry.setAttribute('position', new BufferAttribute(position, 3));
  geometry.setAttribute('aSeed', new BufferAttribute(seed, 4));
  geometry.setAttribute('aA', new BufferAttribute(colour[0]!, 3, true));
  geometry.setAttribute('aB', new BufferAttribute(colour[1]!, 3, true));
  geometry.setAttribute('aC', new BufferAttribute(colour[2]!, 3, true));
  const material = new ShaderMaterial({
    vertexShader: VERT,
    fragmentShader: FRAG,
    transparent: true,
    depthTest: false,
    depthWrite: false,
    uniforms: {
      uFrom: { value: 0 },
      uTo: { value: 1 },
      uMix: { value: 0 },
      uTime: { value: 0 },
      uSize: { value: 4 },
      uAmp: { value: 0.62 },
      uAspect: { value: aspect },
    },
  });
  const points = new Points(geometry, material);
  points.frustumCulled = false;
  const scene = new Scene();
  scene.add(points);
  const camera = new PerspectiveCamera(FOV, 1, 0.1, 50);
  const tanHalf = Math.tan((FOV * Math.PI) / 360);
  const u = material.uniforms;

  return {
    renderer,
    resize(width, height, pixelRatio) {
      renderer.setPixelRatio(pixelRatio);
      renderer.setSize(width, height, false);
      const va = width / height;
      // Cover the viewport with the picture; on wide screens push it away from the copy side (right in LTR, left in RTL).
      const visibleH = Math.min(2, (2 * PARTICLE_ASPECT) / va);
      camera.aspect = va;
      const side = getComputedStyle(renderer.domElement).direction === 'rtl' ? -1 : 1;
      camera.position.set(va > 1.2 ? -0.09 * visibleH * va * side : 0, 0, visibleH / (2 * tanHalf));
      camera.updateProjectionMatrix();
      const pxPerUnit = (height * pixelRatio) / (2 * tanHalf);
      u.uSize!.value = (2 / rows) * 1.5 * pxPerUnit;
    },
    frame(time) {
      const s = params.state;
      u.uFrom!.value = s.from;
      u.uTo!.value = s.to;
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
