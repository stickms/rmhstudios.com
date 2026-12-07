/**
 * RMH Deeplink's own error and not-found pages, so a failed load or a bad address keeps the reader inside the site.
 * "Try again" reloads the route before resetting the boundary: a loader error stays on the match, so a bare reset
 * would only re-throw it.
 */
import { useCallback, useEffect, useRef } from 'react';
import { useRouter } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { reportClientError } from '@/lib/client-errors';
import { orFallback } from '@/lib/errors/settle';
import { isStaleBuildError, reloadForStaleBuild } from '@/lib/stale-build';
import { PlateFrame } from './ornament';
import { DlLink } from './shared';

export function DeeplinkErrorPage({ error, reset }: { error: unknown; reset?: () => void }) {
  const { t } = useTranslation('c-deeplink');
  const router = useRouter();
  const resetRef = useRef(reset);
  resetRef.current = reset;

  const retry = useCallback(() => {
    void orFallback(() => router.invalidate(), undefined, { source: 'deeplink:retry' }).then(() => resetRef.current?.());
  }, [router]);

  useEffect(() => {
    reportClientError(error, { source: 'route-error' });
    if (isStaleBuildError(error)) reloadForStaleBuild();
  }, [error]);

  return (
    <section className="dl-status dl-wrap" role="alert">
      <PlateFrame>
        <p className="dl-sc">{t('status.error.plate', { defaultValue: 'A plate failed to print' })}</p>
        <h1 className="dl-status-title">{t('status.error.title', { defaultValue: 'This page did not load.' })}</h1>
        <p>{t('status.error.line', { defaultValue: 'Something went wrong on our side. Try again, or go back to the front page.' })}</p>
        <div className="dl-actions">
          <button type="button" className="dl-button" onClick={retry}>
            {t('status.error.retry', { defaultValue: 'Try again' })}
          </button>
          <DlLink to="/deeplink" className="dl-button dl-button-line">
            {t('status.home', { defaultValue: 'Front page' })}
          </DlLink>
        </div>
      </PlateFrame>
    </section>
  );
}

export function DeeplinkNotFoundPage() {
  const { t } = useTranslation('c-deeplink');
  return (
    <section className="dl-status dl-wrap">
      <PlateFrame>
        <p className="dl-sc">{t('status.not-found.plate', { defaultValue: 'Plate missing from the cabinet' })}</p>
        <h1 className="dl-status-title">{t('status.not-found.title', { defaultValue: 'There is no page at this address.' })}</h1>
        <p>{t('status.not-found.line', { defaultValue: 'It may have moved when the site was rebuilt. The atlas and the index list every page.' })}</p>
        <div className="dl-actions">
          <DlLink to="/deeplink" className="dl-button">
            {t('status.home', { defaultValue: 'Front page' })}
          </DlLink>
          <DlLink to="/deeplink/atlas" className="dl-button dl-button-line">
            {t('nav.atlas', { defaultValue: 'Atlas' })}
          </DlLink>
        </div>
      </PlateFrame>
    </section>
  );
}
