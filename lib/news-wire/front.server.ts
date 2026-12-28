import { cached } from '@/lib/cached.server';
import { getNewsFront, NEWS_PAGE_SIZE, type NewsFrontItem, type NewsFrontQuery } from '@/lib/news';
import { NEWS_FRONT_TAG } from './sources';

export interface NewsFrontPage {
  items: NewsFrontItem[];
  total: number;
  page: number;
  pageSize: number;
}

/**
 * One page of `/news`. The unsearched views are the same for every reader and change once per ingest, which drops the
 * tag. A search goes straight to the replica: its keys are unbounded and each is read once.
 */
export async function loadNewsFront({ category, q, page = 1 }: NewsFrontQuery): Promise<NewsFrontPage> {
  const query = { category, q, page };
  const result = q
    ? await getNewsFront(query)
    : await cached(`news:front:${category ?? 'all'}:${page}`, 60_000, () => getNewsFront(query), {
        tags: [NEWS_FRONT_TAG],
      });
  return { ...result, page, pageSize: NEWS_PAGE_SIZE };
}
