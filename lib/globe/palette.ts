/**
 * The planet's colours, read from the site's tokens so every theme reaches the globe (design.md section 1, "Every
 * theme"): Day is ink dots on a pale body, Night light dots on a dark one, and a bought theme is whatever its tokens
 * say. The shader takes them as `u_pal` (lib/globe/shader.ts): twelve vec3.
 *
 *   0 ink     the dots, the graticule, the ring and its satellites (`--site-text`)
 *   1 lit     the body where the light falls, and the collar round a destination dot
 *   2 shade   the body turned away from the light
 *   3 rim     the light gathered at the limb
 *   4 accent  the destinations (`--site-accent`)
 *   5 halo    the atmosphere just outside the limb
 *   6         alpha of a land dot, of a sea dot, and of the graticule
 *   7         alpha of the ring, alpha of the halo, and the strength of the soft highlight
 *   8         not a colour: the halftone rows, docked and open (written by lib/globe/view.ts, left alone here)
 *   9-11      the dots' three pastels (`--pastel-lilac`, `--pastel-rose`, `--pastel-peach`): as they are at night, a
 *             shade deeper by day so they hold on the pale body
 *
 * Read once, and again only when the root's class or style changes (lib/globe/view.ts watches them): never per frame.
 */
import { PALETTE_SIZE } from './shader';

type Rgb = [number, number, number];

let probe: CanvasRenderingContext2D | null | undefined;

/** Any CSS colour (a token's computed value: hex, rgb(), color-mix(), oklch()) as 0..1 sRGB, or null. */
function rgb(css: string): Rgb | null {
  const value = css.trim();
  if (!value) return null;
  if (probe === undefined) {
    const canvas = document.createElement('canvas');
    canvas.width = canvas.height = 1;
    probe = canvas.getContext('2d', { willReadFrequently: true });
  }
  if (!probe) return null;
  probe.clearRect(0, 0, 1, 1);
  probe.fillStyle = '#000';
  probe.fillStyle = value;
  probe.fillRect(0, 0, 1, 1);
  const d = probe.getImageData(0, 0, 1, 1).data;
  return [d[0]! / 255, d[1]! / 255, d[2]! / 255];
}

const mix = (a: Rgb, b: Rgb, t: number): Rgb => [
  a[0] + (b[0] - a[0]) * t,
  a[1] + (b[1] - a[1]) * t,
  a[2] + (b[2] - a[2]) * t,
];
const luma = (c: Rgb) => 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];

/** The Orbit tokens, for a machine whose computed style says nothing (the values in app/globals/tokens-themes.css). */
const DAY = { text: [0.059, 0.063, 0.071], bg: [0.937, 0.933, 0.918], surface: [1, 1, 1], accent: [0.702, 0.208, 0.027] };
/** The pastel group (app/globals/tokens-themes.css), for the same machine. */
const PASTEL = { lilac: [0.769, 0.69, 0.91], rose: [0.941, 0.714, 0.769], peach: [0.941, 0.8, 0.667], cream: [1, 0.957, 0.894] };

/** Fill `out` (PALETTE_SIZE * 3 numbers) from the tokens as they apply to `el`. */
export function readPalette(el: Element, out: Float32Array): Float32Array {
  const style = getComputedStyle(el);
  const token = (name: string, fallback: number[]): Rgb =>
    rgb(style.getPropertyValue(name)) ?? (fallback as Rgb);
  const text = token('--site-text', DAY.text);
  const bg = token('--site-bg', DAY.bg);
  const surface = token('--site-surface', DAY.surface);
  const accent = token('--site-accent', DAY.accent);
  const night = luma(bg) < luma(text);
  const lilac = token('--pastel-lilac', PASTEL.lilac);
  const rose = token('--pastel-rose', PASTEL.rose);
  const peach = token('--pastel-peach', PASTEL.peach);
  const cream = token('--pastel-cream', PASTEL.cream);
  // By day the pastels are taken a shade toward the ink so a dot holds on the pale body.
  const dot = (c: Rgb): Rgb => (night ? c : mix(c, text, 0.3));
  const colours: Rgb[] = night
    ? [
        text,
        mix(mix(bg, text, 0.11), lilac, 0.12),
        mix(mix(bg, [0, 0, 0], 0.45), lilac, 0.06),
        mix(bg, text, 0.36),
        accent,
        mix(bg, text, 0.3),
        [0.95, 0.24, 0.1],
        [0.38, 0.3, 0.035],
        dot(lilac),
        dot(rose),
        dot(peach),
      ]
    : [
        text,
        mix(mix(surface, [1, 1, 1], 0.5), cream, 0.5),
        mix(mix(surface, text, 0.12), lilac, 0.3),
        mix(mix(surface, text, 0.2), lilac, 0.4),
        accent,
        mix(surface, [1, 1, 1], 0.5),
        [0.92, 0.26, 0.13],
        [0.42, 0.75, 0.05],
        dot(lilac),
        dot(rose),
        dot(peach),
      ];
  // Slot 8 is the view's (the halftone rows): the colours before it, then the pastels after it.
  for (let i = 0; i < colours.length && i < PALETTE_SIZE; i++) out.set(colours[i]!, (i < 8 ? i : i + 1) * 3);
  return out;
}
