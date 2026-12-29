/**
 * The input for Explore's index (`lib/explore-index.ts`), gathered on the server from what the page loads already (the
 * discovery payload and the margin's writing) and the games and apps catalog, then laid out once. The catalog stays out
 * of the client bundle: only the laid-out model (titles, links, pictures and points) reaches the page.
 */
import { apps, games } from '@/lib/catalog';
import { listExplore, type ExploreResult } from '@/lib/explore.server';
import { getExploreStats } from '@/lib/explore-stats.server';
import { getBlogPosts, getOfficialBuilds, getUserBuilds } from '@/lib/sidebar-data';
import { variantUrl } from '@/lib/images/variants.gen';
import { exploreStats, layoutExploreIndex, type ExploreIndexModel, type IndexLeafInput } from '@/lib/explore-index';

const listed = <T extends { unlisted?: boolean; hidden?: boolean; service?: boolean }>(entries: T[]) =>
  entries.filter((e) => !e.unlisted && !e.hidden && !e.service);

/** The first line of a post, short enough for a label. */
function postTitle(content: string | undefined): string {
  const line =
    (content ?? '')
      .split('\n')
      .find((l) => l.trim())
      ?.trim() ?? '';
  return line.length > 60 ? `${line.slice(0, 59)}…` : line;
}

export function buildExploreIndex(
  discovery: ExploreResult,
  blogPosts: Array<{ slug: string; title: string }>,
  stats?: { people: number | null; posts: number | null },
): ExploreIndexModel {
  const catalogLeaf = (e: { id: string; title: string; href: string; imagePath?: string }): IndexLeafInput => ({
    key: e.id,
    title: e.title,
    href: e.href,
    // The 160px rung of the art (a 26px node at 2x and up), never the full-size master.
    image: e.imagePath ? (variantUrl(e.imagePath, 160) ?? e.imagePath) : null,
  });
  const listedGames = listed(games);
  const model = layoutExploreIndex([
    { id: 'games', href: '/games', leaves: listedGames.map(catalogLeaf) },
    { id: 'apps', href: '/games?kind=app', leaves: listed(apps).map(catalogLeaf) },
    {
      id: 'people',
      href: '/explore?tab=people',
      leaves: discovery.suggestedUsers.map((u) => ({
        key: u.id,
        title: u.name || u.username || u.handle || '',
        href: `/u/${u.handle || u.id}`,
        image: u.image ?? null,
        round: true,
      })),
    },
    {
      id: 'communities',
      href: '/communities',
      leaves: discovery.communities.map((c) => ({ key: c.id, title: c.name, href: `/c/${c.slug}` })),
    },
    {
      id: 'tags',
      href: '/explore?tab=tags',
      leaves: discovery.trendingTags.map((t) => ({ key: t.tag, title: `#${t.tag}`, href: `/tag/${t.tag}` })),
    },
    {
      id: 'library',
      href: '/library',
      leaves: discovery.libraryDocs.map((d) => ({ key: d.id, title: d.title, href: `/library/${d.slug}` })),
    },
    {
      id: 'writing',
      href: '/blog',
      leaves: blogPosts.map((p) => ({ key: p.slug, title: p.title, href: `/blog/${p.slug}` })),
    },
    {
      id: 'posts',
      href: '/',
      leaves: discovery.hotPosts
        .filter((p) => p.user)
        .map((p) => ({
          key: p.id,
          title: postTitle(p.content) || p.user?.name || '',
          href: `/u/${p.user!.handle || p.user!.id}/post/${p.id}`,
        }))
        .filter((l) => l.title),
    },
  ]);
  return {
    ...model,
    stats: exploreStats({
      people: stats?.people,
      posts: stats?.posts,
      games: listedGames.length + listed(apps).length,
    }),
  };
}

/**
 * The index on its own, for the `~` modal (`/api/explore/map`): the same inputs `/explore`'s loader gathers, minus what
 * only the full page shows. Each is cached on the server (`listExplore`'s shared slices, the blog list and the stats),
 * and the modal asks only when it opens, so no page load pays for it.
 */
export async function loadExploreIndex(viewerId: string | null): Promise<ExploreIndexModel> {
  const [discovery, blogPosts, stats] = await Promise.all([listExplore(viewerId), getBlogPosts(), getExploreStats()]);
  return buildExploreIndex(discovery, blogPosts, stats);
}

/** The column's builds and writing, as `/explore`'s loader gathers them. Each is cached on the server. */
export async function loadExploreShelves() {
  const [userBuilds, blogPosts] = await Promise.all([getUserBuilds(), getBlogPosts()]);
  return { officialBuilds: getOfficialBuilds(), userBuilds, blogPosts };
}

export type ExploreShelves = Awaited<ReturnType<typeof loadExploreShelves>>;
