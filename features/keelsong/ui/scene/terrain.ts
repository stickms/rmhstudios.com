/**
 * The sand. The height function is baked once into a float texture (height, slope x, slope z, coral mask); a grid that
 * follows the camera is displaced from it on the GPU, so the whole sea floor is one draw call.
 *
 * Cost per frame: one 48k-triangle mesh, and per sand pixel one height fetch, procedural ripples and (high quality)
 * a 12-step march toward the sun for dune shadows.
 */
import * as THREE from 'three';
import { REEFS, heightAt, smooth } from '../../engine/terrain';

const SIZE = 1024;
const EXTENT = 2400;
const GRID = 156;

export async function bakeHeights(onProgress: (k: number) => void, floatLinear: boolean): Promise<THREE.DataTexture> {
  const h = new Float32Array(SIZE * SIZE);
  const step = EXTENT / SIZE;
  let slice = performance.now();
  for (let j = 0; j < SIZE; j++) {
    for (let i = 0; i < SIZE; i++) h[j * SIZE + i] = heightAt((i + 0.5) * step - EXTENT / 2, (j + 0.5) * step - EXTENT / 2);
    if (performance.now() - slice > 24) {
      onProgress(j / SIZE);
      await new Promise((r) => setTimeout(r));
      slice = performance.now();
    }
  }
  const data = floatLinear ? new Float32Array(SIZE * SIZE * 4) : new Uint16Array(SIZE * SIZE * 4);
  const put = (i: number, v: number): void => {
    data[i] = floatLinear ? v : THREE.DataUtils.toHalfFloat(v);
  };
  const clamp = (n: number): number => Math.max(0, Math.min(SIZE - 1, n));
  for (let j = 0; j < SIZE; j++) {
    for (let i = 0; i < SIZE; i++) {
      const o = (j * SIZE + i) * 4;
      const x = (i + 0.5) * step - EXTENT / 2;
      const z = (j + 0.5) * step - EXTENT / 2;
      put(o, h[j * SIZE + i]!);
      put(o + 1, (h[j * SIZE + clamp(i + 1)]! - h[j * SIZE + clamp(i - 1)]!) / (2 * step));
      put(o + 2, (h[clamp(j + 1) * SIZE + i]! - h[clamp(j - 1) * SIZE + i]!) / (2 * step));
      let coral = 0;
      for (const r of REEFS) {
        const d = Math.hypot(x - r.x, z - r.z);
        if (d < r.r * 1.5) coral = Math.max(coral, 1 - smooth(r.r * 0.82, r.r * 1.12, d));
      }
      put(o + 3, coral);
    }
  }
  const t = new THREE.DataTexture(data, SIZE, SIZE, THREE.RGBAFormat, floatLinear ? THREE.FloatType : THREE.HalfFloatType);
  t.wrapS = t.wrapT = THREE.MirroredRepeatWrapping;
  t.minFilter = t.magFilter = THREE.LinearFilter;
  t.needsUpdate = true;
  return t;
}

const SHARED = /* glsl */ `
uniform sampler2D uH;
uniform vec4 uKeel;   // x, z, yaw, strength of the wake
uniform vec4 uPit;    // x, z, radius, depth of the sinkhole
uniform vec2 uFoot;   // the player: sand never heaps over the camera
uniform float uTime;
vec4 floorAt(vec2 p) { return textureLod(uH, p / ${EXTENT.toFixed(1)} + 0.5, 0.0); }
float wake(vec2 p) {
  float h = 0.0;
  vec2 d = p - uKeel.xy;
  if (uKeel.w > 0.01 && dot(d, d) < 14400.0) {
    vec2 f = vec2(sin(uKeel.z), cos(uKeel.z));
    float back = -dot(d, f);
    float side = abs(dot(d, vec2(f.y, -f.x)));
    h += 3.4 * exp(-(back * back) / 110.0 - side * side / 34.0);
    float tail = smoothstep(0.0, 14.0, back) * exp(-max(back, 0.0) / 46.0);
    float edge = side - 3.0 - back * 0.16;
    h += tail * (1.9 * exp(-edge * edge / 5.0) - 1.3 * exp(-side * side / 12.0));
    h *= uKeel.w * (0.15 + 0.85 * smoothstep(2.0, 11.0, distance(p, uFoot)));
  }
  vec2 q = p - uPit.xy;
  float r = length(q);
  if (r < uPit.z * 2.0) {
    h -= uPit.w * (1.0 - smoothstep(0.0, uPit.z, r));
    h += uPit.w * 0.16 * sin(r * 1.5 - uTime * 16.0) * (1.0 - smoothstep(uPit.z * 0.7, uPit.z * 1.9, r));
  }
  return h;
}`;

