/**
 * A small CSS colour parser for shader uniforms, kept pure (no three.js) so it is testable and costs nothing in a
 * page's chunk. Accepts `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, `rgb()`/`rgba()` with commas or spaces, and
 * `transparent`. Values come back in display space, 0..1, which is what the kit's shaders expect.
 */
import { clamp01 } from '@/lib/core/math';

export type Rgba = [number, number, number, number];

export function parseColor(input: string, fallback: Rgba = [0, 0, 0, 1]): Rgba {
  const s = input.trim().toLowerCase();
  if (s === 'transparent') return [0, 0, 0, 0];
  if (s.startsWith('#')) {
    const hex = s.slice(1);
    if (!/^[0-9a-f]+$/.test(hex)) return [...fallback];
    if (hex.length === 3 || hex.length === 4) {
      const v = [...hex].map((c) => parseInt(c + c, 16) / 255);
      return [v[0]!, v[1]!, v[2]!, v[3] ?? 1];
    }
    if (hex.length === 6 || hex.length === 8) {
      const v = [0, 2, 4, 6].map((i) => (i < hex.length ? parseInt(hex.slice(i, i + 2), 16) / 255 : 1));
      return [v[0]!, v[1]!, v[2]!, v[3]!];
    }
    return [...fallback];
  }
  const m = /^rgba?\(([^)]*)\)$/.exec(s);
  if (m) {
    const parts = m[1]!
      .replace(/\//g, ' ')
      .split(/[\s,]+/)
      .filter(Boolean);
    if (parts.length < 3) return [...fallback];
    const channel = (p: string) => (p.endsWith('%') ? parseFloat(p) / 100 : parseFloat(p) / 255);
    const alpha = (p: string | undefined) => (p === undefined ? 1 : p.endsWith('%') ? parseFloat(p) / 100 : parseFloat(p));
    const out: Rgba = [channel(parts[0]!), channel(parts[1]!), channel(parts[2]!), alpha(parts[3])];
    if (out.some((n) => !Number.isFinite(n))) return [...fallback];
    return out.map((n) => clamp01(n)) as Rgba;
  }
  return [...fallback];
}

/** `parseColor` without the alpha. */
export function parseRgb(input: string, fallback: Rgba = [0, 0, 0, 1]): [number, number, number] {
  const [r, g, b] = parseColor(input, fallback);
  return [r, g, b];
}
