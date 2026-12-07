/**
 * The Mews' own error and not-found pages, so a failed load or a bad address
 * keeps the reader inside the microsite. "Try again" reloads the route before
 * resetting the boundary: a loader error stays on the match, so a bare reset
 * would only re-throw it.
 */
import { useCallback, useEffect, useRef } from 'react';
import { useRouter } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { reportClientError } from '@/lib/client-errors';
import { orFallback } from '@/lib/errors/settle';
import { isStaleBuildError, reloadForStaleBuild } from '@/lib/stale-build';
import { Cta } from './shared';
import { CoachWheel, FrameOrnament } from './ornament';

export function CarsErrorPage({ error, reset }: { error: unknown; reset?: () => void }) {
  const { t } = useTranslation('c-rmh-cars');
  const router = useRouter();
  const resetRef = useRef(reset);
  resetRef.current = reset;

  const retry = useCallback(() => {
    void orFallback(() => router.invalidate(), undefined, { source: 'rmh-cars:retry' }).then(() => resetRef.current?.());
  }, [router]);

  useEffect(() => {
    reportClientError(error, { source: 'route-error' });
    if (isStaleBuildError(error)) reloadForStaleBuild();
  }, [error]);

  return (
    <section className="rmhc-status" role="alert">
      <div className="rmhc-wrap">
        <div className="rmhc-frame rmhc-status-panel">
          <FrameOrnament crown />
          <CoachWheel className="rmhc-status-wheel" />
          <h1 className="rmhc-title">{t('status-error-title', { defaultValue: 'A wheel has come off.' })}</h1>
          <p className="rmhc-lede">
            {t('status-error-line', { defaultValue: 'This page failed to load. Try again, or return to the Mews.' })}
          </p>
          <div className="rmhc-hero-actions">
            <button type="button" className="rmhc-cta rmhc-cta-gilt" onClick={retry}>
              {t('status-retry', { defaultValue: 'Try again' })}
            </button>
            <Cta to="/rmh-cars" variant="line">
              {t('status-home', { defaultValue: 'Back to the Mews' })}
            </Cta>
          </div>
        </div>
      </div>
    </section>
  );
}

export function CarsNotFoundPage() {
  const { t } = useTranslation('c-rmh-cars');
  return (
    <section className="rmhc-status">
      <div className="rmhc-wrap">
        <div className="rmhc-frame rmhc-status-panel">
          <FrameOrnament crown />
          <CoachWheel className="rmhc-status-wheel" />
          <h1 className="rmhc-title">{t('status-missing-title', { defaultValue: 'No coach stands in this bay.' })}</h1>
          <p className="rmhc-lede">
            {t('status-missing-line', {
              defaultValue: 'The page you asked for is not in the Mews. The showroom and the rideshare are both a door away.',
            })}
          </p>
          <div className="rmhc-hero-actions">
            <Cta to="/rmh-cars">{t('status-home', { defaultValue: 'Back to the Mews' })}</Cta>
            <Cta to="/rmh-cars/models" variant="line">
              {t('status-showroom', { defaultValue: 'Open the showroom' })}
            </Cta>
          </div>
        </div>
      </div>
    </section>
  );
}
