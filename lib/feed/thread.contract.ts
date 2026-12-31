/** An authored thread, for the Rust server. Client-safe. */
import { endpoint } from '@/lib/contract/endpoint';
import type { FeedItem } from '@/lib/feed-types';

export const getThreadApi = endpoint<{
  res: { items: FeedItem[] };
}>()({
  method: 'GET',
  path: '/api/feed/thread/$rootId',
});
