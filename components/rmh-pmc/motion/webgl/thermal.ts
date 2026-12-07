/**
 * The thermal reveal: a lazily imported three.js effect (see mount.ts).
 *
 * The hero <video> is the texture. A half-resolution ping-pong pair of render targets holds a decaying trail
 * (density in R, a flow vector in GB, biased by 0.5): each frame the previous trail is advected a little along its
 * own flow, blurred, faded (~1.2s) and the pointer's capsule is splatted in. The output shader draws the plain,
 * graded frame and, where the trail is, the same frame's luma remapped to a thermal palette, nudged along the flow
 * so the edge looks liquid.
 *
 * With a fine pointer the splat follows the mouse; with touch, or after the mouse has been idle, it drifts on a
 * slow Lissajous path. Nothing in `frame` allocates.
 */
import {
  BufferAttribute,
  BufferGeometry,
  HalfFloatType,
  LinearFilter,
  Mesh,
  NoColorSpace,
  OrthographicCamera,
  Scene,
  ShaderMaterial,
  UnsignedByteType,
  Vector2,
  VideoTexture,
  WebGLRenderTarget,
  WebGLRenderer,
} from 'three';
import type { EffectContext, WebglEffect } from './mount';
import { lissajous, thermalGlsl, trailDecay, trailSize } from './thermal-math';

export interface ThermalParams {
  video: HTMLVideoElement;
  /** Receives pointer moves (the whole hero, so the text above the canvas does not block them). */
  pointerTarget: HTMLElement;
  /** The hero's dark overlay alpha, applied to the plain frame so the canvas matches the video it covers. */
  dim: number;
  finePointer: boolean;
}

const VERT = /* glsl */ `
varying vec2 vUv;
void main() {
  vUv = position.xy * 0.5 + 0.5;
  gl_Position = vec4(position.xy, 0.0, 1.0);
}`;

const TRAIL_FRAG = /* glsl */ `
precision highp float;
uniform sampler2D uPrev;
uniform vec2 uTexel;
uniform vec2 uA;
uniform vec2 uB;
uniform vec2 uVel;
uniform float uAspect;
uniform float uRadius;
uniform float uStrength;
uniform float uDecay;
uniform float uVelDecay;
uniform float uAdvect;
uniform float uInit;
varying vec2 vUv;
vec2 flow(vec4 s) { return (s.gb - 0.5) * 2.0; }
void main() {
  if (uInit > 0.5) { gl_FragColor = vec4(0.0, 0.5, 0.5, 1.0); return; }
  vec4 s = texture2D(uPrev, vUv);
  vec2 p = vUv - flow(s) * uAdvect;
  vec4 c = texture2D(uPrev, p);
  vec4 n = texture2D(uPrev, p + vec2(uTexel.x, 0.0)) + texture2D(uPrev, p - vec2(uTexel.x, 0.0))
         + texture2D(uPrev, p + vec2(0.0, uTexel.y)) + texture2D(uPrev, p - vec2(0.0, uTexel.y));
  n *= 0.25;
  float d = mix(c.r, n.r, 0.5);
  vec2 v = mix(flow(c), flow(n), 0.5);
  vec2 asp = vec2(uAspect, 1.0);
  vec2 pa = (vUv - uA) * asp;
  vec2 ba = (uB - uA) * asp;
  float h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-6), 0.0, 1.0);
  float dist = length(pa - ba * h);
  float g = exp(-(dist * dist) / (uRadius * uRadius));
  d += g * uStrength;
  v += uVel * g;
  d = max(d * uDecay - 0.006, 0.0);
  v *= uVelDecay;
  gl_FragColor = vec4(min(d, 1.0), clamp(v, -1.0, 1.0) * 0.5 + 0.5, 1.0);
}`;

