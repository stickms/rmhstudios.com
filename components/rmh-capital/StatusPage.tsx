/**
 * RMH Capital's own error and not-found pages, so a failed load or a bad address keeps the reader inside the
 * microsite (its top bar, rail, footer and voice) instead of dropping them onto the main site's fallback. Both are
 * a tape like every other page: one opening panel, then the end panel.
 *
 * Both pages are one screen on the same grid: the heading, one line and the two buttons directly under it at the top
 * of the start side, and on the end side the six businesses as plain links in the order of the company arc, so a
 * reader who lands here has somewhere to go. The screen draws nothing: the end panel that follows holds the firm's
 * mark.
 *
 * "Try again" reloads the route before resetting the boundary: a loader error stays on the match, so a bare reset
 * would only re-throw it.
 */
import { useCallback, useEffect, useRef } from 'react';
import type { ReactNode } from 'react';
import { useRouter } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { reportClientError } from '@/lib/client-errors';
import { orFallback } from '@/lib/errors/settle';
import { isStaleBuildError, reloadForStaleBuild } from '@/lib/stale-build';
import { useAxes } from './chrome/axes';
import { businessName } from './content/businesses';
import type { BusinessId } from './content/businesses';
import { Ink } from './ink/Ink';
import { Panel } from './tape/Panel';
import { Tape } from './tape/Tape';
import { CapLink } from './ui/CapLink';
import { Cta } from './ui/Cta';

/** The six businesses in the order of the company arc, as the Businesses chapter shows them. */
const ARC_ORDER: BusinessId[] = [
  'venture-capital',
  'corporate-banking',
  'investment-banking',
  'markets',
  'management-consulting',
  'private-equity',
];

/** The six businesses as plain links, so a reader who lands here has somewhere to go. */
function Businesses() {
  const { t } = useTranslation('c-rmh-capital');
  return (
    <nav className="rc-status-where" aria-label={t('ax-status-404-businesses', { defaultValue: 'Our businesses' })}>
      <ul className="rc-status-links">
        {ARC_ORDER.map((id) => (
          <li key={id}>
            <CapLink to={`/rmh-capital/businesses/${id}`} className="rc-status-link rc-link">
              {businessName(t, id)}
            </CapLink>
          </li>
        ))}
      </ul>
    </nav>
  );
}

/** The one screen both pages share: the heading, its line and the buttons, then the six businesses. */
function StatusScreen({ tick, alert, children }: { tick: string; alert?: boolean; children: ReactNode }) {
  return (
    <Panel size="screen" className="rc-status" labelledBy="rc-status-title" tick={tick}>
      <div className="rc-status-body" role={alert ? 'alert' : undefined}>
        {children}
      </div>
      <Businesses />
    </Panel>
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
      <StatusScreen tick={t('ax-status-error-tick', { defaultValue: 'Load failed' })} alert>
        <Ink as="h1" className="rc-t-display rc-status-title" id="rc-status-title">
          {t('ax-status-error-heading', { defaultValue: 'This page did not load' })}
        </Ink>
        <p className="rc-t-body rc-status-line">
          {t('ax-status-error-line-short', {
            defaultValue: 'This page failed to load. Try again, or go to the first page.',
          })}
        </p>
        <div className="rc-actions rc-status-actions">
          <Cta onClick={retry}>{t('hb-status-retry', { defaultValue: 'Try again' })}</Cta>
          <Cta to="/rmh-capital" variant="line">
            {t('ax-status-home-page', { defaultValue: 'Home page' })}
          </Cta>
        </div>
      </StatusScreen>
    </Tape>
  );
}

export function CapitalNotFoundPage() {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  return (
    <Tape axis={{ label: axes.status }}>
      <StatusScreen tick={t('ax-status-404-tick', { defaultValue: 'Page not found' })}>
        <Ink as="h1" className="rc-t-display rc-status-title" id="rc-status-title">
          {t('ax-status-404-heading', { defaultValue: 'Page not found' })}
        </Ink>
        <p className="rc-t-body rc-status-line">
          {t('ax-status-404-line-short', { defaultValue: 'There is no page at this address.' })}
        </p>
        <div className="rc-actions rc-status-actions">
          <Cta to="/rmh-capital">{t('ax-status-home-page', { defaultValue: 'Home page' })}</Cta>
          <Cta to="/rmh-capital/insights" variant="line">
            {t('nav-insights', { defaultValue: 'Insights' })}
          </Cta>
        </div>
      </StatusScreen>
    </Tape>
  );
}
