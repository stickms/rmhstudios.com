import { useState } from 'react';
import { Link, useNavigate } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { UserAvatar } from '@/components/ui/UserAvatar';
import { Button } from '@/components/ui/button';
import { ContextRail } from '@/components/feed/ContextRail';
import { useSession } from '@/components/Providers';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { useOptimisticAction } from '@/hooks/useOptimisticAction';
import { api } from '@/lib/contract/client';
import { notifyFollowChanged } from '@/lib/discovery/margin-query';
import { toggleFollowApi } from '@/lib/profile/follow.contract';
import { getProfileApi } from '@/lib/profile/profile.contract';

export interface AuthorRailUser {
  id: string;
  name?: string | null;
  image?: string | null;
  handle?: string | null;
}

/**
 * The post page's margin (Meniscus, thread pattern): the author, under an "Author" head in the margin's own list style,
 * the row a link to their profile, then what the byline beside it does not say: their bio line, their counts and a
 * quiet Follow pill that knows whether the reader already follows them (the profile the hover card reads, fetched once
 * the margin is on screen). Portalled into the margin, so a phone and a server render never see it, and nothing on the
 * page depends on it.
 */
export function AuthorRail({ user }: { user: AuthorRailUser }) {
  return (
    <ContextRail>
      <AuthorRailBody user={user} />
    </ContextRail>
  );
}

interface RailProfile {
  id: string;
  bio: string | null;
  followerCount: number;
  followingCount: number;
  isFollowing: boolean;
  isOwnProfile: boolean;
}

/** Mounted only inside the margin's portal, so the profile is requested only where the margin is drawn. */
function AuthorRailBody({ user }: { user: AuthorRailUser }) {
  const { t } = useTranslation('feed');
  const fmt = useLocaleFormat();
  const navigate = useNavigate();
  const { data: session } = useSession();
  const name = user.name || t('unknown-user', { defaultValue: 'Unknown' });
  const { data } = useQuery({
    queryKey: ['author-rail', user.id],
    queryFn: () => api(getProfileApi, { params: { id: user.id } }) as Promise<RailProfile>,
    staleTime: 60_000,
    retry: false,
  });
  // The reader's own toggle over what the server said, so the pill answers at once.
  const [override, setOverride] = useState<{ following: boolean; delta: number } | null>(null);
  const { run, pending } = useOptimisticAction();
  const following = override?.following ?? data?.isFollowing ?? false;
  const followers = (data?.followerCount ?? 0) + (override?.delta ?? 0);

  const toggle = () => {
    if (!session?.user) {
      void navigate({ to: '/login', search: { callbackURL: undefined } });
      return;
    }
    const was = following;
    const before = override;
    run({
      apply: () => setOverride({ following: !was, delta: (before?.delta ?? 0) + (was ? -1 : 1) }),
      rollback: () => setOverride(before),
      commit: () =>
        api(toggleFollowApi, { params: { id: user.id } }).then((result) => {
          notifyFollowChanged();
          return result;
        }),
    });
  };

  // The counts line sits in a `bdi` so an English fallback on an Arabic page keeps "0 followers" in order.
  return (
    <section className="site-margin__group">
      <h2 className="site-margin__head">{t('post-author-rail', { defaultValue: 'Author' })}</h2>
      <div className="site-margin__row site-margin__person">
        <Link to={`/u/${user.handle || user.id}` as string} className="site-margin__person-link">
          <UserAvatar src={user.image ?? undefined} alt="" size={40} fallbackName={name} fallback="initials" />
          <span className="site-margin__person-text">
            <bdi className="site-margin__row-title block truncate">{name}</bdi>
            {user.handle && (
              <span className="site-margin__row-meta block truncate">
                <bdi>@{user.handle}</bdi>
              </span>
            )}
          </span>
        </Link>
        {data && !data.isOwnProfile ? (
          <Button variant="default" size="sm" aria-pressed={following} disabled={pending} onClick={toggle}>
            {following ? t('following', { defaultValue: 'Following' }) : t('follow', { defaultValue: 'Follow' })}
          </Button>
        ) : null}
      </div>
      {data?.bio ? (
        <p className="site-margin__author-bio">
          <bdi>{data.bio}</bdi>
        </p>
      ) : null}
      {data ? (
        <p className="site-margin__row-meta site-margin__author-counts">
          <bdi>
            {t('author-rail-follower-counts', {
              count: followers,
              followers: fmt.number(followers),
              following: fmt.number(data.followingCount),
              defaultValue_one: '{{followers}} follower · {{following}} following',
              defaultValue: '{{followers}} followers · {{following}} following',
            })}
          </bdi>
        </p>
      ) : null}
    </section>
  );
}
