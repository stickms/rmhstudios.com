/**
 * RMHHomes: the six pages and what the chrome needs to know about each (client-safe, pure).
 *
 * Every page is its own ground (docs/superpowers/specs/2026-12-07-homes-page-identities-design.md, section 1.2).
 * The layout reads the leaf route's key to paint `html` in the page's colour (so overscroll and the lot-line
 * wipe land on the right ground) and the menu draws one swatch per page from the same table.
 */

export type HomesPageKey = 'index' | 'listing' | 'compare' | 'submit' | 'manage' | 'split' | 'status';

/** The ground of each page, the value its `.hm-p-*` group gives `--p-bg`. A test holds the two together. */
export const PAGE_BG: Readonly<Record<HomesPageKey, string>> = {
  index: '#ebe4d2',
  listing: '#1b1522',
  compare: '#f2f4f5',
  submit: '#f5f0e2',
  manage: '#f5f0e2',
  split: '#d8e7d3',
  status: '#17191c',
};

/** The accent each page draws its lot-line wipe in. */
export const PAGE_ACCENT: Readonly<Record<HomesPageKey, string>> = {
  index: '#0b5f73',
  listing: '#ffb27a',
  compare: '#b0147a',
  submit: '#b0391a',
  manage: '#0b5f73',
  split: '#b0391a',
  status: '#e9b949',
};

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
