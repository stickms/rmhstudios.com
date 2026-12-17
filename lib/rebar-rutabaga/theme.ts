/**
 * Rebar & Rutabaga: the palette of each course page, one set per dish (the maximalist redesign,
 * docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Course").
 *
 * Each course keeps the stage it had (the food's own colour, now pushed to full saturation: sap green became cobalt
 * round a pale-green pearl, rye gold sits on violet, the swede's plum went deep) and the rest of the page fights it:
 * a ground in a near-complement of the stage, two flat text fields and three loud matter colours that clash with both.
 * No two courses share a ground, so the nine pages never read as one page recoloured.
 *
 *   - `bg`, `ink`, `muted`: the stage, the text on it (7:1 or better) and its quieter text (4.5:1 or better).
 *   - `accent`: the sphere's colour, the food's (3:1 or better on the stage: a graphic, not text).
 *   - `ground`: the page behind everything. No text sits on it.
 *   - `field` / `fieldInk`: the main reading field (7:1 or better). `field2` / `field2Ink`: the strips (4.5:1 or better).
 *   - `hot`: three matter colours for blobs, swarms and strokes. Never behind text.
 *
 * The test beside the data (`__tests__/design.test.ts`) holds every text pair and the clash.
 */
import type { CourseId } from './course-ids';

export interface CourseTheme {
  bg: string;
  ink: string;
  accent: string;
  muted: string;
  ground: string;
  field: string;
  fieldInk: string;
  field2: string;
  field2Ink: string;
  hot: readonly [string, string, string];
}

export const COURSE_THEME: Readonly<Record<CourseId, CourseTheme>> = {
  'birch-caviar': {
    bg: '#1238c9',
    ink: '#f2ffd6',
    accent: '#d6f08a',
    muted: '#c9d6ff',
    ground: '#ff2f92',
    field: '#f4ffd0',
    fieldInk: '#0f1a6b',
    field2: '#ff8a1c',
    field2Ink: '#1d0b00',
    hot: ['#00e5c3', '#7b2cff', '#c6f53b'],
  },
  'rye-espuma': {
    bg: '#5b1fd6',
    ink: '#fff1c4',
    accent: '#e0b44a',
    muted: '#e2d3ff',
    ground: '#e0213b',
    field: '#2b0f4a',
    fieldInk: '#fff1c4',
    field2: '#2ee6a6',
    field2Ink: '#10002a',
    hot: ['#ff3dcf', '#0a7cff', '#f0b323'],
  },
  'oyster-reverse': {
    bg: '#0b2a6e',
    ink: '#e9fbff',
    accent: '#9fd0d6',
    muted: '#b8d4ef',
    ground: '#ff5a4e',
    field: '#eafff8',
    fieldInk: '#0b2a6e',
    field2: '#f7ff3c',
    field2Ink: '#1b1b00',
    hot: ['#ff2fa0', '#00a86b', '#9d4dff'],
  },
  'rutabaga-400': {
    bg: '#3a0050',
    ink: '#ffe7a8',
    accent: '#e8c27a',
    muted: '#e6c8f0',
    ground: '#00e08a',
    field: '#ffe7a8',
    fieldInk: '#3a0050',
    field2: '#ff4d00',
    field2Ink: '#1a0026',
    hot: ['#00c2ff', '#ff2bd6', '#c8ff00'],
  },
  'cod-nitro': {
    bg: '#0a1f63',
    ink: '#f0fbff',
    accent: '#8fc4ff',
    muted: '#bcd2f5',
    ground: '#ff6a00',
    field: '#fff0f6',
    fieldInk: '#0a1f63',
    field2: '#ff3fb4',
    field2Ink: '#1a0012',
    hot: ['#ffe500', '#00d68f', '#6cc4ff'],
  },
  'marrow-pearls': {
    bg: '#4a0010',
    ink: '#fff4d1',
    accent: '#ff9a8c',
    muted: '#f2c4c4',
    ground: '#00c7b7',
    field: '#fff4d1',
    fieldInk: '#4a0010',
    field2: '#2b0a6b',
    field2Ink: '#ffd7e0',
    hot: ['#c6ff2e', '#ff8a00', '#e3122f'],
  },
  'reindeer-smoke': {
    bg: '#1d1240',
    ink: '#f6f0ff',
    accent: '#b9a7d9',
    muted: '#cbbff0',
    ground: '#ff5b00',
    field: '#102a12',
    fieldInk: '#e6ffd8',
    field2: '#ffe14d',
    field2Ink: '#2a0e45',
    hot: ['#00f0ff', '#ff2a6d', '#9cff00'],
  },
  'cloudberry-frozen': {
    bg: '#3b0a52',
    ink: '#fff0d0',
    accent: '#ffc24d',
    muted: '#e8c9f2',
    ground: '#00a3ff',
    field: '#fff0d0',
    fieldInk: '#3b0a52',
    field2: '#ff3d8b',
    field2Ink: '#1c0010',
    hot: ['#7dff5a', '#ff6f00', '#00ffd5'],
  },
  gravel: {
    bg: '#1b1b21',
    ink: '#f3f0ea',
    accent: '#cfcac2',
    muted: '#c4c0b8',
    ground: '#00ff9d',
    field: '#1b1b21',
    fieldInk: '#f3f0ea',
    field2: '#ff3b1f',
    field2Ink: '#160500',
    hot: ['#ff00e5', '#ffd400', '#4d5bff'],
  },
};

/**
 * The second pass (owner, 2026-12-17: "even more colors"): five more colours a course, each clashing with its stage,
 * its ground and its matter colours, for stamps, tags, balloons, ransom letters, shapes and confetti. Each carries its
 * own ink, picked by contrast (`clashInk`), so any word set on one measures 4.5:1 or better.
 */
