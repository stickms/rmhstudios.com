import { apiRoute } from '@/lib/api/route.server';
import { defineHandler } from '@/lib/api/handler.server';
import { OG_RATE_LIMIT } from '@/lib/og/rate-limit.server';
import { prisma } from '@/lib/prisma.server';
import { resolveUserDisplay } from '@/lib/user-display';
import { renderProfileOgImage } from '@/lib/og/profile-image.server';

/**
 * GET /api/og/profile/$id — dynamic Open Graph card image (PNG) for a profile.
 * $id may be a handle or a user id (matching the /u/$userid route).
 */
export const route = apiRoute('/api/og/profile/$id', {
  GET: defineHandler({ auth: 'none', rateLimit: OG_RATE_LIMIT }, async ({ params }) => {
    const id = params.id.replace(/^@/, '');
    const select = {
      id: true,
      name: true,
      handle: true,
      username: true,
      image: true,
      followerCount: true,
      deletionScheduledAt: true,
      profile: { select: { displayName: true, customImage: true, bio: true } },
    } as const;

    const user =
      (await prisma.user.findUnique({ where: { handle: id }, select })) ??
      (await prisma.user.findUnique({ where: { id }, select }));

    // An account in its deletion grace period is hidden at once, like its profile page.
    if (!user || user.deletionScheduledAt) {
      return new Response('Not found', { status: 404 });
    }

    const resolved = resolveUserDisplay(user);
    const postCount = await prisma.rMHark.count({
      where: { userId: user.id, deletedAt: null },
    });

    const png = await renderProfileOgImage({
      id: user.id,
      name: resolved.name || 'RMH Studios',
      handle: user.handle ?? user.username ?? null,
      image: resolved.image ?? null,
      bio: user.profile?.bio ?? null,
      followerCount: user.followerCount ?? 0,
      postCount,
    });

    return new Response(new Uint8Array(png), {
      headers: {
        'Content-Type': 'image/png',
        'Cache-Control': 'public, max-age=600, s-maxage=3600, stale-while-revalidate=86400',
      },
    });
  }),
});
