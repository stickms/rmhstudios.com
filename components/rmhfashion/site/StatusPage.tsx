/**
 * RMH Fashion's own error and not-found pages, so a failed load or a bad address keeps the reader inside the
 * maison (its nav, footer and voice) instead of dropping them onto the main site's fallback.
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
import { Cta } from './shared';
import { GiltFrame } from './ornament';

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
    <section className="fstatus" role="alert">
      <GiltFrame tone="mirror" className="fstatus-frame">
        <h1 className="f-title">{t('status.error.title', { defaultValue: 'A dropped stitch.' })}</h1>
        <p className="f-body">
          {t('status.error.line', { defaultValue: 'This page failed to load. Try again, or return to the front of the house.' })}
        </p>
        <div className="fstatus-actions">
          <button type="button" className="fcta fcta-gilt" onClick={retry}>
            <span>{t('status.error.retry', { defaultValue: 'Try again' })}</span>
          </button>
          <Cta to="/rmh-fashion" variant="line">
            {t('status.home', { defaultValue: 'Return to the maison' })}
          </Cta>
        </div>
      </GiltFrame>
    </section>
  );
}

export function FashionNotFoundPage() {
  const { t } = useTranslation('c-rmhfashion');
  return (
    <section className="fstatus">
      <GiltFrame tone="mirror" className="fstatus-frame">
        <p className="f-script">{t('status.not-found.script', { defaultValue: 'Nothing on this rail' })}</p>
        <h1 className="f-title">{t('status.not-found.title', { defaultValue: 'This page was never cut.' })}</h1>
        <p className="f-body">
          {t('status.not-found.line', {
            defaultValue: 'The address does not match a page, a collection or a look. The collections are a good place to start.',
          })}
        </p>
        <div className="fstatus-actions">
          <Cta to="/rmh-fashion/collections">{t('status.collections', { defaultValue: 'See the collections' })}</Cta>
          <Cta to="/rmh-fashion" variant="line">
            {t('status.home', { defaultValue: 'Return to the maison' })}
          </Cta>
        </div>
      </GiltFrame>
    </section>
  );
}
