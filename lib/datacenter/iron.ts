/**
 * The iron palette of a thermal camera, as one pure function the shader and the DOM fallback share, so the cell the
 * fallback paints and the field the shader draws are the same colour at the same temperature.
 *
 * Five stops from the cold end to white-hot: deep violet, magenta, red-orange, amber, cream. The range is 16 to 44 °C,
 * which holds every inlet the thermal model produces (24.0 to 42.3 °C) and the 18 and 27 °C ASHRAE marks with room to
 * spare. The stops are mirrored in the fragment shader of `components/rmh-datacenter/cooling/thermal-effect.ts`
 * (`iron()`); `__tests__/iron.test.ts` holds the two to the same numbers.
 */

export const IRON_MIN_C = 16;
export const IRON_MAX_C = 44;

/** The five stops, linear sRGB-ish 0..255 as drawn (the shader divides by 255). */
export const IRON_STOPS: readonly (readonly [number, number, number])[] = [
  [42, 10, 94],
  [138, 28, 124],
  [232, 85, 58],
  [255, 179, 71],
  [255, 246, 214],
];

/** The colour at `c` degrees, clamped to the range. */
export function ironRgb(c: number): [number, number, number] {
  const x = Math.min(1, Math.max(0, (c - IRON_MIN_C) / (IRON_MAX_C - IRON_MIN_C))) * (IRON_STOPS.length - 1);
  const i = Math.min(IRON_STOPS.length - 2, Math.floor(x));
  const f = x - i;
  const a = IRON_STOPS[i]!;
  const b = IRON_STOPS[i + 1]!;
  return [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f];
}

/** `ironRgb` as a CSS colour. */
export function ironCss(c: number): string {
  const [r, g, b] = ironRgb(c);
  return `rgb(${Math.round(r)} ${Math.round(g)} ${Math.round(b)})`;
}

/** A CSS `linear-gradient` of the whole ramp, `dir` e.g. `to top`. */
export function ironGradient(dir: string): string {
  const stops = IRON_STOPS.map(
    (s, i) => `rgb(${s[0]} ${s[1]} ${s[2]}) ${Math.round((i / (IRON_STOPS.length - 1)) * 100)}%`,
  );
  return `linear-gradient(${dir}, ${stops.join(', ')})`;
}

/** Where `c` sits on the ramp, 0 (cold end) to 1 (hot end). */
export function ironFraction(c: number): number {
  return Math.min(1, Math.max(0, (c - IRON_MIN_C) / (IRON_MAX_C - IRON_MIN_C)));
}
