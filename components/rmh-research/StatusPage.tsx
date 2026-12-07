/**
 * The academy's own error and not-found pages, so a failed load or a bad
 * address keeps the reader inside RMH Research (its bar, its footer, its
 * voice) instead of dropping them onto the main site's fallback.
 *
 * "Try again" reloads the route before resetting the boundary: a loader error
 * stays on the match, so a bare reset would only re-throw it.
 */
import { useCallback, useEffect, useRef } from 'react';
import { Link, useRouter } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { reportClientError } from '@/lib/client-errors';
import { orFallback } from '@/lib/errors/settle';
import { isStaleBuildError, reloadForStaleBuild } from '@/lib/stale-build';
import { Cartouche, Seal } from './ornament';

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
    <section className="sec status" role="alert">
      <div className="wrap">
        <Cartouche className="status-frame" crest>
          <p className="kicker">{t('status.error.kicker', { defaultValue: 'Erratum' })}</p>
          <h1 className="h1">{t('status.error.title', { defaultValue: 'This leaf failed to print.' })}</h1>
          <p className="lede">
            {t('status.error.line', { defaultValue: 'The page could not be loaded. Try again, or return to the frontispiece.' })}
          </p>
          <div className="actions">
            <button type="button" className="btn" onClick={retry}>
              {t('status.error.retry', { defaultValue: 'Try again' })}
            </button>
            <Link className="btn-quiet" to="/rmh-research">
              {t('status.home', { defaultValue: 'Return to the frontispiece' })}
            </Link>
          </div>
        </Cartouche>
      </div>
    </section>
  );
}

export function ResearchNotFoundPage() {
  const { t } = useTranslation('c-rmh-research');
  return (
    <section className="sec status">
      <div className="wrap">
        <Cartouche className="status-frame" crest>
          <Seal className="status-seal" label={t('seal-ring-missing', { defaultValue: 'NON INVENTUM · NOT IN THE ARCHIVE · ' })} />
          <p className="kicker">{t('status.not-found.kicker', { defaultValue: 'Folio missing' })}</p>
          <h1 className="h1">{t('status.not-found.title', { defaultValue: 'No such leaf in the archive.' })}</h1>
          <p className="lede">
            {t('status.not-found.line', {
              defaultValue: 'This address names no paper, author, field or page of the academy. The archive search finds what it holds.',
            })}
          </p>
          <div className="actions">
            <Link className="btn" to="/rmh-research/archive">
              {t('status.search', { defaultValue: 'Search the archive' })}
            </Link>
            <Link className="btn-quiet" to="/rmh-research">
              {t('status.home', { defaultValue: 'Return to the frontispiece' })}
            </Link>
          </div>
        </Cartouche>
      </div>
    </section>
  );
}
