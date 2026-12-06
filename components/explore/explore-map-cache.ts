/**
 * The `~` modal's copy of Explore's index (`/api/explore/map`), kept for five minutes in memory, as `/explore`'s route
 * keeps its preload: discovery moves on the scale of minutes, and a reader who opens and closes the modal a few times
 * asks once. A failed fetch is not kept, so the next opening asks again.
 */
import { api } from '@/lib/contract/client';
import { exploreMapApi } from '@/lib/discovery/explore.contract';
import type { ExploreIndexModel } from '@/lib/explore-index';

export const EXPLORE_MAP_TTL_MS = 5 * 60_000;

type Fetch = () => Promise<ExploreIndexModel>;

const fetchMap: Fetch = () => api(exploreMapApi).then((res) => res.index);

let held: { at: number; promise: Promise<ExploreIndexModel>; value?: ExploreIndexModel } | null = null;

/** The index: the copy in hand while it is fresh, else a new fetch. */
export function loadExploreMap(now: number = Date.now(), fetch: Fetch = fetchMap): Promise<ExploreIndexModel> {
  if (held && now - held.at < EXPLORE_MAP_TTL_MS) return held.promise;
  const promise = fetch();
  const entry: NonNullable<typeof held> = { at: now, promise };
  held = entry;
  promise.then(
    (value) => {
      entry.value = value;
    },
    () => {
      // Not kept: the caller sees the failure, and the next opening fetches again.
      if (held === entry) held = null;
    },
  );
  return promise;
}

/** The fresh copy already in hand, if there is one, so a reopening renders the index at once with no skeleton. */
export function peekExploreMap(now: number = Date.now()): ExploreIndexModel | null {
  return held?.value && now - held.at < EXPLORE_MAP_TTL_MS ? held.value : null;
}

/** Tests only: forget the copy in hand. */
export function resetExploreMap(): void {
  held = null;
}
