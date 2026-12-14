import { useRefusalText } from '@/components/errors/useRefusalText';
import { useEffect, useState } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Link, useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { Bell, Bookmark, List as ListIcon, Plus, Rss } from 'lucide-react';
import { PageLayout } from '@/components/feed/PageLayout';
import { useSession } from '@/components/Providers';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { Skeleton } from '@/components/ui/skeleton';
import { LoadingStatus } from '@/components/ui/skeletons/LoadingStatus';
import { PageTabs } from '@/components/feed/PageTabs';
import { type TabItem } from '@/components/ui/tabs';
import { ListsManager } from '@/components/lists/ListsManager';
import { SavedSearches } from '@/components/search/SavedSearches';
import { DiscoverySettings } from './DiscoverySettings';
import { userListsQuery } from '@/lib/lists/list-feed.queries';
import { useArrival } from '@/components/ui/arrive';
import { DIRECTORY_LIST_CLASS, DIRECTORY_ROW_CLASS } from '@/components/ui/directory-item';
import type { FeedSummary } from '@/lib/discovery/feeds.server';
import { feedsQuery } from '@/lib/discovery/feeds.queries';
import { EMPTY_FEED_FORM, FeedForm, feedBody } from './FeedForm';
import { api } from '@/lib/contract/client';
import { cn } from '@/lib/utils';
import type { FeedsTab } from './feeds-tabs';
import { createCustomFeedApi } from '@/lib/discovery/discovery.contract';

function FeedRow({ f }: { f: FeedSummary }) {
  const { t } = useTranslation('f-discovery');
  const bits = [...f.tags.map((x) => `#${x}`), ...f.keywords];
  return (
    <li>
      <Link
        to="/feeds/$id"
        params={{ id: f.id }}
        className="-mx-3 block rounded-(--lq-media-radius) px-3 py-3 transition-colors duration-[90ms] hover:bg-(--lq-pool)"
      >
        <p className="text-body font-semibold leading-[22px] text-site-text">{f.name}</p>
        <p className="t-meta mt-0.5 truncate">
          {bits.slice(0, 6).join(' · ')}
          {f.peopleCount
            ? ` · ${t('feeds-people-count', { count: f.peopleCount, defaultValue_one: '{{count}} person', defaultValue_other: '{{count}} people' })}`
            : ''}
        </p>
        {f.isPublic && (
          <p className="t-meta">
            {t('feeds-subscribers', {
              count: f.subscriberCount,
              defaultValue_one: '{{count}} subscriber', defaultValue: '{{count}} subscribers',
            })}
          </p>
        )}
      </Link>
    </li>
  );
}

function Section({ title, items }: { title: string; items: FeedSummary[] }) {
  if (!items.length) return null;
  return (
    <section>
      <h2 className="site-section-label mb-3">{title}</h2>
      <ul className="space-y-1">
        {items.map((f) => (
          <FeedRow key={f.id} f={f} />
        ))}
      </ul>
    </section>
  );
}

/** A `FeedRow` before it arrives: its `py-3` padding, a 22px name line and a 20px detail line. */
function FeedRowSkeleton({ name }: { name: string }) {
  return (
    <li aria-hidden className="py-3">
      <div className="flex h-[22px] items-center">
        <Skeleton className="h-3.5" style={{ inlineSize: name }} />
      </div>
      <div className="mt-0.5 flex h-5 items-center">
        <Skeleton className="h-3 w-[60%]" />
      </div>
    </li>
  );
}

/**
 * The feed sections while they load: two `Section`s (which ones have rows is the data's to say, so their labels wait
 * too) in the sections' own spacing, three rows each.
 */
function FeedSectionsSkeleton({ label }: { label: string }) {
  return (
    <div className="space-y-6" aria-busy="true">
      <LoadingStatus label={label} />
      {[0, 1].map((s) => (
        <section key={s} aria-hidden>
          {/* One line box of the section label's own type. */}
          <div className="site-section-label mb-3 flex h-[1lh] items-center">
            <Skeleton className="h-[0.75em] w-24" />
          </div>
          <ul className="space-y-1">
            {['45%', '30%', '38%'].map((w) => (
              <FeedRowSkeleton key={w} name={w} />
            ))}
          </ul>
        </section>
      ))}
    </div>
  );
}

