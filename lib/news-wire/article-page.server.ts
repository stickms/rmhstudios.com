import { getNewsArticleBySlug, getRelatedNews } from '@/lib/news';
import { getDiscussionState } from '@/lib/news-wire/discussion.server';
import { EMPTY_DISCUSSION } from '@/lib/news-wire/discussion';
import { storedSummary } from '@/lib/news-wire/summary.server';
import { getStoryForArticle } from '@/lib/reading/stories.server';

/**
 * What `/news/$slug` draws, for its loader and for the Rust page's endpoint. Null when there is no such article, or it
 * is unpublished and `isAdmin` says no (asked only then). `viewerId` is null for HTML that every reader shares.
 */
export async function loadNewsArticle(slug: string, viewerId: string | null, isAdmin: () => Promise<boolean>) {
  const article = await getNewsArticleBySlug(slug);
  if (!article) return null;
  if (article.status !== 'PUBLISHED' && !(await isAdmin())) return null;
  const { summary: rawSummary, discordMessageId: _discord, ...rest } = article;
  void _discord;
  const [story, related, discussion] = await Promise.all([
    // L5: "Part of story: X" is part of the server HTML, so it never shifts the layout.
    getStoryForArticle(slug),
    getRelatedNews(article.category, slug, 5),
    getDiscussionState(slug, viewerId),
  ]);
  // The cached summary rides in the HTML; a missing one is requested by the browser after paint, never here.
  return {
    ...rest,
    summary: storedSummary({ summary: rawSummary }),
    story,
    related,
    discussion: discussion ?? EMPTY_DISCUSSION,
  };
}
