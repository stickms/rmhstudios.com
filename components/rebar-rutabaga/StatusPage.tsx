/**
 * The banquet site's own error and not-found pages: a pearl has rolled off the end of the bar. The one centred
 * composition on the site, because it is a dead end. They keep the guest in the room (nav, footer, voice) instead of
 * dropping them onto the main site's fallback.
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
import { Mark } from './Chrome';

export function RebarErrorPage({ error, reset }: { error: unknown; reset?: () => void }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const router = useRouter();
  const resetRef = useRef(reset);
  resetRef.current = reset;

  const retry = useCallback(() => {
    void orFallback(() => router.invalidate(), undefined, { source: 'rebar-rutabaga:retry' }).then(() => resetRef.current?.());
  }, [router]);

  useEffect(() => {
    reportClientError(error, { source: 'route-error' });
    if (isStaleBuildError(error)) reloadForStaleBuild();
  }, [error]);

  return (
    <section className="rrx-status" role="alert">
      <div className="rrx-status-inner">
        <Mark pearlX={44} />
        <h1>{t('site.status.errorTitle', { defaultValue: 'Something fell off the pass.' })}</h1>
        <p>
          {t('site.status.errorLine', {
            defaultValue: 'This page did not reach the table. Try again, or go back to the front of the house.',
          })}
        </p>
        <div className="rrx-status-actions">
          <button type="button" className="rrx-btn" onClick={retry}>
            {t('site.status.retry', { defaultValue: 'Try again' })}
          </button>
          <Link to="/rebar-rutabaga" className="rrx-btn rrx-btn-line">
            {t('site.status.home', { defaultValue: 'Front of the house' })}
          </Link>
        </div>
      </div>
    </section>
  );
}

export function RebarNotFoundPage() {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <section className="rrx-status">
      <div className="rrx-status-inner">
        <Mark pearlX={44} />
        <h1>{t('site.status.notFoundTitle', { defaultValue: 'Not on tonight’s menu.' })}</h1>
        <p>
          {t('site.status.notFoundLine', {
            defaultValue: 'There is no page at this address. The nine courses, the rooms and the book are all one step away.',
          })}
        </p>
        <div className="rrx-status-actions">
          <Link to="/rebar-rutabaga/menu" className="rrx-btn">
            {t('site.status.menu', { defaultValue: 'Read the menu' })}
          </Link>
          <Link to="/rebar-rutabaga" className="rrx-btn rrx-btn-line">
            {t('site.status.home', { defaultValue: 'Front of the house' })}
          </Link>
        </div>
      </div>
    </section>
  );
}
