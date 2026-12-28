import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { ADSENSE_CLIENT_ID, slotIdFor } from '@/lib/ads/adsense';
import { getNewsArticlePageApi } from '@/lib/news-wire/news-wire.contract';
import { loadNewsArticle } from '@/lib/news-wire/article-page.server';

/**
 * GET /api/news/article/:slug — a published WIRE article as its page draws it, for the Rust web server. 404 for anything
 * else: an editorial body and an admin's preview are React's to draw. The discussion is the reader's own.
 */
export const route = apiRoute('/api/news/article/$slug', {
  GET: implement(
    getNewsArticlePageApi,
    { auth: 'optional', rateLimit: 'read', microCache: false },
    async ({ params, userId }) => {
      const article = await loadNewsArticle(params.slug ?? '', userId, async () => false);
      if (!article || article.origin !== 'WIRE') return Response.json({ error: 'Not found' }, { status: 404 });
      const { title, description, category, image, sourceUrl, sourcePublisher, publishedAt, summary, story } = article;
      return {
        title,
        description,
        category,
        image,
        sourceUrl,
        sourcePublisher,
        publishedAt,
        summary,
        story,
        related: article.related,
        discussion: article.discussion,
        // The ad unit needs the app, so a build that sells the space leaves the page to React.
        ads: ADSENSE_CLIENT_ID !== '' && slotIdFor('article-end') !== '',
      };
    },
  ),
});
