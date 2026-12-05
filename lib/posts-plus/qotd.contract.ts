/**
 * Contracts for /api/qotd/** (redesign audit C1, batch 5). Client-safe: view
 * types come from the server module by `import type`.
 */
import { endpoint } from '@/lib/contract/endpoint';
import type { QotdArchiveRow, QotdThreadView, QotdToday } from '@/lib/posts-plus/qotd.server';

/** Today's question post, its answer count and how many replies the viewer has posted (0 signed out). */
export const getQotdTodayApi = endpoint<{
  res: QotdToday;
}>()({
  method: 'GET',
  path: '/api/qotd/today',
});

/** Today's and the past 29 days' prompts with answer counts. Public. */
export const getQotdArchiveApi = endpoint<{
  res: {
    days: QotdArchiveRow[];
  };
}>()({
  method: 'GET',
  path: '/api/qotd/archive',
});

/** One day's question as a post: where to read and answer it. Today when `day` is omitted; 404 outside the archive window. */
export const getQotdThreadApi = endpoint<{
  query: {
    day?: string | undefined;
  };
  res: QotdThreadView;
}>()({
  method: 'GET',
  path: '/api/qotd/thread',
});