const OUT_FRAG = /* glsl */ `
precision highp float;
uniform sampler2D uVideo;
uniform sampler2D uTrail;
uniform vec2 uCover;
uniform float uDim;
varying vec2 vUv;
${thermalGlsl()}
vec2 cover(vec2 uv) { return (uv - 0.5) * uCover + 0.5; }
void main() {
  vec4 t = texture2D(uTrail, vUv);
  vec2 fl = (t.gb - 0.5) * 2.0;
  float m = smoothstep(0.07, 0.5, t.r);
  vec3 plain = texture2D(uVideo, cover(vUv)).rgb;
  float pl = dot(plain, vec3(0.299, 0.587, 0.114));
  plain = ((mix(vec3(pl), plain, 0.78) - 0.5) * 1.06 + 0.5) * 0.96 * (1.0 - uDim);
  vec3 src = texture2D(uVideo, cover(vUv + fl * 0.035 * m)).rgb;
  float l = dot(src, vec3(0.299, 0.587, 0.114));
  l = pow(smoothstep(0.02, 0.78, l), 0.75);
  vec3 th = thermal(l);
  // No rim: a glowing edge reads as a neon outline. The sensor view simply bleeds in where the trail is.
  vec3 col = mix(plain, th, m);
  gl_FragColor = vec4(col, 1.0);
}`;

