/**
 * RMH PMC's own error and not-found pages, so a failed load or a bad address
 * keeps the reader inside the microsite (its nav, footer and voice) instead of
 * dropping them onto the main site's fallback.
 *
 * "Try again" reloads the route before resetting the boundary: a loader error
 * stays on the match, so a bare reset would only re-throw it.
 */
import { useCallback, useEffect, useRef } from 'react';
import { useRouter } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { reportClientError } from '@/lib/client-errors';
import { orFallback } from '@/lib/errors/settle';
import { isStaleBuildError, reloadForStaleBuild } from '@/lib/stale-build';
import { Cta } from './shared';

export function PmcErrorPage({ error, reset }: { error: unknown; reset?: () => void }) {
  const { t } = useTranslation('c-rmh-pmc');
  const router = useRouter();
  const resetRef = useRef(reset);
  resetRef.current = reset;

  const retry = useCallback(() => {
    // A failed reload is reported, then the boundary resets either way.
    void orFallback(() => router.invalidate(), undefined, { source: 'rmh-pmc:retry' }).then(() => resetRef.current?.());
  }, [router]);

  useEffect(() => {
    reportClientError(error, { source: 'route-error' });
    // A chunk deleted by a deploy: retrying would refetch the same dead URL.
    if (isStaleBuildError(error)) reloadForStaleBuild();
  }, [error]);

  return (
    <section className="sec pmc-status" role="alert">
      <div className="wrap pmc-status-inner">
        <h1 className="t-section">{t('status.error.title-v2', { defaultValue: 'That did not happen.' })}</h1>
        <p className="t-lede">
          {t('status.error.line-v2', {
            defaultValue: 'No page failed. The media invented it. Try again, or return to the front page.',
          })}
        </p>
        <div className="pmc-status-actions">
          <button type="button" className="cta cta-ink" onClick={retry}>
            {t('status.error.retry', { defaultValue: 'Try again' })}
          </button>
          <Cta to="/rmh-pmc" variant="line">
            {t('status.home', { defaultValue: 'Go to the front page' })}
          </Cta>
        </div>
      </div>
    </section>
  );
}

export function PmcNotFoundPage() {
  const { t } = useTranslation('c-rmh-pmc');
  return (
    <section className="sec pmc-status">
      <div className="wrap pmc-status-inner">
        <h1 className="t-section">{t('status.not-found.title-v2', { defaultValue: 'Page? What page.' })}</h1>
        <p className="t-lede">
          {t('status.not-found.line-v2', {
            defaultValue: 'That page never existed. Anyone saying otherwise is a lawyer.',
          })}
        </p>
        <div className="pmc-status-actions">
          <Cta to="/rmh-pmc" variant="ink">
            {t('status.home', { defaultValue: 'Go to the front page' })}
          </Cta>
        </div>
      </div>
    </section>
  );
}
