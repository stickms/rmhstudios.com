import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { listFeedQuery } from '@/lib/lists/list-feed.queries';
import { useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { Pin, Trash2 } from 'lucide-react';
import { Link } from '@tanstack/react-router';

import { Button } from '@/components/ui/button';
import { IconButton } from '@/components/ui/icon-button';
import { UserAvatar } from '@/components/ui/UserAvatar';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { EmptyState } from '@/components/ui/empty-state';
import { Dialog, DialogContent, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { RelativeTime } from '@/components/ui/RelativeTime';
import { formatRelativeTime } from '@/lib/i18n/relative-time';
import { useConfirm } from '@/components/ui/confirm-dialog';
import type { ListView } from '@/lib/lists/constants';
import type { ResolvedUser } from '@/lib/user-display';
import type { ListTimelinePost } from '@/lib/lists/lists.server';
import { api } from '@/lib/contract/client';
import { deleteListApi, listFeedApi, updateListApi } from '@/lib/lists/lists.contract';
import { ARRIVE, useArrival, useArrivingKeys } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { Handle } from '@/components/ui/handle';

export function ListDetailView({ list, members }: { list: ListView; members: ResolvedUser[] }) {
  const { t, i18n } = useTranslation('c-lists');
  const navigate = useNavigate();
  const confirm = useConfirm();
  const [pinned, setPinned] = useState(list.pinned);
  const [membersOpen, setMembersOpen] = useState(false);
  const firstPage = useQuery({
    ...listFeedQuery(list.id),
    retry: false,
  });
  // Further pages ("load more") are client-owned and appended after the first.
  const [more, setMore] = useState<{
    posts: ListTimelinePost[];
    cursor: string | null;
  } | null>(null);
  const posts = [...(firstPage.data?.items ?? []), ...(more?.posts ?? [])];
  const cursor = more ? more.cursor : (firstPage.data?.nextCursor ?? null);
  const loading = firstPage.isPending;
  const arrival = useArrival(!loading);
  const isNew = useArrivingKeys(posts.map((p) => p.id));

  async function loadMore() {
    if (!cursor) return;
    let data;
    try {
      data = await api(listFeedApi, {
        params: {
          id: list.id,
        },
        query: {
          cursor,
        },
      });
    } catch {
      return;
    }
    setMore((prev) => ({
      posts: [...(prev?.posts ?? []), ...data.items],
      cursor: data.nextCursor,
    }));
  }

  async function togglePin() {
    const next = !pinned;
    setPinned(next);
    // A non-2xx answer throws (HttpError), so a refused pin rolls back too.
    await api(updateListApi, {
      params: {
        id: list.id,
      },
      body: {
        pinned: next,
      },
    }).catch(() => setPinned(!next));
  }

  async function remove() {
    const ok = await confirm({
      title: t('delete-title', {
        defaultValue: 'Delete this list?',
      }),
      description: t('delete-desc', {
        defaultValue: 'This cannot be undone.',
      }),
      danger: true,
    });
    if (!ok) return;
    try {
      await api(deleteListApi, {
        params: {
          id: list.id,
        },
      });
    } catch {
      return;
    }
    toast.success(
      t('deleted', {
        defaultValue: 'List deleted',
      }),
    );
    void navigate({
      to: '/feeds',
      search: {
        tab: 'lists',
      },
    });
  }

  return (
    <div className="pt-2 pb-12">
      {/* What the list is (its line and its people) at the start, the owner's two controls at the end, on one row. */}
      <div className="mb-6 flex flex-wrap items-center gap-x-4 gap-y-3">
        <div className="min-w-0 flex-1">
          {list.bio ? (
            <p dir="auto" className="t-body text-site-text-muted">
              {list.bio}
            </p>
          ) : null}
          {/* The people, said in words beside their faces; the whole line opens the member list.
              ui-handrolled-ok: a facepile and a wrapping meta line, which Button's fixed height and label slot cannot hold. */}
          <button
            type="button"
            onClick={() => setMembersOpen(true)}
            className={cn(
              '-mx-2 flex min-h-11 items-center gap-3 rounded-full px-2 text-start hover:bg-(--lq-pool)',
              list.bio && 'mt-2',
            )}
          >
            {members.length > 0 && (
              <span aria-hidden className="flex items-center -space-x-2">
                {members.slice(0, 6).map((m) => (
                  <UserAvatar
                    key={m.id}
                    src={m.image ?? undefined}
                    alt=""
                    size={28}
                    fallbackName={m.name ?? undefined}
                    className="ring-2 ring-site-bg"
                  />
                ))}
              </span>
            )}
            <span className="t-meta flex flex-wrap gap-x-3">
              <span className="whitespace-nowrap">
                {t('member-count', {
                  count: list.memberCount,
                  defaultValue_one: '{{count}} member',
                  defaultValue_other: '{{count}} members',
                })}
              </span>
              <span className="whitespace-nowrap">
                {list.visibility === 'UNLISTED'
                  ? t('visibility-unlisted', { defaultValue: 'Unlisted' })
                  : t('visibility-private', { defaultValue: 'Private' })}
              </span>
            </span>
          </button>
          <Dialog open={membersOpen} onOpenChange={setMembersOpen}>
            <DialogContent>
              <DialogHeader>
                <DialogTitle>{t('members-title', { defaultValue: 'People on this list' })}</DialogTitle>
              </DialogHeader>
              <ul className="max-h-[60vh] overflow-y-auto">
                {members.map((m) => (
                  <li key={m.id} className="border-b border-(--lq-rule) last:border-b-0">
                    <Link
                      to={`/u/${m.handle || m.id}` as string}
                      className="flex min-h-14 items-center gap-3"
                      onClick={() => setMembersOpen(false)}
                    >
                      <UserAvatar src={m.image ?? undefined} alt="" size={32} fallbackName={m.name ?? undefined} />
                      <span className="min-w-0">
                        <span dir="auto" className="block truncate text-body leading-[22px] font-semibold text-site-text">
                          {m.name ?? m.handle}
                        </span>
                        {m.handle ? <span className="t-meta block truncate"><Handle handle={m.handle} /></span> : null}
                      </span>
                    </Link>
                  </li>
                ))}
              </ul>
            </DialogContent>
          </Dialog>
        </div>
        {list.isOwner ? (
          <div className="flex items-center gap-2">
            <Button variant="default" size="sm" onClick={togglePin} aria-pressed={pinned}>
              <Pin className={pinned ? 'fill-current' : undefined} aria-hidden />
              {pinned
                ? t('pinned', {
                    defaultValue: 'Pinned',
                  })
                : t('pin', {
                    defaultValue: 'Pin',
                  })}
            </Button>
            <IconButton
              icon={Trash2}
              variant="danger"
              size="icon-sm"
              onClick={remove}
              label={t('delete-list', {
                defaultValue: 'Delete list',
              })}
            />
          </div>
        ) : null}
      </div>

      {loading ? (
        // The list's own rows: a 24px avatar beside the name, then up to three lines of text (line-clamp-3).
        <div role="status" aria-label={t('list-posts-loading', { defaultValue: 'Loading posts' })}>
          <ul aria-hidden>
            {[3, 2, 3].map((lines, i) => (
              <li key={i} className="border-b border-(--lq-rule) py-4">
                <span className="mb-1.5 flex items-center gap-2.5">
                  <Skeleton className="size-8 shrink-0 rounded-full" />
                  <SkeletonText variant="t-body" widths={['8rem']} className="min-w-0 flex-1" />
                </span>
                <SkeletonText variant="t-body" lines={lines} />
              </li>
            ))}
          </ul>
        </div>
      ) : posts.length === 0 ? (
        <EmptyState
          className={arrival}
          title={t('feed-empty-title', {
            defaultValue: 'No posts yet',
          })}
          description={t('feed-empty-desc', {
            defaultValue: 'Posts from this list show up here.',
          })}
        />
      ) : (
        <ul className={arrival}>
          {posts.map((p) => (
            <li key={p.id} className={cn('row-hover border-b border-(--lq-rule) py-4', isNew(p.id) && ARRIVE)}>
              <div>
                <Link
                  to="/thread/$rootId"
                  params={{
                    rootId: p.id,
                  }}
                  className="block"
                >
                  <span className="mb-1.5 flex items-center gap-2.5">
                    <UserAvatar
                      src={p.author.image ?? undefined}
                      alt={p.author.name ?? 'User'}
                      size={32}
                      fallbackName={p.author.name ?? undefined}
                    />
                    <span className="truncate text-body font-semibold text-site-text">
                      {p.author.name ?? p.author.handle}
                    </span>
                    <RelativeTime
                      date={p.createdAt}
                      format={(at, now) => formatRelativeTime(at, i18n.language, now)}
                      className="t-meta shrink-0"
                    />
                  </span>
                  <span
                    dir="auto"
                    className="line-clamp-3 whitespace-pre-wrap break-words text-start text-body leading-6 text-site-text [unicode-bidi:plaintext]"
                  >
                    {p.content}
                  </span>
                </Link>
              </div>
            </li>
          ))}
        </ul>
      )}

      {cursor ? (
        <div className="mt-4 flex justify-center">
          <Button variant="default" onClick={loadMore}>
            {t('load-more', {
              defaultValue: 'Load more',
            })}
          </Button>
        </div>
      ) : null}
    </div>
  );
}
