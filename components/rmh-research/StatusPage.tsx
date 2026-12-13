/**
 * The microsite's own error and not-found pages, so a failed load or a bad address keeps the reader inside RMH
 * Research (its bar, its footer, its search) instead of dropping them onto the main site's fallback.
 *
 * "Try again" reloads the route before resetting the boundary: a loader error stays on the match, so a bare reset
 * would only re-throw it.
 */
import { useCallback, useEffect, useRef } from 'react';
import { Link, useRouter } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { reportClientError } from '@/lib/client-errors';
import { orFallback } from '@/lib/errors/settle';
import { isStaleBuildError, reloadForStaleBuild } from '@/lib/stale-build';
import { SearchBox } from './SearchBox';

export function ResearchErrorPage({ error, reset }: { error: unknown; reset?: () => void }) {
  const { t } = useTranslation('c-rmh-research');
  const router = useRouter();
  const resetRef = useRef(reset);
  resetRef.current = reset;

  const retry = useCallback(() => {
    void orFallback(() => router.invalidate(), undefined, { source: 'rmh-research:retry' }).then(() => resetRef.current?.());
  }, [router]);

  useEffect(() => {
    reportClientError(error, { source: 'route-error' });
    if (isStaleBuildError(error)) reloadForStaleBuild();
  }, [error]);

  return (
    <section className="rr-wrap rr-statuspage" role="alert">
      <p className="rr-statuspage-code">{t('rr-status-error-code', { defaultValue: 'Error' })}</p>
      <h1 className="rr-h1">{t('rr-status-error-title', { defaultValue: 'This page did not load.' })}</h1>
      <p className="rr-lede">{t('rr-status-error-line', { defaultValue: 'Try again, or start a new search.' })}</p>
      <div className="rr-actions">
        <button type="button" className="rr-btn rr-btn--primary" onClick={retry}>
          {t('rr-retry', { defaultValue: 'Try again' })}
        </button>
        <Link className="rr-btn" to="/rmh-research">
          {t('rr-status-home', { defaultValue: 'RMH Research home' })}
        </Link>
      </div>
    </section>
  );
}

export function ResearchNotFoundPage() {
  const { t } = useTranslation('c-rmh-research');
  return (
    <section className="rr-wrap rr-statuspage">
      <p className="rr-statuspage-code">404</p>
      <h1 className="rr-h1">{t('rr-status-missing-title', { defaultValue: 'Nothing at this address.' })}</h1>
      <p className="rr-lede">
        {t('rr-status-missing-line', { defaultValue: 'No paper, researcher or field has this address. A search usually finds it.' })}
      </p>
      <div className="rr-statuspage-search">
        <SearchBox />
      </div>
      <Link className="rr-btn rr-btn--quiet" to="/rmh-research">
        {t('rr-status-home', { defaultValue: 'RMH Research home' })}
      </Link>
    </section>
  );
}
