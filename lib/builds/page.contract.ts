/** What the Rust server draws /builds/$slug and its issues page from. Client-safe: types only. */
import { endpoint } from '@/lib/contract/endpoint';
import type { AwardDef, AwardGroup } from '@/lib/awards/catalog';
import type { WatchLevel } from '@/lib/discovery/schema';
import type { Build, BuildComment } from '@/lib/user-builds-types';

export interface PageHead {
  title: string;
  description: string;
  /** The share picture's path; null takes the card drawn from the page. */
  image: string | null;
  imageAlt: string;
  /** A public member build's feed of releases. */
  feed: string | null;
}

export interface OfficialBuild {
  id: string;
  title: string;
  longDescription: string;
  status: string | null;
  tags: string[];
  href: string;
  isGame: boolean;
  imagePath: string | null;
}

export interface CommentsPage {
  items: BuildComment[];
  nextCursor: string | null;
  hasMore: boolean;
  locked: boolean;
  canLock: boolean;
  composer: 'open' | 'signed-out' | 'locked' | 'restricted';
}

export type BuildPageData =
  | { kind: 'official'; head: PageHead; build: OfficialBuild }
  | {
      kind: 'user-build';
      head: PageHead;
      /** As this viewer may see it: unlocked for its owner and buyers. */
      build: Build;
      comments: CommentsPage;
      openIssues: number;
      awards: { groups: AwardGroup[]; total: number };
      catalog: AwardDef[];
      /** Null for a signed-out viewer. */
      watch: WatchLevel | null;
    };

export const getBuildPageApi = endpoint<{ res: BuildPageData }>()({
  method: 'GET',
  path: '/api/builds/$id/page',
});

/** The build an issues page is about. 404 for a private build unless the viewer made it. */
export const getIssuesBuildApi = endpoint<{
  res: { id: string; slug: string; title: string; visibility: string };
}>()({
  method: 'GET',
  path: '/api/builds/$id/issue-head',
});