/**
 * The Lists tab while the caller's lists load: `ListsManager`'s frame (its gutters) over rows in the directory's own
 * rhythm (a 56px squircle tile, the name and its facts, a hairline from the text column).
 */
function ListsTabPending() {
  const { t } = useTranslation('c-lists');
  return (
    <div className="pt-2 pb-12" aria-busy="true">
      <LoadingStatus label={t('loading-lists', { defaultValue: 'Loading your lists…' })} />
      <ul aria-hidden className={DIRECTORY_LIST_CLASS}>
        {['40%', '55%', '32%', '48%'].map((w) => (
          <li key={w} className={cn(DIRECTORY_ROW_CLASS, 'flex items-start gap-4 py-5')}>
            <Skeleton className="size-14 shrink-0 rounded-[var(--lq-squircle,26%)]" />
            <div className="min-w-0 flex-1">
              <div className="flex h-6 items-center">
                <Skeleton className="h-4" style={{ inlineSize: w }} />
              </div>
              <div className="mt-2 flex h-5 items-center">
                <Skeleton className="h-3 w-[30%]" />
              </div>
            </div>
          </li>
        ))}
      </ul>
    </div>
  );
}

export { FEEDS_TABS, type FeedsTab } from './feeds-tabs';

/** The Lists tab: the caller's lists of accounts, each a Feed of kind 'list'. */
function ListsTab({ creating, onCreatingChange }: { creating: boolean; onCreatingChange: (v: boolean) => void }) {
  const lists = useQuery({ ...userListsQuery(), retry: false });
  const arrival = useArrival(!!lists.data);
  if (!lists.data) return <ListsTabPending />;
  return (
    <div className={arrival}>
      <ListsManager initial={lists.data.lists} creating={creating} onCreatingChange={onCreatingChange} />
    </div>
  );
}

/**
 * /feeds - the one place for every Feed: custom feeds (define them, find ones
 * other members published, A4), lists of accounts, saved searches and keyword
 * alerts. They are one model (`CustomFeed`, `lib/feeds/kinds.ts`); the tabs are
 * its kinds. Reached from Explore.
 */
