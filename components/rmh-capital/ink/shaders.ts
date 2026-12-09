/**
 * The ink's shaders: a ShaderMaterial port of shadergradient's "defaults" plane (MIT, ruucm and stone-skipper; see
 * LICENSE.shadergradient.md). Upstream runs these lines inside a MeshPhysicalMaterial through onBeforeCompile; under
 * its ambient-only halo light that shading is a constant factor, so a plain ShaderMaterial gives the same picture with
 * no shader chunks (several of which three 0.187 no longer has). Strings only: no three import, so the tests and the
 * entry can read the parameters without pulling three in.
 *
 * Kept from upstream: the vertex displacement `0.75 * cnoise(0.43 * position * density + time * speed)` along the
 * normal, and the colour mix `mix(mix(c1, c2, smoothstep(-3, 3, x)), c3, z)`. Changed: z is clamped to 0..1 and scaled
 * by `uZ`, so the colours never extrapolate past the palette (the unclamped mix drops to 3.9:1 on paper). The pointer
 * pulls both mix positions toward a point of the palette (paper never leaves it), and the hero's glow lifts the colour toward white near the pointer (deep ground only: brighter is more contrast there).
 */
import { CNOISE } from './glsl/noise';
import { PULL } from './palette';

export const INK_VERTEX = /* glsl */ `${CNOISE}
uniform float uTime;
uniform float uSpeed;
uniform float uNoiseDensity;
uniform float uNoiseStrength;
varying vec3 vPos;

void main() {
  float t = uTime * uSpeed;
  float distortion = 0.75 * cnoise(0.43 * position * uNoiseDensity + t);
  vec3 pos = position + normal * distortion * uNoiseStrength;
  vPos = pos;
  gl_Position = projectionMatrix * modelViewMatrix * vec4(pos, 1.0);
}
`;

export const INK_FRAGMENT = /* glsl */ `
uniform vec3 uC1;
uniform vec3 uC2;
uniform vec3 uC3;
uniform float uLight;
uniform float uZ;
uniform float uGlow;
uniform vec2 uGlowAt;
uniform vec4 uRegion;
uniform vec2 uPtr;
uniform vec2 uPtrK;
uniform float uPull;
uniform float uLift;
varying vec3 vPos;

void main() {
  vec2 uv = (gl_FragCoord.xy - uRegion.xy) / uRegion.zw;
  float xs = smoothstep(-3.0, 3.0, vPos.x);
  float zs = clamp(vPos.z * uZ, 0.0, 1.0);
  float k = 0.0;
  if (uPull > 0.0) {
    k = (1.0 - smoothstep(0.0, 1.0, length((uv - uPtr) * uPtrK))) * uPull;
    xs = mix(xs, ${PULL.x.toFixed(3)}, k);
    zs = mix(zs, ${PULL.z.toFixed(3)}, k);
  }
  vec3 c = mix(mix(uC1, uC2, xs), uC3, zs) * uLight;
  c = mix(c, vec3(1.0), uLift * k);
  if (uGlow > 0.0) {
    vec2 d = (uv - uGlowAt) * vec2(uRegion.z / uRegion.w, 1.0);
    c = mix(c, vec3(1.0), uGlow * (1.0 - smoothstep(0.0, 0.9, length(d))));
  }
  gl_FragColor = vec4(clamp(c, 0.0, 1.0), 1.0);
}
`;

/** One look of the field: the noise and the colour mix. Speed is folded into the phase, so it is 1 here. */
export interface InkLook {
  density: number;
  strength: number;
  /** The halo preset's light: ambient 1.2 * PI through the physical material comes to 0.8 * 1.2. */
  light: number;
  /** Scale on z before the clamp: lower keeps more of c1 and c2. */
  z: number;
}

/** The shared field every heading samples: shadergradient's halo preset, gentler. */
export const FIELD_LOOK: InkLook = { density: 1.3, strength: 4, light: 0.96, z: 0.42 };
/** The end wordmark's own window: stronger noise, full z. */
export const HERO_LOOK: InkLook = { density: 1.45, strength: 5, light: 0.96, z: 0.6 };

/** The halo preset's mesh and camera (Geometry.tsx, presets.ts): a 10 x 10 plane, 1 x 192 segments. */
export const HALO = {
  plane: { size: 10, segX: 1, segY: 192 },
  position: [-1.4, 0, 0] as const,
  /** Degrees. */
  rotation: [0, 10, 50] as const,
  camera: { fov: 45, distance: 3.6 },
} as const;
