import { createFileRoute } from '@tanstack/react-router';
import { prisma } from '@/lib/prisma.server';
import { withDeveloperApi, apiOptions } from '@/lib/api/with-developer-api.server';
import { serializeAuthor, apiAuthorSelect } from '@/lib/api/serializers.server';
import { levelInfo } from '@/lib/xp/levels';
import { isHiddenAccount } from '@/lib/api/v1/feeds.server';
import { getBlockedAuthorIds } from '@/lib/moderation.server';

/**
 * GET /api/v1/users/{handle} — a public user profile by handle.
 *
 * Same rule as GET /api/v1/users/{handle}/posts: a banned or deleted account, one in its deletion grace period, or one
 * in a block with the key owner is a 404, so the profile is hidden as soon as the member asks for it to be.
 */
export const Route = createFileRoute('/api/v1/users/$handle')({
  server: {
    handlers: {
      OPTIONS: () => apiOptions(),

      GET: ({ request, params }) =>
        withDeveloperApi(
          request,
          async ({ userId, json, error }) => {
            const handle = params.handle.replace(/^@/, '');
            const user = await prisma.user.findUnique({
              where: { handle },
              select: {
                ...apiAuthorSelect,
                createdAt: true,
                // Read for the hidden-account check only; serializeAuthor never copies them out.
                banReason: true,
                bannedUntil: true,
                deletionScheduledAt: true,
                profile: { select: { displayName: true, customImage: true, bio: true, location: true, website: true, xp: true } },
              },
            });
            if (!user || isHiddenAccount(user)) return error('not_found', 'User not found.', 404);
            if (user.id !== userId && (await getBlockedAuthorIds(userId)).includes(user.id)) {
              return error('not_found', 'User not found.', 404);
            }

            const [followers, following, posts] = await Promise.all([
              prisma.follow.count({ where: { followingId: user.id } }),
              prisma.follow.count({ where: { followerId: user.id } }),
              prisma.rMHark.count({ where: { userId: user.id, deletedAt: null, audience: 'PUBLIC' } }),
            ]);

            const author = serializeAuthor(user);
            return json({
              ...author,
              bio: user.profile?.bio ?? null,
              location: user.profile?.location ?? null,
              website: user.profile?.website ?? null,
              createdAt: user.createdAt,
              stats: { followers, following, posts, level: levelInfo(user.profile?.xp ?? 0).level },
            });
          },
          { scope: 'read:users' }
        ),
    },
  },
});
