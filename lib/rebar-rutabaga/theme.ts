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

/** The CSS custom properties a course page puts on its root; `rr-course.css` reads nothing else for colour. */
export function courseThemeVars(id: CourseId): Record<string, string> {
  const t = COURSE_THEME[id];
  return {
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
