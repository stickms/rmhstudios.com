/**
 * The plotting bench stays readable in every theme (spec docs/superpowers/specs/2026-12-09-rmhcalculator-redesign.md
 * section 3.3, rule 6).
 *
 * The calculator paints with `color-mix(in oklab, …)` formulas over the site's `--site-*` tokens
 * (components/rmhcalculator/styles/base.css) and four fixed colours (app/globals/tokens-themes.css). Neither
 * `appearance-contrast` nor `color-vision-a11y` resolves those formulas, so this test does: it reads the formula sets
 * out of the stylesheets, resolves them the way a browser does (OKLab interpolation, premultiplied against
 * `transparent`, alpha composited in sRGB), and measures every pair of section 3.3 at its worst point over Day, Night
 * and every official site theme, each under no colour-vision mode and the two retints. A share changed in base.css that
 * puts any pair under its need fails here, naming the pair, the theme and the mode.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { OFFICIAL_SITE_THEMES } from '@/lib/themes/official';
import { themeCssVars } from '@/lib/themes/tokens';

const ROOT = process.cwd();
const strip = (css: string) => css.replace(/\/\*[\s\S]*?\*\//g, '');
const BASE = strip(readFileSync(join(ROOT, 'components/rmhcalculator/styles/base.css'), 'utf8'));
const THEMES = strip(readFileSync(join(ROOT, 'app/globals/tokens-themes.css'), 'utf8'));
const PALETTE = strip(readFileSync(join(ROOT, 'app/palettes/rmhcalculator.css'), 'utf8'));

// ── Reading the stylesheets ─────────────────────────────────────────────────────────────────────────────────────────

/** The custom properties declared in the first block whose selector is exactly `selector` and which declares `probe`. */
function block(css: string, selector: string, probe: string): Record<string, string> {
  const esc = selector.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  for (const m of css.matchAll(new RegExp(`(?:^|[}\\s])${esc}\\s*\\{([^{}]*)\\}`, 'g'))) {
    if (!m[1].includes(probe)) continue;
    const out: Record<string, string> = {};
    for (const d of m[1].matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)) out[d[1]] = d[2].trim().replace(/\s+/g, ' ');
    return out;
  }
  throw new Error(`no block "${selector}" declaring ${probe}`);
}

const DAY_SET = block(BASE, '.rmhcalc', '--calc-bench');
const NIGHT_SET = block(BASE, '.style-graphite .rmhcalc', '--calc-sheet');
const PLAIN_SET = block(BASE, "html[data-user-theme='community'] .rmhcalc", '--calc-bench');
const FIXED = block(PALETTE, ':root', '--calc-signal');
const SITE_DAY = block(THEMES, ':root,\n.style-default', '--site-bg');
const SITE_NIGHT = block(THEMES, '.style-graphite', '--site-bg');
const CV_RG = block(
  THEMES,
  "html[data-color-vision='deuteranopia'],\nhtml[data-color-vision='protanopia']",
  '--site-danger',
);
const CV_RG_NIGHT = block(
  THEMES,
  "html[data-color-vision='deuteranopia']:is(.style-graphite),\nhtml[data-color-vision='protanopia']:is(.style-graphite),\nhtml[data-color-vision='deuteranopia'] :where(.app-theme[data-tier='app']:not(.app-light)),\nhtml[data-color-vision='protanopia'] :where(.app-theme[data-tier='app']:not(.app-light))",
  '--site-danger',
);
const CV_TRI = block(THEMES, "html[data-color-vision='tritanopia']", '--site-danger');
const CV_TRI_NIGHT = block(
  THEMES,
  "html[data-color-vision='tritanopia']:is(.style-graphite),\nhtml[data-color-vision='tritanopia'] :where(.app-theme[data-tier='app']:not(.app-light))",
  '--site-danger',
);

// ── Colour maths ────────────────────────────────────────────────────────────────────────────────────────────────────

interface Colour {
  /** sRGB, 0..1, not premultiplied. */
  rgb: [number, number, number];
  a: number;
}
const lin = (v: number) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
const delin = (v: number) => (v <= 0.0031308 ? v * 12.92 : 1.055 * v ** (1 / 2.4) - 0.055);
const clamp01 = (v: number) => Math.min(1, Math.max(0, v));

function toOklab([r, g, b]: [number, number, number]): [number, number, number] {
  const [R, G, B] = [lin(r), lin(g), lin(b)];
  const l = Math.cbrt(0.4122214708 * R + 0.5363325363 * G + 0.0514459929 * B);
  const m = Math.cbrt(0.2119034982 * R + 0.6806995451 * G + 0.1073969566 * B);
  const s = Math.cbrt(0.0883024619 * R + 0.2817188376 * G + 0.6299787005 * B);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}
