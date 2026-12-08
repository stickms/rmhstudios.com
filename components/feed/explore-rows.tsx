/**
 * The rows Explore draws for each kind of thing it recommends: a person with Follow, a community, a trending tag, a
 * book and a piece of the studio's writing. Each is the row's content only, so a list can hang it where it lives:
 * `ExploreRecommendations` puts it on the spine (a `SpineItem`), and Explore's sections
 * (`components/explore/ExploreSections.tsx`) in an Editions panel.
 */
import { useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { api } from '@/lib/contract/client';
import { notifyFollowChanged } from '@/lib/discovery/margin-query';
import { toggleFollowApi } from '@/lib/profile/follow.contract';
import { useSession } from '@/components/session/session-context';
import { Button } from '@/components/ui/button';
import { UserAvatar } from '@/components/ui/UserAvatar';
import { WhyTrending } from '@/components/discovery/WhyTrending';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import type { DiscoveryBlogPost, DiscoveryData } from './ExploreRecommendations';

/** Avatar / community tile size on the Explore rows, in px. */
export const AVATAR_SIZE = 40;

type Person = DiscoveryData['suggestedUsers'][number];
type Community = DiscoveryData['communities'][number];
type Tag = DiscoveryData['trendingTags'][number];
type Book = DiscoveryData['libraryDocs'][number];

/** A person to follow: their face, name and follower count as one link, and Follow beside it. */
export function PersonRow({ user }: { user: Person }) {
  const { t } = useTranslation('feed');
  return (
    <div className="flex items-center justify-between gap-3">
      <Link to={`/u/${user.handle || user.id}` as string} className="flex min-h-11 min-w-0 items-center gap-3">
        <UserAvatar src={user.image} alt="" size={AVATAR_SIZE} />
        <span className="min-w-0">
          <span dir="auto" className="t-body block truncate font-semibold">
            {user.name || user.handle}
          </span>
          <span className="t-meta block truncate">
            {t('follower-count', {
              count: user.followerCount,
              defaultValue_one: '{{count}} follower', defaultValue: '{{count}} followers',
            })}
          </span>
        </span>
      </Link>
      <FollowButton userId={user.id} />
    </div>
  );
}

/** A community: its emoji tile, name, member count and description, as one link. */
export function CommunityRow({ community: c }: { community: Community }) {
  const { t } = useTranslation('feed');
  return (
    <Link to={`/c/${c.slug}` as string} className="flex items-center gap-3">
      {/* A community's picture is its emoji; a placeholder tile per Steel section 5 (bg-subtle, 1px rule, 8px). */}
      <span
        aria-hidden
        className="flex shrink-0 items-center justify-center rounded-site border border-site-border bg-site-bg-subtle text-xl"
        style={{ width: AVATAR_SIZE, height: AVATAR_SIZE }}
      >
        {c.icon || '👥'}
      </span>
      <span className="min-w-0">
        <span dir="auto" className="t-body block truncate font-semibold">
          {c.name}
        </span>
        <span className="t-meta block truncate">
          {t('member-count', { count: c.memberCount, defaultValue_one: '{{count}} member', defaultValue: '{{count}} members' })}
          {c.description ? (
            <>
              {' · '}
              <bdi>{c.description}</bdi>
            </>
          ) : null}
        </span>
      </span>
    </Link>
  );
}

/** A trending tag: the tag as a link, how many posts carry it, and why it is trending. */
export function TrendingTag({ tag }: { tag: Tag }) {
  return (
    <span className="inline-flex items-center gap-1.5">
      <Link to={`/tag/${tag.tag}` as string} className="hit-slop font-medium">
        #{tag.tag}
      </Link>
      <span className="t-meta">{tag.count}</span>
      <WhyTrending tag={tag.tag} />
    </span>
  );
}

/** A book in the library: its title and description. */
export function BookRow({ doc }: { doc: Book }) {
  const { t } = useTranslation('feed');
  return (
    <Link to={`/library/${doc.slug}` as string} className="block">
      <p className="t-body truncate font-semibold">{doc.title}</p>
      <p className="t-meta truncate">{doc.description || t('library-book', { defaultValue: 'In the library' })}</p>
    </Link>
  );
}

/** A piece of the studio's writing: its title and date. */
export function WritingRow({ post }: { post: DiscoveryBlogPost }) {
  const fmt = useLocaleFormat();
  return (
    <Link to={`/blog/${post.slug}` as string} className="block">
      <p className="t-body truncate font-semibold">{post.title}</p>
      <p className="t-meta truncate">{fmt.date(new Date(post.date))}</p>
    </Link>
  );
}

/**
 * A Follow button for a suggested person: optimistic, undone if the request fails. Signed out, it sends you to sign in
 * and back to `callbackURL`. `size` is the Button's (the margin's quiet pill is `sm`).
 */
export function FollowButton({
  userId,
  size,
  callbackURL = '/explore',
}: {
  userId: string;
  size?: 'sm';
  callbackURL?: string;
}) {
  const { t } = useTranslation('feed');
  const { data: session } = useSession();
  const [following, setFollowing] = useState(false);
  const [busy, setBusy] = useState(false);

  if (!session) {
    return (
      <Button asChild variant="default" size={size}>
        <Link to="/login" search={{ callbackURL }}>
          {t('follow', { defaultValue: 'Follow' })}
        </Link>
      </Button>
    );
  }
  return (
    <Button
      variant="default"
      size={size}
      aria-pressed={following}
      disabled={busy}
      onClick={async () => {
        const was = following;
        setFollowing(!was);
        setBusy(true);
        try {
          await api(toggleFollowApi, { params: { id: userId } });
          notifyFollowChanged();
        } catch {
          setFollowing(was);
        } finally {
          setBusy(false);
        }
      }}
    >
      {following ? t('following', { defaultValue: 'Following' }) : t('follow', { defaultValue: 'Follow' })}
    </Button>
  );
}
