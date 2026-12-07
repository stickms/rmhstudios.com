/**
 * RMH Ladder's own error and not-found pages, so a failed load or a bad address keeps the reader inside the ladder
 * (its bar, footer and voice). "Try again" reloads the route before resetting the boundary: a loader error stays
 * on the match, so a bare reset would only re-throw it.
 */
import { useCallback, useEffect, useRef } from 'react';
import { Link, useRouter } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { reportClientError } from '@/lib/client-errors';
import { orFallback } from '@/lib/errors/settle';
import { isStaleBuildError, reloadForStaleBuild } from '@/lib/stale-build';
import { RailMark } from './RailMark';

export function LadderErrorPage({ error, reset }: { error: unknown; reset?: () => void }) {
  const { t } = useTranslation('c-rmhladder');
  const router = useRouter();
  const resetRef = useRef(reset);
  resetRef.current = reset;

  const retry = useCallback(() => {
    void orFallback(() => router.invalidate(), undefined, { source: 'rmhladder:retry' }).then(() =>
      resetRef.current?.(),
    );
  }, [router]);

  useEffect(() => {
    reportClientError(error, { source: 'route-error' });
    if (isStaleBuildError(error)) reloadForStaleBuild();
  }, [error]);

  return (
    <section className="lx-status" role="alert">
      <RailMark snapped={4} className="lx-status__rail" />
      <div className="lx-status__text">
        <p className="lx-status__code">{t('status.error.code', { defaultValue: 'Error' })}</p>
        <h1 className="lx-status__title">{t('status.error.title2', { defaultValue: 'A rung gave way.' })}</h1>
        <p className="lx-status__line">
          {t('status.error.line', {
            defaultValue: 'This page failed to load. Try again, or go back to the front page.',
          })}
        </p>
        <div className="lx-status__actions">
          <button type="button" className="lx-status__btn" data-primary onClick={retry}>
            {t('status.error.retry', { defaultValue: 'Try again' })}
          </button>
          <Link to="/rmhladder" className="lx-status__btn">
            {t('status.home', { defaultValue: 'Go to the front page' })}
          </Link>
        </div>
      </div>
    </section>
  );
}

export function LadderNotFoundPage() {
  const { t } = useTranslation('c-rmhladder');
  return (
    <section className="lx-status">
      <RailMark missing={4} className="lx-status__rail" />
      <div className="lx-status__text">
        <p className="lx-status__code">404</p>
        <h1 className="lx-status__title">{t('status.notFound.title2', { defaultValue: 'That rung isn’t here.' })}</h1>
        <p className="lx-status__line">
          {t('status.notFound.line2', {
            defaultValue: 'The page does not exist, or the job has been retired. Rung 4 is the one missing in the drawing.',
          })}
        </p>
        <div className="lx-status__actions">
          <Link to="/rmhladder/jobs" className="lx-status__btn" data-primary>
            {t('status.jobs', { defaultValue: 'Browse verified jobs' })}
          </Link>
          <Link to="/rmhladder" className="lx-status__btn">
            {t('status.home', { defaultValue: 'Go to the front page' })}
          </Link>
        </div>
      </div>
    </section>
  );
}
