/**
 * RMHHomes, compare: the tape rows of the specification sheet (client-safe, pure).
 *
 * Every numeric row draws, in each cell, a bar whose length is the value normalised across the shown homes (the least
 * at 12%, the most at 100%, so a bar is never empty) and marks the best value. "Best" is defined per row (lowest price,
 * most square feet, ...), the definition is printed under the row's name, and a tie of every home marks none. The
 * summary above the sheet is generated from the same winners.
 */
import type { CompareCell, CompareRow, CompareRowKey, ComparisonModel } from './compare';

export type TapeKey = Extract<CompareRowKey, 'price' | 'perSqft' | 'beds' | 'baths' | 'sqft' | 'distance' | 'afford'>;

/** Which end of a row is the good one. */
export const TAPE_BETTER: Readonly<Record<TapeKey, 'low' | 'high'>> = {
  price: 'low',
  perSqft: 'low',
  beds: 'high',
  baths: 'high',
  sqft: 'high',
  distance: 'low',
  afford: 'low',
};

export interface Tape {
  better: 'low' | 'high';
  /** The number behind each cell, or `null` where nothing was given. */
  values: Array<number | null>;
  /** Bar length in percent, 12 to 100; `null` without a value. */
  pct: Array<number | null>;
  /** The cells that hold the best value (empty when there is nothing to compare, or every value is the same). */
  best: boolean[];
}

export const MIN_BAR = 12;

export function isTapeKey(key: CompareRowKey): key is TapeKey {
  return key in TAPE_BETTER;
}

function numberOf(cell: CompareCell): number | null {
  switch (cell.kind) {
    case 'money':
    case 'number':
      return Number.isFinite(cell.value) ? cell.value : null;
    case 'distance':
      return Number.isFinite(cell.km) ? cell.km : null;
    case 'afford':
      return Number.isFinite(cell.monthlyCost) ? cell.monthlyCost : null;
    default:
      return null;
  }
}

export function tapeFor(row: CompareRow): Tape | null {
  if (!isTapeKey(row.key)) return null;
  const better = TAPE_BETTER[row.key];
  const values = row.cells.map(numberOf);
  const present = values.filter((v): v is number => v != null);
  const min = Math.min(...present);
  const max = Math.max(...present);
  const flat = present.length < 2 || max === min;
  const pct = values.map((v) => (v == null ? null : flat ? 100 : MIN_BAR + ((v - min) / (max - min)) * (100 - MIN_BAR)));
  const target = better === 'low' ? min : max;
  const best = values.map((v) => !flat && v != null && v === target);
  return { better, values, pct, best };
}

export type Trait = 'cheapest' | 'per-sqft' | 'largest' | 'nearest';
const TRAIT_OF_ROW: Partial<Record<CompareRowKey, Trait>> = { price: 'cheapest', perSqft: 'per-sqft', sqft: 'largest', distance: 'nearest' };

/** For each column, the traits it wins on the rows that headline the summary. */
export function winnersByColumn(model: ComparisonModel): Trait[][] {
  const out: Trait[][] = model.columns.map(() => []);
  for (const row of model.rows) {
    const trait = TRAIT_OF_ROW[row.key];
    if (!trait) continue;
    const tape = tapeFor(row);
    tape?.best.forEach((isBest, i) => {
      if (isBest) out[i]?.push(trait);
    });
  }
  return out;
}
