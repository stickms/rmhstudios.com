/**
 * The microsite's own error and not-found pages, so a failed load or a bad address keeps the reader inside RMH
 * Research (its running head, its colophon, its search) instead of dropping them onto the main site's fallback.
 *
 * Each opens with a content stroke ending in the tick ("not": the page is not here), then, hanging from the stroke on
 * the second vertical (frame plus gutter, FINAL.md section 6), one sentence saying what happened, the next step and the
 * search field (FINAL.md section 8.11). Plate IX, Dürer's Melencolia I (tools at rest, the work stopped), stands at the
 * inline end on a wide screen. Words follow design.md section 6: what happened, then what to do.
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
import { Composer } from './Composer';
import { Plate } from './Plate';

/** A content stroke ending in the tick, then the status word. The word carries it; the drawing is aria-hidden. */
function StatusMark({ children }: { children: string }) {
  return (
    <p className="rr-statuspage-code">
      <span className="rr-statuspage-mark" aria-hidden="true">
        <span className="rr-statuspage-stroke" />
        <span className="rr-tick" />
      </span>
      <span>{children}</span>
    </p>
  );
}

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
      <StatusMark>{t('rr-status-error-code', { defaultValue: 'Error' })}</StatusMark>
      <div className="rr-statuspage-body">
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
        <div className="rr-statuspage-search">
          <Composer />
        </div>
      </div>
      <Plate placement="error" className="rr-statuspage-plate" />
    </section>
  );
}

export function ResearchNotFoundPage() {
  const { t } = useTranslation('c-rmh-research');
  return (
    <section className="rr-wrap rr-statuspage">
      <StatusMark>404</StatusMark>
      <div className="rr-statuspage-body">
        <h1 className="rr-h1">{t('rr-status-missing-title', { defaultValue: 'Nothing at this address.' })}</h1>
        <p className="rr-lede">
          {t('rr-status-missing-line', { defaultValue: 'No paper, researcher or field has this address. A search usually finds it.' })}
        </p>
        <div className="rr-statuspage-search">
          <Composer />
        </div>
        <Link className="rr-btn rr-btn--quiet" to="/rmh-research">
          {t('rr-status-home', { defaultValue: 'RMH Research home' })}
        </Link>
      </div>
      <Plate placement="error" className="rr-statuspage-plate" />
    </section>
  );
}
