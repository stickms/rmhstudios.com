/**
 * The twelve field pigments, the folio's historical colours (docs/superpowers/specs/2026-12-07-research-site-scheme.md
 * section 2.2). A paper, field or plate takes its field's pigment as the page's one tint: a kicker rule, a chip, the
 * figure's highlight series. Never a ground. Every pigment holds at least 4.9:1 on the inset (`PAPER_GROUND`, vellum-2),
 * so it can set text, and at least 5.6:1 on vellum. The values are ours (components/rmh-research/CREDITS.md).
 * Client-safe and pure: the page styles read them, and `contrastRatio` lets a test hold the promise.
 */
import type { DivisionId, FieldId } from './types';

/** The inset ground, vellum-2: cards, tiles, tables, the archive drawer. */
export const PAPER_GROUND = '#e8dcc3';
/** The page ground, vellum. */
export const VELLUM = '#f3ebdb';
/** Iron-gall ink. */
export const INK = '#1d1712';

export const FIELD_DEEP: Readonly<Record<FieldId, string>> = {
  mathematics: '#2c4a7a', // Prussian blue
  physics: '#5a3a8a', // cobalt violet
  chemistry: '#1f6470', // verdigris
  biology: '#3d6620', // sap green
  medicine: '#a3301f', // vermilion earth
  neuroscience: '#8a2f6e', // madder purple
  psychology: '#8c4810', // burnt sienna
  earth: '#6e5410', // raw umber-ochre
  astronomy: '#33407e', // indigo
  'computer-science': '#26624f', // terre verte
  engineering: '#6f4a2a', // burnt umber
  'social-sciences': '#7d2f4a', // rose madder
};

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

/** A pigment mixed `pct` percent into vellum: the tile and chip tint. Ink holds at least 11:1 on every one at 18. */
export function mixIntoVellum(hex: string, pct = 18): string {
  const h = hex.replace('#', '');
  const v = VELLUM.replace('#', '');
  const out = [0, 2, 4].map((i) => {
    const c = parseInt(h.slice(i, i + 2), 16);
    const w = parseInt(v.slice(i, i + 2), 16);
    return Math.round(c * (pct / 100) + w * (1 - pct / 100))
      .toString(16)
      .padStart(2, '0');
  });
  return `#${out.join('')}`;
}

/** The division heads of the fields map: the darkest pigment of the division's fields. White type holds 5.5:1 on each. */
export const DIVISION_FILL: Readonly<Record<DivisionId, string>> = {
  formal: '#2c4a7a',
  physical: '#33407e',
  life: '#3d6620',
  human: '#7d2f4a',
};

/** A stable 32-bit hash of a string (FNV-1a): the seed for everything an id varies. */
export function hashId(id: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < id.length; i++) {
    h ^= id.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  return h >>> 0;
}
