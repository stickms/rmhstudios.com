import { useState } from 'react';

/**
 * Arrival marks for content that lands after a wait: the class fades it in once (CSS `.lx-root .arrive`, 160ms, and
 * nothing under reduced motion). Content that was there on first paint never animates.
 */
export const ARRIVE = 'arrive';

/** `ARRIVE` once `ready` turns true after having been false in this component's life. */
export function useArrival(ready: boolean): string | undefined {
  const [waited, setWaited] = useState(!ready);
  if (!ready && !waited) setWaited(true);
  return ready && waited ? ARRIVE : undefined;
}

/** Which keys are new since the first non-empty list (rows that arrived after a refetch). */
export function useArrivingKeys(keys: readonly (string | number)[]): (key: string | number) => boolean {
  const [baseline, setBaseline] = useState<ReadonlySet<string | number> | null>(() =>
    keys.length > 0 ? new Set(keys) : null,
  );
  if (baseline === null && keys.length > 0) setBaseline(new Set(keys));
  if (baseline !== null && keys.length === 0) setBaseline(null);
  return (key) => baseline !== null && !baseline.has(key);
}
