/**
 * The twelve field accents, one deep colour per field. A paper page's accent is its field's colour; every one is at
 * least 5.8:1 on the paper ground (`PAPER_GROUND`), so it can set text, a rule or a chip's fill under white type.
 *
 * Hues follow the dark half of the ColorBrewer "Paired" set (Cynthia Brewer, Apache-2.0, https://colorbrewer2.org),
 * darkened until each passes the contrast above. The values are ours; see components/rmh-research/CREDITS.md.
 * Client-safe and pure: the page styles read them, and `contrastRatio` lets a test hold the promise.
 */
import type { DivisionId, FieldId } from './types';

export const PAPER_GROUND = '#fcfcfa';

export const FIELD_DEEP: Readonly<Record<FieldId, string>> = {
  mathematics: '#1d4ed8',
  physics: '#5b32c4',
  chemistry: '#0e6a82',
  biology: '#25681a',
  medicine: '#b42323',
  neuroscience: '#a1239b',
  psychology: '#9c4607',
  earth: '#7a5a12',
  astronomy: '#3040b0',
  'computer-science': '#0b6e5c',
  engineering: '#8a4b14',
  'social-sciences': '#8c2d62',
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

/**
 * The field page's ground: one mid-tone per field, with ink on top at 7:1 or better (the pastel half of the
 * ColorBrewer "Paired" and "Set2" sets, Apache-2.0, lightened by us). Text on the page sits in `FIELD_INK` only; the
 * deep accents of `FIELD_DEEP` are fills.
 */
export const FIELD_GROUND: Readonly<Record<FieldId, string>> = {
  mathematics: '#a9c4f5',
  'computer-science': '#9fd8e8',
  engineering: '#e8c27a',
  physics: '#c3b1f0',
  chemistry: '#f0a8c4',
  astronomy: '#8fa0e8',
  earth: '#c8d28a',
  biology: '#8fd6a0',
  medicine: '#f0a09a',
  neuroscience: '#f2b27a',
  psychology: '#e6a3e0',
  'social-sciences': '#a3d9c7',
};
export const FIELD_INK = '#0e0e0e';

/** The four division fills of the fields map: white type on each holds 5.5:1 or better. */
export const DIVISION_FILL: Readonly<Record<DivisionId, string>> = {
  formal: '#4b3fa0',
  physical: '#0e6b8a',
  life: '#17703a',
  human: '#a4470a',
};
/** Ink on the lighter field plots inside a division. */
export const MAP_INK = '#1a1530';

/** A stable 32-bit hash of a string (FNV-1a): the seed for everything an id varies. */
export function hashId(id: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < id.length; i++) {
    h ^= id.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  return h >>> 0;
}

/** The twelve card colours an author's nameplate can take, one chosen by the hash of the author's id. Ink holds 7:1 on each. */
export const CARD_COLOURS: readonly string[] = [
  '#f2b27a',
  '#9fd8e8',
  '#e6a3e0',
  '#c8d28a',
  '#f0a09a',
  '#a9c4f5',
  '#e8c27a',
  '#8fd6a0',
  '#c3b1f0',
  '#f0a8c4',
  '#a3d9c7',
  '#8fa0e8',
];
export const CARD_INK = '#14100c';

/** The hue step (0 to 11) of an author's card: stable for an id. */
export function cardStep(id: string): number {
  return hashId(id) % CARD_COLOURS.length;
}
