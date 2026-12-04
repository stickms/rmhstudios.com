import { useSyncExternalStore } from 'react';

const never = () => () => {};

/**
 * The value of a list root's `data-fly-end` (Sprint 16, 19's run-out hook): `''` once the list has nothing more to load and
 * the page has hydrated, `undefined` otherwise. It is `undefined` in the server markup and in the first client render, so
 * hydration matches, and it changes no style (no site rule reads it). Not `useState` and `useEffect`: a render test that
 * seeds `useState` by position is not shifted by it.
 */
export function useFlyoverEnd(done: boolean): '' | undefined {
  const hydrated = useSyncExternalStore(
    never,
    () => true,
    () => false,
  );
  return hydrated && done ? '' : undefined;
}

/**
 * The instant of a row that shows no `<time>` of its own (Sprint 16, 24), as the value of the row's `data-fly-time`
 * attribute: an ISO string the engine reads as the row's time (`meta.time`, `lib/flyover/planes.ts`) so the inbox and
 * collections can group by day. It lives in this module, which every list that sets it already loads, so it adds no chunk
 * of its own (a new chunk is one more entry in the critical-path entry's preload map). An attribute, not an element: a `data-fly*` hint (V-26) adds no node, so the flat page's
 * DOM shape, its `:last-child` / `space-y` selectors and its accessibility tree are the base's whatever the setting.
 * `undefined` (React writes no attribute) for a missing or unparsable instant.
 */
export function flyoverTime(at: string | number | Date | null | undefined): string | undefined {
  if (at === null || at === undefined) return undefined;
  const ms = at instanceof Date ? at.getTime() : new Date(at).getTime();
  return Number.isNaN(ms) ? undefined : new Date(ms).toISOString();
}
