/**
 * Hex ⇄ HSV for the colour picker (`components/ui/color-picker.tsx`).
 *
 * The picker edits hue, saturation and value (brightness) because that is the shape of its two controls: a pad
 * (x = saturation, y = value) over a hue strip. Hex is what the rest of the app stores.
 */

export interface Hsv {
  /** 0–360 */
  h: number;
  /** 0–100 */
  s: number;
  /** 0–100 */
  v: number;
}

const HEX6 = /^#?([0-9a-f]{6})$/i;
const HEX3 = /^#?([0-9a-f]{3})$/i;

/** `#rrggbb` (lowercase) from `#rgb` / `#rrggbb` with or without the hash, or `null` when it is not a colour. */
export function normalizeHex(input: string): string | null {
  const value = input.trim();
  const six = HEX6.exec(value)?.[1];
  if (six) return `#${six.toLowerCase()}`;
  const three = HEX3.exec(value)?.[1];
  if (three) return `#${[...three].map((c) => c + c).join('').toLowerCase()}`;
  return null;
}

export function hexToHsv(hex: string): Hsv {
  const norm = normalizeHex(hex) ?? '#000000';
  const r = parseInt(norm.slice(1, 3), 16) / 255;
  const g = parseInt(norm.slice(3, 5), 16) / 255;
  const b = parseInt(norm.slice(5, 7), 16) / 255;
  const max = Math.max(r, g, b);
  const delta = max - Math.min(r, g, b);
  let h = 0;
  if (delta !== 0) {
    if (max === r) h = ((g - b) / delta) % 6;
    else if (max === g) h = (b - r) / delta + 2;
    else h = (r - g) / delta + 4;
    h *= 60;
    if (h < 0) h += 360;
  }
  return { h, s: max === 0 ? 0 : (delta / max) * 100, v: max * 100 };
}

export function hsvToHex({ h, s, v }: Hsv): string {
  const sat = s / 100;
  const val = v / 100;
  const f = (n: number) => {
    const k = (n + h / 60) % 6;
    return val - val * sat * Math.max(0, Math.min(k, 4 - k, 1));
  };
  const byte = (x: number) => Math.round(x * 255).toString(16).padStart(2, '0');
  return `#${byte(f(5))}${byte(f(3))}${byte(f(1))}`;
}

/** Black or white, whichever reads on `hex` (WCAG relative luminance), for a glyph drawn over an arbitrary colour. */
export function readableInk(hex: string): '#000000' | '#ffffff' {
  const norm = normalizeHex(hex) ?? '#000000';
  const channel = (i: number) => {
    const c = parseInt(norm.slice(i, i + 2), 16) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  };
  const luminance = 0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5);
  return luminance > 0.179 ? '#000000' : '#ffffff';
}
