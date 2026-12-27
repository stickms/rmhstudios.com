import type { FeedItem } from '@/lib/feed-types';

/** The `/api/explore` payload, which Explore's route loader also prefetches for the server's HTML. */
export interface DiscoveryData {
  trendingTags: { tag: string; count: number }[];
  hotPosts: FeedItem[];
  suggestedUsers: {
    id: string;
    name: string | null;
    image: string | null;
    handle: string | null;
    followerCount: number;
  }[];
  communities: {
    id: string;
    slug: string;
    name: string;
    description: string | null;
    icon: string | null;
    color: string | null;
    memberCount: number;
  }[];
  libraryDocs: { id: string; slug: string; title: string; description: string }[];
}

export interface DiscoveryOfficialBuild {
  id: string;
  title: string;
  thumbnailUrl: string | null;
  href: string;
  status?: string;
}

export interface DiscoveryUserBuild {
  id: string;
  slug: string;
  title: string;
  thumbnailUrl: string | null;
}

export interface DiscoveryBlogPost {
  slug: string;
  title: string;
  date: string;
}
