/**
 * RMH Capital's own error and not-found pages, so a failed load or a bad address keeps the reader inside the
 * microsite (its top bar, rail, footer and voice) instead of dropping them onto the main site's fallback. Both are
 * a tape like every other page: one opening panel, then the footer.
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
import { useAxes } from './chrome/axes';
import { Panel } from './tape/Panel';
import { Tape } from './tape/Tape';
import { Cta } from './ui/Cta';

/** Thirteen decades of an empty axis, and the marker past its end. Decoration only. */
function OffAxis() {
  return (
    <span className="rc-status-axis" aria-hidden="true">
      {Array.from({ length: 13 }, (_, i) => (
        <span key={i} className="rc-status-tick" />
      ))}
      <span className="rc-status-marker" />
    </span>
  );
}

export function CapitalErrorPage({ error, reset }: { error: unknown; reset?: () => void }) {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();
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
    <Tape axis={{ label: axes.status }}>
      <Panel
        size="screen"
        className="rc-status"
        labelledBy="rc-status-title"
        tick={t('ax-status-error-tick', { defaultValue: 'Load failed' })}
      >
        <div className="rc-status-body" role="alert">
          <h1 className="rc-t-display rc-status-title" id="rc-status-title">
            {t('hb-status-error-title', { defaultValue: 'The books do not balance.' })}
          </h1>
          <p className="rc-t-body rc-status-line">
            {t('ax-status-error-line', {
              defaultValue: 'This page failed to load. Try again, or start again from the first page.',
            })}
          </p>
          <div className="rc-actions">
            <Cta onClick={retry}>{t('hb-status-retry', { defaultValue: 'Try again' })}</Cta>
            <Cta to="/rmh-capital" variant="line">
              {t('ax-status-home', { defaultValue: 'Return to RMH Capital' })}
            </Cta>
          </div>
        </div>
      </Panel>
    </Tape>
  );
}

export function CapitalNotFoundPage() {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  return (
    <Tape axis={{ label: axes.status }}>
      <Panel
        size="screen"
        className="rc-status"
        labelledBy="rc-status-title"
        tick={t('ax-status-404-tick', { defaultValue: 'Page not found' })}
      >
        <div className="rc-status-body">
          <h1 className="rc-t-display rc-status-title" id="rc-status-title">
            {t('ax-status-404-title', { defaultValue: 'Off the chart.' })}
          </h1>
          <p className="rc-t-body rc-status-line">
            {t('ax-status-404-line', {
              defaultValue: 'There is no page at this address. It may have moved, or it never existed.',
            })}
          </p>
          <div className="rc-actions">
            <Cta to="/rmh-capital">{t('ax-status-home', { defaultValue: 'Return to RMH Capital' })}</Cta>
            <Cta to="/rmh-capital/insights" variant="line">
              {t('hb-status-insights', { defaultValue: 'Read the letters' })}
            </Cta>
          </div>
        </div>
        <OffAxis />
      </Panel>
    </Tape>
  );
}
