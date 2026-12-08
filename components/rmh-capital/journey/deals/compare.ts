/**
 * The compare state: which transactions the reader has chosen, at most two. Choosing a third lets go of the one chosen
 * first, so the reader never has to un-choose before choosing again.
 */
import { useCallback, useState } from 'react';

/** The next choice after the reader toggles `id`. Pure. */
export function nextPicks(picked: readonly string[], id: string): string[] {
  if (picked.includes(id)) return picked.filter((p) => p !== id);
  return [...picked, id].slice(-2);
}

export function useCompare() {
  const [picked, setPicked] = useState<string[]>([]);
  const toggle = useCallback((id: string) => setPicked((p) => nextPicks(p, id)), []);
  const pair: [string, string] | null = picked.length === 2 ? [picked[0]!, picked[1]!] : null;
  return { picked, pair, toggle };
}
