import { apiRoute } from '@/lib/api/route.server';
import { defineHandler } from '@/lib/api/handler.server';
import { OG_RATE_LIMIT } from '@/lib/og/rate-limit.server';
import { prisma } from '@/lib/prisma.server';
import { publishedLogWhere } from '@/lib/blog/publication';
import { renderPageCard } from '@/lib/og/page-card.server';

/** Roughly how many words a minute the devlog's readers get through. */
const WPM = 220;

/**
 * GET /api/og/blog/$slug — the Open Graph card for a devlog post.
 *
 * Only used when the post has no hero image of its own: an author who picked a
 * picture for the post picked it for the unfurl too. Everything else — most of
 * the archive — previewed as the site-wide default image, which named neither
 * the post nor even the blog.
 */
export const route = apiRoute('/api/og/blog/$slug', {
  GET: defineHandler({ auth: 'none', rateLimit: OG_RATE_LIMIT }, async ({ params }) => {
    const post = await prisma.blogPost.findFirst({
      // The card also illustrates a newsroom-only release on its newsroom page, and then names that page.
      where: { slug: params.slug, ...publishedLogWhere(new Date(), { newsroom: true }) },
      select: {
        slug: true,
        title: true,
        description: true,
        date: true,
        tags: true,
        content: true,
        updatedAt: true,
        newsroomOnly: true,
      },
    });
    if (!post) return new Response('Not found', { status: 404 });

    const words = post.content.split(/\s+/).filter(Boolean).length;
    const minutes = Math.max(1, Math.round(words / WPM));

    const png = await renderPageCard({
      cacheKey: `blog:${post.slug}:${post.updatedAt.getTime()}`,
      eyebrow: post.newsroomOnly ? 'Newsroom' : 'Devlog',
      title: post.title,
      subtitle: post.description,
      lead: post.tags.slice(0, 3).join(' · '),
      path: post.newsroomOnly ? `/rmh-pmc/newsroom/${post.slug}` : `/blog/${post.slug}`,
      stats: [
        { value: `${minutes} min`, label: 'read', lead: true },
        ...(post.date ? [{ value: post.date, label: 'published' }] : []),
      ],
    });

    return new Response(new Uint8Array(png), {
      headers: {
        'Content-Type': 'image/png',
        'Cache-Control': 'public, max-age=3600, s-maxage=86400, stale-while-revalidate=604800',
      },
    });
  }),
});
