import { lazy, Suspense, useCallback, useEffect, useState } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { useCookieConsentAnswered } from '@/components/site/CookieConsent';
import { ArrowUpRight, MessageCircle, X } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Dialog, DialogClose, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog';
import { Tabs } from '@/components/ui/tabs';
import { SkeletonText } from '@/components/ui/skeleton';
import {
  markSitewideAnnouncementSeen,
  SITEWIDE_ANNOUNCEMENT_QUERY_KEY,
  useSitewideAnnouncement,
  useSitewideAnnouncementContent,
} from '@/hooks/useSitewideAnnouncement';
import {
  hasSeenLocally,
  isAnnouncementLive,
  markSeenLocally,
  type SitewideAnnouncementResponse,
} from '@/lib/sitewide-announcement';
import { useSitewideAnnouncementStore } from '@/stores/sitewideAnnouncementStore';
import '@/components/ui/spine.css';
import { ArrivalSuspense, useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';

// Mirrors the first-run gates in WhatsNewModal / LanguageFirstRunModal / WelcomeModal (same keys, same event) so the
// popup never stacks on top of them. Mirrored rather than imported: those modules are lazy chunks of their own.
const LANG_KEY = 'rmh-lang-picked-v1';
const LANG_PICKED_EVENT = 'rmh:lang-picked';
const WELCOME_KEY = 'rmh-welcome-seen-v1';
let presentedInThisRuntime = false;

// The post's markdown and its discussion load only once the dialog has the post to
// show — not with the overlays chunk every `_site` page fetches after `load`
// (components/announcements/SitewideAnnouncementBody.tsx). One chunk, two slots.
const loadBody = () => import('@/components/announcements/SitewideAnnouncementBody');
const AnnouncementPost = lazy(() => loadBody().then((m) => ({ default: m.AnnouncementPost })));
const AnnouncementDiscussion = lazy(() =>
  loadBody().then((m) => ({ default: m.AnnouncementDiscussion })),
);
const AnnouncementRelatedPosts = lazy(() =>
  loadBody().then((m) => ({ default: m.AnnouncementRelatedPosts })),
);
const AnnouncementDiscussionStatus = lazy(() =>
  loadBody().then((m) => ({ default: m.AnnouncementDiscussionStatus })),
);

/**
 * The post's markdown without its opening `# Title` line: the dialog sets the title itself, so a post that starts with
 * its own heading (most announcements do) showed it twice.
 */
export function withoutLeadingTitle(content: string): string {
  return content.replace(/^\s*#[ \t]+[^\n]*(\r?\n)*/, '');
}

type DiscussionState = 'loading' | 'none' | number;

/** The way out, on whichever header row is showing: 44px, a filled circle so it reads as a control at a glance. */
function CloseButton({ className, label }: { className?: string; label: string }) {
  return (
    <DialogClose
      className={cn(
        'inline-flex size-11 shrink-0 items-center justify-center rounded-[var(--site-radius-pill)] bg-site-bg-subtle text-site-text transition-colors duration-(--m1) ease-[ease] hover:bg-site-border',
        className,
      )}
    >
      <X className="size-4" aria-hidden />
      <span className="sr-only">{label}</span>
    </DialogClose>
  );
}

function readStorage(key: string) {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

/**
 * The newest live sitewide announcement (a blog post with `announcement: true`). Opens itself once per runtime when
 * unseen; the feed row reopens it any time through `useSitewideAnnouncementStore`. It yields to the "What's new" release
 * dialog and the first-run dialogs.
 *
 * Layout (owner-approved mockups, 2026-12-16). From `lg` up, a wide dialog in two panes: the article on the start side
 * with its "View" link and "Got it" pinned under it, and the discussion on the end side with its composer pinned under
 * it. Each pane scrolls on its own, and the close button stays in the top corner. Below `lg` (a full-screen sheet on a
 * phone, a centred dialog on a tablet), Article and Discussion are tabs on the top row, beside the close button. The
 * close button and "Got it" never scroll away.
 */
export function SitewideAnnouncementModal() {
  const { t } = useTranslation('feed');
  const { data: session, isPending } = useSession();
  const consentAnswered = useCookieConsentAnswered();
  const queryClient = useQueryClient();
  const pathname = useRouterState({ select: (s) => s.location.pathname });

  const [tab, setTab] = useState<'article' | 'discussion'>('article');
  const [discussion, setDiscussion] = useState<DiscussionState>('loading');
  const onTotal = useCallback((n: number) => setDiscussion(n), []);
  const onUnavailable = useCallback(() => {
    setDiscussion('none');
    setTab('article');
  }, []);

  const open = useSitewideAnnouncementStore((s) => s.open);
  // Every opening starts on the article.
  useEffect(() => {
    if (open) setTab('article');
  }, [open]);
  const setOpen = useSitewideAnnouncementStore((s) => s.setOpen);
  const whatsNewOpen = useSitewideAnnouncementStore((s) => s.whatsNewOpen);

  const { data } = useSitewideAnnouncement();
  const summary = data?.announcement ?? null;

  // The welcome modal exposes no dismissal signal, only localStorage, so the gate is re-read on the language event and
  // on navigation.
  const [langTick, setLangTick] = useState(0);
  useEffect(() => {
    const bump = () => setLangTick((n) => n + 1);
    window.addEventListener(LANG_PICKED_EVENT, bump);
    return () => window.removeEventListener(LANG_PICKED_EVENT, bump);
  }, []);

  const eligible =
    !!summary &&
    !isPending &&
    consentAnswered &&
    isAnnouncementLive(summary) &&
    !data?.seen &&
    !hasSeenLocally(summary) &&
    !whatsNewOpen &&
    !presentedInThisRuntime;

  useEffect(() => {
    if (!eligible) return;
    if (!readStorage(LANG_KEY)) return;
    if (session && !readStorage(WELCOME_KEY)) return;
    const timer = window.setTimeout(() => {
      // Re-check at fire time: What's new may have taken the screen during the delay.
      if (presentedInThisRuntime || useSitewideAnnouncementStore.getState().whatsNewOpen) return;
      presentedInThisRuntime = true;
      setOpen(true);
    }, 700);
    return () => window.clearTimeout(timer);
    // langTick and pathname are re-run triggers for the localStorage gates above.
  }, [eligible, session, setOpen, langTick, pathname]);

  const { data: full, isLoading, isError } = useSitewideAnnouncementContent(open || eligible);
  // Fetch the reader's chunk alongside the post's content, not after it.
  useEffect(() => {
    if (open || eligible) void loadBody();
  }, [open, eligible]);
  const announcement = full?.announcement ?? summary;
  // Steel M9: the full post replaces the spinner inside the open dialog.
  const bodyArrival = useArrival(
    isError || !(isLoading || full?.announcement?.content === undefined),
  );

  const dismiss = useCallback(() => {
    if (summary) {
      markSeenLocally(summary);
      if (session) {
        markSitewideAnnouncementSeen(summary.id);
      }
      queryClient.setQueryData<SitewideAnnouncementResponse>(SITEWIDE_ANNOUNCEMENT_QUERY_KEY, (prev) =>
        prev ? { ...prev, seen: true } : prev,
      );
    }
    setOpen(false);
  }, [summary, session, queryClient, setOpen]);

  // Stay mounted while closing so the primitive's 160 ms fade-out runs; Radix unmounts the content itself.
  if (!announcement) return null;

  const content = full?.announcement?.content;
  const body = content === undefined ? undefined : withoutLeadingTitle(content);
  // The post's own shape: paragraphs of prose, so the dialog opens at about the height the announcement lands at.
  const loadingSpinner = (
    <div role="status" aria-label={t('sitewide-announcement-loading', { defaultValue: 'Loading announcement' })}>
      <SkeletonText variant="t-prose" lines={6} />
    </div>
  );

  const ready = body !== undefined && !isError;
  // The pane is there from the start, so the dialog does not change width when the post arrives; it goes only if the
  // post has no discussion.
  const hasDiscussion = !isError && discussion !== 'none';
  const count = typeof discussion === 'number' ? discussion : undefined;
  const closeLabel = t('sitewide-announcement-close', { defaultValue: 'Close' });
  const discussionLabel = t('discussion-heading', { defaultValue: 'Discussion' });

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) dismiss();
      }}
    >
      <DialogContent
        mobileFullscreen
        hideClose
        // Orbit's buttons, fields, tabs, meta and spine stations, as on the page beneath (components/ui/liquid.css, "Scope").
        data-orbit-scope
        // The base dialog is a grid, and a grid track grows to its widest child: a long word, a table or a wide picture
        // in the post pushed the whole dialog past the screen's edge. Here it is a column of rows on a phone and two
        // fixed panes on a wide screen, every pane `min-w-0`, and only the panes scroll.
        className={cn(
          'flex flex-col gap-0 overflow-hidden p-0 pt-[max(0.25rem,env(safe-area-inset-top))] outline-none',
          'sm:h-[min(48rem,calc(100dvh-3rem))] sm:max-h-none sm:max-w-2xl sm:gap-0 sm:p-0',
          'lg:grid lg:grid-rows-[minmax(0,1fr)]',
          hasDiscussion ? 'lg:max-w-6xl lg:grid-cols-[minmax(0,1fr)_23.75rem]' : 'lg:max-w-3xl lg:grid-cols-1',
        )}
        // The dialog itself takes focus on open, so a screen reader starts at its title and no control (a tab in the
        // strip, whose scroller clips the ring) wears a focus ring before the reader has pressed anything. Tab goes
        // from there.
        onOpenAutoFocus={(e) => {
          e.preventDefault();
          if (e.currentTarget instanceof HTMLElement) e.currentTarget.focus();
        }}
      >
        {/* Whether there is a discussion, and its count: kept outside the pane, which goes when there is none. */}
        {!isError ? (
          <Suspense fallback={null}>
            <AnnouncementDiscussionStatus
              slug={announcement.slug}
              onTotal={onTotal}
              onUnavailable={onUnavailable}
            />
          </Suspense>
        ) : null}

        {/* Below lg: the tabs share the top row with the close button. */}
        <div className="flex shrink-0 items-center gap-2 ps-3 pe-2 pb-1 sm:pt-2 lg:hidden">
          <div className="min-w-0 flex-1">
            {hasDiscussion ? (
              <Tabs
                aria-label={t('sitewide-announcement-sections', { defaultValue: 'Announcement sections' })}
                value={tab}
                onChange={(id) => setTab(id === 'discussion' ? 'discussion' : 'article')}
                tabs={[
                  { id: 'article', label: t('sitewide-announcement-article-tab', { defaultValue: 'Article' }) },
                  { id: 'discussion', label: discussionLabel, count },
                ]}
              />
            ) : null}
          </div>
          <CloseButton label={closeLabel} />
        </div>

        <div
          className={cn(
            // Below lg the tab strip draws its own rule; with no tabs, a rule sets the post off the close button's row.
            'flex min-h-0 min-w-0 flex-1 flex-col',
            !hasDiscussion && 'border-t border-site-border lg:border-t-0',
            tab !== 'article' && 'max-lg:hidden',
          )}
        >
          <div className="hidden h-16 shrink-0 items-center justify-between border-b border-site-border ps-8 pe-3 lg:flex">
            <p className="t-body font-semibold text-site-text">
              {t('sitewide-announcement-label', { defaultValue: 'Announcement' })}
            </p>
            {hasDiscussion ? null : <CloseButton label={closeLabel} />}
          </div>

          <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain px-5 pt-6 pb-8 sm:px-8 sm:pt-7">
            <DialogTitle className="t-title [overflow-wrap:anywhere]">{announcement.title}</DialogTitle>
            {announcement.description ? (
              <DialogDescription className="t-prose mt-3 text-site-text-muted">{announcement.description}</DialogDescription>
            ) : null}
            {announcement.image ? (
              <div className="mt-6 aspect-video overflow-hidden rounded-site border border-site-border bg-site-bg-subtle">
                <img src={announcement.image} alt="" loading="lazy" className="size-full object-cover" />
              </div>
            ) : null}
            <div className="mt-6">
              {isError ? (
                <p className={cn('t-body text-site-text-muted', bodyArrival)}>
                  {t('sitewide-announcement-error', {
                    defaultValue: 'The full announcement could not be loaded.',
                  })}
                </p>
              ) : body === undefined || isLoading ? (
                loadingSpinner
              ) : (
                <ArrivalSuspense fallback={loadingSpinner}>
                  {/* The post's section headings are spine stations, drawn by the Orbit scope as quiet heads. */}
                  <div
                    className={cn(
                      't-prose max-w-[65ch] [overflow-wrap:anywhere] [&_img]:max-w-full',
                      bodyArrival,
                    )}
                  >
                    <AnnouncementPost content={body} />
                  </div>
                </ArrivalSuspense>
              )}
            </div>
            {ready ? (
              <div className="mt-8">
                <Suspense fallback={null}>
                  <AnnouncementRelatedPosts slug={announcement.slug} />
                </Suspense>
              </div>
            ) : null}
          </div>

          <div className="flex shrink-0 items-center gap-4 border-t border-site-border px-5 pt-3 pb-[max(0.75rem,env(safe-area-inset-bottom))] sm:px-8 sm:pb-3 lg:pe-4">
            <Link
              to="/blog/$slug"
              params={{ slug: announcement.slug }}
              onClick={dismiss}
              className="t-body inline-flex min-h-11 items-center gap-1.5 font-medium text-site-text underline underline-offset-4"
            >
              {t('sitewide-announcement-view', { defaultValue: 'View' })}
              <ArrowUpRight className="size-4" aria-hidden />
            </Link>
            <Button variant="primary" className="h-11 flex-1 px-6 sm:ms-auto sm:flex-none" onClick={dismiss}>
              {t('sitewide-announcement-dismiss', { defaultValue: 'Got it' })}
            </Button>
          </div>
        </div>

        {hasDiscussion ? (
          <aside
            aria-label={discussionLabel}
            className={cn(
              'flex min-h-0 min-w-0 flex-1 flex-col lg:border-s lg:border-site-border lg:bg-site-bg',
              tab !== 'discussion' && 'max-lg:hidden',
            )}
          >
            <div className="hidden h-16 shrink-0 items-center gap-2 border-b border-site-border ps-5 pe-3 lg:flex">
              <MessageCircle className="size-4 text-site-text-muted" aria-hidden />
              <p className="t-heading">{discussionLabel}</p>
              {count !== undefined ? <span className="t-meta">{count}</span> : null}
              <CloseButton className="ms-auto" label={closeLabel} />
            </div>
            {/* Posting here does not dismiss the announcement. */}
            <Suspense fallback={null}>
              <AnnouncementDiscussion slug={announcement.slug} variant="panel" />
            </Suspense>
          </aside>
        ) : null}
      </DialogContent>
    </Dialog>
  );
}
