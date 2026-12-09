import { useEffect } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/session/session-context';
import { UserAvatar } from '@/components/ui/UserAvatar';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { api } from '@/lib/contract/client';
import { exploreApi } from '@/lib/discovery/explore.contract';
import { marginExploreKey } from '@/lib/discovery/margin-query';
import { useMarginRefreshOnFollow } from '@/hooks/useMarginRefreshOnFollow';
import type { ExploreResult } from '@/lib/explore.server';
import { useIdleReady } from '@/hooks/useIdleReady';
import { useFreshUser } from '@/stores/userDisplayStore';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { FollowButton } from '@/components/feed/explore-rows';
import { MARGIN_PEOPLE_ROWS, MARGIN_TAG_ROWS } from '@/lib/prepaint/margin-lists';
import { rememberMarginLists } from './margin-lists-memory';
import { MarginListsReserve } from './MarginListsReserve';

type SuggestedUser = ExploreResult['suggestedUsers'][number];

const TTL = 5 * 60_000;

/**
 * The margin's two short lists (Meniscus): what is trending and who to follow, each under a 15/600 heading, rows that
 * take a pool on hover. A person is a 40px avatar, the name, the handle and, when accounts the viewer follows already follow them, one
 * line saying who (owner, 2026-11-13: this replaces L6's "no pictures" for people; a tag still has none). It loads after
 * the main column, once the browser is idle, from the Explore data the old live rail used, and only at a width that
 * displays the margin (MarginColumn).
 */
export default function MarginLists() {
  const { t } = useTranslation('feed');
  const fmt = useLocaleFormat();
  const idle = useIdleReady();
  // The suggestions leave out whoever this viewer follows, so the cache entry belongs to them
  // (lib/discovery/margin-query.ts); a follow elsewhere on the site marks it stale.
  const { data: session, isPending: sessionPending } = useSession();
  const viewerId = session?.user?.id;
  useMarginRefreshOnFollow(viewerId);
  // Supplementary: a failure leaves the lists out. The cache is shared across pages, so a client navigation re-uses it.
  const { data, isError } = useQuery({
    queryKey: marginExploreKey(viewerId),
    queryFn: ({ signal }) =>
      api(exploreApi, {
        signal,
      }),
    // Not before the session has settled: the first fetch would be the signed-out list, keyed to nobody.
    enabled: idle && !sessionPending,
    staleTime: TTL,
    retry: false,
  });
  const tags = data?.trendingTags?.slice(0, MARGIN_TAG_ROWS) ?? [];
  const people = data?.suggestedUsers?.slice(0, MARGIN_PEOPLE_ROWS) ?? [];
  // Steel M9: fetched after idle, the rows land in the reserve's place and fade in (the headings were already there);
  // from the shared cache they are just there.
  const arrival = useArrival(!!data);
  // The next page load reserves exactly these rows from its first frame (lib/prepaint/margin-lists.ts).
  useEffect(() => {
    if (data) rememberMarginLists(tags.length, people.length);
  }, [data, tags.length, people.length]);

  // Until the data lands the lists hold their space (MarginColumn draws the same reserve while this chunk loads); a
  // failed fetch leaves them out.
  if (!data) return isError ? null : <MarginListsReserve />;

  return (
    <>
      {tags.length > 0 && (
        <section className="site-margin__group">
          <h2 className="site-margin__head">
            {t('trending', {
              defaultValue: 'Trending',
            })}
          </h2>
          <ul className={cn('site-margin__list', arrival)}>
            {tags.map((entry) => (
              <li key={entry.tag}>
                <Link to={`/tag/${entry.tag}` as string} className="site-margin__row">
                  {/* Isolated: a tag keeps its own direction, "#photography" in Arabic chrome, not "photography#". */}
                  <bdi className="site-margin__row-title">#{entry.tag}</bdi>
                  <span className="site-margin__row-meta">
                    {t('margin-trend-posts', {
                      count: entry.count,
                      formatted: fmt.number(entry.count),
                      defaultValue_one: '{{formatted}} post',
                      defaultValue_other: '{{formatted}} posts',
                    })}
                  </span>
                </Link>
              </li>
            ))}
          </ul>
        </section>
      )}
      {people.length > 0 && (
        <section className="site-margin__group">
          <h2 className="site-margin__head">
            {t('who-to-follow', {
              defaultValue: 'Who to follow',
            })}
          </h2>
          <ul className={cn('site-margin__list', arrival)}>
            {people.map((person) => (
              <li key={person.id}>
                <SuggestedPerson person={person} />
              </li>
            ))}
          </ul>
        </section>
      )}
    </>
  );
}

/** One suggestion: the freshest avatar and name the client knows (userDisplayStore), then why it is suggested. */
function SuggestedPerson({ person }: { person: SuggestedUser }) {
  const { t } = useTranslation('feed');
  const fresh = useFreshUser(person) ?? person;
  const name = fresh.name || fresh.handle || person.name || person.handle;
  const mutuals = person.mutuals;

  let why: string | null = null;
  if (mutuals && mutuals.names.length > 0) {
    const [a, b] = mutuals.names;
    const rest = mutuals.count - mutuals.names.length;
    if (b && rest > 0) {
      why = t('who-to-follow-mutual-more', {
        a,
        b,
        count: rest,
        defaultValue_one: 'Followed by {{a}}, {{b}} and {{count}} other you follow',
        defaultValue_other: 'Followed by {{a}}, {{b}} and {{count}} others you follow',
      });
    } else if (b) {
      why = t('who-to-follow-mutual-two', {
        a,
        b,
        defaultValue: 'Followed by {{a}} and {{b}}',
      });
    } else if (rest > 0) {
      why = t('who-to-follow-mutual-one-more', {
        a,
        count: rest,
        defaultValue_one: 'Followed by {{a}} and {{count}} other you follow',
        defaultValue_other: 'Followed by {{a}} and {{count}} others you follow',
      });
    } else {
      why = t('who-to-follow-mutual-one', {
        a,
        defaultValue: 'Followed by {{a}}',
      });
    }
  }

  // The row is the link to the person; Follow is its own control beside it (a button cannot sit inside a link).
  return (
    <div className="site-margin__row site-margin__person">
      <Link to={`/u/${person.handle || person.id}` as string} className="site-margin__person-link">
        <UserAvatar src={fresh.image} alt="" size={40} fallbackName={name ?? undefined} fallback="initials" />
        <span className="site-margin__person-text">
          {/* Isolated, so a Latin name keeps its own order in Arabic chrome. */}
          <bdi className="site-margin__row-title block truncate">{name}</bdi>
          {person.handle && (
            <span className="site-margin__row-meta block truncate">
              <bdi>@{person.handle}</bdi>
            </span>
          )}
          {why && <span className="site-margin__row-meta block">{why}</span>}
        </span>
      </Link>
      <FollowButton userId={person.id} size="sm" callbackURL="/" />
    </div>
  );
}