export function create(ctx: EffectContext<ThermalParams>): WebglEffect {
  const { canvas, params, phone } = ctx;
  const renderer = new WebGLRenderer({ canvas, antialias: false, alpha: false, powerPreference: 'high-performance' });
  renderer.autoClear = true;

  const videoTexture = new VideoTexture(params.video);
  videoTexture.colorSpace = NoColorSpace;
  videoTexture.minFilter = LinearFilter;
  videoTexture.generateMipmaps = false;

  const floatOk = renderer.extensions.has('EXT_color_buffer_float') || renderer.extensions.has('EXT_color_buffer_half_float');
  const trailType = floatOk ? HalfFloatType : UnsignedByteType;
  const makeTarget = (w: number, h: number) =>
    new WebGLRenderTarget(w, h, {
      type: trailType,
      minFilter: LinearFilter,
      magFilter: LinearFilter,
      depthBuffer: false,
      stencilBuffer: false,
    });
  let targetA = makeTarget(16, 16);
  let targetB = makeTarget(16, 16);

  const geometry = new BufferGeometry();
  geometry.setAttribute('position', new BufferAttribute(new Float32Array([-1, -1, 0, 3, -1, 0, -1, 3, 0]), 3));
  const camera = new OrthographicCamera(-1, 1, 1, -1, 0, 1);
  const trailMaterial = new ShaderMaterial({
    vertexShader: VERT,
    fragmentShader: TRAIL_FRAG,
    depthTest: false,
    depthWrite: false,
    uniforms: {
      uPrev: { value: targetA.texture },
      uTexel: { value: new Vector2(1, 1) },
      uA: { value: new Vector2(0.5, 0.5) },
      uB: { value: new Vector2(0.5, 0.5) },
      uVel: { value: new Vector2() },
      uAspect: { value: 1 },
      uRadius: { value: 0.085 },
      uStrength: { value: 0 },
      uDecay: { value: 1 },
      uVelDecay: { value: 1 },
      uAdvect: { value: 0 },
      uInit: { value: 1 },
    },
  });
  const outMaterial = new ShaderMaterial({
    vertexShader: VERT,
    fragmentShader: OUT_FRAG,
    depthTest: false,
    depthWrite: false,
    uniforms: {
      uVideo: { value: videoTexture },
      uTrail: { value: targetA.texture },
      uCover: { value: new Vector2(1, 1) },
      uDim: { value: params.dim },
    },
  });
  const quad = new Mesh(geometry, trailMaterial);
  quad.frustumCulled = false;
  const scene = new Scene();
  scene.add(quad);

  // Pointer state, all preallocated.
  const target = { x: 0.5, y: 0.5 };
  const cur = { x: 0.5, y: 0.5 };
  const prev = { x: 0.5, y: 0.5 };
  const path = { x: 0.5, y: 0.5 };
  let lastMove = -100;
  let now = 0;
  let initPasses = 2;
  let wasIdle = true;
  let aspect = 1;

  const onMove = (e: PointerEvent) => {
    if (e.pointerType === 'touch') return;
    // The canvas fills the media layer, which the home hero scales while scrolling out: map to what is visible.
    const r = canvas.getBoundingClientRect();
    if (r.width < 1 || r.height < 1) return;
    target.x = (e.clientX - r.left) / r.width;
    target.y = 1 - (e.clientY - r.top) / r.height;
    lastMove = now;
  };
  if (params.finePointer) params.pointerTarget.addEventListener('pointermove', onMove, { passive: true });

  const runTrail = (read: WebGLRenderTarget, write: WebGLRenderTarget) => {
    trailMaterial.uniforms.uPrev!.value = read.texture;
    renderer.setRenderTarget(write);
    renderer.render(scene, camera);
  };

  return {
    renderer,
    resize(width, height, pixelRatio) {
      renderer.setPixelRatio(pixelRatio);
      renderer.setSize(width, height, false);
      aspect = width / height;
      const size = trailSize(width, height, phone);
      targetA.setSize(size.w, size.h);
      targetB.setSize(size.w, size.h);
      (trailMaterial.uniforms.uTexel!.value as Vector2).set(1 / size.w, 1 / size.h);
      trailMaterial.uniforms.uAspect!.value = aspect;
      initPasses = 2;
      const vw = params.video.videoWidth || 16;
      const vh = params.video.videoHeight || 9;
      const va = vw / vh;
      (outMaterial.uniforms.uCover!.value as Vector2).set(aspect > va ? 1 : aspect / va, aspect > va ? va / aspect : 1);
    },
    frame(time, dt) {
      now = time;
      const idle = !params.finePointer || time - lastMove > 3.5;
      if (idle) {
        lissajous(time, path);
        target.x = path.x;
        target.y = path.y;
      }
      if (wasIdle && !idle) {
        // Taking over from the drift: start at the pointer, not a streak across the screen.
        cur.x = target.x;
        cur.y = target.y;
      }
      wasIdle = idle;
      const follow = 1 - Math.exp(-dt * (idle ? 3 : 16));
      prev.x = cur.x;
      prev.y = cur.y;
      cur.x += (target.x - cur.x) * follow;
      cur.y += (target.y - cur.y) * follow;

      const u = trailMaterial.uniforms;
      const dx = cur.x - prev.x;
      const dy = cur.y - prev.y;
      const speed = Math.sqrt(dx * dx * aspect * aspect + dy * dy);
      (u.uA!.value as Vector2).set(prev.x, prev.y);
      (u.uB!.value as Vector2).set(cur.x, cur.y);
      (u.uVel!.value as Vector2).set(Math.max(-1, Math.min(1, dx * 30)), Math.max(-1, Math.min(1, dy * 30)));
      u.uStrength!.value = idle ? 0.38 : Math.min(0.95, 0.35 + speed * 40);
      u.uDecay!.value = trailDecay(dt);
      u.uVelDecay!.value = Math.exp(-dt * 2.4);
      u.uAdvect!.value = 0.004 * Math.min(dt * 60, 3);

      videoTexture.update();
      quad.material = trailMaterial;
      if (initPasses > 0) {
        u.uInit!.value = 1;
        runTrail(targetA, targetB);
        runTrail(targetB, targetA);
        u.uInit!.value = 0;
        initPasses = 0;
      }
      runTrail(targetA, targetB);
      const swap = targetA;
      targetA = targetB;
      targetB = swap;

      outMaterial.uniforms.uTrail!.value = targetA.texture;
      quad.material = outMaterial;
      renderer.setRenderTarget(null);
      renderer.render(scene, camera);
    },
    dispose() {
      params.pointerTarget.removeEventListener('pointermove', onMove);
      targetA.dispose();
      targetB.dispose();
      videoTexture.dispose();
      geometry.dispose();
      trailMaterial.dispose();
      outMaterial.dispose();
    },
  };
}
