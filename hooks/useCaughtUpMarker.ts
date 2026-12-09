import { useEffect, useMemo, useRef, useState } from 'react';
import { useSession } from '@/components/Providers';
import type { FeedItem } from '@/lib/feed-types';
import {
  caughtUpBoundary,
  caughtUpKey,
  caughtUpLegacyKey,
  newSinceCount,
  nextVisitMarker,
  readVisitMarker,
  type VisitMarker,
} from '@/lib/feed/caught-up';

/**
 * X7 — where to draw "You're all caught up" in the home timeline.
 *
 * Returns the id of the first post from the member's previous visit (the
 * divider goes right before it), or null, with the visit's time and the count
 * of posts since (the home head's live line, Meniscus spec decision 4). The previous visit's marker is read
 * ONCE after mount; the new one (the boundary, and the time the member left) is
 * written when the tab is hidden or closed, so a session costs a couple of
 * localStorage writes and the server is never involved. localStorage can throw
 * or be empty (private windows, blocked storage); every access is guarded and
 * the feed simply renders without a divider.
 */
/** Where the previous visit ends in the loaded feed, when it ended, and how much is new since. */
export interface CaughtUp {
  /** The id of the first post from the previous visit (the divider goes right before it), or null. */
  beforeId: string | null;
  /** When the previous visit ended (ISO), or null when unknown. Read after mount, so never during SSR. */
  since: string | null;
  /** Settled posts in the loaded feed newer than the marker. */
  newCount: number;
}

export function useCaughtUpMarker(items: readonly FeedItem[], enabled: boolean): CaughtUp {
  const { data: session } = useSession();
  const userId = session?.user?.id ?? null;
  const key = caughtUpKey(userId);
  const legacyKey = caughtUpLegacyKey(userId);
  const [visit, setVisit] = useState<VisitMarker>({ seenThrough: null, leftAt: null });
  const latest = useRef(items);
  latest.current = items;

  // Read the previous session's marker once per account, after hydration.
  useEffect(() => {
    if (!enabled) return;
    try {
      const ls = window.localStorage;
      setVisit(readVisitMarker(ls.getItem(key), ls.getItem(legacyKey)));
    } catch {
      setVisit({ seenThrough: null, leftAt: null });
    }
  }, [enabled, key, legacyKey]);

  // Persist what this session saw when the member leaves it.
  useEffect(() => {
    if (!enabled) return;
    const flush = () => {
      if (latest.current.length === 0) return;
      try {
        const ls = window.localStorage;
        const stored = readVisitMarker(ls.getItem(key), ls.getItem(legacyKey));
        ls.setItem(key, JSON.stringify(nextVisitMarker(stored, latest.current, new Date())));
      } catch {
        /* storage unavailable — no divider next time, nothing else lost */
      }
    };
    const onHide = () => {
      if (document.visibilityState === 'hidden') flush();
    };
    document.addEventListener('visibilitychange', onHide);
    window.addEventListener('pagehide', flush);
    return () => {
      document.removeEventListener('visibilitychange', onHide);
      window.removeEventListener('pagehide', flush);
      flush();
    };
  }, [enabled, key, legacyKey]);

  const { seenThrough, leftAt } = visit;
  return useMemo(
    () =>
      enabled
        ? {
            beforeId: caughtUpBoundary(items, seenThrough),
            since: leftAt,
            newCount: newSinceCount(items, seenThrough),
          }
        : { beforeId: null, since: null, newCount: 0 },
    [enabled, items, seenThrough, leftAt],
  );
}
