/** Contract of what the wiki pages are drawn from. Client-safe: types by `import type`. */
import { endpoint } from '@/lib/contract/endpoint';
import type { WikiCommunity } from '@/lib/communities/page-access.server';
import type { CommunityPageDTO, CommunityPageSummary } from '@/lib/communities/pages.server';

export interface WikiIndexData {
  community: WikiCommunity;
  pages: CommunityPageSummary[];
  /** A moderator or site admin who is not refused by a timeout or a ban. */
  canCreate: boolean;
  signedIn: boolean;
}

export interface WikiPageData {
  community: WikiCommunity;
  page: CommunityPageDTO;
  /** A moderator or site admin who is not refused by a timeout or a ban. */
  canModerate: boolean;
}

/** `?page=` gives one page, without it the list. Each with the community's colour. */
export const wikiViewApi = endpoint<{
  query: { page?: string | undefined };
  res: (WikiIndexData | WikiPageData) & { color: string | null };
}>()({ method: 'GET', path: '/api/communities/$slug/wiki' });
