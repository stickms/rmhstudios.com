/**
 * RMH Ladder's own error and not-found pages, so a failed load or a bad address keeps the reader inside the vault
 * (its header, footer and voice). "Try again" reloads the route before resetting the boundary: a loader error stays
 * on the match, so a bare reset would only re-throw it.
 */
import { useCallback, useEffect, useRef } from 'react';
import { Link, useRouter } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { reportClientError } from '@/lib/client-errors';
import { orFallback } from '@/lib/errors/settle';
import { isStaleBuildError, reloadForStaleBuild } from '@/lib/stale-build';
import { Plate } from './ornament';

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
      <Plate numeral="Tav. ∅" className="lx-status__plate">
        <h1 className="lx-display lx-display--sm">{t('status.error.title', { defaultValue: 'A stair gave way.' })}</h1>
        <p className="lx-lede">
          {t('status.error.line', {
            defaultValue: 'This page failed to load. Try again, or go back to the front page.',
          })}
        </p>
        <div className="lx-actions">
          <button type="button" className="lx-btn" data-variant="primary" onClick={retry}>
            {t('status.error.retry', { defaultValue: 'Try again' })}
          </button>
          <Link to="/rmhladder" className="lx-btn">
            {t('status.home', { defaultValue: 'Go to the front page' })}
          </Link>
        </div>
      </Plate>
    </section>
  );
}

export function LadderNotFoundPage() {
  const { t } = useTranslation('c-rmhladder');
  return (
    <section className="lx-status">
      <Plate numeral="Tav. ∅" className="lx-status__plate">
        <h1 className="lx-display lx-display--sm">
          {t('status.notFound.title', { defaultValue: 'This stair leads nowhere.' })}
        </h1>
        <p className="lx-lede">
          {t('status.notFound.line', {
            defaultValue:
              'Piranesi drew staircases that end in mid-air. This address is one of them: the page does not exist, or the job has been retired.',
          })}
        </p>
        <div className="lx-actions">
          <Link to="/rmhladder" className="lx-btn" data-variant="primary">
            {t('status.home', { defaultValue: 'Go to the front page' })}
          </Link>
          <Link to="/rmhladder/jobs" className="lx-btn">
            {t('status.jobs', { defaultValue: 'Browse verified jobs' })}
          </Link>
        </div>
      </Plate>
    </section>
  );
}
