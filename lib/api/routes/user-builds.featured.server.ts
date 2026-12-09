import { pageSize } from '@/lib/pagination';
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import * as C from '@/lib/user-builds.contract';
/**
 * Featured Builds API
 * GET /api/user-builds/featured - Get featured builds
 */

import { prisma } from '@/lib/prisma.server';
import { resolveUser } from '@/lib/user-display';
import { buildCardSelect, cardGatedLinks } from '@/lib/user-builds-list';

export const route = apiRoute('/api/user-builds/featured', {
  GET: implement(
    C.featuredUserBuildsApi,
    { auth: 'optional' },
    async ({ request, userId: currentUserId }) => {
      const { searchParams } = new URL(request.url);
      const limit = pageSize(searchParams.get('limit'), 6, 20);

      // Get current user session (optional)

      const builds = await prisma.userBuild.findMany({
        where: {
          visibility: 'PUBLIC',
          featured: true,
        },
        orderBy: { publishedAt: 'desc' },
        take: limit,
        select: buildCardSelect(currentUserId),
      });

      const mappedBuilds = builds.map((build: any) => ({
        id: build.id,
        slug: build.slug,
        title: build.title,
        description: build.description,
        thumbnailUrl: build.thumbnailUrl,
        thumbnailAlt: build.thumbnailAlt ?? null,
        // A paid build's links are what an unlock buys: null unless the viewer owns or unlocked it.
        ...cardGatedLinks(build, currentUserId),
        featured: build.featured,
        technologies: build.technologies,
        likeCount: build.likeCount,
        commentCount: build.commentCount,
        viewCount: build.viewCount,
        publishedAt: build.publishedAt?.toISOString() ?? null,
        user: resolveUser(build.user),
        category: build.category,
        tags: build.tags.map((t: { name: string }) => t.name),
        liked: currentUserId ? build.likes?.length > 0 : false,
      }));

      return Response.json({ builds: mappedBuilds });
    },
  ),
});
