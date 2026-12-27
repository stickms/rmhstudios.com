import { Link } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { AVATAR_SIZE } from '@/components/feed/explore-rows';
import { UserAvatar } from '@/components/ui/UserAvatar';
import { useArrival } from '@/components/ui/arrive';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { api } from '@/lib/contract/client';
import { tipsLeaderboardApi } from '@/lib/discovery/explore.contract';

/**
 * The week's most supported creators, at the foot of Explore's People view. A request of its own, made in the browser
 * so it never holds the page up, and nothing at all when nobody has been tipped.
 */
export function TopSupported() {
  const { t } = useTranslation('feed');
  const fmt = useLocaleFormat();
  const { data } = useQuery({
    queryKey: ['tips-leaderboard', 'week'],
    queryFn: () => api(tipsLeaderboardApi, { query: { range: 'week' } }),
    staleTime: 5 * 60_000,
    retry: false,
  });
  const leaders = data?.leaders?.slice(0, 5) ?? [];
  const arrival = useArrival(leaders.length > 0);
  if (leaders.length === 0) return null;
  return (
    <section className={`xs-section ${arrival ?? ''}`} aria-labelledby="explore-supported-name">
      <div className="xs-band">
        <div className="xs-head">
          <h2 id="explore-supported-name" className="xs-head__name">
            {t('top-supported-this-week', { defaultValue: 'Top supported this week' })}
          </h2>
        </div>
        <ul className="xs-cards">
          {leaders.map(({ user, total }) => (
            <li key={user.id} className="xs-card">
              <Link
                to={`/u/${user.handle || user.id}` as string}
                className="flex min-h-11 items-center justify-between gap-3"
              >
                <span className="flex min-w-0 items-center gap-3">
                  <UserAvatar src={user.image} alt="" size={AVATAR_SIZE} />
                  <span dir="auto" className="t-body truncate font-semibold">
                    {user.name || user.handle}
                  </span>
                </span>
                <span className="t-meta">{fmt.number(total)}</span>
              </Link>
            </li>
          ))}
        </ul>
      </div>
    </section>
  );
}
