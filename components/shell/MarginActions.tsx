import { Suspense, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { ArrowUp, PenLine } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { scrollPageToTop } from '@/components/ui/back-to-top';
import { WRITE_HREF } from './sections';
import { LazyComposeModal, composeIntentProps, useWarmComposeModal } from '@/components/feed/compose-modal-chunk';

/** The composer, in its own chunk: only needed once "Write a post" is pressed. */
const ComposeModal = LazyComposeModal;

/**
 * The desktop's two floating-style actions at the foot of the margin column: "Write a post" as a quiet pill with its
 * words (Meniscus: an unlabelled pencil alone in the margin read as a stray glyph), and "Back to top" as an icon, above `MarginFooter` (owner, 2026-11-28: they replace the sidebar's "Write a post" button). The phone
 * has the same two in `FabLane`; this is displayed from 1280px, where the margin is.
 *
 * "Write a post" is for a signed-in viewer only, as on the phone (`FabLane`): `/share` renders nothing without a session,
 * so for a signed-out viewer the link led to a blank page. It stays a link to `/share` (complete with scripting off);
 * a plain click opens the composer over the page they are on.
 *
 * "Back to top" is not there until the page is scrolled (`past`, from `MarginColumn`, which owns the sentinel). Then it
 * comes out of the compose icon, as it does on the phone: in its reserved slot it slides out from under the pill in M3's
 * 280 ms while it fades in (M5), on transform and opacity only (`.site-margin__to-top` in site-shell.css). Signed out
 * there is no compose icon, so it is the row's only icon: it holds its place, at the same left edge the pen has, and
 * just fades in (`data-solo`), like the phone's pill does when it is alone. Hidden, it is `inert`, so it takes no tab stop and no press.
 */
export function MarginActions({ past }: { past: boolean }) {
  const { t } = useTranslation('feed');
  const { t: tUi } = useTranslation('c-ui');
  const { data: session } = useSession();
  const [composeOpen, setComposeOpen] = useState(false);
  // Latched: once opened, the dialog stays mounted, so closing it plays its M5 fade instead of unmounting in a frame.
  const [composeLoaded, setComposeLoaded] = useState(false);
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
          onClick={(e) => {
            if (e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
            e.preventDefault();
            setComposeLoaded(true);
            setComposeOpen(true);
          }}
          className="site-margin__write"
        >
          <PenLine className="h-5 w-5 shrink-0" aria-hidden />
          <span>{writeLabel}</span>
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
        className="site-margin__to-top flex h-11 items-center justify-center rounded-full text-site-text"
      >
        <ArrowUp className="h-5 w-5 shrink-0" aria-hidden />
      </button>
      {composeLoaded && (
        <Suspense fallback={null}>
          <ComposeModal open={composeOpen} onClose={() => setComposeOpen(false)} />
        </Suspense>
      )}
    </div>
  );
}
