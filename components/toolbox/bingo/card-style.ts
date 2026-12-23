import type { CSSProperties } from 'react';
import { contrastRatio, parseColor } from '@/lib/toolbox/contrast';
import { estimateWidth, type BingoCard } from '@/lib/toolbox/bingo';

/** A ticket's squares are a little taller than wide, as on a printed 90-ball ticket. */
export const cellRatio = (card: BingoCard) => (card.cols === 9 ? 1.15 : 1);

/** The largest type a square takes: numbers fill it, words leave room. */
export const maxFit = (value: string) => (/^\d{1,2}$/.test(value) ? 0.44 : 0.23);

/** The title's size in cqw: 6, and smaller for a title that would run past two lines, so a printed page keeps its cards. */
export const titleSize = (title: string) => Math.min(6, 160 / Math.max(1, estimateWidth(title)));

/** The card's fixed palette off the screen: a printed sheet and a PNG are white with dark ink in every theme. */
export const PAPER = { paper: '#fff', ink: '#111', quiet: '#4a4d53', line: '#6b6e76' } as const;

/** PAPER for the print rules in bingo.css. */
export const paperVars = {
  '--bingo-print-paper': PAPER.paper,
  '--bingo-print-ink': PAPER.ink,
  '--bingo-print-quiet': PAPER.quiet,
  '--bingo-print-line': PAPER.line,
} as CSSProperties;

const BLACK = { r: 17, g: 17, b: 17 };
const WHITE = { r: 255, g: 255, b: 255 };

/** Black or white, whichever reads better on `accent`. One of the two always holds 4.5:1. */
export function inkOn(accent: string): string {
  const colour = parseColor(accent) ?? WHITE;
  return contrastRatio(colour, WHITE) >= contrastRatio(colour, BLACK) ? PAPER.paper : PAPER.ink;
}

export function cardVars(card: BingoCard, accent: string): CSSProperties {
  return {
    '--bingo-cols': card.cols,
    '--bingo-ratio': cellRatio(card),
    '--bingo-accent': accent,
    '--bingo-accent-ink': inkOn(accent),
  } as CSSProperties;
}
