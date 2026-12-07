/**
 * Rebar & Rutabaga: the palette of each course page, one set per dish, chosen to be the food: sap green, rye gold, sea
 * grey, swede plum with cream flesh, frost blue, lingonberry, juniper smoke, cloudberry amber, graphite.
 *
 * A course page sets these four as `--p-*` variables on its root, so components read `var(--p-ink)` and never a hex.
 * Contrast on `bg` (WCAG 2.x): ink 13.6 to 15.1, accent 7.8 to 13.2, muted 6.5 to 7.9. The test beside the data holds it.
 */
import type { CourseId } from './course-ids';

export interface CourseTheme {
  bg: string;
  ink: string;
  accent: string;
  muted: string;
}

export const COURSE_THEME: Readonly<Record<CourseId, CourseTheme>> = {
  'birch-caviar': { bg: '#17211a', ink: '#eef3e4', accent: '#d6f08a', muted: '#a9b8a0' },
  'rye-espuma': { bg: '#241d12', ink: '#f3ead2', accent: '#e0b44a', muted: '#b3a888' },
  'oyster-reverse': { bg: '#1a2327', ink: '#e6eeef', accent: '#9fd0d6', muted: '#9db0b4' },
  'rutabaga-400': { bg: '#22132a', ink: '#f4eaf6', accent: '#e8c27a', muted: '#b9a3c0' },
  'cod-nitro': { bg: '#101b2b', ink: '#e8f0fa', accent: '#8fc4ff', muted: '#97a9bf' },
  'marrow-pearls': { bg: '#2b1013', ink: '#f6e4e2', accent: '#ff9a8c', muted: '#c4a09c' },
  'reindeer-smoke': { bg: '#1d1b20', ink: '#ebe8ee', accent: '#b9a7d9', muted: '#a9a4b0' },
  'cloudberry-frozen': { bg: '#2c1a05', ink: '#fbe9c9', accent: '#ffc24d', muted: '#c2a982' },
  gravel: { bg: '#1c1c1e', ink: '#e9e6e1', accent: '#cfcac2', muted: '#a3a09b' },
};

/** The CSS custom properties a course page puts on its root. */
export function courseThemeVars(id: CourseId): Record<string, string> {
  const t = COURSE_THEME[id];
  return { '--p-bg': t.bg, '--p-ink': t.ink, '--p-accent': t.accent, '--p-muted': t.muted };
}
