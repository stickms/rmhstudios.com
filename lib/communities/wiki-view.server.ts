/**
 * What the two wiki pages are drawn from: the React loaders (`/c/$slug/wiki`, `/c/$slug/wiki/$page`) and the endpoint
 * the Rust pages ask (`/api/communities/$slug/wiki`) call these. A missing community, a private one the viewer may not
 * read and a missing page are the same null.
 */
import { db } from '@/lib/db.server';
import { isModerator } from '@/lib/communities/page-policy';
import { resolveWikiCommunity } from '@/lib/communities/page-access.server';
import { getCommunityPage, listCommunityPages } from '@/lib/communities/pages.server';
import type { WikiIndexData, WikiPageData } from '@/lib/communities/wiki-view.contract';

export async function getWikiIndex(
  slug: string,
  viewerId: string | null,
  isAdmin: boolean,
): Promise<WikiIndexData | null> {
  const resolved = await resolveWikiCommunity({ slug }, viewerId, isAdmin);
  if (!resolved) return null;
  const { community, access } = resolved;
  return {
    community,
    pages: await listCommunityPages(access),
    canCreate: (isAdmin || isModerator(access.role)) && access.writeRefusal === null,
    signedIn: viewerId !== null,
  };
}

export async function getWikiPageView(
  slug: string,
  pageSlug: string,
  viewerId: string | null,
  isAdmin: boolean,
): Promise<WikiPageData | null> {
  const resolved = await resolveWikiCommunity({ slug }, viewerId, isAdmin);
  if (!resolved) return null;
  const page = await getCommunityPage(resolved.access, pageSlug, viewerId, isAdmin);
  if (!page) return null;
  return {
    community: resolved.community,
    page,
    canModerate: (isAdmin || isModerator(resolved.access.role)) && resolved.access.writeRefusal === null,
  };
}

/** The community's own colour, which the Rust pages wear. */
export async function wikiColor(communityId: string): Promise<string | null> {
  const row = await db.community.findUnique({ where: { id: communityId }, select: { color: true } });
  return row?.color ?? null;
}
