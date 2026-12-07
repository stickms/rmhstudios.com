import { lazy, useCallback, useEffect, useRef, useState, type CSSProperties, type MouseEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { useRouter } from '@tanstack/react-router';
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog';
import { ArrivalSuspense } from '@/components/ui/arrive';
import { Spine } from '@/components/ui/spine';
import { PostArticleSkeleton, ReplyListSkeleton, type PostSeed } from '@/components/feed/post-detail/PostSkeleton';
import { prefetchPostDetail } from '@/lib/feed/post-detail-prefetch';
import { orFallback } from '@/lib/errors/settle';
import { SilentErrorBoundary } from '@/components/errors/SilentErrorBoundary';
import { Button } from '@/components/ui/button';
import { PostOpenContext } from '@/components/feed/post-open';
import type { PostRemoval } from '@/components/feed/RMHarkOverflowMenu';
import type { FeedItem } from '@/lib/feed-types';
import { panelHref, postOf } from './post-panel';

/** The post page's own component, in its own chunk (the route's), fetched when the first post opens over the world. */
const loadPostDetail = () => import('@/components/feed/PostDetail').then((m) => ({ default: m.PostDetail }));
let PostDetail = lazy(loadPostDetail);

/** The post route's id, whose loader reads the author and the post's size for the page's first frame (`PostSeed`). */
const POST_ROUTE = '/_site/u/$userid/post/$postid';

interface Props {
  /** The address of the post on show, or null when the panel is closed. */
  href: string | null;
  /** The tapped tile's title (a post's author): the dialog's name until the post's own author is known. */
  label: string;
  /** Where the world's layer starts beside the shell's sidebar (`--world-start`), so the panel centres in the world. */
  start: string;
  onClose: () => void;
  /** A plain click on a link inside the panel: another post replaces this one; anything else leaves the world. */
  onLink: (href: string) => void;
  /** Give focus back to the tapped tile's link, without scrolling the page. */
  onReturnFocus: () => void;
  /** The post left the reader's view from its menu (deleted, its author blocked or muted). */
  onRemove: (why: PostRemoval, post: FeedItem) => void;
}

/** What the panel shows while the post's chunk loads: the post page's own shape, reserved at its size. */
function WorldPostPending({ seed }: { seed: PostSeed | null }) {
  const { t } = useTranslation('feed');
  return (
    <div className="post-page">
      <span role="status" className="sr-only">
        {t('loading-post', { defaultValue: 'Loading post…' })}
      </span>
      <Spine flyover="thread">
        <PostArticleSkeleton seed={seed} />
        <ReplyListSkeleton count={2} />
      </Spine>
    </div>
  );
}

/**
 * The post could not load or render (its chunk failed: a stale client after a deploy, a reader gone offline; or a throw
 * in the thread). Inside the panel, so the world and the post's entry are untouched: try again, or close.
 */
export function WorldPostError({ onRetry, onClose }: { onRetry: () => void; onClose: () => void }) {
  const { t } = useTranslation('feed');
  return (
    <div role="alert" className="flex flex-col items-center justify-center px-4 pt-12 pb-12 text-center">
      <p className="mb-2 text-lg font-medium text-site-text">
        {t('world-post-error', { defaultValue: 'Could not load this post' })}
      </p>
      <p className="mb-4 text-sm text-site-text-muted">
        {t('world-post-error-detail', { defaultValue: 'Check your connection, then try again.' })}
      </p>
      <div className="flex gap-3">
        <Button size="sm" variant="primary" onClick={onRetry}>
          {t('world-post-retry', { defaultValue: 'Try again' })}
        </Button>
        <Button size="sm" variant="default" onClick={onClose}>
          {t('world-post-close', { defaultValue: 'Close' })}
        </Button>
      </div>
    </div>
  );
}

/**
 * A post open over the world (docs/world.md, "Owner amendment, 2026-12-06: posts open over the world"): the post page's
 * own component (`PostDetail`, with its thread, replies and actions) in a dialog over the dimmed world, so the 3D view
 * is never left. The address and the history are `post-panel.ts`'s; `WorldOverlay` holds the world still under it.
 *
 * Its data is the post route's: the route's loader through the router's preload (cached as a hover preload is, so the
 * real page later finds it warm), and the body and replies `PostDetail` reads, started at once
 * (`prefetchPostDetail`). Until the chunk lands the panel shows the post page's loading shape, never a blank panel.
 */
export function WorldPost({ href, label, start, onClose, onLink, onReturnFocus, onRemove }: Props) {
  const { t } = useTranslation('feed');
  const router = useRouter();
  const post = href ? postOf(href) : null;
  // The last post shown, kept through the panel's closing fade.
  const shownRef = useRef(post);
  if (post) shownRef.current = post;
  const shown = shownRef.current;
  const [seeds, setSeeds] = useState<Record<string, PostSeed | null>>({});
  /** Tries after a failure: a new boundary, and a new import of the post's chunk. */
  const [attempt, setAttempt] = useState(0);
  const retry = useCallback(() => {
    PostDetail = lazy(loadPostDetail);
    setAttempt((n) => n + 1);
  }, []);

  const postid = post?.postid;
  const userid = post?.userid;
  useEffect(() => {
    if (!postid || !userid) return;
    prefetchPostDetail(postid);
    let live = true;
    const to = `/u/${encodeURIComponent(userid)}/post/${encodeURIComponent(postid)}`;
    void orFallback(router.preloadRoute({ to }), undefined, { source: 'world:post-preload' }).then((matches) => {
      const match = matches?.find((m) => m.routeId === POST_ROUTE);
      const seed = (match?.loaderData as { meta?: { seed?: PostSeed } | null } | undefined)?.meta?.seed ?? null;
      if (live) setSeeds((all) => ({ ...all, [postid]: seed }));
    });
    return () => {
      live = false;
    };
  }, [postid, userid, router]);

  // Every link in the panel, router link or plain anchor: the overlay decides (another post here, anything else out).
  const onClickCapture = useCallback(
    (event: MouseEvent<HTMLDivElement>) => {
      if (event.defaultPrevented) return;
      const anchor = (event.target as Element | null)?.closest?.('a[href]') as HTMLAnchorElement | null;
      const to = panelHref(anchor, event, window.location.origin);
      if (to === null) return;
      event.preventDefault();
      onLink(to);
    },
    [onLink],
  );

  const seed = shown ? (seeds[shown.postid] ?? null) : null;
  const name = seed?.author?.name || label;
  return (
    <Dialog open={href !== null} onOpenChange={(next) => !next && onClose()}>
      <DialogContent
        className="world-post"
        overlayClassName="world-post-scrim"
        style={{ '--world-post-start': start } as CSSProperties}
        aria-modal="true"
        aria-describedby={undefined}
        onClickCapture={onClickCapture}
        // Focus goes to the panel itself, not its first control (the close button, while the post loads): the reader
        // starts at the post, and Tab reaches its controls.
        onOpenAutoFocus={(event) => {
          event.preventDefault();
          (event.currentTarget as HTMLElement | null)?.focus({ preventScroll: true });
        }}
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          onReturnFocus();
        }}
      >
        <DialogTitle className="sr-only">
          {name
            ? t('post-by', { defaultValue: 'Post by {{name}}', name })
            : t('post-page-title', { defaultValue: 'Post' })}
        </DialogTitle>
        {/* Each post its own scroller, from its top: one opened from inside the panel, or stepped back to. A post a card
            or its actions opens inside it (a related post, a quoted original, a comment button) shows here too. */}
        <PostOpenContext.Provider value={onLink}>
          <div key={shown?.postid} className="world-post__body">
            {shown && (
              <SilentErrorBoundary
                key={attempt}
                label="world-post"
                fallback={<WorldPostError onRetry={retry} onClose={onClose} />}
              >
                <ArrivalSuspense fallback={<WorldPostPending seed={seed} />}>
                  <PostDetail
                    postId={shown.postid}
                    seed={seed}
                    onRemove={onRemove}
                    pathname={`/u/${encodeURIComponent(shown.userid)}/post/${encodeURIComponent(shown.postid)}`}
                  />
                </ArrivalSuspense>
              </SilentErrorBoundary>
            )}
          </div>
        </PostOpenContext.Provider>
      </DialogContent>
    </Dialog>
  );
}
