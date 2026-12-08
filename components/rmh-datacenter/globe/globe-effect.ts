/**
 * The index page's night-side globe: one lazily imported three.js context, one draw call.
 *
 * A unit sphere carries NASA's Black Marble night lights through a fragment shader that tints the grey texture to
 * sodium amber and lifts its gamma so a city reads as a lamp. The six campuses are not meshes: the shader draws a ring
 * on the surface at each campus's real longitude and latitude, its radius growing with the square root of the campus's
 * megawatts, and the campus the reader is on pulses for a few cycles after the camera arrives. The camera follows the
 * descent in `lib/datacenter/globe-view.ts` (the same arithmetic the still poster's pins use), eased toward the stop
 * the page's scroll names.
 *
 * It renders only while something changes: the loop reports rest once the camera has arrived and the pulse has run
 * its cycles, and the page wakes it on the next scroll. The pixel ratio is clamped by the mount (1.5, and 1 on phones).
 */
import {
  Color,
  LinearFilter,
  Mesh,
  NoColorSpace,
  PerspectiveCamera,
  Scene,
  ShaderMaterial,
  SphereGeometry,
  Texture,
  Vector4,
  WebGLRenderer,
} from 'three';
import { loadImage } from '@/components/venture-fx/webgl/load-image';
import type { EffectContext, WebglEffect } from '@/components/venture-fx/webgl/mount';
import { CAMPUSES } from '@/lib/datacenter/campuses';
import { CAMPUS_COORDS } from '@/lib/datacenter/network';
import {
  GLOBE_FOV_DEG,
  lonLatToVec,
  ringRadius,
  scaledDist,
  seatFor,
  viewAt,
  type Stage,
} from '@/lib/datacenter/globe-view';

export interface GlobeParams {
  texture: string;
  stages: Stage[];
  /** The stop the page's scroll names, fractional. Written by the page, read each frame. */
  stage: number;
  /** The integer stop the caption shows (the campus that pulses), or -1. */
  active: number;
  /** Mirrors the seat for a right-to-left page. */
  rtl: boolean;
}

const VERT = /* glsl */ `
varying vec3 vP;
varying vec3 vN;
varying vec3 vV;
void main() {
  vP = position;
  vN = normalize(normalMatrix * normal);
  vec4 mv = modelViewMatrix * vec4(position, 1.0);
  vV = -mv.xyz;
  gl_Position = projectionMatrix * mv;
}`;

const FRAG = /* glsl */ `
precision highp float;
varying vec3 vP;
varying vec3 vN;
varying vec3 vV;
uniform sampler2D uTex;
uniform vec4 uPins[6];
uniform float uActive;
uniform float uPulse;
void main() {
  vec3 n = normalize(vP);
  vec2 uv = vec2(atan(n.x, n.z) / 6.2831853 + 0.5, asin(clamp(n.y, -1.0, 1.0)) / 3.1415927 + 0.5);
  float lamp = pow(texture2D(uTex, uv).r, 0.62);
  // graphite duotone: shadows #101214, highlights a warm white; the pins below are the only colour
  vec3 col = mix(vec3(0.0627, 0.0706, 0.0784), vec3(0.953, 0.937, 0.902), clamp(lamp * 1.1, 0.0, 1.0));
  float rim = pow(1.0 - clamp(dot(normalize(vN), normalize(vV)), 0.0, 1.0), 3.0);
  col += vec3(0.10, 0.11, 0.12) * rim;
  vec3 pin = vec3(1.0, 0.702, 0.278);
  for (int i = 0; i < 6; i++) {
    float r = uPins[i].w;
    float d = acos(clamp(dot(n, uPins[i].xyz), -1.0, 1.0));
    float on = 1.0 - step(0.5, abs(float(i) - uActive));
    float ring = 1.0 - smoothstep(0.0, 0.0052 + 0.0016 * on, abs(d - r));
    float core = 1.0 - smoothstep(r * 0.10, r * 0.16, d);
    float pr = r * (1.0 + 1.5 * uPulse);
    float pulse = on * step(0.0, uPulse) * (1.0 - smoothstep(0.0, 0.0028, abs(d - pr))) * (1.0 - uPulse);
    float a = max(max(ring * (0.55 + 0.45 * on), core * (0.35 + 0.65 * on)), pulse);
    col = mix(col, pin, a);
  }
  gl_FragColor = vec4(col, 1.0);
}`;

