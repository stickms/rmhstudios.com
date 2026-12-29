/** The head of a post's page, for the Rust server. Client-safe. */
import { endpoint } from '@/lib/contract/endpoint';

export interface PostHead {
  title: string;
  description: string;
  imageAlt: string;
  /** The share picture's path. */
  image: string;
  publishedTime: string | null;
  handle: string | null;
  embeddable: boolean;
  indexable: boolean;
}

export const getPostHeadApi = endpoint<{
  res: { head: PostHead | null };
}>()({
  method: 'GET',
  path: '/api/feed/post-head/$id',
});
