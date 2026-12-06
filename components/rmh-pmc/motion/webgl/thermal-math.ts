/**
 * Pure maths for the thermal reveal (no three.js, so it is cheap to test and the shader and the tests share one
 * palette).
 */

export interface ThermalStop {
  at: number;
  rgb: readonly [number, number, number];
}

/** Luma 0..1 mapped black -> deep indigo -> magenta -> orange -> near-white (display-space values). */
export const THERMAL_STOPS: readonly ThermalStop[] = [
  { at: 0, rgb: [0, 0, 0] },
  { at: 0.27, rgb: [0.1, 0.04, 0.38] },
  { at: 0.52, rgb: [0.84, 0.07, 0.5] },
  { at: 0.76, rgb: [1, 0.5, 0.08] },
  { at: 1, rgb: [1, 0.96, 0.88] },
];

const smooth = (a: number, b: number, x: number): number => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};

/** The same piecewise smoothstep blend the fragment shader runs. Writes into `out`. */
export function thermalPalette(luma: number, out: [number, number, number] = [0, 0, 0]): [number, number, number] {
  const l = Math.min(1, Math.max(0, luma));
  let r = THERMAL_STOPS[0]!.rgb[0];
  let g = THERMAL_STOPS[0]!.rgb[1];
  let b = THERMAL_STOPS[0]!.rgb[2];
  for (let i = 1; i < THERMAL_STOPS.length; i++) {
    const a = THERMAL_STOPS[i - 1]!;
    const s = THERMAL_STOPS[i]!;
    const k = smooth(a.at, s.at, l);
    r += (s.rgb[0] - r) * k;
    g += (s.rgb[1] - g) * k;
    b += (s.rgb[2] - b) * k;
  }
  out[0] = r;
  out[1] = g;
  out[2] = b;
  return out;
}

const f = (n: number): string => n.toFixed(4);

/** GLSL for `vec3 thermal(float l)`, generated from `THERMAL_STOPS` so it cannot drift from `thermalPalette`. */
export function thermalGlsl(): string {
  const lines = THERMAL_STOPS.map((s, i) => `  const vec3 S${i} = vec3(${f(s.rgb[0])}, ${f(s.rgb[1])}, ${f(s.rgb[2])});`);
  const blends = THERMAL_STOPS.slice(1).map(
    (s, i) => `  c = mix(c, S${i + 1}, smoothstep(${f(THERMAL_STOPS[i]!.at)}, ${f(s.at)}, l));`,
  );
  return `vec3 thermal(float l) {\n${lines.join('\n')}\n  vec3 c = S0;\n${blends.join('\n')}\n  return c;\n}`;
}

/** Slow Lissajous path (3:4) in 0..1 uv, for touch screens and idle mice. Writes into `out`. */
export function lissajous(time: number, out: { x: number; y: number }): { x: number; y: number } {
  out.x = 0.5 + 0.34 * Math.sin(time * 0.45 + 0.6);
  out.y = 0.5 + 0.27 * Math.sin(time * 0.6);
  return out;
}

/** Per-frame multiplier so the trail falls to `floor` of its strength after `seconds`, at any frame rate. */
export function trailDecay(dt: number, seconds = 1.2, floor = 0.05): number {
  return Math.exp((dt * Math.log(floor)) / seconds);
}

/** How big the trail texture is: half the host, capped, smaller on phones. */
export function trailSize(width: number, height: number, phone: boolean): { w: number; h: number } {
  const scale = phone ? 0.3 : 0.5;
  const maxSide = phone ? 320 : 768;
  const k = Math.min(scale, maxSide / Math.max(width, height, 1));
  return { w: Math.max(16, Math.round(width * k)), h: Math.max(16, Math.round(height * k)) };
}
