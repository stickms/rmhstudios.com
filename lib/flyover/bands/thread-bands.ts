/**
 * The posts family's bands (Sprint 16, 20): what a post's page, a thread and a series read as, derived from the planes the
 * engine already measured. Pure: planes, a clock and a zone in, `Band[]` out. The engine calls it on the client only,
 * after mount, so the server never groups anything and there is no hydration difference.
 *
 * - **A post's page** (`.post-page`): "Post" is the opened post, "Replies" starts at the reply field and runs through the
 *   replies, "Hidden replies" starts at the disclosure the author's hidden replies sit under. The related-posts station
 *   closes them (it is a station of its own, and the engine already makes a band of it).
 * - **A thread** (`ThreadView`'s spine of one author's posts): one band per author turn when the thread alternates
 *   authors, otherwise the home feed's time bands.
 * - **A series**: its parts are stations the page already renders, and the engine makes bands of direct stations itself.
 *   A part's station that sits inside a wrapper plane (the part's own box holds the station and its post) gets its band
 *   here, named by the station's own text.
 *
 * The planes' elements are read only through `closest`, `matches`, `querySelector` and `tagName`, so a synthetic plane
 * with a small fake element exercises every branch in node.
 */
import type { Band, Plane } from '../types';
import { timeBands } from './time-bands';

export type PostBandId = 'post' | 'replies' | 'hidden';

const DEFAULT_LABELS: Record<PostBandId, string> = {
  post: 'Post',
  replies: 'Replies',
  hidden: 'Hidden replies',
};

let labels: Record<PostBandId, string> = { ...DEFAULT_LABELS };

/**
 * The translated band names (`posts-band-<id>` keys from `components/flyover/labels-posts.ts`); a missing key keeps the
 * English default. Called by the labels loader at boot, before the first measure.
 */
export function setPostsBandLabels(source: Readonly<Record<string, string>>): void {
  const next = { ...DEFAULT_LABELS };
  for (const id of Object.keys(DEFAULT_LABELS) as PostBandId[]) {
    const value = source[`posts-band-${id}`];
    if (typeof value === 'string' && value !== '') next[id] = value;
  }
  labels = next;
}

const SURFACE = '[data-flyover-surface]';
const STATION = '.spine-station';
const DISCLOSURE = 'button[aria-expanded][aria-controls]';
/** A post row's author: the marked name on a feed row, else the name inside the author's profile link (a post card). */
const AUTHOR = "[data-slot='author-name'], a[href^='/u/'] .font-semibold";

const byTop = (a: Plane, b: Plane): number => a.rect.y - b.rect.y;
const bottomOf = (p: Plane): number => p.rect.y + p.rect.h;

/** A station plane, or a plane whose own box holds a station (a series part's wrapper). */
const holdsStation = (p: Plane): boolean => p.kind === 'station' || p.el.querySelector(STATION) !== null;
const isArticle = (p: Plane): boolean => p.el.tagName === 'ARTICLE';

/** The lowest edge of every plane, the foot of the last band. */
const footOf = (planes: readonly Plane[]): number => planes.reduce((m, p) => Math.max(m, bottomOf(p)), 0);

function postBands(planes: readonly Plane[]): Band[] {
  const post = planes.find(isArticle) ?? planes[0];
  if (!post) return [];
  const after = planes.filter((p) => p.rect.y > post.rect.y);
  const foot = footOf(planes);

  // The reply field (or, where there is none, the first reply) opens "Replies"; a deleted post has neither.
  const replies = after.find((p) => p.kind === 'composer' || isArticle(p));
  const station = after.find((p) => holdsStation(p) && (!replies || p.rect.y > replies.rect.y));
  const stationTop = station ? station.rect.y : foot;
  const hidden = replies
    ? after.find(
        (p) =>
          p.rect.y > replies.rect.y &&
          p.rect.y < stationTop &&
          !isArticle(p) &&
          p.el.querySelector(DISCLOSURE) !== null,
      )
    : undefined;

  const runs: Array<{ id: PostBandId; start: number; end: number }> = [];
  const repliesTop = replies ? replies.rect.y : stationTop;
  runs.push({ id: 'post', start: post.rect.y, end: repliesTop });
  if (replies) {
    runs.push({ id: 'replies', start: replies.rect.y, end: hidden ? hidden.rect.y : stationTop });
    if (hidden) runs.push({ id: 'hidden', start: hidden.rect.y, end: stationTop });
  }
  return runs
    .filter((r) => r.end > r.start)
    .map((r, i) => ({ id: r.id, start: r.start, end: r.end, label: labels[r.id], tone: (i % 2) as 0 | 1 }));
}

function seriesBands(planes: readonly Plane[]): Band[] {
  const parts = planes.filter((p) => p.kind !== 'station' && holdsStation(p));
  const foot = footOf(planes);
  return parts.map((p, i) => {
    const next = parts[i + 1];
    const name = (p.el.querySelector(STATION)?.textContent ?? '').trim().replace(/\s+/g, ' ');
    return { id: `part-${i}`, start: p.rect.y, end: next ? next.rect.y : foot, label: name, tone: (i % 2) as 0 | 1 };
  });
}

const authorOf = (p: Plane): string =>
  (p.el.querySelector(AUTHOR)?.textContent ?? p.meta.label ?? '').trim().replace(/\s+/g, ' ');

function authorBands(planes: readonly Plane[]): Band[] | null {
  const turns: Array<{ name: string; start: number; bottom: number }> = [];
  for (const p of planes) {
    const name = authorOf(p);
    const last = turns[turns.length - 1];
    // A row with no author name (a notice between posts) stays in the turn it falls in.
    if (last && (name === '' || last.name === name)) last.bottom = Math.max(last.bottom, bottomOf(p));
    else turns.push({ name, start: p.rect.y, bottom: bottomOf(p) });
  }
  const authors = new Set(turns.map((t) => t.name).filter((n) => n !== ''));
  if (authors.size < 2) return null;
  return turns.map((t, i) => {
    const next = turns[i + 1];
    return {
      id: `author-${i}`,
      start: t.start,
      end: next ? next.start : t.bottom,
      label: t.name,
      tone: (i % 2) as 0 | 1,
    };
  });
}

export function threadBands(planes: readonly Plane[], now: number, zone: string): Band[] {
  // Only what hangs on the surface's own spine: the page title and the back row are not part of any band.
  const onSurface = planes.filter((p) => p.el.closest(SURFACE) !== null).sort(byTop);
  if (onSurface.length === 0) return [];

  if (onSurface.some((p) => p.el.closest('.post-page') !== null)) return postBands(onSurface);
  if (onSurface.some(holdsStation)) return seriesBands(onSurface);
  return authorBands(onSurface) ?? timeBands(onSurface, now, zone);
}
