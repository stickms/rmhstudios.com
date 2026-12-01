/**
 * The contract between the route that serves a Log without the app and the reading island that hydrates it
 * (components/reading/island.tsx): where the island mounts, and the data it re-renders from.
 *
 * The server renders `<ArticleContent>` inside `#rmh-reading-island` and writes the post as JSON beside it; the island
 * calls `hydrateRoot` on that element with the same component and the same data, so what the browser already shows is
 * what React adopts. Anything that made the two renders differ would be a hydration mismatch, which is why the data is
 * exactly the props ArticleContent takes.
 */
import type { ArticlePost } from '@/components/blog/ArticleContent';

export const READING_ISLAND_ID = 'rmh-reading-island';
export const READING_ISLAND_DATA_ID = 'rmh-reading-island-data';

export interface ReadingIslandData {
  slug: string;
  post: ArticlePost;
}

/** The post fields ArticleContent reads, and nothing else (the island ships them to the browser a second time). */
export function pickArticlePost(post: Record<string, unknown>): ArticlePost {
  return {
    title: String(post.title ?? ''),
    date: String(post.date ?? ''),
    content: String(post.content ?? ''),
    image: typeof post.image === 'string' ? post.image : null,
    tags: Array.isArray(post.tags) ? (post.tags as string[]) : [],
    announcement: post.announcement === true,
    business: typeof post.business === 'string' ? post.business : null,
    status: typeof post.status === 'string' ? post.status : null,
  };
}

/** JSON safe to place inside a `<script type="application/json">`: no `</script>`, no line separators. */
export function serializeReadingIslandData(data: ReadingIslandData): string {
  return JSON.stringify(data)
    .replace(/</g, '\\u003c')
    .split(String.fromCharCode(0x2028))
    .join('\\u2028')
    .split(String.fromCharCode(0x2029))
    .join('\\u2029');
}

export function readReadingIslandData(doc: Pick<Document, 'getElementById'> = document): ReadingIslandData | null {
  const el = doc.getElementById(READING_ISLAND_DATA_ID);
  if (!el?.textContent) return null;
  try {
    return JSON.parse(el.textContent) as ReadingIslandData;
  } catch {
    return null;
  }
}
