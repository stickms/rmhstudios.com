/** Near-term committed eras (Year 1–3); everything further out is aspirational. Encodes "committed vs aspirational,"
 *  which is true about the content. The rail draws it by shape, not colour: a committed era's node is a filled ink
 *  droplet, an aspirational one an open ring (and the current era, the first, is the ripple). */
export const COMMITTED_YEARS = new Set(['Year 1', 'Year 2', 'Year 3']);

export type EraKind = 'committed' | 'aspirational';

/** Whether an era is committed or aspirational; the node's `data-era` value. */
export function eraKindFor(year: string): EraKind {
  return COMMITTED_YEARS.has(year) ? 'committed' : 'aspirational';
}
