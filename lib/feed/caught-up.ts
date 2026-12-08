/**
 * "You're all caught up" (X7) — pure helpers. Client-safe.
 *
 * The marker is one small record per member per browser: `seenThrough`, the
 * newest post the feed had loaded when the member last left it (where the
 * divider goes), and `leftAt`, when they left (what the live line prints: "Since
 * your visit at 18:00" is the visit's own time, never a post's). It is written
 * when the tab is hidden or closed (not on every scroll, not on mount), and read
 * once when the feed mounts. v1 stored the bare `seenThrough` string; it is read
 * as a boundary with no visit time, so an old marker draws the divider but no
 * time it cannot vouch for. Cross-device sync is deliberately out of scope — a per-viewer
 * convenience, kept in localStorage, costs the server nothing on the hottest
 * read path on the site.
 */

import type { FeedItem } from '@/lib/feed-types';

const KEY_PREFIX = 'rmh:feed:seen-through:v2:';
const V1_PREFIX = 'rmh:feed:seen-through:v1:';

export function caughtUpKey(userId: string | null | undefined): string {
  return `${KEY_PREFIX}${userId ?? 'anon'}`;
}

/** The v1 key, read once as a fallback so members who visited before v2 keep their divider. */
export function caughtUpLegacyKey(userId: string | null | undefined): string {
  return `${V1_PREFIX}${userId ?? 'anon'}`;
}

/** The previous visit as stored. */
export interface VisitMarker {
  /** The newest settled post loaded when the member left (ISO): the divider's boundary. */
  seenThrough: string | null;
  /** When the member left (ISO): the live line's time. Null for a v1 marker, which never recorded it. */
  leftAt: string | null;
}

const isIso = (v: unknown): v is string => typeof v === 'string' && Number.isFinite(Date.parse(v));

/** Parses a stored v2 record, or a v1 bare timestamp (`legacy`). Anything malformed reads as no visit. */
export function readVisitMarker(raw: string | null, legacy: string | null = null): VisitMarker {
  if (raw) {
    try {
      const v = JSON.parse(raw) as Partial<VisitMarker>;
      return { seenThrough: isIso(v.seenThrough) ? v.seenThrough : null, leftAt: isIso(v.leftAt) ? v.leftAt : null };
    } catch {
      /* fall through to the legacy marker */
    }
  }
  return { seenThrough: isIso(legacy) ? legacy : null, leftAt: null };
}

/**
 * The record to store as the member leaves: the boundary only ever moves forward (to the newest post loaded now, or
 * the stored one if that is newer), and the visit time is always now.
 */
export function nextVisitMarker(stored: VisitMarker, items: readonly FeedItem[], now: Date): VisitMarker {
  const newest = newestSeen(items);
  const seenThrough =
    newest && (!stored.seenThrough || Date.parse(newest) > Date.parse(stored.seenThrough))
      ? newest
      : stored.seenThrough;
  return { seenThrough, leftAt: now.toISOString() };
}

/** Items that count as a real, server-confirmed post (no optimistic or pinned-in rows). */
function isSettled(item: FeedItem): boolean {
  return item.type === 'rmhark' && !item.pending && !item.id.startsWith('temp-');
}

/** Newest `createdAt` among settled posts, as an ISO string; null if none. */
export function newestSeen(items: readonly FeedItem[]): string | null {
  let best: string | null = null;
  let bestMs = -Infinity;
  for (const item of items) {
    if (!isSettled(item)) continue;
    const ms = Date.parse(item.createdAt);
    if (Number.isFinite(ms) && ms > bestMs) {
      bestMs = ms;
      best = item.createdAt;
    }
  }
  return best;
}

/**
 * The id of the first item that belongs to the previous session, provided at
 * least one newer item sits above it — the divider is drawn immediately before
 * that item. Null when there is nothing new, nothing old on screen yet, or no
 * previous session.
 */
export function caughtUpBoundary(items: readonly FeedItem[], seenThrough: string | null): string | null {
  if (!seenThrough) return null;
  const seenMs = Date.parse(seenThrough);
  if (!Number.isFinite(seenMs)) return null;
  let sawNew = false;
  for (const item of items) {
    if (!isSettled(item)) continue;
    const ms = Date.parse(item.createdAt);
    if (!Number.isFinite(ms)) continue;
    if (ms > seenMs) sawNew = true;
    else if (sawNew) return item.id;
  }
  return null;
}

/**
 * How many settled posts in `items` are newer than the previous visit's marker: the count the home head's live line and
 * the caught-up divider report ("14 new posts"). Counts only what is loaded, which is what the reader is about to see.
 */
export function newSinceCount(items: readonly FeedItem[], seenThrough: string | null): number {
  if (!seenThrough) return 0;
  const seenMs = Date.parse(seenThrough);
  if (!Number.isFinite(seenMs)) return 0;
  let n = 0;
  for (const item of items) {
    if (!isSettled(item)) continue;
    const ms = Date.parse(item.createdAt);
    if (Number.isFinite(ms) && ms > seenMs) n++;
  }
  return n;
}
