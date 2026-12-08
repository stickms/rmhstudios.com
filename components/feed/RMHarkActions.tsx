import { Heart, MessageCircle, Repeat2, Share } from 'lucide-react';
import { FeedAction } from '@/components/ui/feed-action';
import { useNavigate } from '@tanstack/react-router';
import { lazy, Suspense, useState, useRef } from 'react';
import { useFeedStore } from '@/stores/feedStore';
import { useSession } from '@/components/Providers';
import type { FeedItem } from '@/lib/feed-types';

// Quote-compose modal — only opens on the"quote"repost action, so it's
// code-split out of the initial feed chunk and imported on first open.
const ComposeModal = LazyComposeModal;
// The repost menu (./RepostMenu): mounted the first time it opens, fetched on intent.
const loadRepostMenu = () => import('./RepostMenu');
const RepostMenu = lazy(loadRepostMenu);
// Quotes view (X10) — its own chunk, fetched the first time "View quotes" is picked.
const QuotesDialog = lazy(() =>
  import('./QuotesDialog').then((m) => ({ default: m.QuotesDialog })),
);
import { useTranslation } from 'react-i18next';
import { useOptimisticAction } from '@/hooks/useOptimisticAction';
import { useSignInPrompt } from '@/hooks/useSignInPrompt';
import { formatCount } from './format-count';
import { useHideCountsInFeed } from './use-hide-counts-in-feed';
import { bumpCount, displayCount } from '@/lib/feed/quiet-counts';
import { cn } from '@/lib/utils';
import { bookmarkPostApi, likePostApi, repostPostApi } from '@/lib/feed/rmhark-actions.contract';
import { api } from '@/lib/contract/client';
import { usePostAction } from './feed-nav';
import { toast } from '@/lib/toast';
import { LazyComposeModal } from './compose-modal-chunk';

interface RMHarkActionsProps {
  item: FeedItem;
  onUpdate?: (id: string, updates: Partial<FeedItem>) => void;
  /**
   * Spacing from whatever sits above, supplied by the host.
   *
   * The row used to carry its own `mt-3`, which is wrong for a shared component:
   * the wheel card places it in a flex column that ALREADY has a gap, so the two
   * stacked and the toolbar sat twice as far from the post as it should.
   */
  className?: string;
  /** Where "Reply" goes. A feed row opens the post; the post page itself focuses its reply field instead. */
  onReply?: () => void;
}

