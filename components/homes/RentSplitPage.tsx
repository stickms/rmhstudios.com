import { useMemo } from 'react';
import { parseRentSplit, serializeRentSplit, type RentSplitSearch, type RentSplitState } from '@/lib/homes/rent-split-url';
import { SplitSheet } from './split/SplitSheet';

/** Standalone fair-rent-split page body (F10); `onChange` mirrors the state into the URL. */
export function RentSplitPage({
  search,
  onSearch,
}: {
  search: RentSplitSearch;
  onSearch: (next: Required<RentSplitSearch>) => void;
}) {
  // Parsed once: later edits flow out to the URL, never back in.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const initial = useMemo(() => parseRentSplit(search), []);
  return <SplitSheet initial={initial} onChange={(s: RentSplitState) => onSearch(serializeRentSplit(s))} />;
}
