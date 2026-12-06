/**
 * RMH Capital's own error and not-found pages, so a failed load or a bad
 * address keeps the reader inside the Palazzo (its nav, footer and voice)
 * instead of dropping them onto the main site's fallback.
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
import { Frame, Medallion } from './ornament';
import { Cta } from './shared';

export function CapitalErrorPage({ error, reset }: { error: unknown; reset?: () => void }) {
  const { t } = useTranslation('c-rmh-capital');
  const router = useRouter();
  const resetRef = useRef(reset);
  resetRef.current = reset;

  const retry = useCallback(() => {
    void orFallback(() => router.invalidate(), undefined, { source: 'rmh-capital:retry' }).then(() =>
      resetRef.current?.(),
    );
  }, [router]);

  useEffect(() => {
    reportClientError(error, { source: 'route-error' });
    if (isStaleBuildError(error)) reloadForStaleBuild();
  }, [error]);

  return (
    <section className="rc-status" role="alert">
      <Frame className="rc-status-frame">
        <Medallion emblem="scales" className="rc-status-medal" legend="ERRARE · HUMANUM · EST ·" />
        <h1 className="t-section">{t('hb-status-error-title', { defaultValue: 'The books do not balance.' })}</h1>
        <p className="t-lede">
          {t('hb-status-error-line', {
            defaultValue: 'This page failed to load. Try again, or return to the front hall.',
          })}
        </p>
        <div className="actions">
          <button type="button" className="cta cta--gilt" onClick={retry}>
            <span>{t('hb-status-retry', { defaultValue: 'Try again' })}</span>
          </button>
          <Cta to="/rmh-capital" variant="line">
            {t('hb-status-home', { defaultValue: 'Return to the front hall' })}
          </Cta>
        </div>
      </Frame>
    </section>
  );
}

export function CapitalNotFoundPage() {
  const { t } = useTranslation('c-rmh-capital');
  return (
    <section className="rc-status">
      <Frame className="rc-status-frame">
        <Medallion emblem="key" className="rc-status-medal" legend="NULLA · PAGINA · HIC ·" />
        <h1 className="t-section">{t('hb-status-404-title', { defaultValue: 'No such room in the Palazzo.' })}</h1>
        <p className="t-lede">
          {t('hb-status-404-line', {
            defaultValue: 'The page you asked for does not exist, or has been moved to another wing.',
          })}
        </p>
        <div className="actions">
          <Cta to="/rmh-capital">{t('hb-status-home', { defaultValue: 'Return to the front hall' })}</Cta>
          <Cta to="/rmh-capital/insights" variant="line">
            {t('hb-status-insights', { defaultValue: 'Read the letters' })}
          </Cta>
        </div>
      </Frame>
    </section>
  );
}
