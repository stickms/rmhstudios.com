import { useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { BookOpen } from 'lucide-react';
import { useSession } from '@/components/session/session-context';
import { UserAvatar } from '@/components/ui/UserAvatar';
import { useArrival } from '@/components/ui/arrive';
import { api } from '@/lib/contract/client';
import { exploreApi } from '@/lib/discovery/explore.contract';
import { marginExploreKey } from '@/lib/discovery/margin-query';
import { useMarginRefreshOnFollow } from '@/hooks/useMarginRefreshOnFollow';
import type { ExploreResult } from '@/lib/explore.server';
import { useIdleReady } from '@/hooks/useIdleReady';
import { useFreshUser } from '@/stores/userDisplayStore';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { FollowButton } from '@/components/feed/explore-rows';
import { MARGIN_IDS, MARGIN_ROWS } from '@/lib/prepaint/margin-lists';
import type { FeedItem } from '@/lib/feed-types';
import { useRememberMarginLists } from './margin-lists-memory';
import { MarginListsReserve } from './MarginListsReserve';
import { MarginSection } from './MarginSection';
import { MarginToday } from './MarginToday';

type SuggestedUser = ExploreResult['suggestedUsers'][number];

const TTL = 5 * 60_000;
/** The sections drawn from the Explore payload; Today has a request of its own. */
const EXPLORE_IDS = MARGIN_IDS.filter((id) => id !== 'today');

/** What a post says, on one line: its words with the line breaks closed up. */
const oneLine = (text: string) => text.replace(/\s+/g, ' ').trim();

/** A post fit to be quoted out of its place: it has words, and neither a warning nor a price stands in front of them. */
const quotable = (post: FeedItem) =>
  !!post.content?.trim() && !!post.user && !post.isSensitive && !post.contentWarning && !post.locked && !post.deletedAt;

/**
 * The margin's own sections, each a title over a few rows of one height: what the member has left to do today, then
 * samples of what is on the site (tags, posts, people, communities, books). A tag, a community and a book are one line
 * with their count at its end; a post and a person are two (owner, 2026-12-27: "hashtags are taking up too much vertical
 * space for simple lines of text", "add more things"). A section with nothing in it is not drawn.
 *
 * COST: one request, the Explore payload the lists already read, after the main column and once the browser is idle, and
 * only at a width that displays the margin (MarginColumn); `MarginToday` asks for one more for a member.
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
  const tags = data?.trendingTags?.slice(0, MARGIN_ROWS.tags) ?? [];
  const posts = data?.hotPosts?.filter(quotable).slice(0, MARGIN_ROWS.posts) ?? [];
  const people = data?.suggestedUsers?.slice(0, MARGIN_ROWS.people) ?? [];
  const communities = data?.communities?.slice(0, MARGIN_ROWS.communities) ?? [];
  const books = data?.libraryDocs?.slice(0, MARGIN_ROWS.library) ?? [];
  // Fetched after idle, the rows land in the reserve's place and fade in (the titles were already there); from the
  // shared cache they are just there.
  const arrival = useArrival(!!data);
  // The next page load reserves exactly these rows from its first frame (lib/prepaint/margin-lists.ts).
  useRememberMarginLists(!!data, {
    tags: tags.length,
    posts: posts.length,
    people: people.length,
    communities: communities.length,
    library: books.length,
  });

  // Until the data lands the sections hold their space (MarginColumn draws the same reserve while this chunk loads); a
  // failed fetch leaves them out.
  if (!data)
    return (
      <>
        <MarginToday />
        {!isError && <MarginListsReserve only={EXPLORE_IDS} />}
      </>
    );

  return (
    <>
      <MarginToday />
      {tags.length > 0 && (
        <MarginSection title={t('trending', { defaultValue: 'Trending' })}>
          <ul className={arrival}>
            {tags.map((entry) => (
              <li key={entry.tag}>
                <Link to={`/tag/${entry.tag}` as string} className="site-margin__row">
                  {/* Isolated: a tag keeps its own direction, "#photography" in Arabic chrome, not "photography#". */}
                  <bdi className="site-margin__row-title">#{entry.tag}</bdi>
                  <span className="site-margin__row-meta">
                    {t('margin-trend-posts', {
                      count: entry.count,
                      formatted: fmt.compact(entry.count),
                      defaultValue_one: '{{formatted}} post',
                      defaultValue_other: '{{formatted}} posts',
                    })}
                  </span>
                </Link>
              </li>
            ))}
          </ul>
        </MarginSection>
      )}
      {posts.length > 0 && (
        <MarginSection title={t('margin-popular', { defaultValue: 'Popular posts' })}>
          <ul className={arrival}>
            {posts.map((post) => (
              <li key={post.id}>
                <Link
                  to={`/u/${post.user!.handle || post.user!.id}/post/${post.id}` as string}
                  className="site-margin__row"
                  data-tall=""
                >
                  <span className="site-margin__row-text">
                    <bdi className="site-margin__row-title">{oneLine(post.content!)}</bdi>
                    <bdi className="site-margin__row-meta">{post.user!.name || post.user!.handle}</bdi>
                  </span>
                </Link>
              </li>
            ))}
          </ul>
        </MarginSection>
      )}
      {people.length > 0 && (
        <MarginSection title={t('who-to-follow', { defaultValue: 'Who to follow' })}>
          <ul className={arrival}>
            {people.map((person) => (
              <li key={person.id}>
                <SuggestedPerson person={person} />
              </li>
            ))}
          </ul>
        </MarginSection>
      )}
      {communities.length > 0 && (
        <MarginSection title={t('margin-communities', { defaultValue: 'Communities' })} to="/communities">
          <ul className={arrival}>
            {communities.map((community) => (
              <li key={community.id}>
                <Link to={`/c/${community.slug}` as string} className="site-margin__row">
                  <span aria-hidden className="site-margin__row-icon">
                    {community.icon || '👥'}
                  </span>
                  <bdi className="site-margin__row-title">{community.name}</bdi>
                  <span className="site-margin__row-meta" aria-hidden>
                    {fmt.compact(community.memberCount)}
                  </span>
                  <span className="sr-only">
                    {t('member-count', {
                      count: community.memberCount,
                      defaultValue_one: '{{count}} member',
                      defaultValue: '{{count}} members',
                    })}
                  </span>
                </Link>
              </li>
            ))}
          </ul>
        </MarginSection>
      )}
      {books.length > 0 && (
        <MarginSection title={t('margin-library', { defaultValue: 'From the library' })} to="/library">
          <ul className={arrival}>
            {books.map((book) => (
              <li key={book.id}>
                <Link to={`/library/${book.slug}` as string} className="site-margin__row">
                  <BookOpen aria-hidden />
                  <bdi className="site-margin__row-title">{book.title}</bdi>
                </Link>
              </li>
            ))}
          </ul>
        </MarginSection>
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

  // The row is the link to the person; Follow is its own control beside it (a button cannot sit inside a link). Two
  // lines, always: why they are suggested, when there is a why, stands in for the handle.
  return (
    <div className="site-margin__row site-margin__person" data-tall="">
      <Link
        to={`/u/${person.handle || person.id}` as string}
        className="site-margin__person-link"
        title={why ?? undefined}
      >
        <UserAvatar src={fresh.image} alt="" size={32} fallbackName={name ?? undefined} fallback="initials" />
        <span className="site-margin__row-text">
          {/* Isolated, so a Latin name keeps its own order in Arabic chrome. */}
          <bdi className="site-margin__row-title">{name}</bdi>
          {(why || person.handle) && <bdi className="site-margin__row-meta">{why ?? `@${person.handle}`}</bdi>}
        </span>
      </Link>
      <FollowButton userId={person.id} size="sm" callbackURL="/" />
    </div>
  );
}
