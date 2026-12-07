/**
 * Catalogue numbers for the archive's cards and the paper page's running head.
 * A paper's folio is its place among the papers of its year, in catalogue
 * order, counted from 1; its call number is the field code, the year and the
 * folio: `PHYS 2019-047`.
 */
import { PAPERS } from './catalog';
import { getField } from './fields';
import type { Paper } from './types';

const FOLIOS = (() => {
  const perYear = new Map<number, number>();
  const out = new Map<string, number>();
  for (const p of PAPERS) {
    const n = (perYear.get(p.year) ?? 0) + 1;
    perYear.set(p.year, n);
    out.set(p.id, n);
  }
  return out;
})();

/** 1-based position of the paper among those of its year. */
export function folioOf(paper: Paper): number {
  return FOLIOS.get(paper.id) ?? 1;
}

export function callNumber(paper: Paper): string {
  return `${getField(paper.field).code} ${paper.year}-${String(folioOf(paper)).padStart(3, '0')}`;
}
