/**
 * The twelve field accents, one deep colour per field. A paper page's accent is its field's colour; every one is at
 * least 5.8:1 on the paper ground (`PAPER_GROUND`), so it can set text, a rule or a chip's fill under white type.
 *
 * Hues follow the dark half of the ColorBrewer "Paired" set (Cynthia Brewer, Apache-2.0, https://colorbrewer2.org),
 * darkened until each passes the contrast above. The values are ours; see components/rmh-research/CREDITS.md.
 * Client-safe and pure: the page styles read them, and `contrastRatio` lets a test hold the promise.
 */
import type { FieldId } from './types';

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