export function RMHarkActions({ item, onUpdate, className, onReply }: RMHarkActionsProps) {
  const navigate = useNavigate();
  const { t } = useTranslation('feed');
  // Select just the action (a stable reference) so this component doesn't
  // re-render on every unrelated feed-store change.
  const storeUpdate = useFeedStore((s) => s.updateItem);
  // Shared root-level session (one subscription for the whole app).
  const { data: session } = useSession();
  const [repostMenu, setRepostMenu] = useState(false);
  const [quoteOpen, setQuoteOpen] = useState(false);
  // Latch so the quote modal stays mounted after first open (close animation).
  const quoteMounted = useRef(false);
  const repostMenuMounted = useRef(false);
  repostMenuMounted.current ||= repostMenu;
  quoteMounted.current ||= quoteOpen;
  const [quotesOpen, setQuotesOpen] = useState(false);
  const quotesMounted = useRef(false);
  quotesMounted.current ||= quotesOpen;
  const repostBtnRef = useRef<HTMLButtonElement>(null);
  const { run: runLike } = useOptimisticAction();
  const { run: runRepost } = useOptimisticAction();
  const promptSignIn = useSignInPrompt();
  // "Hide counts while browsing": the viewer's own switch. The author's switch arrives as `null` counts from the server.
  const hideCounts = useHideCountsInFeed();
  const likeCount = displayCount(item.likeCount, hideCounts);
  const repostCount = displayCount(item.repostCount, hideCounts);
  const commentCount = displayCount(item.commentCount, hideCounts);
  const viewCount = displayCount(item.viewCount, hideCounts);

  // Outside-press dismissal, Escape, focus return, the roving arrow keys and the
  // close animation all live in AnchoredMenu now. This file used to carry its own
  // copy of the first three — and, because the panel was an in-place
  // `absolute left-0 top-full … z-50`, it was measured inside the page frame's
  // stacking context (pinned at z-index 1), so on a post near the top of the
  // column it painted UNDER the top bar. AnchoredMenu portals to <body>.

  const updateItem = onUpdate ?? storeUpdate;
  const actualId = item.actualId ?? item.id;

  const handleCommentClick = (e?: React.MouseEvent) => {
    e?.stopPropagation();
    if (onReply) {
      onReply();
      return;
    }
    navigate({ to: `/u/${item.user?.handle || item.user?.id}/post/${actualId}` });
  };

  const toggleLike = (e?: React.MouseEvent) => {
    e?.stopPropagation();
    if (!session) {
      promptSignIn(t('like-sign-in', { defaultValue: 'Sign in to like RMHarks.' }));
      return;
    }
    const wasLiked = item.liked;
    const prevCount = item.likeCount;
    runLike({
      apply: () =>
        updateItem(item.id, {
          liked: !wasLiked,
          likeCount: bumpCount(item.likeCount, wasLiked ? -1 : 1),
        }),
      rollback: () => updateItem(item.id, { liked: wasLiked, likeCount: prevCount }),
      commit: () => api(likePostApi, { params: { id: actualId } }),
    });
  };

  const toggleRepost = (e?: React.MouseEvent) => {
    e?.stopPropagation();
    if (!session) {
      promptSignIn(t('rermhark-sign-in', { defaultValue: 'Sign in to reRMHark.' }));
      return;
    }
    const wasReposted = item.reposted;
    const prevCount = item.repostCount;
    runRepost({
      apply: () =>
        updateItem(item.id, {
          reposted: !wasReposted,
          repostCount: bumpCount(item.repostCount, wasReposted ? -1 : 1),
        }),
      rollback: () => updateItem(item.id, { reposted: wasReposted, repostCount: prevCount }),
      commit: () => api(repostPostApi, { params: { id: actualId } }),
    });
  };

  // The repost button's click, also the `t` key's.
  const toggleRepostMenu = (e?: React.MouseEvent) => {
    e?.stopPropagation();
    // Every item in this menu needs an account, so a signed-out visitor gets
    // the prompt at the trigger instead of a menu that dead-ends.
    if (!session) {
      promptSignIn(t('rermhark-sign-in', { defaultValue: 'Sign in to reRMHark.' }));
      return;
    }
    setRepostMenu((v) => !v);
  };

  // The `s` key: the post menu's Bookmark row, without the menu (the home row's menu is not mounted until it opens).
  const { run: runBookmark } = useOptimisticAction();
  const toggleSave = () => {
    if (!session) {
      toast.error(t('bookmark-sign-in', { defaultValue: 'Please sign in to bookmark posts.' }));
      return;
    }
    const was = !!item.bookmarked;
    runBookmark({
      apply: () => updateItem(item.id, { bookmarked: !was }),
      rollback: () => updateItem(item.id, { bookmarked: was }),
      commit: async () => {
        const data = await api(bookmarkPostApi, { params: { id: actualId } });
        updateItem(item.id, { bookmarked: !!data.bookmarked });
        toast.success(
          data.bookmarked
            ? t('bookmark-saved', { defaultValue: 'Saved to bookmarks' })
            : t('bookmark-removed', { defaultValue: 'Removed from bookmarks' }),
        );
      },
    });
  };

  // Keyboard: `l`, `t`, `r` and `s` on the focused post run these same handlers (feed-nav.tsx).
  // An optimistic or deleted post has nothing to act on (its card ignores the pointer too).
  const actable = !item.pending && !item.deletedAt;
  usePostAction(item.id, 'like', toggleLike, actable);
  usePostAction(item.id, 'repost', toggleRepostMenu, actable);
  usePostAction(item.id, 'reply', handleCommentClick, actable);
  usePostAction(item.id, 'save', toggleSave, actable);

  // Share, the row's fourth act (Meniscus direction): the system share sheet where there is one, else the link is
  // copied. No dialog and no extra chunk; the post menu keeps the full share panel (QR, embed).
  const share = async (e?: React.MouseEvent) => {
    e?.stopPropagation();
    const url = `${window.location.origin}/u/${item.user?.handle || item.user?.id}/post/${actualId}`;
    if (typeof navigator.share === 'function') {
      try {
        await navigator.share({ url });
      } catch {
        // The reader closed the share sheet (AbortError): nothing went wrong.
      }
      return;
    }
    try {
      await navigator.clipboard.writeText(url);
      toast.success(t('post-link-copied', { defaultValue: 'Link copied' }));
    } catch {
      toast.error(t('post-link-copy-failed', { defaultValue: 'Could not copy the link' }));
    }
  };
  const shareLabel = t('action-share', { defaultValue: 'Share' });

  const repostLabel = t('action-repost', { defaultValue: 'Repost' });
  const likeLabel = t('like', { defaultValue: 'Like' });
  const replyLabel = t('reply', { defaultValue: 'Reply' });

  // K8 (Steel, as amended by the owner on 2026-11-13: "try using more minimal icons across the UI instead of text"):
  // each action is its icon with the count beside it, in muted ink. The word is still the control's name (visually
  // hidden, and the hover title). "On" is ink, a filled heart or a heavier stroke, and the count at weight 600 (A2),
  // never a colour. No counter animation. Each keeps a 44px hit area (A3) through the stylesheet's ::after.
  return (
    <div className={cn('feed-actions', className)}>
      {/* Reply and like lead (Meniscus: the two most used sit on the leading half of the row), then repost. */}
      <FeedAction icon={MessageCircle} label={replyLabel} count={formatCount(commentCount)} onClick={handleCommentClick} />
      <FeedAction
        icon={Heart}
        fill
        label={likeLabel}
        count={formatCount(likeCount)}
        pressed={!!item.liked}
        onClick={toggleLike}
      />

      <div className="feed-actions__slot">
        <FeedAction
          ref={repostBtnRef}
          icon={Repeat2}
          label={repostLabel}
          count={formatCount(repostCount)}
          on={!!item.reposted}
          // Fetch the menu as the reader reaches for it, so it is there by the click.
          onPointerEnter={session ? () => void loadRepostMenu() : undefined}
          onPointerDown={session ? () => void loadRepostMenu() : undefined}
          onFocus={session ? () => void loadRepostMenu() : undefined}
          onClick={toggleRepostMenu}
          aria-haspopup="menu"
          aria-expanded={repostMenu}
        >
          {item.reposted && <span className="sr-only">{t('action-reposted', { defaultValue: 'Reposted' })}</span>}
        </FeedAction>
        {repostMenuMounted.current && (
          <Suspense fallback={null}>
            <RepostMenu
              open={repostMenu}
              onClose={() => setRepostMenu(false)}
              anchorRef={repostBtnRef}
              label={repostLabel}
              reposted={!!item.reposted}
              hasQuotes={item.repostCount === null || (item.repostCount ?? 0) > 0}
              onRepost={() => {
                setRepostMenu(false);
                toggleRepost();
              }}
              onQuote={() => {
                setRepostMenu(false);
                setQuoteOpen(true);
              }}
              onViewQuotes={() => {
                setRepostMenu(false);
                setQuotesOpen(true);
              }}
            />
          </Suspense>
        )}
      </div>

      {quoteMounted.current && (
        <Suspense fallback={null}>
          <ComposeModal
            open={quoteOpen}
            onClose={() => setQuoteOpen(false)}
            quoteItem={{ id: item.actualId ?? item.id, content: item.content, user: item.user }}
          />
        </Suspense>
      )}

      {quotesMounted.current && (
        <Suspense fallback={null}>
          <QuotesDialog
            open={quotesOpen}
            onClose={() => setQuotesOpen(false)}
            postId={item.actualId ?? item.id}
          />
        </Suspense>
      )}

      {/* Views are a fact, not an action: muted meta pushed to the inline end, beside share, in the body face. */}
      {(viewCount ?? 0) > 0 ? (
        <bdi className="feed-actions__views">
          {t('post-views', {
            n: formatCount(viewCount),
            count: viewCount ?? 0,
            defaultValue_one: '{{n}} view',
            defaultValue: '{{n}} views',
          })}
        </bdi>
      ) : (
        <span className="feed-actions__views" aria-hidden />
      )}
      <FeedAction icon={Share} label={shareLabel} onClick={(e) => void share(e)} />
    </div>
  );
}