const FRAG_TOOLS = /* glsl */ `
uniform vec3 uSun;
uniform vec3 uSunTint;
uniform float uSquall;
uniform float uDay;
varying vec3 vPos;
float h21(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float vnoise(vec2 p) {
  vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
  return mix(mix(h21(i), h21(i + vec2(1, 0)), f.x), mix(h21(i + vec2(0, 1)), h21(i + vec2(1, 1)), f.x), f.y);
}
/* Broken coral: three octaves, each turned so no grid shows. */
float grit(vec2 p) {
  mat2 m = mat2(0.74, 0.67, -0.67, 0.74);
  return vnoise(p * 1.9) + 0.5 * vnoise(m * p * 4.7) + 0.25 * vnoise(m * m * p * 11.3);
}
/* Wind ripples: height of a warped sine train. Faded where a pixel covers a whole ripple. */
float ripple(vec2 p, float len, float warp) {
  float w = vnoise(p / (len * 9.0)) * warp;
  float s = sin(dot(p, vec2(0.86, 0.51)) * 6.2832 / len + w);
  return s * 0.5 + 0.5 * (1.0 - abs(s));
}`;

export class Terrain {
  readonly mesh: THREE.Mesh;
  readonly uniforms: Record<string, THREE.IUniform>;

  constructor(heights: THREE.Texture, high: boolean) {
    this.uniforms = {
      uH: { value: heights },
      uKeel: { value: new THREE.Vector4() },
      uPit: { value: new THREE.Vector4() },
      uFoot: { value: new THREE.Vector2() },
      uTime: { value: 0 },
      uSun: { value: new THREE.Vector3(0, 1, 0) },
      uSunTint: { value: new THREE.Color(1, 0.8, 0.6) },
      uSquall: { value: 0 },
      uDay: { value: 1 },
    };
    const mat = new THREE.MeshStandardMaterial({ color: 0xffffff, roughness: 0.95, metalness: 0 });
    mat.defines = { ...mat.defines, ...(high ? { DUNE_SHADOWS: '' } : {}) };
    mat.onBeforeCompile = (sh) => {
      Object.assign(sh.uniforms, this.uniforms);
      sh.vertexShader = sh.vertexShader
        .replace('#include <common>', `#include <common>\nvarying vec3 vPos;\n${SHARED}`)
        .replace(
          '#include <begin_vertex>',
          `vec2 wp = position.xz + modelMatrix[3].xz;
           vec3 transformed = vec3(position.x, floorAt(wp).x + wake(wp), position.z);
           vPos = vec3(wp.x, transformed.y, wp.y);`,
        );
      sh.fragmentShader = sh.fragmentShader
        .replace('#include <common>', `#include <common>\n${SHARED}\n${FRAG_TOOLS}`)
        .replace(
          '#include <color_fragment>',
          `vec4 fl = floorAt(vPos.xz);
           float reach = length(vPos - cameraPosition);
           float coral = fl.a;
           coral = smoothstep(0.35, 0.65, coral + (vnoise(vPos.xz * 0.35) - 0.5) * 0.5);
           float steep = length(fl.yz);
           float broad = vnoise(vPos.xz * 0.011);
           vec3 sand = mix(vec3(0.72, 0.38, 0.32), vec3(0.88, 0.60, 0.52), smoothstep(-0.05, 0.5, broad * 0.8 + vPos.y * 0.012));
           // Salt crust dries out white in the hollows between dunes.
           float crust = smoothstep(0.58, 0.78, vnoise(vPos.xz * 0.023 + 9.0) - steep * 0.55);
           sand = mix(sand, vec3(0.90, 0.88, 0.86), crust * 0.72);
           sand *= 0.95 + 0.1 * vnoise(vPos.xz * 3.0);
           float strata = vnoise(vec2(vPos.y * 1.7, vnoise(vPos.xz * 0.09) * 5.0));
           vec3 rock = mix(vec3(0.25, 0.12, 0.19), vec3(0.50, 0.27, 0.32), strata);
           rock = mix(rock, sand * 0.88, smoothstep(0.42, 0.72, vnoise(vPos.xz * 0.11) * 0.7 + vnoise(vPos.xz * 0.6) * 0.3 - steep * 0.8) * 0.9);
           diffuseColor.rgb = mix(sand, rock, coral);`,
        )
        .replace(
          '#include <normal_fragment_begin>',
          `vec2 slope = fl.yz;
           float e = 0.35;
           if (uKeel.w > 0.01 || uPit.w > 0.01) {
             float w0 = wake(vPos.xz);
             slope += vec2(wake(vPos.xz + vec2(e, 0.0)) - w0, wake(vPos.xz + vec2(0.0, e)) - w0) / e;
           }
           float fine = (1.0 - smoothstep(12.0, 46.0, reach)) * (1.0 - coral);
           float mid = (1.0 - smoothstep(60.0, 210.0, reach)) * (1.0 - coral * 0.7);
           if (mid > 0.0) {
             vec2 p = vPos.xz;
             float calm = 1.0 - smoothstep(0.3, 0.75, steep);
             if (fine > 0.0) {
               float a = ripple(p, 0.46, 9.0);
               float patchy = smoothstep(0.25, 0.75, vnoise(p * 0.14 + 5.0));
               slope += fine * calm * patchy * 0.2 * vec2(ripple(p + vec2(0.03, 0.0), 0.46, 9.0) - a, ripple(p + vec2(0.0, 0.03), 0.46, 9.0) - a) / 0.26;
             }
             float b = ripple(p, 5.6, 9.0);
             slope += mid * calm * 0.085 * vec2(ripple(p + vec2(0.3, 0.0), 5.6, 9.0) - b, ripple(p + vec2(0.0, 0.3), 5.6, 9.0) - b) / 0.3;
             float n0 = vnoise(p * 1.3);
             slope += coral * (1.0 - smoothstep(25.0, 80.0, reach)) * 0.22 * vec2(vnoise(p * 1.3 + vec2(0.3, 0.0)) - n0, vnoise(p * 1.3 + vec2(0.0, 0.3)) - n0) / 0.3;
             float near = coral * (1.0 - smoothstep(8.0, 26.0, reach));
             vec2 tp = mat2(0.8, 0.6, -0.6, 0.8) * p;
             float n1 = grit(tp);
             slope += near * 0.055 * vec2(grit(tp + vec2(0.05, 0.0)) - n1, grit(tp + vec2(0.0, 0.05)) - n1) / 0.05;
           }
           vec3 worldN = normalize(vec3(-slope.x, 1.0, -slope.y));
           vec3 normal = normalize((viewMatrix * vec4(worldN, 0.0)).xyz);
           vec3 nonPerturbedNormal = normal;`,
        )
        .replace(
          '#include <lights_fragment_end>',
          `#include <lights_fragment_end>
           float lit = 1.0;
           #ifdef DUNE_SHADOWS
           if (reach < 900.0) {
             float tt = 3.0;
             for (int i = 0; i < 12; i++) {
               vec3 q = vPos + uSun * tt;
               lit = min(lit, 0.5 + 9.0 * (q.y - floorAt(q.xz).x) / tt);
               tt *= 1.42;
             }
             lit = mix(smoothstep(0.0, 1.0, lit), 1.0, smoothstep(600.0, 900.0, reach));
           }
           #endif
           reflectedLight.directDiffuse *= lit;
           reflectedLight.directSpecular *= lit;
           // Salt grains flash as the eye passes them.
           if (reach < 70.0 && coral < 0.5) {
             vec2 grain = vPos.xz * 34.0;
             vec2 cell = floor(grain);
             float g = h21(cell);
             float flash = pow(max(0.0, sin(g * 60.0 + dot(cameraPosition.xz, vec2(0.9, 1.3)) + g * uTime)), 40.0);
             reflectedLight.directSpecular += step(0.985, h21(cell + 3.7)) * smoothstep(0.42, 0.1, length(fract(grain) - 0.5)) * flash * lit * uSunTint * uDay * 3.0 * (1.0 - smoothstep(10.0, 40.0, reach));
           }`,
        )
        .replace(
          '#include <fog_fragment>',
          `#ifdef USE_FOG
             // Haze takes the sun's colour when looking toward it.
             vec3 look = normalize(vPos - cameraPosition);
             float toward = pow(max(0.0, dot(look, uSun)), 5.0);
             float f = 1.0 - exp(-fogDensity * fogDensity * vFogDepth * vFogDepth);
             gl_FragColor.rgb = mix(gl_FragColor.rgb, fogColor + uSunTint * toward * 0.3 * uDay * (1.0 - uSquall), f);
           #endif`,
        );
    };
    this.mesh = new THREE.Mesh(gridGeometry(), mat);
    this.mesh.frustumCulled = false;
    this.mesh.receiveShadow = true;
  }

  follow(x: number, z: number): void {
    this.mesh.position.set(Math.round(x / 4) * 4, 0, Math.round(z / 4) * 4);
  }
}

/** Fine squares under the camera, stretched toward the horizon. */
function gridGeometry(): THREE.BufferGeometry {
  const warp = (u: number): number => Math.sign(u) * (Math.abs(u) * 74 + Math.abs(u) ** 5 * 1900);
  const pos: number[] = [];
  const idx: number[] = [];
  for (let j = 0; j <= GRID; j++) {
    for (let i = 0; i <= GRID; i++) {
      pos.push(warp((i / GRID) * 2 - 1), 0, warp((j / GRID) * 2 - 1));
      if (i < GRID && j < GRID) {
        const a = j * (GRID + 1) + i;
        idx.push(a, a + GRID + 1, a + 1, a + 1, a + GRID + 1, a + GRID + 2);
      }
    }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
  g.setAttribute('normal', new THREE.Float32BufferAttribute(new Float32Array(pos.length).fill(0).map((_, i) => (i % 3 === 1 ? 1 : 0)), 3));
  g.setIndex(idx);
  return g;
}