export const COURSE_CLASH: Readonly<Record<CourseId, readonly [string, string, string, string, string]>> = {
  'birch-caviar': ['#ff6b00', '#00b3ff', '#ffd400', '#9b00ff', '#00c46a'],
  'rye-espuma': ['#ff5f00', '#00d1ff', '#c4ff00', '#ff2a55', '#7a4dff'],
  'oyster-reverse': ['#ff8a00', '#e100ff', '#00ffd0', '#ffd000', '#ff2f6d'],
  'rutabaga-400': ['#ff8a00', '#2f5bff', '#ffe600', '#ff3b6b', '#00ffd5'],
  'cod-nitro': ['#ff2bd6', '#b6ff00', '#7d3cff', '#ff5050', '#00e1ff'],
  'marrow-pearls': ['#ff00a8', '#00e6ff', '#ffe100', '#3d5cff', '#7bff6b'],
  'reindeer-smoke': ['#ff00c8', '#ffd000', '#00ff85', '#ff4500', '#3a7bff'],
  'cloudberry-frozen': ['#ff0066', '#b4ff00', '#2be4ff', '#8a2bff', '#ffe500'],
  gravel: ['#00e5ff', '#ff7a00', '#c8ff2e', '#ff2d6f', '#a64dff'],
};

const DARK_INK = '#0b0b12';
const LIGHT_INK = '#fffdf5';
const lin = (c: number) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
/** Relative luminance of a #rrggbb colour (WCAG). */
export function luminance(hex: string): number {
  const n = Number.parseInt(hex.slice(1), 16);
  return 0.2126 * lin(((n >> 16) & 255) / 255) + 0.7152 * lin(((n >> 8) & 255) / 255) + 0.0722 * lin((n & 255) / 255);
}
/** WCAG contrast of two #rrggbb colours. */
export function contrast(a: string, b: string): number {
  const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x! + 0.05) / (y! + 0.05);
}
/** The ink for words on a clash colour: whichever of a near-black and a near-white reads better. */
export const clashInk = (bg: string) => (contrast(bg, DARK_INK) >= contrast(bg, LIGHT_INK) ? DARK_INK : LIGHT_INK);

/** The darkest and lightest grey of a paper or fabric scan as it is built (the `duotone` in its recipe). */
export const PAPER_LO = 0x8a;
/**
 * How a paper scan lies on a field: the blend and opacity that give the most visible grain while the words, measured
 * against both the darkest and the lightest grain, still read at 4.5:1 or better. Multiply darkens the field, screen
 * lightens it, normal lays the grey over it; each is tried at opacities 0.05 to 0.4 (more would wash the colour out).
 */
export function paperOn(field: string, ink: string): { blend: 'multiply' | 'screen' | 'normal'; alpha: number; grain: number } {
  const lo = PAPER_LO / 255;
  const ch = (hex: string) => [16, 8, 0].map((s) => ((Number.parseInt(hex.slice(1), 16) >> s) & 255) / 255);
  const f = ch(field);
  const toHex = (c: number[]) => `#${c.map((v) => Math.round(Math.min(1, Math.max(0, v)) * 255).toString(16).padStart(2, '0')).join('')}`;
  const mix = (blend: string, a: number, p: number) =>
    f.map((c) => {
      const b = blend === 'multiply' ? c * p : blend === 'screen' ? 1 - (1 - c) * (1 - p) : p;
      return c * (1 - a) + b * a;
    });
  let best: { blend: 'multiply' | 'screen' | 'normal'; alpha: number; grain: number } = { blend: 'normal', alpha: 0, grain: 0 };
  for (const blend of ['multiply', 'screen', 'normal'] as const) {
    for (let k = 1; k <= 8; k++) {
      const a = k / 20;
      const dark = mix(blend, a, lo);
      const light = mix(blend, a, 1);
      if (contrast(toHex(dark), ink) < 4.6 || contrast(toHex(light), ink) < 4.6) break;
      const grain = Math.max(...dark.map((v, i) => Math.abs(v - light[i]!))) * 255;
      if (grain > best.grain + 0.5) best = { blend, alpha: a, grain: Math.round(grain) };
    }
  }
  return best;
}

/** The CSS custom properties a course page puts on its root; `rr-course.css` reads nothing else for colour. */
export function courseThemeVars(id: CourseId): Record<string, string> {
  const t = COURSE_THEME[id];
  const x = COURSE_CLASH[id];
  const p1 = paperOn(t.field, t.fieldInk);
  const p2 = paperOn(t.field2, t.field2Ink);
  return {
    '--c-paper-blend': p1.blend,
    '--c-paper-a': String(p1.alpha),
    '--c-paper2-blend': p2.blend,
    '--c-paper2-a': String(p2.alpha),
    ...Object.fromEntries(
      x.flatMap((c, i) => [
        [`--c-x${i + 1}`, c],
        [`--c-x${i + 1}-ink`, clashInk(c)],
        // paper on a clash colour lightens it under dark ink and darkens it under light ink, never the other way
        [`--c-x${i + 1}-blend`, clashInk(c) === DARK_INK ? 'screen' : 'multiply'],
      ]),
    ),
    '--c-bg': t.bg,
    '--c-ink': t.ink,
    '--c-accent': t.accent,
    '--c-muted': t.muted,
    '--c-ground': t.ground,
    '--c-field': t.field,
    '--c-field-ink': t.fieldInk,
    '--c-field2': t.field2,
    '--c-field2-ink': t.field2Ink,
    '--c-hot1': t.hot[0],
    '--c-hot2': t.hot[1],
    '--c-hot3': t.hot[2],
  };
}
