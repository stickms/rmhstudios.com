import { useEffect } from 'react';
import { writeString } from '@/lib/core/persist';
import { MARGIN_LISTS_KEY, MARGIN_PEOPLE_ROWS, MARGIN_TAG_ROWS } from '@/lib/prepaint/margin-lists';

/**
 * What MarginLists writes when the lists land: how many rows each held, for the next page load's pre-paint step
 * (lib/prepaint/margin-lists.ts), and the same marks on this document, for a reserve drawn again this visit.
 */
export function rememberMarginLists(tags: number, people: number): void {
  const t = String(Math.min(tags, MARGIN_TAG_ROWS));
  const p = String(Math.min(people, MARGIN_PEOPLE_ROWS));
  writeString(MARGIN_LISTS_KEY, `${t}:${p}`);
  document.documentElement.setAttribute('data-margin-tags', t);
  document.documentElement.setAttribute('data-margin-people', p);
}

/** Remembers the lists' row counts once they have landed (`ready`), so the next load reserves exactly that shape. */
export function useRememberMarginLists(ready: boolean, tags: number, people: number): void {
  useEffect(() => {
    if (ready) rememberMarginLists(tags, people);
  }, [ready, tags, people]);
}
