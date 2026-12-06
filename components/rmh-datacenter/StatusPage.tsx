/**
 * RMH Datacenter's own error and not-found pages, so a failed load or a bad address keeps the reader inside the
 * microsite (its bar, its footer, its voice) instead of dropping them onto the main site's fallback.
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
import { Cta, Frame } from './shared';

export function DcErrorPage({ error, reset }: { error: unknown; reset?: () => void }) {
  const { t } = useTranslation('c-rmh-datacenter');
  const router = useRouter();
  const resetRef = useRef(reset);
  resetRef.current = reset;

  const retry = useCallback(() => {
    // A failed reload is reported, then the boundary resets either way.
    void orFallback(() => router.invalidate(), undefined, { source: 'rmh-datacenter:retry' }).then(() =>
      resetRef.current?.(),
    );
  }, [router]);

  useEffect(() => {
    reportClientError(error, { source: 'route-error' });
    // A chunk deleted by a deploy: retrying would refetch the same dead URL.
    if (isStaleBuildError(error)) reloadForStaleBuild();
  }, [error]);

  return (
    <section className="dc-status" role="alert">
      <div className="dc-wrap">
        <Frame className="dc-status-frame">
          <p className="dc-kicker">{t('status-error-kicker', { defaultValue: 'Fault on this feed' })}</p>
          <h1 className="dc-h1">{t('status-error-title', { defaultValue: 'This page tripped its breaker.' })}</h1>
          <p className="dc-lede">
            {t('status-error-line', {
              defaultValue: 'It failed to load. The B side is still up: try again, or go back to the overview.',
            })}
          </p>
          <div className="dc-actions">
            <button type="button" className="dc-cta dc-cta-gilt" onClick={retry}>
              {t('status-retry', { defaultValue: 'Try again' })}
            </button>
            <Cta to="/rmh-datacenter" variant="line">
              {t('status-home', { defaultValue: 'Go to the overview' })}
            </Cta>
          </div>
        </Frame>
      </div>
    </section>
  );
}

export function DcNotFoundPage() {
  const { t } = useTranslation('c-rmh-datacenter');
  return (
    <section className="dc-status">
      <div className="dc-wrap">
        <Frame className="dc-status-frame">
          <p className="dc-kicker">{t('status-404-kicker', { defaultValue: 'No such aisle' })}</p>
          <h1 className="dc-h1">{t('status-404-title', { defaultValue: 'Nothing is racked at this address.' })}</h1>
          <p className="dc-lede">
            {t('status-404-line', {
              defaultValue: 'The page does not exist, or it moved. The six campuses and every page are one click away.',
            })}
          </p>
          <div className="dc-actions">
            <Cta to="/rmh-datacenter">{t('status-home', { defaultValue: 'Go to the overview' })}</Cta>
            <Cta to="/rmh-datacenter/facilities" variant="line">
              {t('all-six-campuses', { defaultValue: 'All six campuses' })}
            </Cta>
          </div>
        </Frame>
      </div>
    </section>
  );
}
