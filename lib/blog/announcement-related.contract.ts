/**
 * Contract for the posts related to a sitewide announcement. Client-safe: types only.
 * Only a blog post with `announcement: true` has them; any other slug answers 404.
 */
import { endpoint } from '@/lib/contract/endpoint';
import type { FeedItem } from '@/lib/feed-types';

/** Most related posts one read returns, newest first. */
export const ANNOUNCEMENT_RELATED_LIMIT = 20;

export const announcementRelatedPostsApi = endpoint<{
  res: {
    items: FeedItem[];
  };
}>()({
  method: 'GET',
  path: '/api/blog/$slug/related',
});
