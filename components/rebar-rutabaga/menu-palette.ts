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
  // the second pass's clashing six (owner, 2026-12-17: "use even more colors")
  cobalt: '#2236ff',
  lilac: '#c4a3ff',
  scarlet: '#c41420',
  bubblegum: '#ff8ad0',
  sky: '#79d2ff',
  rust: '#a0400c',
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
    [M.ink, M.lilac],
    [M.ink, M.bubblegum],
    [M.ink, M.sky],
    [M.cream, M.cobalt],
    [M.cream, M.scarlet],
    [M.cream, M.rust],
  ] as [string, string][],
  /**
   * Text fields carry a paper, newsprint or lace scan multiplied into their colour (`.rm-field` in rr-menu.css). The
   * darkest pixel of any of those scans is 0.71 of white (measured with sharp's stats on the 450 px files), so each
   * pair here must still reach 4.5:1 with its field darkened to that floor. Turquoise and tangerine do not, so they
   * stay as grounds and slabs and never sit under papered text.
   */
  paperFloor: 0.71,
  papered: [
    [M.ink, M.mustard],
    [M.ink, M.lime],
    [M.ink, M.cream],
    [M.ink, M.lilac],
    [M.ink, M.sky],
    [M.cream, M.magenta],
    [M.cream, M.teal],
    [M.cream, M.plum],
    [M.mustard, M.plum],
    [M.cream, M.moss],
    [M.cream, M.cobalt],
    [M.cream, M.scarlet],
    [M.cream, M.rust],
  ] as [string, string][],
};

/** A #rrggbb colour with every channel multiplied by `k` (a multiplied paper's darkest pixel). */
export function shade(hex: string, k: number): string {
  return `#${[1, 3, 5].map((i) => Math.round(parseInt(hex.slice(i, i + 2), 16) * k).toString(16).padStart(2, '0')).join('')}`;
}

const lum = (hex: string) => {
  const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * c[0]! + 0.7152 * c[1]! + 0.0722 * c[2]!;
};

/** WCAG contrast ratio of two #rrggbb colours. */
export function ratio(a: string, b: string): number {
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi! + 0.05) / (lo! + 0.05);
}
