/**
 * RMHHomes: the six pages and what the chrome needs to know about each (client-safe, pure).
 *
 * One site scheme (docs/superpowers/specs/2026-12-07-homes-site-scheme.md): every page is a sheet of the same
 * survey atlas, printed on atlas manila under a light bar. The layout reads the leaf route's key for the footer's sheet
 * number and paints `html` in the one ground so the overscroll and the notch match it.
 */

export type HomesPageKey = 'index' | 'listing' | 'compare' | 'submit' | 'manage' | 'split' | 'status';

/** The survey sheet, G1: the ground of every page. `--hm-survey` in homes.css is the same value; a test holds them together. */
export const SURVEY_GROUND = '#f1e5bc';

/** The sheet number of each page in the atlas (the footer's registry line); the 404 is no sheet. */
export const SHEET: Readonly<Record<HomesPageKey, number>> = { index: 1, listing: 2, compare: 3, submit: 4, manage: 5, split: 6, status: 0 };

/** The key for a leaf route id (`/homes/`, `/homes/listing/$id`, ...); anything else is the status page. */
export function pageKeyFor(routeId: string | undefined): HomesPageKey {
  switch (routeId) {
    case '/homes/':
      return 'index';
    case '/homes/listing/$id':
      return 'listing';
    case '/homes/compare':
      return 'compare';
    case '/homes/submit':
      return 'submit';
    case '/homes/manage':
      return 'manage';
    case '/homes/rent-split':
      return 'split';
    default:
      return 'status';
  }
}

function luminance(hex: string): number {
  const h = hex.replace('#', '');
  const [r = 0, g = 0, b = 0] = [0, 2, 4].map((i) => {
    const c = parseInt(h.slice(i, i + 2), 16) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** WCAG contrast ratio of two `#rrggbb` colours. */
export function contrastRatio(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x) as [number, number];
  return (hi + 0.05) / (lo + 0.05);
}
