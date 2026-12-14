/**
 * The search page's passes, as pure decisions. A search answers in passes: the first answer lists the indexes still
 * answering (`pending`), and the page asks the next pass while any are, up to the last one. Each pass is its own
 * request and cache entry, so a partial answer never stands in for a later pass. The pass is never in the address.
 */
import type { WorkSearchResult } from '@/lib/rmh-research/scholar/types';

/** The last pass the page asks for; whatever is still pending after it comes back as not answering in time. */
export const LAST_PASS = 3;

type PassAnswer = Pick<WorkSearchResult, 'pass' | 'pending'>;

/**
 * The next pass to ask for, or null. Only an answer to the pass that was asked counts (not a placeholder kept from an
 * earlier pass), and only while it lists pending indexes and the last pass has not come back.
 */
export function nextPass(answer: PassAnswer | null | undefined, asked: number, placeholder: boolean): number | null {
  if (!answer || placeholder || answer.pass !== asked) return null;
  if (answer.pending.length === 0 || answer.pass >= LAST_PASS) return null;
  return answer.pass + 1;
}

/** Rows are still coming: no rows yet, but indexes still answering. The page shows the loading ledger, not "nothing". */
export function stillComing(answer: Pick<WorkSearchResult, 'results' | 'pending'> | null | undefined): boolean {
  return !!answer && answer.results.length === 0 && answer.pending.length > 0;
}

/** Two search query keys for the same search, whatever their pass (the key's last element). */
export function sameSearch(a: readonly unknown[], b: readonly unknown[]): boolean {
  return a.length === b.length && a.slice(0, -1).every((v, i) => v === b[i]);
}
