import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getNewsArticlePageApi } from '@/lib/news-wire/news-wire.contract';
import { loadNewsArticle } from '@/lib/news-wire/article-page.server';
import { listGlossary } from '@/lib/reading/glossary.server';

/**
 * GET /api/news/article/:slug — an article as its page draws it, for the Rust web server. An unpublished one is an
 * admin's to preview; anybody else gets the 404. The discussion is the reader's own.
 */
export const route = apiRoute('/api/news/article/$slug', {
  GET: implement(
    getNewsArticlePageApi,
    { auth: 'optional', rateLimit: 'read', microCache: false },
    async ({ params, userId, isAdmin }) => {
      const article = await loadNewsArticle(params.slug ?? '', userId, async () => isAdmin);
      if (!article) return Response.json({ error: 'Not found' }, { status: 404 });
      const written = article.origin !== 'WIRE';
      const { title, description, category, image, sourceUrl, sourcePublisher, publishedAt, summary, story } = article;
      return {
        origin: article.origin,
        content: written ? article.content : '',
        glossary: written ? await listGlossary() : [],
        sourceTitle: article.sourceTitle,
        date: article.date,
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
      };
    },
  ),
});
