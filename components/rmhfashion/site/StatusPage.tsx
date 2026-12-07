/**
 * RMH Fashion's own error and not-found pages, so a failed load or a bad address keeps the reader inside the
 * maison (its nav, footer and voice) instead of dropping them onto the main site's fallback.
 *
 * A dropped stitch: the running stitch crosses the screen, stops, and a needle hangs from its end by the thread.
 *
 * "Try again" reloads the route before resetting the boundary: a loader error stays on the match, so a bare reset
 * would only re-throw it.
 */
import { useCallback, useEffect, useRef } from 'react';
import { useRouter } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { reportClientError } from '@/lib/client-errors';
import { orFallback } from '@/lib/errors/settle';
import { isStaleBuildError, reloadForStaleBuild } from '@/lib/stale-build';
import { FLink } from './shared';

/** The stitch, and the needle hanging from its end. Decoration. */
function DroppedStitch() {
  return (
    <div className="fx-status-line" aria-hidden="true">
      <svg viewBox="0 0 760 150" fill="none" focusable="false">
        <path className="thread" d="M0 34H400C448 34 470 52 464 96" stroke="var(--p-accent)" strokeWidth="2.5" />
        <path d="M464 90V146" stroke="var(--p-ink)" strokeWidth="3" strokeLinecap="round" />
        <ellipse cx="464" cy="98" rx="2.6" ry="7" stroke="var(--p-ink)" strokeWidth="1.5" />
      </svg>
    </div>
  );
}

export function FashionErrorPage({ error, reset }: { error: unknown; reset?: () => void }) {
  const { t } = useTranslation('c-rmhfashion');
  const router = useRouter();
  const resetRef = useRef(reset);
  resetRef.current = reset;

  const retry = useCallback(() => {
    void orFallback(() => router.invalidate(), undefined, { source: 'rmh-fashion:retry' }).then(() => resetRef.current?.());
  }, [router]);

  useEffect(() => {
    reportClientError(error, { source: 'route-error' });
    if (isStaleBuildError(error)) reloadForStaleBuild();
  }, [error]);

  return (
    <section className="fx-status fx-wrap" role="alert">
      <DroppedStitch />
      <h1>{t('status.error.title', { defaultValue: 'A dropped stitch.' })}</h1>
      <p>{t('status.error.line', { defaultValue: 'This page failed to load. Try again, or return to the front of the house.' })}</p>
      <div className="fx-acts">
        <button type="button" className="fx-btn fx-btn-solid" onClick={retry}>
          {t('status.error.retry', { defaultValue: 'Try again' })}
        </button>
        <FLink to="/rmh-fashion" className="fx-btn">
          {t('status.home', { defaultValue: 'Return to the maison' })}
        </FLink>
      </div>
    </section>
  );
}

export function FashionNotFoundPage() {
  const { t } = useTranslation('c-rmhfashion');
  return (
    <section className="fx-status fx-wrap">
      <DroppedStitch />
      <h1>{t('status.not-found.title', { defaultValue: 'This page was never cut.' })}</h1>
      <p>
        {t('status.not-found.line', {
          defaultValue: 'The address does not match a page, a collection or a look. The collections are a good place to start.',
        })}
      </p>
      <div className="fx-acts">
        <FLink to="/rmh-fashion/collections" className="fx-btn fx-btn-solid">
          {t('status.collections', { defaultValue: 'See the collections' })}
        </FLink>
        <FLink to="/rmh-fashion" className="fx-btn">
          {t('status.home', { defaultValue: 'Return to the maison' })}
        </FLink>
      </div>
    </section>
  );
}
