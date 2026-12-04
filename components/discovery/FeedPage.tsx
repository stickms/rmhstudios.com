import { useCallback, useEffect, useState } from 'react';
import { Link, useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { BellOff, BellPlus, Pencil, Search, Trash2 } from 'lucide-react';
import { PageLayout } from '@/components/feed/PageLayout';
import { RMHarkCard } from '@/components/feed/RMHarkCard';
import { Spine, SpineItem } from '@/components/ui/spine';
import { useSession } from '@/components/Providers';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { Skeleton } from '@/components/ui/skeleton';
import { LoadingStatus } from '@/components/ui/skeletons/LoadingStatus';
import { RMHarkCardSkeletons } from '@/components/feed/RMHarkCardSkeleton';
import { useArrival, useArrivingKeys } from '@/components/ui/arrive';
import { useFlyoverEnd } from '@/components/flyover/useFlyoverEnd';
import { useConfirm } from '@/components/ui/confirm-dialog';
import type { FeedItem } from '@/lib/feed-types';
import { api } from '@/lib/contract/client';
import { HttpError } from '@/lib/http';
import { cn } from '@/lib/utils';
import { getCustomFeedApi, type CustomFeedView } from '@/lib/discovery/discovery.contract';
import { FeedForm, feedBody, type FeedFormValue } from './FeedForm';

/**
 * /feeds/$id - one Feed of any kind: keyset-paginated posts, subscribe, and owner edit (A4).
 * A list is managed on /lists/$id and a saved search runs on /explore; both open here too.
 */
export function FeedPage({ id }: { id: string }) {
  const { t } = useTranslation('f-discovery');
  const { data: session } = useSession();
  const confirm = useConfirm();
  const navigate = useNavigate();
  const [view, setView] = useState<CustomFeedView | null>(null);
  const [items, setItems] = useState<FeedItem[]>([]);
  const [missing, setMissing] = useState(false);
  const [editing, setEditing] = useState(false);
  const [busy, setBusy] = useState(false);
  const [loadingMore, setLoadingMore] = useState(false);
  // Steel M9: the feed replaces the skeleton; "Load more" appends rows that fade one by one.
  const arrival = useArrival(!!view || missing);
  const isNew = useArrivingKeys(items.map((i) => i.id));
  // Flyover (20): the list has nothing more to load once a page came back with no cursor.
  const flyEnd = useFlyoverEnd(!!view && !view.nextCursor);

  const load = useCallback(
    async (cursor?: string) => {
      try {
        const v = await api(getCustomFeedApi, { params: { id }, query: cursor ? { cursor } : {} });
        setView(v);
        setItems((prev) => (cursor ? [...prev, ...v.items] : v.items));
      } catch (e) {
        if (e instanceof HttpError && e.status === 404) {
          setMissing(true);
          return;
        }
        toast.error(t('feed-load-failed', { defaultValue: 'Could not load the feed' }));
      }
    },
    [id, t],
  );

  useEffect(() => {
    void load();
  }, [load]);

  const send = async (url: string, method: string, body?: unknown) => {
    setBusy(true);
    try {
      const res = await fetch(url, {
        method,
        credentials: 'include',
        headers: { 'Content-Type': 'application/json' },
        body: body ? JSON.stringify(body) : undefined,
      });
      if (!res.ok) {
        const err = (await res.json().catch(() => null)) as { error?: string } | null;
        toast.error(err?.error ?? t('feed-action-failed', { defaultValue: 'That did not work' }));
        return false;
      }
      return true;
    } finally {
      setBusy(false);
    }
  };

  if (missing) {
    return (
      <PageLayout title={t('feed-title', { defaultValue: 'Feed' })} backTo="/feeds">
        <div className={cn('pb-12', arrival)}>
          <EmptyState
            title={t('feed-missing', { defaultValue: 'This feed does not exist or is private' })}
          />
        </div>
      </PageLayout>
    );
  }
  if (!view) {
    return (
      <PageLayout title={t('feed-title', { defaultValue: 'Feed' })} backTo="/feeds">
        {/* The marker is on the skeleton too (V-25): the engine follows the root when the loaded list replaces it. The
            feed's own shape: the description row (its text-sm line and an sm action, which one depends on who you are)
            over post cards. The title is the generic one until the feed's name arrives (PageLayout's title is text). */}
        <Spine flyover="feed" className="pb-12" aria-busy="true">
          <LoadingStatus label={t('feed-loading', { defaultValue: 'Loading the feed…' })} />
          <SpineItem dot={false} className="flex flex-wrap items-center gap-3" aria-hidden>
            <div className="flex h-5 min-w-0 flex-1 items-center">
              <Skeleton className="h-3.5 w-[60%]" />
            </div>
            <Skeleton className="h-9 w-28 rounded-site pointer-coarse:h-11" />
          </SpineItem>
          <RMHarkCardSkeletons count={4} />
        </Spine>
      </PageLayout>
    );
  }
  const { feed } = view;
  const initial: FeedFormValue = {
    name: feed.name,
    description: feed.description ?? '',
    tags: feed.tags.join(', '),
    people: feed.people.join(', '),
    keywords: feed.keywords.join(', '),
    isPublic: feed.isPublic,
  };

  return (
    <PageLayout
      title={feed.name}
      wrapTitle
      backTo="/feeds"
      description={feed.description ?? undefined}
    >
      <Spine flyover="feed" data-fly-end={flyEnd} className={cn('pb-12', arrival)}>
        <SpineItem dot={false} className="flex flex-wrap items-center gap-3">
          <p className="min-w-0 flex-1 text-sm text-site-text-muted">
            {[
              ...(feed.query ? [feed.query] : []),
              ...feed.tags.map((x) => `#${x}`),
              ...feed.keywords,
            ].join(' · ')}
            {feed.peopleCount
              ? ` · ${t('feeds-people', { count: feed.peopleCount, defaultValue_one: '{{count}} person', defaultValue: '{{count}} people' })}`
              : ''}
          </p>
          {!feed.isOwner && session && (
            <Button
              variant={feed.subscribed ? 'default' : 'default'}
              size="sm"
              loading={busy}
              onClick={async () => {
                if (await send(`/api/feeds/${id}/subscribe`, feed.subscribed ? 'DELETE' : 'POST'))
                  void load();
              }}
            >
              {feed.subscribed ? <BellOff aria-hidden /> : <BellPlus aria-hidden />}
              {feed.subscribed
                ? t('feed-subscribed', { defaultValue: 'Subscribed' })
                : t('feed-subscribe', { defaultValue: 'Subscribe' })}
            </Button>
          )}
          {!feed.isOwner && !session && (
            <Link to="/login" search={{ callbackURL: `/feeds/${id}` }}>
              <Button variant="default" size="sm">
                {t('feeds-signin-cta', { defaultValue: 'Sign in' })}
              </Button>
            </Link>
          )}
          {feed.isOwner && (
            <div className="flex gap-2">
              {feed.kind === 'feed' && (
                <Button variant="default" size="sm" onClick={() => setEditing((e) => !e)}>
                  <Pencil aria-hidden /> {t('feed-edit', { defaultValue: 'Edit' })}
                </Button>
              )}
              {feed.kind === 'list' && (
                <Link to="/lists/$id" params={{ id }}>
                  <Button variant="default" size="sm">
                    <Pencil aria-hidden />{' '}
                    {t('feed-manage-list', { defaultValue: 'Manage members' })}
                  </Button>
                </Link>
              )}
              {feed.kind === 'search' && feed.query && (
                <Link to="/explore" search={{ q: feed.query, tab: 'top' }}>
                  <Button variant="default" size="sm">
                    <Search aria-hidden /> {t('feed-run-search', { defaultValue: 'Run search' })}
                  </Button>
                </Link>
              )}
              <Button
                variant="default"
                size="sm"
                loading={busy}
                onClick={async () => {
                  if (
                    !(await confirm({
                      title: t('feed-delete-confirm', { defaultValue: 'Delete this feed?' }),
                      danger: true,
                    }))
                  )
                    return;
                  if (await send(`/api/feeds/${id}`, 'DELETE')) void navigate({ to: '/feeds' });
                }}
              >
                <Trash2 aria-hidden /> {t('feed-delete', { defaultValue: 'Delete' })}
              </Button>
            </div>
          )}
        </SpineItem>

        {editing && feed.isOwner && feed.kind === 'feed' && (
          <SpineItem dot={false}>
            <FeedForm
              initial={initial}
              busy={busy}
              submitLabel={t('feed-save', { defaultValue: 'Save' })}
              onCancel={() => setEditing(false)}
              onSubmit={async (v) => {
                if (await send(`/api/feeds/${id}`, 'PATCH', feedBody(v))) {
                  setEditing(false);
                  void load();
                }
              }}
            />
          </SpineItem>
        )}

        {feed.kind === 'search' ? null : items.length === 0 ? (
          <EmptyState title={t('feed-empty', { defaultValue: 'No matching posts yet' })} />
        ) : (
          items.map((item) =>
            isNew(item.id) ? (
              <div key={item.id} className="arrive-group">
                <RMHarkCard item={item} />
              </div>
            ) : (
              <RMHarkCard key={item.id} item={item} />
            ),
          )
        )}
        {view.nextCursor && (
          <SpineItem dot={false} className="flex justify-center border-b-0">
            <Button
              variant="default"
              size="sm"
              loading={loadingMore}
              onClick={async () => {
                setLoadingMore(true);
                try {
                  await load(view.nextCursor!);
                } finally {
                  setLoadingMore(false);
                }
              }}
            >
              {t('feed-more', { defaultValue: 'Load more' })}
            </Button>
          </SpineItem>
        )}
      </Spine>
    </PageLayout>
  );
}