const PULSE_SECONDS = 1.6;
const PULSE_CYCLES = 3;

export async function create(ctx: EffectContext<GlobeParams>): Promise<WebglEffect> {
  const { canvas, params } = ctx;
  const img = await loadImage(params.texture);
  const tex = new Texture(img);
  tex.colorSpace = NoColorSpace;
  tex.generateMipmaps = false;
  tex.minFilter = LinearFilter;
  tex.magFilter = LinearFilter;
  tex.needsUpdate = true;

  const renderer = new WebGLRenderer({ canvas, antialias: true, alpha: false, powerPreference: 'high-performance' });
  renderer.setClearColor(new Color('#101214'), 1);

  const pins = CAMPUSES.map((c) => {
    const at = CAMPUS_COORDS[c.code]!;
    const v = lonLatToVec(at.lon, at.lat);
    return new Vector4(v[0], v[1], v[2], ringRadius(c.megawatts));
  });
  // The shader's pin index is the campus's position among the stages' campus stops, so the active stop names a pin.
  const pinOf = (stage: Stage | undefined) => (stage?.campus ? CAMPUSES.indexOf(stage.campus) : -1);

  const material = new ShaderMaterial({
    vertexShader: VERT,
    fragmentShader: FRAG,
    uniforms: { uTex: { value: tex }, uPins: { value: pins }, uActive: { value: -1 }, uPulse: { value: -1 } },
  });
  const geometry = new SphereGeometry(1, ctx.phone ? 64 : 96, ctx.phone ? 40 : 64);
  const scene = new Scene();
  scene.add(new Mesh(geometry, material));
  const camera = new PerspectiveCamera(GLOBE_FOV_DEG, 1, 0.1, 40);

  let w = 1;
  let h = 1;
  let cur = params.stage;
  let lastActive = -2;
  let pulseStart = 0;

  const place = () => {
    const aspect = w / h;
    const view = viewAt(params.stages, cur);
    const dir = lonLatToVec(view.lon, view.lat);
    const d = scaledDist(view.dist, aspect);
    camera.position.set(dir[0] * d, dir[1] * d, dir[2] * d);
    camera.up.set(0, 1, 0);
    camera.lookAt(0, 0, 0);
    camera.aspect = aspect;
    const seat = seatFor(aspect);
    const sx = params.rtl ? -seat.x : seat.x;
    camera.setViewOffset(w, h, -sx * w, seat.y * h, w, h);
  };

  return {
    renderer,
    resize(width, height, pixelRatio) {
      w = width;
      h = height;
      renderer.setPixelRatio(pixelRatio);
      renderer.setSize(width, height, false);
      place();
    },
    frame(time, dt) {
      const target = params.stage;
      cur = dt > 0 ? cur + (target - cur) * (1 - Math.exp(-dt * 5.5)) : cur;
      const settled = Math.abs(target - cur) < 0.0015;
      if (settled) cur = target;
      const active = params.active;
      if (active !== lastActive) {
        lastActive = active;
        pulseStart = time;
      }
      const stage = params.stages[active];
      const pin = stage?.kind === 'campus' ? pinOf(stage) : -1;
      const pulseAge = (time - pulseStart) / PULSE_SECONDS;
      const pulsing = pin >= 0 && pulseAge < PULSE_CYCLES;
      material.uniforms.uActive!.value = pin;
      material.uniforms.uPulse!.value = pulsing ? pulseAge % 1 : -1;
      place();
      renderer.render(scene, camera);
      return !(settled && !pulsing);
    },
    dispose() {
      geometry.dispose();
      material.dispose();
      tex.dispose();
    },
  };
}
