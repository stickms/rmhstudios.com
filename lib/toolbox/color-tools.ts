/** Colour conversions beyond what the contrast checker needs: OKLCH, CSS strings, and palettes. */

import { clamp } from '@/lib/core/math';
import { hslToRgb, parseColor, rgbToHsl, toHex, type Rgb } from '@/lib/toolbox/contrast';

export { parseColor, toHex };
export type { Rgb };

const lin = (c: number) => {
  const s = c / 255;
  return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
};
const gamma = (c: number) => 255 * (c <= 0.0031308 ? 12.92 * c : 1.055 * c ** (1 / 2.4) - 0.055);

export interface Oklch {
  /** Lightness, 0 to 1. */
  l: number;
  /** Chroma, about 0 to 0.4. */
  c: number;
  /** Hue in degrees, 0 to 360. */
  h: number;
}

export function rgbToOklch({ r, g, b }: Rgb): Oklch {
  const lr = lin(r);
  const lg = lin(g);
  const lb = lin(b);
  const l = Math.cbrt(0.4122214708 * lr + 0.5363325363 * lg + 0.0514459929 * lb);
  const m = Math.cbrt(0.2119034982 * lr + 0.6806995451 * lg + 0.1073969566 * lb);
  const s = Math.cbrt(0.0883024619 * lr + 0.2817188376 * lg + 0.6299787005 * lb);
  const L = 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s;
  const A = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
  const B = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  const c = Math.hypot(A, B);
  const h = c < 1e-4 ? 0 : ((Math.atan2(B, A) * 180) / Math.PI + 360) % 360;
  return { l: L, c, h };
}

export function oklchToRgb({ l: L, c, h }: Oklch): Rgb {
  const A = c * Math.cos((h * Math.PI) / 180);
  const B = c * Math.sin((h * Math.PI) / 180);
  const l = (L + 0.3963377774 * A + 0.2158037573 * B) ** 3;
  const m = (L - 0.1055613458 * A - 0.0638541728 * B) ** 3;
  const s = (L - 0.0894841775 * A - 1.291485548 * B) ** 3;
  const r = 4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s;
  const g = -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s;
  const b = -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s;
  return {
    r: clamp(Math.round(gamma(clamp(r, 0, 1))), 0, 255),
    g: clamp(Math.round(gamma(clamp(g, 0, 1))), 0, 255),
    b: clamp(Math.round(gamma(clamp(b, 0, 1))), 0, 255),
  };
}

const trim = (n: number, places: number) => String(Number(n.toFixed(places)));

export const rgbString = ({ r, g, b }: Rgb): string => `rgb(${Math.round(r)}, ${Math.round(g)}, ${Math.round(b)})`;

export function hslString(rgb: Rgb): string {
  const { h, s, l } = rgbToHsl(rgb);
  return `hsl(${trim(h, 0)}, ${trim(s * 100, 0)}%, ${trim(l * 100, 0)}%)`;
}

export function oklchString(rgb: Rgb): string {
  const { l, c, h } = rgbToOklch(rgb);
  return `oklch(${trim(l * 100, 1)}% ${trim(c, 3)} ${trim(h, 1)})`;
}

/** Parse everything `parseColor` does, plus `oklch(62% 0.2 250)`. */
export function parseAnyColor(input: string): Rgb | null {
  const m = /^oklch\(\s*([\d.]+)(%?)\s+([\d.]+)\s+([\d.]+)(?:deg)?\s*\)$/i.exec(input.trim());
  if (m) {
    const l = Number(m[1]) / (m[2] ? 100 : 1);
    const c = Number(m[3]);
    const h = Number(m[4]);
    if ([l, c, h].every(Number.isFinite)) return oklchToRgb({ l, c, h });
    return null;
  }
  return parseColor(input);
}

function rotate(rgb: Rgb, degrees: number): Rgb {
  const { h, s, l } = rgbToHsl(rgb);
  return hslToRgb((h + degrees + 360) % 360, s, l);
}

export type Harmony = 'complementary' | 'analogous' | 'triadic' | 'tetradic' | 'split';

const OFFSETS: Record<Harmony, number[]> = {
  complementary: [0, 180],
  analogous: [-30, 0, 30],
  triadic: [0, 120, 240],
  tetradic: [0, 90, 180, 270],
  split: [0, 150, 210],
};

export const HARMONIES = Object.keys(OFFSETS) as Harmony[];

export const harmony = (rgb: Rgb, kind: Harmony): Rgb[] => OFFSETS[kind].map((d) => rotate(rgb, d));

/** Eleven shades from near-white to near-black at the colour's hue, 50 to 950, keeping the base colour's own step. */
export function shades(rgb: Rgb): { step: number; rgb: Rgb }[] {
  const { c, h } = rgbToOklch(rgb);
  const steps = [50, 100, 200, 300, 400, 500, 600, 700, 800, 900, 950];
  const lightness = [0.97, 0.93, 0.87, 0.78, 0.68, 0.58, 0.49, 0.41, 0.33, 0.26, 0.19];
  return steps.map((step, i) => ({
    step,
    rgb: oklchToRgb({ l: lightness[i] as number, c: c * (1 - Math.abs((lightness[i] as number) - 0.6) * 0.9), h }),
  }));
}
