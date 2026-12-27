import { useEffect } from 'react';
import { readString, writeString } from '@/lib/core/persist';
import { MARGIN_IDS, MARGIN_LISTS_KEY, MARGIN_ROWS, type MarginSectionId } from '@/lib/prepaint/margin-lists';

export type MarginCounts = Partial<Record<MarginSectionId, number>>;

/**
 * What the margin's sections write when they land: how many rows each holds, for the next page load's pre-paint step
 * (lib/prepaint/margin-lists.ts), and the same numbers on this document, for a reserve drawn again this visit. A
 * section that is not named keeps what it last had.
 */
export function rememberMarginLists(counts: MarginCounts): void {
  const held = (readString(MARGIN_LISTS_KEY) ?? '').split(':');
  const next = MARGIN_IDS.map((id, i) => {
    const rows = counts[id];
    if (rows === undefined) return held.length === MARGIN_IDS.length ? held[i]! : '0';
    const shown = String(Math.min(rows, MARGIN_ROWS[id]));
    document.documentElement.style.setProperty(`--margin-${id}`, shown);
    return shown;
  });
  writeString(MARGIN_LISTS_KEY, next.join(':'));
}

/** Remembers the rows once they have landed (`ready`). `key` names the counts, so the write runs when they change. */
export function useRememberMarginLists(ready: boolean, counts: MarginCounts): void {
  const key = JSON.stringify(counts);
  useEffect(() => {
    if (ready) rememberMarginLists(JSON.parse(key) as MarginCounts);
  }, [ready, key]);
}
