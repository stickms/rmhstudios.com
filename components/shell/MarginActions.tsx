import { lazy, Suspense, useEffect, useState } from 'react';
import { Link, useRouterState } from '@tanstack/react-router';
import { ArrowUp, PenLine } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { scrollPageToTop } from '@/components/ui/back-to-top';
import { flyoverOffBeforePaint } from '@/lib/appearance/prefs';
import { onFlyoverPage } from '@/lib/flyover/page-toggle';
import { useThemeStore } from '@/stores/themeStore';
import { WRITE_HREF } from './sections';
import { LazyComposeModal, composeIntentProps, useWarmComposeModal } from '@/components/feed/compose-modal-chunk';

/** The composer, in its own chunk: only needed once "Write a post" is pressed. */
const ComposeModal = LazyComposeModal;

/**
 * The flyover's page toggle, in its own chunk with its own sheet: only a page with a flyover surface ever downloads it,
 * so the site sheet and the critical path do not grow.
 */
const FlyoverDockButton = lazy(() => import('@/components/flyover/FlyoverDockButton'));

/**
 * True on a page with a flyover surface where the flyover is not off before paint (the setting Off, the device asking
 * for reduced motion or Globe motion Still, which also stamp `html[data-flyover='off']`; a toggle would do nothing
 * there). Read from the store, so a change in the Appearance panel is heard in the same render, and again after each
 * navigation, when the new page's surface marker is in the document.
 */
function useFlyoverSurfaceHere(): boolean {
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const setting = useThemeStore((s) => s.flyover);
  const still = useThemeStore((s) => s.jellyMotion) === 'still';
  const [here, setHere] = useState(false);
  useEffect(() => {
    const mq = window.matchMedia?.('(prefers-reduced-motion: reduce)');
    const check = () =>
      setHere(
        document.querySelector('[data-flyover-surface]') !== null &&
          !flyoverOffBeforePaint({ setting, reducedMotion: !!mq?.matches, still }),
      );
    check();
    mq?.addEventListener('change', check);
    return () => mq?.removeEventListener('change', check);
  }, [pathname, setting, still]);
  return here;
}

/**
 * Say what the flyover's page toggle did (Shift + ~ or the dock button), as a toast a screen reader also hears. The
 * margin is in every `_site` page's shell at every width (shown from 1280 px), so it is the one listener; the announcer
 * and its strings load on the first toggle.
 */
function useFlyoverPageAnnouncer(): void {
  useEffect(
    () =>
      onFlyoverPage((off) => {
        void import('@/components/flyover/announce').then((m) => m.announceFlyoverPage(off));
      }),
    [],
  );
}

/**
 * The desktop's two floating-style actions, "Write a post" and "Back to top", as icons in a row at the foot of the
 * margin column, above `MarginFooter` (owner, 2026-11-28: they replace the sidebar's "Write a post" button). The phone
 * has the same two in `FabLane`; this is displayed from 1280px, where the margin is.
 *
 * "Write a post" is for a signed-in viewer only, as on the phone (`FabLane`): `/share` renders nothing without a session,
 * so for a signed-out viewer the link led to a blank page. It stays a link to `/share` (complete with scripting off);
 * a plain click opens the composer over the page they are on.
 *
 * "Back to top" is not there until the page is scrolled (`past`, from `MarginColumn`, which owns the sentinel). Then it
 * grows out of the compose icon, as it does on the phone: its slot widens from nothing in M3's 280 ms while its icon
 * fades in (M5), `.site-margin__top` in site-shell.css. Signed out there is no compose icon, so it is the row's only
 * icon: it holds its place, at the same left edge the pen has, and just fades in (`data-solo`), like the phone's pill
 * does when it is alone. Hidden, it is `inert`, so it takes no tab stop and no press.
 *
 * A third icon, the flyover's page toggle, follows them on a page with a flyover surface (desktop, fine pointer only;
 * `components/flyover/FlyoverDockButton.tsx`). It shares the back-to-top icon's arrival: it grows in once `past`.
 */
export function MarginActions({ past }: { past: boolean }) {
  const { t } = useTranslation('feed');
  const { t: tUi } = useTranslation('c-ui');
  const { data: session } = useSession();
  const flyable = useFlyoverSurfaceHere();
  useFlyoverPageAnnouncer();
  const [composeOpen, setComposeOpen] = useState(false);
  // The dialog opens in the press's own frame: its chunk is warm before anyone reaches for it (./compose-modal-chunk).
  useWarmComposeModal(Boolean(session));
  const writeLabel = t('shell-write-post', {
    defaultValue: 'Write a post',
  });
  const topLabel = tUi('back-to-top', {
    defaultValue: 'Back to top',
  });

  return (
    <div className="site-margin__actions">
      {session && (
        <Link
          to={WRITE_HREF}
          {...composeIntentProps}
          aria-label={writeLabel}
          title={writeLabel}
          onClick={(e) => {
            if (e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
            e.preventDefault();
            setComposeOpen(true);
          }}
          className="flex size-11 shrink-0 items-center justify-center rounded-full text-site-text hover:bg-site-bg-subtle"
        >
          <PenLine className="h-5 w-5 shrink-0" aria-hidden />
        </Link>
      )}
      <button
        type="button"
        onClick={scrollPageToTop}
        data-shown={past || undefined}
        // Alone in the row (no compose icon to grow out of) it keeps its place and only fades in.
        data-solo={!session || undefined}
        inert={!past}
        aria-label={topLabel}
        title={topLabel}
        className="site-margin__top flex h-11 items-center justify-center rounded-full text-site-text hover:bg-site-bg-subtle"
      >
        <ArrowUp className="h-5 w-5 shrink-0" aria-hidden />
      </button>
      {flyable && (
        <Suspense fallback={null}>
          <FlyoverDockButton past={past} />
        </Suspense>
      )}
      {composeOpen && (
        <Suspense fallback={null}>
          <ComposeModal open onClose={() => setComposeOpen(false)} />
        </Suspense>
      )}
    </div>
  );
}
