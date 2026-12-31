/** Contract for the embeddable post widget (`/embed/post/$id`). Client-safe. */
import { endpoint } from '@/lib/contract/endpoint';
import type { EmbedPostView } from './embed-post.server';

/** The post as an embed shows it, or null when it may not be embedded. */
export const getEmbedPostApi = endpoint<{
  res: { post: EmbedPostView | null };
}>()({ method: 'GET', path: '/api/feed/embed-post/$id' });
