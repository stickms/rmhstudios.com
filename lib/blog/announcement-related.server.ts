/**
 * The RMHarks related to the most recent sitewide announcement, shown under it beside the discussion. Server-only.
 * Contract: ./announcement-related.contract.ts
 *
 * A post is related when it
 *  - links to the announcement (`/blog/<slug>` in its text), written since a day before it went live;
 *  - is a bot's reaction to it (`BotReaction`, kind 'announcement', refKey = the blog post id);
 *  - is the legacy announcer-authored post it was once discussed under (`announcementPostId`); or
 *  - quotes one of the above.
 * Every post passes the same visibility rules as a quote list: not deleted, an audience the viewer may see, a community
 * the viewer may see, and no author the viewer blocked, was blocked by or muted.
 */
import type { FeedItem } from '@/lib/feed-types';
import { prisma } from '@/lib/prisma.server';
import { audienceWhereExact, communityVisibleWhere } from '@/lib/feed/audience.server';
import { getHiddenAuthorIds } from '@/lib/moderation.server';
import { rmharkIncludeLite, mapRmharksWithBoundedReactions } from '@/lib/feed/map-feed-item.server';
import { publishedLogWhere } from '@/lib/blog/publication';
import { ANNOUNCEMENT_RELATED_LIMIT } from '@/lib/blog/announcement-related.contract';

const DAY_MS = 24 * 60 * 60 * 1000;

/** Pure: whether `content` links to the log `slug` (and not to a longer slug that starts with it). */
export function linksToLog(content: string, slug: string): boolean {
  const escaped = slug.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  return new RegExp(`/blog/${escaped}(?![A-Za-z0-9_-])`, 'i').test(content);
}

/**
 * The related posts, newest first; null unless `slug` is the most recent published announcement. Only that one has
 * them (owner, 2026-12-05): older announcements keep their discussion but show no related posts.
 */
export async function listAnnouncementRelatedPosts(slug: string, viewerId: string | null): Promise<FeedItem[] | null> {
  const post = await prisma.blogPost.findFirst({
    where: { announcement: true, announcedAt: { not: null }, ...publishedLogWhere(new Date()) },
    orderBy: [{ announcedAt: 'desc' }, { id: 'desc' }],
    select: { id: true, slug: true, announcedAt: true, createdAt: true, announcementPostId: true },
  });
  if (!post || post.slug !== slug) return null;

  const reactions = await prisma.botReaction.findMany({
    where: { kind: 'announcement', refKey: post.id, postId: { not: null } },
    orderBy: { createdAt: 'desc' },
    take: 100,
    select: { postId: true },
  });
  const direct = [
    ...reactions.flatMap((r) => (r.postId ? [r.postId] : [])),
    ...(post.announcementPostId ? [post.announcementPostId] : []),
  ];
  const since = new Date((post.announcedAt ?? post.createdAt).getTime() - DAY_MS);

  const hidden = await getHiddenAuthorIds(viewerId);
  const rows = await prisma.rMHark.findMany({
    where: {
      deletedAt: null,
      ...communityVisibleWhere(viewerId),
      ...(hidden.length > 0 ? { userId: { notIn: hidden } } : {}),
      AND: [
        audienceWhereExact(viewerId),
        {
          OR: [
            { createdAt: { gte: since }, content: { contains: `/blog/${slug}`, mode: 'insensitive' } },
            ...(direct.length > 0 ? [{ id: { in: direct } }, { originalId: { in: direct } }] : []),
          ],
        },
      ],
    },
    orderBy: [{ createdAt: 'desc' }, { id: 'desc' }],
    // Room for the text matches that only start with the slug, which are dropped below.
    take: ANNOUNCEMENT_RELATED_LIMIT * 2,
    include: rmharkIncludeLite(viewerId),
  });

  const directSet = new Set(direct);
  const kept = rows
    .filter(
      (r) =>
        directSet.has(r.id) || (r.originalId !== null && directSet.has(r.originalId)) || linksToLog(r.content, slug),
    )
    .slice(0, ANNOUNCEMENT_RELATED_LIMIT);
  return mapRmharksWithBoundedReactions(kept, viewerId);
}