function fromOklab([L, A, B]: [number, number, number]): [number, number, number] {
  const l = (L + 0.3963377774 * A + 0.2158037573 * B) ** 3;
  const m = (L - 0.1055613458 * A - 0.0638541728 * B) ** 3;
  const s = (L - 0.0894841775 * A - 1.291485548 * B) ** 3;
  return [
    4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ].map((v) => clamp01(delin(clamp01(v)))) as [number, number, number];
}

function hex(h: string): Colour {
  let s = h.replace('#', '');
  if (s.length === 3) s = [...s].map((c) => c + c).join('');
  return { rgb: [0, 2, 4].map((i) => parseInt(s.slice(i, i + 2), 16) / 255) as [number, number, number], a: 1 };
}
const TRANSPARENT: Colour = { rgb: [0, 0, 0], a: 0 };

/** `color-mix(in oklab, x p%, y)`: premultiplied interpolation, as CSS Color 5 specifies. */
function mix(x: Colour, p: number, y: Colour): Colour {
  const t = p / 100;
  const a = x.a * t + y.a * (1 - t);
  if (a === 0) return TRANSPARENT;
  if (y.a === 0) return { rgb: x.rgb, a };
  if (x.a === 0) return { rgb: y.rgb, a };
  const X = toOklab(x.rgb);
  const Y = toOklab(y.rgb);
  const lab = [0, 1, 2].map((i) => (X[i] * x.a * t + Y[i] * y.a * (1 - t)) / a) as [number, number, number];
  return { rgb: fromOklab(lab), a };
}
/** `top` painted over an opaque `ground`, in sRGB. */
function over(top: Colour, ground: Colour): Colour {
  return { rgb: top.rgb.map((v, i) => v * top.a + ground.rgb[i] * (1 - top.a)) as [number, number, number], a: 1 };
}
const luminance = (c: Colour) => {
  const [r, g, b] = c.rgb.map(lin);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
function contrast(x: Colour, y: Colour): number {
  const a = luminance(x);
  const b = luminance(y);
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
}

// ── A small CSS value resolver: var(), color-mix(in oklab, …), light-dark(), hex, transparent ─────────────────────

/** Split at top-level commas. */
function args(s: string): string[] {
  const out: string[] = [];
  let depth = 0;
  let cur = '';
  for (const ch of s) {
    if (ch === '(') depth++;
    if (ch === ')') depth--;
    if (ch === ',' && depth === 0) {
      out.push(cur.trim());
      cur = '';
    } else cur += ch;
  }
  out.push(cur.trim());
  return out;
}
function call(v: string, name: string): string | null {
  if (!v.startsWith(`${name}(`) || !v.endsWith(')')) return null;
  return v.slice(name.length + 1, -1);
}

function resolver(env: Record<string, string>, dark: boolean) {
  const seen = new Map<string, Colour>();
  const value = (v: string, depth = 0): Colour => {
    if (depth > 30) throw new Error(`cycle at ${v}`);
    v = v.trim();
    if (v === 'transparent') return TRANSPARENT;
    if (/^#[0-9a-f]{3,8}$/i.test(v)) return hex(v);
    const vr = call(v, 'var');
    if (vr !== null) {
      const [name, fallback] = args(vr);
      if (name in env) return named(name, depth + 1);
      if (fallback !== undefined) return value(fallback, depth + 1);
      throw new Error(`unset ${name}`);
    }
    const ld = call(v, 'light-dark');
    if (ld !== null) {
      const [light, darkV] = args(ld);
      return value(dark ? darkV : light, depth + 1);
    }
    const cm = call(v, 'color-mix');
    if (cm !== null) {
      const [space, first, second] = args(cm);
      if (space !== 'in oklab') throw new Error(`unsupported space ${space}`);
      const m = /^(.*)\s+([\d.]+)%$/.exec(first);
      if (!m) throw new Error(`no share in ${first}`);
      return mix(value(m[1], depth + 1), Number(m[2]), value(second, depth + 1));
    }
    throw new Error(`cannot resolve ${v}`);
  };
  const named = (name: string, depth = 0): Colour => {
    const hit = seen.get(name);
    if (hit) return hit;
    const c = value(env[name], depth);
    seen.set(name, c);
    return c;
  };
  return named;
}

// ── The grounds: Day, Night, every official theme; each under no colour-vision mode and the two retints ───────────

interface Ground {
  theme: string;
  mode: 'none' | 'deuteranopia/protanopia' | 'tritanopia';
  dark: boolean;
  site: Record<string, string>;
}

function grounds(): Ground[] {
  const editions: Array<{ theme: string; dark: boolean; site: Record<string, string> }> = [
    { theme: 'Day', dark: false, site: SITE_DAY },
    { theme: 'Night', dark: true, site: { ...SITE_DAY, ...SITE_NIGHT } },
  ];
  for (const [id, theme] of Object.entries(OFFICIAL_SITE_THEMES)) {
    const vars = themeCssVars(theme.tokens);
    // The pre-paint (and Providers) add `.style-graphite` when a bought theme's ground is dark, so the Night formulas
    // and the Night semantic colours apply.
    const dark = luminance(hex(vars['--site-bg'])) < 0.5;
    const edition = dark ? { ...SITE_DAY, ...SITE_NIGHT } : SITE_DAY;
    editions.push({ theme: theme.name ?? id, dark, site: { ...edition, ...vars } });
  }
  const out: Ground[] = [];
  for (const e of editions) {
    out.push({ ...e, mode: 'none' });
    out.push({ ...e, mode: 'deuteranopia/protanopia', site: { ...e.site, ...CV_RG, ...(e.dark ? CV_RG_NIGHT : {}) } });
    out.push({ ...e, mode: 'tritanopia', site: { ...e.site, ...CV_TRI, ...(e.dark ? CV_TRI_NIGHT : {}) } });
  }
  return out;
}

/** The pairs of section 3.3: [what, foreground, ground, need]. Text needs 4.5, graphics and boundaries 3. */
function pairs(g: Ground): Array<[string, Colour, Colour, number]> {
  const env = { ...g.site, ...FIXED, ...DAY_SET, ...(g.dark ? NIGHT_SET : {}) };
  const r = resolver(env, g.dark);
  const bench = r('--calc-bench');
  const sheet = r('--calc-sheet');
  const tape = r('--calc-tape');
  const surface = r('--site-surface');
  const ink = r('--calc-ink');
  const ink2 = r('--calc-ink-2');
  const edge = r('--calc-edge');
  // Grid tones are opaque mixes into the sheet; the major line is the worst point any word or pen meets on paper.
  const major = r('--calc-grid-major');
  const minor = r('--calc-grid-minor');
  // The wash's first frame over the tape (the newest row).
  const washed = over(r('--calc-wash'), tape);
  const signal = r('--calc-signal');
  const signalFg = r('--calc-signal-fg');
  const signalLine = r('--calc-signal-line');
  return [
    ['ink on bench', ink, bench, 4.5],
    ['ink-2 on bench', ink2, bench, 4.5],
    ['ink on sheet', ink, sheet, 4.5],
    ['ink-2 on sheet', ink2, sheet, 4.5],
    ['ink on a major grid line', ink, major, 4.5],
    ['ink-2 on a major grid line', ink2, major, 4.5],
    ['ink-2 on a minor grid line', ink2, minor, 4.5],
    ['ink on tape', ink, tape, 4.5],
    ['ink-2 on tape', ink2, tape, 4.5],
    ['ink on tape under the wash', ink, washed, 4.5],
    ['ink-2 on tape under the wash', ink2, washed, 4.5],
    ["ink on a kit field's fill", ink, surface, 4.5],
    ["ink-2 on a kit field's fill", ink2, surface, 4.5],
    ['signal-fg on signal', signalFg, signal, 4.5],
    ['signal-fg on a pressed = key', signalFg, r('--calc-signal-press'), 4.5],
    ['ink on digit key', ink, r('--calc-key'), 4.5],
    ['ink on a pressed digit key', ink, r('--calc-key-press'), 4.5],
    ['ink on a pressed function key', ink, r('--calc-key-fn-press'), 4.5],
    ['op legend on op key', r('--calc-key-op-fg'), r('--calc-key-op'), 4.5],
    ['op legend on a pressed op key', r('--calc-key-op-fg'), r('--calc-key-op-press'), 4.5],
    ['edge vs bench', edge, bench, 3],
    ['edge vs sheet', edge, sheet, 3],
    ['edge vs tape', edge, tape, 3],
    ["edge vs a kit field's fill", edge, surface, 3],
    ['edge vs digit key fill', edge, r('--calc-key'), 3],
    ['op key fill vs bench', r('--calc-key-op'), bench, 3],
    ['signal-line vs bench', signalLine, bench, 3],
    ['signal-line vs sheet', signalLine, sheet, 3],
    ['signal-line vs tape', signalLine, tape, 3],
    ['axis vs sheet', r('--calc-axis'), sheet, 3],
    ['axis at a major grid line', r('--calc-axis'), major, 3],
    ['pen 1 vs sheet', r('--calc-pen-1'), sheet, 3],
    ['pen 1 at a major grid line', r('--calc-pen-1'), major, 3],
    ['pen 2 vs sheet', r('--calc-pen-2'), sheet, 3],
    ['pen 2 at a major grid line', r('--calc-pen-2'), major, 3],
    ['pen 3 vs sheet', r('--calc-pen-3'), sheet, 3],
    ['pen 3 at a major grid line', r('--calc-pen-3'), major, 3],
    ['pen 4 at a major grid line', r('--calc-pen-4'), major, 3],
    ['danger vs sheet', r('--calc-danger'), sheet, 3],
    ['danger vs tape', r('--calc-danger'), tape, 3],
    ['danger vs bench', r('--calc-danger'), bench, 3],
    ['success vs sheet', r('--calc-success'), sheet, 3],
    ['success vs tape', r('--calc-success'), tape, 3],
    ['focus ring vs bench', ink, bench, 3],
    ['focus ring vs sheet', ink, sheet, 3],
    ['focus ring vs tape', ink, tape, 3],
  ];
}

describe('the plotting bench scheme (spec 3.3)', () => {
  const all = grounds();

  it('reads the three formula sets and the four fixed colours', () => {
    expect(Object.keys(DAY_SET)).toEqual(expect.arrayContaining(['--calc-bench', '--calc-sheet', '--calc-tape']));
    expect(Object.keys(NIGHT_SET)).toEqual(expect.arrayContaining(['--calc-sheet', '--calc-key']));
    expect(Object.keys(FIXED)).toEqual(
      expect.arrayContaining(['--calc-signal', '--calc-signal-fg', '--calc-pen-2', '--calc-pen-3']),
    );
    // Day, Night and every official theme, each under three modes.
    expect(all.length).toBe((2 + Object.keys(OFFICIAL_SITE_THEMES).length) * 3);
  });

  it('holds every pair over Day, Night, every official theme and the colour-vision modes', () => {
    const failures: string[] = [];
    for (const g of all) {
      for (const [what, fg, ground, need] of pairs(g)) {
        const ratio = contrast(fg, ground);
        if (ratio < need) failures.push(`${what}: ${ratio.toFixed(2)} < ${need} (${g.theme}, ${g.mode})`);
      }
    }
    expect(failures).toEqual([]);
  });

  // Re-read on 2026-12-14 when the site moved to Orbit's tokens (warm page, signal orange); every pair still clears its
  // floor in the test above.
  it('keeps the Day and Night readings the spec records (no silent drift in the formulas)', () => {
    const at = (theme: string, what: string) => {
      const g = all.find((x) => x.theme === theme && x.mode === 'none');
      if (!g) throw new Error(theme);
      const p = pairs(g).find(([w]) => w === what);
      if (!p) throw new Error(what);
      return contrast(p[1], p[2]);
    };
    expect(at('Day', 'ink-2 on a major grid line')).toBeCloseTo(9.09, 1);
    expect(at('Night', 'ink-2 on a major grid line')).toBeCloseTo(7.51, 1);
    expect(at('Day', 'edge vs sheet')).toBeCloseTo(6.26, 1);
    expect(at('Day', 'signal-line vs bench')).toBeCloseTo(3.95, 1);
    expect(at('Day', 'signal-fg on signal')).toBeCloseTo(7.48, 1);
  });

  it('paints a community theme with its text only (the plain set, rule 7)', () => {
    for (const name of [
      '--calc-ink-2',
      '--calc-edge',
      '--calc-axis',
      '--calc-signal-line',
      '--calc-pen-1',
      '--calc-pen-2',
      '--calc-pen-3',
      '--calc-pen-4',
    ]) {
      expect(PLAIN_SET[name], name).toBe('var(--site-text)');
    }
    expect(PLAIN_SET['--calc-bench']).toBe('var(--site-bg)');
    expect(PLAIN_SET['--calc-tape']).toBe('var(--site-bg)');
    expect(PLAIN_SET['--calc-sheet']).toBe('var(--site-surface)');
    expect(PLAIN_SET['--calc-grid']).toBe('none');
    expect(PLAIN_SET['--calc-wash']).toBe('transparent');
  });
});
