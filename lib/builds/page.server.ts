/** /builds/$slug, for its React loader and for the endpoint its Rust page is drawn from. */
import { games, apps } from '@/lib/catalog';
import { AWARD_CATALOG } from '@/lib/awards/catalog';
import { listAwards } from '@/lib/awards/awards.server';
import { listComments } from '@/lib/builds/comments.server';
import { listIssues, readIssueBuild } from '@/lib/builds/issues.server';
import { getWatchLevel } from '@/lib/discovery/watch.server';
import { db } from '@/lib/db.server';
import { cardLine } from '@/lib/og/page-copy';
import { ogCardPath } from '@/lib/seo';
import { findBuild, projectBuildDetail } from '@/lib/user-builds-detail.server';
import type { BuildPageData, OfficialBuild } from '@/lib/builds/page.contract';
import type { Build } from '@/lib/user-builds-types';

const COMMENTS = 20;

/** The code-defined build with this id: the official ones are checked first. */
export function officialBuild(slug: string) {
  return [...games, ...apps].find((entry) => entry.id === slug) ?? null;
}

export async function loadBuildPage(
  slug: string,
  viewerId: string | null,
  isAdmin: boolean,
): Promise<BuildPageData | null> {
  const official = officialBuild(slug);
  if (official) {
    const build: OfficialBuild = {
      id: official.id,
      title: official.title,
      longDescription: official.longDescription,
      status: official.status ?? null,
      tags: official.tags,
      href: official.href,
      isGame: games.some((game) => game.id === official.id),
      imagePath: official.imagePath || null,
    };
    return {
      kind: 'official',
      head: {
        title: `${official.title} | Builds`,
        description: `About ${official.title} on RMH Studios. ${cardLine(official.description)}`,
        image: null,
        imageAlt: `${official.title} on RMH Studios`,
        feed: null,
      },
      build,
    };
  }

  const record = await findBuild(slug);
  // A private build has no page of its own here, its creator's included, as the loader has it.
  if (!record || record.visibility === 'PRIVATE') return null;

  const isOwner = viewerId !== null && (viewerId === record.userId || isAdmin);
  const [like, unlock, comments, issues, awards, watch] = await Promise.all([
    viewerId
      ? db.buildLike.findUnique({ where: { buildId_userId: { buildId: record.id, userId: viewerId } } })
      : null,
    viewerId && !isOwner && (record.price ?? 0) > 0
      ? db.buildUnlock.findUnique({
          where: { userId_buildId: { userId: viewerId, buildId: record.id } },
          select: { id: true },
        })
      : null,
    listComments({
      build: {
        id: record.id,
        userId: record.userId,
        visibility: record.visibility,
        commentsLocked: record.commentsLocked,
      },
      viewerId,
      isAdmin,
      cursor: null,
      limit: COMMENTS,
    }),
    readIssueBuild(record.id, viewerId).then((found) =>
      found
        ? listIssues({ build: found, viewerId, status: 'open', sort: 'newest', cursor: undefined, limit: 1 })
        : null,
    ),
    listAwards('build', record.id),
    viewerId ? getWatchLevel(viewerId, 'build', record.id) : null,
  ]);

  const build = projectBuildDetail(record, {
    isOwner,
    liked: !!like,
    unlocked: isOwner || (record.price ?? 0) <= 0 || !!unlock,
  }) as unknown as Build;

  return {
    kind: 'user-build',
    head: {
      title: `${record.title} | Builds`,
      description: record.description,
      image: ogCardPath('build', record.slug),
      imageAlt: record.thumbnailAlt || `${record.title} on RMH Studios`,
      feed: record.visibility === 'PUBLIC' && record.publishedAt ? `/builds/${record.slug}/rss.xml` : null,
    },
    build,
    comments,
    openIssues: issues?.counts.open ?? 0,
    awards,
    catalog: AWARD_CATALOG,
    watch,
  };
}
