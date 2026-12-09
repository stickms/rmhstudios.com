import type { Prisma } from '@prisma/client';
import { userDisplaySelect } from '@/lib/user-display';

/**
 * The columns a build CARD needs — shared by `GET /api/user-builds` and
 * `GET /api/user-builds/featured`.
 *
 * Both used `include`, which selects every scalar on `user_build`, including
 * `readme` (a free-form markdown `Text`, often the largest column on the row)
 * and `price`/`isCurated`/`position`/`updatedAt`, for up to 50 cards a page —
 * none of which a card renders. The detail route (`/api/user-builds/$id`) is the
 * only place the readme is read.
 *
 * `price` and `userId` (and, for a signed-in viewer, their own unlock) are read
 * only to gate the paid links: a card applies the same marketplace rule as the
 * detail view (`projectBuildDetail`), so a paid build's repo and demo never reach
 * a viewer who has not unlocked it. See `cardGatedLinks`.
 */
export function buildCardSelect(viewerId: string | null) {
  return {
    id: true,
    userId: true,
    price: true,
    slug: true,
    title: true,
    description: true,
    thumbnailUrl: true,
    thumbnailAlt: true,
    repoUrl: true,
    demoUrl: true,
    visibility: true,
    featured: true,
    technologies: true,
    likeCount: true,
    commentCount: true,
    viewCount: true,
    createdAt: true,
    publishedAt: true,
    user: {
      select: userDisplaySelect,
    },
    category: {
      select: {
        id: true,
        name: true,
        slug: true,
        color: true,
        iconName: true,
      },
    },
    tags: {
      select: {
        name: true,
      },
    },
    ...(viewerId
      ? {
          likes: {
            where: {
              userId: viewerId,
            },
            select: {
              id: true,
            },
          },
          unlocks: {
            where: {
              userId: viewerId,
            },
            select: {
              id: true,
            },
          },
        }
      : {}),
  } satisfies Prisma.UserBuildSelect;
}

/** The fields of a card row `cardGatedLinks` reads. */
export interface CardLinkSource {
  userId: string;
  price: number | null;
  repoUrl: string | null;
  demoUrl: string | null;
  unlocks?: readonly unknown[];
}

/**
 * A card's repo and demo links under the marketplace gate: a paid build's links are
 * paid content, so they are null unless the viewer owns the build or unlocked it.
 * The same rule as `projectBuildDetail` (`lib/user-builds-detail.server.ts`).
 */
export function cardGatedLinks(
  build: CardLinkSource,
  viewerId: string | null,
): { repoUrl: string | null; demoUrl: string | null } {
  const paid = (build.price ?? 0) > 0;
  const unlocked = !paid || (viewerId !== null && (build.userId === viewerId || (build.unlocks?.length ?? 0) > 0));
  return {
    repoUrl: unlocked ? build.repoUrl : null,
    demoUrl: unlocked ? build.demoUrl : null,
  };
}