export function FeedsPage({
  tab = 'feeds',
  onTabChange,
}: {
  tab?: FeedsTab;
  onTabChange?: (tab: FeedsTab) => void;
}) {
  const { t } = useTranslation('f-discovery');
  const refusalText = useRefusalText();
  const { data: session } = useSession();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const [creating, setCreating] = useState(false);
  const [creatingList, setCreatingList] = useState(false);
  const [busy, setBusy] = useState(false);

  // Seeded by the /feeds loader; fetched here only when the loader had no session to use.
  const list = useQuery({ ...feedsQuery(), enabled: !!session && tab === 'feeds', retry: false });
  const lists = list.data ?? null;
  const loadFailed = list.isError;
  // Steel M9: the lists replace the skeleton when fetched here; seeded by the loader they are there on first paint.
  const arrival = useArrival(!!lists);
  useEffect(() => {
    if (loadFailed) toast.error(t('feeds-load-failed', { defaultValue: 'Could not load feeds' }));
  }, [loadFailed, t]);

  const create = async (v: Parameters<typeof feedBody>[0]) => {
    setBusy(true);
    try {
      const data = await api(createCustomFeedApi, { body: feedBody(v) });
      void navigate({ to: '/feeds/$id', params: { id: data.feed.id } });
    } catch (e) {
      toast.error(
        refusalText.maybe(e) ?? t('feeds-create-failed', { defaultValue: 'Could not create the feed' }),
      );
    } finally {
      setBusy(false);
    }
  };

  const tabs: TabItem[] = [
    { id: 'feeds', label: t('feeds-tab-feeds', { defaultValue: 'Feeds' }), icon: Rss },
    { id: 'lists', label: t('feeds-tab-lists', { defaultValue: 'Lists' }), icon: ListIcon },
    {
      id: 'searches',
      label: t('feeds-tab-searches', { defaultValue: 'Searches' }),
      icon: Bookmark,
    },
    { id: 'alerts', label: t('feeds-tab-alerts', { defaultValue: 'Alerts' }), icon: Bell },
  ];

  return (
    <PageLayout
      title={t('feeds-hub-title', { defaultValue: 'Feeds' })}
      description={t('feeds-hub-desc', {
        defaultValue:
          'Feeds, lists of accounts, saved searches and keyword alerts: everything you follow by person, tag or term.',
      })}
    >
      {session && (
        <PageTabs
          tabs={tabs}
          value={tab}
          onChange={(next) => onTabChange?.(next as FeedsTab)}
          // The two tabs the loader seeds are warmed before they are picked, so a switch draws at once.
          prefetch={(next) => {
            if (next === 'feeds') void queryClient.prefetchQuery(feedsQuery());
            else if (next === 'lists') void queryClient.prefetchQuery(userListsQuery());
          }}
          idBase="feeds"
          aria-label={t('feeds-hub-title', { defaultValue: 'Feeds' })}
          // The one "New …" pill sits at the end of the tab row (page-consistency, "The New action").
          action={
            tab === 'feeds' && !creating ? (
              <Button variant="default" size="sm" onClick={() => setCreating(true)}>
                <Plus aria-hidden /> {t('feeds-new', { defaultValue: 'New feed' })}
              </Button>
            ) : tab === 'lists' && !creatingList ? (
              <Button variant="default" size="sm" onClick={() => setCreatingList(true)}>
                <Plus aria-hidden /> {t('lists-new', { defaultValue: 'New list' })}
              </Button>
            ) : undefined
          }
        />
      )}
      <div
        // ListsManager carries its own page gutters.
        className={!(session && tab === 'lists') ? 'space-y-6 pt-4 pb-12' : ''}
        {...(session
          ? { role: 'tabpanel', id: `feeds-panel-${tab}`, 'aria-labelledby': `feeds-tab-${tab}` }
          : {})}
      >
        {!session ? (
          <EmptyState
            title={t('feeds-signin', { defaultValue: 'Sign in to build and follow feeds' })}
            action={
              <Button asChild variant="default">
                <Link to="/login" search={{ callbackURL: '/feeds' }}>
                  {t('feeds-signin-cta', { defaultValue: 'Sign in' })}
                </Link>
              </Button>
            }
          />
        ) : tab === 'lists' ? (
          <ListsTab creating={creatingList} onCreatingChange={setCreatingList} />
        ) : tab === 'searches' ? (
          <SavedSearches currentQuery="" manage />
        ) : tab === 'alerts' ? (
          <DiscoverySettings only="alerts" />
        ) : (
          <div className="space-y-6">
            {/* New feed needs nothing from the list, so its form opens while the sections load. */}
            {creating && (
              <FeedForm
                initial={EMPTY_FEED_FORM}
                busy={busy}
                submitLabel={t('feeds-create', { defaultValue: 'Create feed' })}
                onSubmit={(v) => void create(v)}
                onCancel={() => setCreating(false)}
              />
            )}
            {!lists ? (
              <FeedSectionsSkeleton label={t('feeds-loading', { defaultValue: 'Loading feeds…' })} />
            ) : (
              <div className={cn('space-y-6', arrival)}>
                {lists.mine.length + lists.subscribed.length + lists.popular.length === 0 && !creating ? (
                  <EmptyState
                    title={t('feeds-empty', { defaultValue: 'No feeds yet' })}
                    description={t('feeds-empty-body', {
                      defaultValue: 'A feed gathers posts by people, tags and words you choose. Make the first one.',
                    })}
                  />
                ) : null}
                <Section title={t('feeds-mine', { defaultValue: 'Your feeds' })} items={lists.mine} />
                <Section
                  title={t('feeds-subscribed', { defaultValue: 'Subscribed' })}
                  items={lists.subscribed}
                />
                <Section
                  title={t('feeds-popular', { defaultValue: 'Popular feeds' })}
                  items={lists.popular}
                />
              </div>
            )}
          </div>
        )}
      </div>
    </PageLayout>
  );
}
