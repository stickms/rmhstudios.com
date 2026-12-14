/**
 * Contracts of a member's weekly watches on keywords and topics (PR4). Client-safe: types and constants only. The
 * schemas are in `watch/schemas.ts`, the database work in `watch/watches.server.ts`, the handlers in
 * `api/research.watches*.server.ts`. Every route needs a signed-in member and answers `private, no-store`.
 */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type { WatchName } from './watch/watch';
import type { watchAddBody, watchItemQuery, watchUpdateBody } from './watch/schemas';

export { WATCH_LIMIT } from './watch/watch';

export interface WatchView {
  id: string;
  /** The picks in canonical order, comma-separated: the topics page's `pick=`. */
  picks: string;
  names: WatchName[];
  /** Whether the weekly email is on for this watch. */
  email: boolean;
  /** When the weekly run last served it, or null before its first run. */
  lastRunAt: string | null;
  createdAt: string;
}

export interface WatchList {
  watches: WatchView[];
  limit: number;
}

/** The member's watches, newest first. */
export const watchListApi = endpoint<{ res: WatchList }>()({ method: 'GET', path: '/api/research/watches' });

/**
 * Watch a set of picks. The server names each pick from OpenAlex itself; watching a set already watched turns its
 * email back on. 404 when OpenAlex holds no such pick, 413 `QUOTA_EXCEEDED` past `WATCH_LIMIT`, 503 when OpenAlex
 * does not answer.
 */
export const watchAddApi = endpoint<{
  body: z.infer<typeof watchAddBody>;
  res: { watch: WatchView };
}>()({ method: 'POST', path: '/api/research/watches' });

/** Turn one watch's weekly email on or off. 404 when the member has no such watch. */
export const watchUpdateApi = endpoint<{
  body: z.infer<typeof watchUpdateBody>;
  res: { watch: WatchView };
}>()({ method: 'PATCH', path: '/api/research/watches/item' });

/** Stop watching. `removed` is false when there was no such watch. */
export const watchRemoveApi = endpoint<{
  query: z.infer<typeof watchItemQuery>;
  res: { removed: boolean };
}>()({ method: 'DELETE', path: '/api/research/watches/item' });
