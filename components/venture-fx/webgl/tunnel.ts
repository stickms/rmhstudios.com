/**
 * The hyperspace tunnel: a lazily imported three.js effect (see mount.ts), generalised from RMH PMC.
 *
 * One instanced draw of thin ribbons on a cylinder around the camera's axis. Each streak has an angle, a radius, a
 * depth phase and a speed multiplier; the vertex shader wraps its depth with `mod`, stretches it with speed and keeps
 * it at least a pixel wide, so nothing is uploaded after the first frame. Streaks take one of three theme colours.
 * The component writes `params.state` from scroll (`tunnelState`); `frame` smooths the speed, advances the travel and
 * writes uniforms. Nothing allocates.
 */
import {
  AdditiveBlending,
  BufferAttribute,
  DoubleSide,
  InstancedBufferAttribute,
  InstancedBufferGeometry,
  Mesh,
  NormalBlending,
  PerspectiveCamera,
  Scene,
  ShaderMaterial,
  Vector3,
  WebGLRenderer,
} from 'three';
import type { EffectContext, WebglEffect } from './mount';
import { streakCount } from './tunnel-math';
import type { TunnelState } from './tunnel-math';

export interface TunnelParams {
  state: TunnelState;
  /** Three streak colours, display-space rgb: the main body, an accent (about 30%) and a rare highlight. */
  colors: [[number, number, number], [number, number, number], [number, number, number]];
  /** Clear colour, display-space rgb. */
  background: [number, number, number];
  /** Additive light (a dark ground) or plain alpha blending (a light ground, where additive would wash out). */
  blend: 'add' | 'normal';
  density: number;
}

const FOV = 72;
const DEPTH = 60;

const VERT = /* glsl */ `
uniform float uTravel;
uniform float uSpeed;
uniform float uFade;
uniform float uDepth;
uniform float uPixel;
uniform vec3 uC0;
uniform vec3 uC1;
uniform vec3 uC2;
attribute vec4 aSeed;
attribute float aTint;
varying float vA;
varying float vX;
varying vec3 vC;

void main() {
  float ang = aSeed.x * 6.2831853;
  float rad = mix(0.9, 5.6, pow(aSeed.y, 0.75));
  float zz = mod(aSeed.z * uDepth + uTravel * mix(0.7, 1.35, aSeed.w), uDepth);
  float d01 = zz / uDepth;
  float len = (0.6 + uSpeed * 3.2) * mix(0.6, 1.7, aSeed.w) * 3.0;
  float zHead = zz - uDepth;
  float z = zHead - (1.0 - position.y) * len;
  vec2 radial = vec2(cos(ang), sin(ang));
  vec2 tang = vec2(-radial.y, radial.x);
  float dist = max(-zHead, 0.1);
  float thick = max(0.014 + aSeed.w * 0.012, uPixel * dist * 1.5);
  vec2 xy = radial * rad + tang * position.x * thick * (0.3 + 0.7 * position.y);
  gl_Position = projectionMatrix * modelViewMatrix * vec4(xy, z, 1.0);

  float inOut = smoothstep(0.0, 0.14, d01) * (1.0 - smoothstep(0.9, 1.0, d01));
  float tail = pow(position.y, 1.7);
  vA = inOut * tail * (0.2 + 0.8 * d01) * (0.55 + uSpeed * 0.9) * uFade;
  vX = position.x;
  vC = mix(mix(uC0, uC1, smoothstep(0.66, 0.72, aTint)), uC2, smoothstep(0.9, 0.94, aTint));
}`;

const FRAG = /* glsl */ `
precision highp float;
varying float vA;
varying float vX;
varying vec3 vC;
void main() {
  float edge = 1.0 - smoothstep(0.2, 0.5, abs(vX));
  gl_FragColor = vec4(vC, clamp(vA * edge, 0.0, 1.0));
}`;

export function create(ctx: EffectContext<TunnelParams>): WebglEffect {
  const { canvas, params, phone } = ctx;
  const count = streakCount(phone, params.density);
  const renderer = new WebGLRenderer({ canvas, antialias: false, alpha: false, powerPreference: 'high-performance' });
  const [br, bg, bb] = params.background;
  renderer.setClearColor((Math.round(br * 255) << 16) | (Math.round(bg * 255) << 8) | Math.round(bb * 255), 1);

  const geometry = new InstancedBufferGeometry();
  geometry.setAttribute('position', new BufferAttribute(new Float32Array([-0.5, 0, 0, 0.5, 0, 0, 0.5, 1, 0, -0.5, 1, 0]), 3));
  geometry.setIndex([0, 1, 2, 0, 2, 3]);
  const seed = new Float32Array(count * 4);
  const tint = new Float32Array(count);
  for (let i = 0; i < count; i++) {
    // Stratified phase so the depth is evenly filled from the first frame.
    seed[i * 4] = Math.random();
    seed[i * 4 + 1] = Math.random();
    seed[i * 4 + 2] = (i + Math.random()) / count;
    seed[i * 4 + 3] = Math.random();
    tint[i] = Math.random();
  }
  geometry.setAttribute('aSeed', new InstancedBufferAttribute(seed, 4));
  geometry.setAttribute('aTint', new InstancedBufferAttribute(tint, 1));
  geometry.instanceCount = count;

  const [c0, c1, c2] = params.colors;
  const material = new ShaderMaterial({
    vertexShader: VERT,
    fragmentShader: FRAG,
    transparent: true,
    depthTest: false,
    depthWrite: false,
    blending: params.blend === 'add' ? AdditiveBlending : NormalBlending,
    // Seen from the axis every ribbon shows the same face, which is its back: cull nothing.
    side: DoubleSide,
    uniforms: {
      uTravel: { value: 0 },
      uSpeed: { value: 0 },
      uFade: { value: 1 },
      uDepth: { value: DEPTH },
      uPixel: { value: 0.002 },
      uC0: { value: new Vector3(...c0) },
      uC1: { value: new Vector3(...c1) },
      uC2: { value: new Vector3(...c2) },
    },
  });
  const mesh = new Mesh(geometry, material);
  mesh.frustumCulled = false;
  const scene = new Scene();
  scene.add(mesh);
  const camera = new PerspectiveCamera(FOV, 1, 0.05, DEPTH + 20);
  const tanHalf = Math.tan((FOV * Math.PI) / 360);
  const u = material.uniforms;
  let travel = 0;
  let speed = 0;

  return {
    renderer,
    resize(width, height, pixelRatio) {
      renderer.setPixelRatio(pixelRatio);
      renderer.setSize(width, height, false);
      camera.aspect = width / height;
      camera.updateProjectionMatrix();
      // World units one CSS pixel spans per unit of distance.
      u.uPixel!.value = (2 * tanHalf) / height;
    },
    frame(time, dt) {
      const s = params.state;
      speed += (s.speed - speed) * (1 - Math.exp(-dt * 4));
      travel += (2.5 + speed * 85) * dt;
      u.uTravel!.value = travel;
      u.uSpeed!.value = speed;
      u.uFade!.value = s.fade;
      camera.rotation.z = s.progress * 0.5 + time * 0.01;
      mesh.visible = s.fade > 0.004;
      renderer.render(scene, camera);
    },
    dispose() {
      geometry.dispose();
      material.dispose();
    },
  };
}
