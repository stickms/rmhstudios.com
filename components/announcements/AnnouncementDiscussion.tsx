import { useEffect, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { ArrowUp, Trash2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { UserAvatar } from '@/components/feed/UserAvatar';
import { useSession } from '@/components/Providers';
import { MemberTextReportButton } from '@/components/moderation/MemberTextReportButton';
import { useArrival } from '@/components/ui/arrive';
import { Button } from '@/components/ui/button';
import { IconButton } from '@/components/ui/icon-button';
import { RelativeTime } from '@/components/ui/RelativeTime';
import { Spinner } from '@/components/ui/spinner';
import { Textarea } from '@/components/ui/textarea';
import {
  createBlogCommentApi,
  deleteBlogCommentApi,
  listBlogCommentsApi,
  BLOG_COMMENT_MAX_LENGTH,
  type BlogCommentList,
} from '@/lib/blog/blog-comments.contract';
import { apiQuery, api } from '@/lib/contract/client';
import { toast } from '@/lib/toast';
import { cn, relativeTimeShort } from '@/lib/utils';

interface AnnouncementDiscussionProps {
  slug: string;
  /**
   * `section` (default): a heading, the comments and the composer in the page's flow, under the post on /blog/$slug.
   * `panel`: the announcement dialog's discussion pane. The comments scroll on their own and the composer stays pinned
   * at the bottom; the dialog draws the heading itself, so the panel's heading is for screen readers only.
   */
  variant?: 'section' | 'panel';
  /** The number of comments, once known. The dialog shows it in its tab and pane heading. */
  onTotal?: (total: number) => void;
  /** Called when the slug has no discussion (the endpoint answered 404), so the dialog can drop the pane. */
  onUnavailable?: () => void;
}

/**
 * The discussion under a sitewide announcement: comments as rows on rules, oldest first, then the composer. Only
 * announcement posts have one (the endpoint answers 404 for any other slug, and nothing renders then). Used under the
 * post on /blog/$slug and as the announcement dialog's discussion pane.
 */
export function AnnouncementDiscussion({ slug, variant = 'section', onTotal, onUnavailable }: AnnouncementDiscussionProps) {
  const { t } = useTranslation('feed');
  const { data: session } = useSession();
  const queryClient = useQueryClient();
  const [draft, setDraft] = useState('');

  const listQuery = apiQuery(listBlogCommentsApi, {
    params: {
      slug,
    },
  });
  const { data, isLoading, isError } = useQuery({
    ...listQuery,
    retry: false,
  });
  const arrival = useArrival(!isLoading);

  const post = useMutation({
    mutationFn: (content: string) =>
      api(createBlogCommentApi, {
        params: {
          slug,
        },
        body: {
          content,
        },
      }),
    onSuccess: ({ comment }) => {
      queryClient.setQueryData<BlogCommentList>(listQuery.queryKey, (prev) =>
        prev
          ? {
              comments: [...prev.comments, comment],
              total: prev.total + 1,
            }
          : {
              comments: [comment],
              total: 1,
            },
      );
      setDraft('');
    },
    onError: (e) =>
      toast.error(
        e instanceof Error && e.message
          ? e.message
          : t('discussion-post-error', {
              defaultValue: 'Your comment could not be posted.',
            }),
      ),
  });

  const remove = useMutation({
    mutationFn: (id: string) =>
      api(deleteBlogCommentApi, {
        params: {
          id,
        },
      }),
    onSuccess: (_res, id) => {
      queryClient.setQueryData<BlogCommentList>(listQuery.queryKey, (prev) =>
        prev
          ? {
              comments: prev.comments.filter((c) => c.id !== id),
              total: Math.max(0, prev.total - 1),
            }
          : prev,
      );
    },
    onError: () =>
      toast.error(
        t('discussion-delete-error', {
          defaultValue: 'The comment could not be deleted.',
        }),
      ),
  });

  const total = data?.total ?? 0;
  useEffect(() => {
    if (data) onTotal?.(data.total);
  }, [data, onTotal]);
  useEffect(() => {
    if (isError) onUnavailable?.();
  }, [isError, onUnavailable]);

  // Not an announcement (or gone): there is no discussion to show.
  if (isError) return null;

  const comments = data?.comments ?? [];
  const canPost = draft.trim().length > 0 && !post.isPending;
  const panel = variant === 'panel';

  const heading = (
    <h2 id={`discussion-${slug}`} className={panel ? 'sr-only' : 't-heading'}>
      {t('discussion-heading', {
        defaultValue: 'Discussion',
      })}
      {data ? <span className="t-meta ms-2">{total}</span> : null}
    </h2>
  );

  const list = isLoading ? (
    <div className="flex justify-center py-6">
      <Spinner
        size={20}
        label={t('discussion-loading', {
          defaultValue: 'Loading discussion',
        })}
      />
    </div>
  ) : comments.length === 0 ? (
    <p className={cn('t-body py-4 text-site-text-muted', arrival)}>
      {t('discussion-empty', {
        defaultValue: 'No comments yet.',
      })}
    </p>
  ) : (
    <ul className={cn(panel ? '' : 'mt-2', arrival)}>
      {comments.map((c) => (
        <li key={c.id} className={cn('flex gap-3 border-b border-site-border py-4', panel && 'last:border-b-0')}>
          <UserAvatar user={c.user} size="sm" />
          <div className="min-w-0 flex-1">
            <div className="flex items-center gap-2">
              <span className="t-label truncate text-site-text">{c.user.name ?? c.user.username}</span>
              <RelativeTime date={c.createdAt} format={relativeTimeShort} className="t-meta" />
              <span className="ms-auto -my-2 flex shrink-0">
                {session && c.user.id !== session.user.id ? (
                  <MemberTextReportButton entityType="blog-comment" entityId={c.id} />
                ) : null}
                {c.canDelete ? (
                  <IconButton
                    icon={Trash2}
                    label={t('discussion-delete', {
                      defaultValue: 'Delete comment',
                    })}
                    variant="ghost"
                    size="icon-sm"
                    disabled={remove.isPending}
                    onClick={() => remove.mutate(c.id)}
                  />
                ) : null}
              </span>
            </div>
            <p dir="auto" className="t-post mt-1 break-words whitespace-pre-wrap">
              {c.content}
            </p>
          </div>
        </li>
      ))}
    </ul>
  );

  const signIn = (
    <Link
      to="/login"
      search={{
        callbackURL: `/blog/${slug}`,
      }}
      className="t-body font-medium text-site-text underline underline-offset-4"
    >
      {t('discussion-sign-in', {
        defaultValue: 'Sign in to join the discussion',
      })}
    </Link>
  );

  if (panel) {
    // The pane: the list scrolls, the composer is pinned under it. One row: the field grows with its text, and the send
    // button keeps to its bottom edge.
    return (
      <section aria-labelledby={`discussion-${slug}`} className="flex min-h-0 flex-1 flex-col">
        {heading}
        <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain px-5">{list}</div>
        <div className="shrink-0 border-t border-site-border px-5 pt-3 pb-[max(0.75rem,env(safe-area-inset-bottom))] sm:pb-4">
          {session ? (
            <form
              className="flex items-end gap-2"
              onSubmit={(e) => {
                e.preventDefault();
                if (canPost) post.mutate(draft.trim());
              }}
            >
              <Textarea
                autosize
                value={draft}
                maxLength={BLOG_COMMENT_MAX_LENGTH}
                rows={1}
                className="max-h-40 min-h-11 min-w-0 flex-1"
                onChange={(e) => setDraft(e.target.value)}
                aria-label={t('discussion-composer-label', {
                  defaultValue: 'Add a comment',
                })}
                placeholder={t('discussion-composer-placeholder', {
                  defaultValue: 'Add a comment',
                })}
              />
              <IconButton
                type="submit"
                icon={ArrowUp}
                label={t('discussion-post', {
                  defaultValue: 'Post',
                })}
                variant="primary"
                size="icon"
                className="size-11 rounded-[var(--site-radius-pill)]"
                disabled={!canPost}
              />
            </form>
          ) : (
            <div className="flex min-h-11 items-center">{signIn}</div>
          )}
        </div>
      </section>
    );
  }

  return (
    <section aria-labelledby={`discussion-${slug}`} className="border-t border-site-border pt-5">
      {heading}

      {list}

      <div className="pt-4">
        {session ? (
          <form
            className="flex flex-col gap-3"
            onSubmit={(e) => {
              e.preventDefault();
              if (canPost) post.mutate(draft.trim());
            }}
          >
            <Textarea
              autosize
              value={draft}
              maxLength={BLOG_COMMENT_MAX_LENGTH}
              rows={3}
              onChange={(e) => setDraft(e.target.value)}
              aria-label={t('discussion-composer-label', {
                defaultValue: 'Add a comment',
              })}
              placeholder={t('discussion-composer-placeholder', {
                defaultValue: 'Add a comment',
              })}
            />
            <Button type="submit" variant="default" className="self-end" disabled={!canPost}>
              {t('discussion-post', {
                defaultValue: 'Post',
              })}
            </Button>
          </form>
        ) : (
          signIn
        )}
      </div>
    </section>
  );
}
