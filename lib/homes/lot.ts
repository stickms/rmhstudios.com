/**
 * The Sanborn code: what a lot is built of, as a fill, a letter and a word (state never by colour alone).
 * Client-safe. The fills are the index's lot colours (`.hm-p-index`); the compare sheet's column rules and the manage
 * cards reuse them, so a house reads as a house on every page.
 */
import type { PropertyType } from './types';

export interface LotCode {
  /** One letter, printed on the pin and in the legend. */
  letter: 'A' | 'H' | 'C' | 'T' | 'R';
  /** Which fill the lot takes (a class suffix: `.hm-lot-brick`). */
  fill: 'brick' | 'frame' | 'stone' | 'fire';
}

export const LOT_CODES: Readonly<Record<PropertyType, LotCode>> = {
  APARTMENT: { letter: 'A', fill: 'brick' },
  HOUSE: { letter: 'H', fill: 'frame' },
  CONDO: { letter: 'C', fill: 'stone' },
  TOWNHOUSE: { letter: 'T', fill: 'stone' },
  ROOM: { letter: 'R', fill: 'fire' },
  OTHER: { letter: 'R', fill: 'fire' },
};

/** The fills in legend order, with the types each stands for. */
export const LOT_LEGEND: ReadonlyArray<{ fill: LotCode['fill']; types: readonly PropertyType[] }> = [
  { fill: 'brick', types: ['APARTMENT'] },
  { fill: 'frame', types: ['HOUSE'] },
  { fill: 'stone', types: ['CONDO', 'TOWNHOUSE'] },
  { fill: 'fire', types: ['ROOM', 'OTHER'] },
];

/** The fill hex for a lot, for SVG that cannot read a class (the bins, the elevation drawing). */
export const LOT_FILL_HEX: Readonly<Record<LotCode['fill'], string>> = {
  brick: '#e9a79a',
  frame: '#ecd472',
  stone: '#a9c4d6',
  fire: '#c9c5bd',
};
