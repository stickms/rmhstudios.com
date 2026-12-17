/**
 * The menu page's palette (the maximalist redesign): turquoise, mustard, magenta, moss and tangerine, fighting, with an
 * aubergine ink and a cream. `rr-menu.css` writes the same hexes as custom properties on `.rp-p-menu`; every pair below
 * is a text colour on the flat field it sits on, and the test holds each to 4.5:1.
 */
export const M = {
  turq: '#14b8b0',
  mustard: '#f0b41c',
  magenta: '#c8106a',
  moss: '#4a6612',
  tang: '#ff6a13',
  ink: '#1d0a22',
  cream: '#fff4d4',
  plum: '#3d0a33',
  teal: '#073f45',
  lime: '#c6e04a',
} as const;

export const MENU_PALETTE = {
  colours: M,
  /** [text, field] */
  pairs: [
    [M.ink, M.turq],
    [M.ink, M.mustard],
    [M.cream, M.magenta],
    [M.ink, M.tang],
    [M.cream, M.moss],
    [M.mustard, M.plum],
    [M.cream, M.teal],
    [M.mustard, M.teal],
    [M.turq, M.plum],
    [M.ink, M.cream],
    [M.ink, M.lime],
    [M.cream, M.plum],
  ] as [string, string][],
};

const lum = (hex: string) => {
  const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * c[0]! + 0.7152 * c[1]! + 0.0722 * c[2]!;
};

/** WCAG contrast ratio of two #rrggbb colours. */
export function ratio(a: string, b: string): number {
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi! + 0.05) / (lo! + 0.05);
}
