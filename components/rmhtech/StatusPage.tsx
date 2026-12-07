/**
 * The microsite's own error and not-found pages, so a failed load or a bad
 * address keeps the reader inside Adaptive Intelligence (its nav, footer and
 * look) instead of dropping them onto the main site's fallback.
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
import { Frame, Gear } from './ornament/Specimens';

export function AiErrorPage({ error, reset }: { error: unknown; reset?: () => void }) {
  const { t } = useTranslation('c-rmhtech');
  const router = useRouter();
  const resetRef = useRef(reset);
  resetRef.current = reset;

  const retry = useCallback(() => {
    void orFallback(() => router.invalidate(), undefined, { source: 'adaptive-intelligence:retry' }).then(() =>
      resetRef.current?.(),
    );
  }, [router]);

  useEffect(() => {
    reportClientError(error, { source: 'route-error' });
    if (isStaleBuildError(error)) reloadForStaleBuild();
  }, [error]);

  return (
    <section className="k-status" role="alert">
      <div className="k-wrap">
        <Frame className="k-status-frame">
          <Gear teeth={18} className="k-status-specimen" />
          <h1 className="k-section">{t('status.error.title', { defaultValue: 'The mechanism jammed.' })}</h1>
          <p className="k-lede">
            {t('status.error.line', {
              defaultValue: 'This page failed to load. Try again, or go back to the front page.',
            })}
          </p>
          <div className="k-actions">
            <button type="button" className="k-cta k-cta--lume" onClick={retry}>
              <span>{t('status.error.retry', { defaultValue: 'Try again' })}</span>
            </button>
            <Cta to="/adaptive-intelligence" variant="line">
              {t('status.home', { defaultValue: 'Go to the front page' })}
            </Cta>
          </div>
        </Frame>
      </div>
    </section>
  );
}

export function AiNotFoundPage() {
  const { t } = useTranslation('c-rmhtech');
  return (
    <section className="k-status">
      <div className="k-wrap">
        <Frame className="k-status-frame">
          <Gear teeth={18} className="k-status-specimen" />
          <h1 className="k-section">{t('status.not-found.title', { defaultValue: 'No such plate.' })}</h1>
          <p className="k-lede">
            {t('status.not-found.line', {
              defaultValue: 'Nothing lives at this address. The page may have moved, or the link may be mistyped.',
            })}
          </p>
          <div className="k-actions">
            <Cta to="/adaptive-intelligence">{t('status.home', { defaultValue: 'Go to the front page' })}</Cta>
          </div>
        </Frame>
      </div>
    </section>
  );
}
