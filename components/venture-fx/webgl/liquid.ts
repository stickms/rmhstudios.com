/**
 * The liquid reveal: a lazily imported three.js effect (see mount.ts), generalised from RMH PMC's thermal hero.
 *
 * Two pictures are textures: the base (the same picture the page shows as an `<img>` under the canvas) and the
 * reveal. A half-resolution ping-pong pair of render targets holds a decaying trail (density in R, a flow vector in
 * GB, biased by 0.5): each frame the previous trail is advected along its own flow, blurred, faded and the pointer's
 * capsule is splatted in. The output shader shows the reveal where the trail is, nudged along the flow so the edge
 * looks liquid, with an optional tint in the band where the two meet.
 *
 * A fine pointer leads the splat; a finger leads it while it is down; otherwise (and after the mouse has been idle)
 * it drifts on a slow Lissajous path, unless drift is off, in which case the loop rests once the trail has faded and
 * wakes on the next pointer move. Nothing in `frame` allocates.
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
  Texture,
  UnsignedByteType,
  Vector2,
  Vector4,
  WebGLRenderTarget,
  WebGLRenderer,
} from 'three';
import { loadImage } from './load-image';
import type { EffectContext, WebglEffect } from './mount';
import { coverScale, lissajous, trailDecay, trailSize } from './liquid-math';

export interface LiquidParams {
  base: string;
  reveal: string;
  /** Receives pointer moves (the whole section, so overlay text does not block them). */
  pointerTarget: HTMLElement;
  finePointer: boolean;
  /** Brush radius as a fraction of the host's height. */
  radius: number;
  /** Seconds for the trail to fade to 5%. */
  decay: number;
  /** Edge tint, display-space rgb plus strength (0 = none). */
  tint: [number, number, number, number];
  /** Drift on a Lissajous path when no pointer leads. */
  drift: boolean;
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
uniform sampler2D uBase;
uniform sampler2D uReveal;
uniform sampler2D uTrail;
uniform vec2 uCoverBase;
uniform vec2 uCoverReveal;
uniform vec4 uTint;
varying vec2 vUv;
void main() {
  vec4 t = texture2D(uTrail, vUv);
  vec2 fl = (t.gb - 0.5) * 2.0;
  float m = smoothstep(0.07, 0.5, t.r);
  vec3 base = texture2D(uBase, (vUv - 0.5) * uCoverBase + 0.5).rgb;
  vec3 rev = texture2D(uReveal, (vUv + fl * 0.035 * m - 0.5) * uCoverReveal + 0.5).rgb;
  vec3 col = mix(base, rev, m);
  float band = clamp(m * (1.0 - m) * 4.0, 0.0, 1.0);
  col = mix(col, uTint.rgb, band * uTint.a);
  gl_FragColor = vec4(col, 1.0);
}`;

function textureFrom(img: HTMLImageElement): Texture {
  const t = new Texture(img);
  t.colorSpace = NoColorSpace;
  t.minFilter = LinearFilter;
  t.magFilter = LinearFilter;
  t.generateMipmaps = false;
  t.flipY = true;
  t.needsUpdate = true;
  return t;
}

export async function create(ctx: EffectContext<LiquidParams>): Promise<WebglEffect> {
  const { canvas, host, params, phone, wake } = ctx;
  const [baseImg, revealImg] = await Promise.all([loadImage(params.base), loadImage(params.reveal)]);
  const renderer = new WebGLRenderer({ canvas, antialias: false, alpha: false, powerPreference: 'high-performance' });
  renderer.autoClear = true;

  const baseTex = textureFrom(baseImg);
  const revealTex = textureFrom(revealImg);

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
      uRadius: { value: params.radius },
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
      uBase: { value: baseTex },
      uReveal: { value: revealTex },
      uTrail: { value: targetA.texture },
      uCoverBase: { value: new Vector2(1, 1) },
      uCoverReveal: { value: new Vector2(1, 1) },
      uTint: { value: new Vector4(...params.tint) },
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
  let initPasses = 2;
  let wasIdle = true;
  let aspect = 1;
  let touching = false;

  const place = (e: PointerEvent) => {
    const r = host.getBoundingClientRect();
    if (r.width < 1 || r.height < 1) return;
    target.x = (e.clientX - r.left) / r.width;
    target.y = 1 - (e.clientY - r.top) / r.height;
    // rAF timestamps share performance.now()'s clock, and this stays right while the loop rests.
    lastMove = performance.now() / 1000;
    wake();
  };
  const onMove = (e: PointerEvent) => {
    if (e.pointerType === 'touch' && !touching) return;
    if (e.pointerType !== 'touch' && !params.finePointer) return;
    place(e);
  };
  const onDown = (e: PointerEvent) => {
    if (e.pointerType !== 'touch') return;
    touching = true;
    place(e);
  };
  const onUp = (e: PointerEvent) => {
    if (e.pointerType === 'touch') touching = false;
  };
  const pt = params.pointerTarget;
  pt.addEventListener('pointermove', onMove, { passive: true });
  pt.addEventListener('pointerdown', onDown, { passive: true });
  pt.addEventListener('pointerup', onUp, { passive: true });
  pt.addEventListener('pointercancel', onUp, { passive: true });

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
      const cb = coverScale(aspect, baseImg.naturalWidth / baseImg.naturalHeight);
      const cr = coverScale(aspect, revealImg.naturalWidth / revealImg.naturalHeight);
      (outMaterial.uniforms.uCoverBase!.value as Vector2).set(cb.x, cb.y);
      (outMaterial.uniforms.uCoverReveal!.value as Vector2).set(cr.x, cr.y);
    },
    frame(time, dt) {
      const led = touching || (params.finePointer && time - lastMove < 3.5);
      const idle = !led;
      if (idle && params.drift) {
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
      const splat = idle ? (params.drift ? 0.38 : 0) : Math.min(0.95, 0.35 + speed * 40);
      (u.uA!.value as Vector2).set(prev.x, prev.y);
      (u.uB!.value as Vector2).set(cur.x, cur.y);
      (u.uVel!.value as Vector2).set(Math.max(-1, Math.min(1, dx * 30)), Math.max(-1, Math.min(1, dy * 30)));
      u.uStrength!.value = splat;
      u.uRadius!.value = params.radius;
      u.uDecay!.value = trailDecay(dt, params.decay);
      u.uVelDecay!.value = Math.exp(-dt * 2.4);
      u.uAdvect!.value = 0.004 * Math.min(dt * 60, 3);
      (outMaterial.uniforms.uTint!.value as Vector4).set(...params.tint);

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
      // With no drift, rest once the last stroke has faded (the trail is gone well before 2.5x its decay).
      return params.drift || led || time - lastMove < params.decay * 2.5;
    },
    dispose() {
      pt.removeEventListener('pointermove', onMove);
      pt.removeEventListener('pointerdown', onDown);
      pt.removeEventListener('pointerup', onUp);
      pt.removeEventListener('pointercancel', onUp);
      targetA.dispose();
      targetB.dispose();
      baseTex.dispose();
      revealTex.dispose();
      geometry.dispose();
      trailMaterial.dispose();
      outMaterial.dispose();
    },
  };
}
