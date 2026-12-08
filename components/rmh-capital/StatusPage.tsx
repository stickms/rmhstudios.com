/**
 * RMH Capital's own error and not-found pages, so a failed load or a bad address keeps the reader inside the
 * microsite (its top bar, rail, footer and voice) instead of dropping them onto the main site's fallback. Both are
 * a tape like every other page: one opening panel, then the end panel.
 *
 * Both pages are one screen on the same grid: the heading and one line at the top of the start side with the actions at
 * its foot, and on the end side the company arc with the six businesses named under it, so a reader who lands here
 * has somewhere to go. Pointing at (or focusing) a name raises its station and turns the camera to it. The firm's mark
 * is left to the end panel that follows, so the screen holds one drawing.
 *
 * "Try again" reloads the route before resetting the boundary: a loader error stays on the match, so a bare reset
 * would only re-throw it.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import type { ReactNode } from 'react';
import { useRouter } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { reportClientError } from '@/lib/client-errors';
import { orFallback } from '@/lib/errors/settle';
import { isStaleBuildError, reloadForStaleBuild } from '@/lib/stale-build';
import { useAxes } from './chrome/axes';
import { BUSINESS_IDS, businessName } from './content/businesses';
import { ArcRibbon } from './scene/arc/ArcRibbon';
import { Ink } from './ink/Ink';
import { Panel } from './tape/Panel';
import { Tape } from './tape/Tape';
import { CapLink } from './ui/CapLink';
import { Cta } from './ui/Cta';

/** The six businesses on the company arc, named in a row under it. Pointing at a name raises its station. */
function Businesses() {
  const { t } = useTranslation('c-rmh-capital');
  const [at, setAt] = useState<number | undefined>(undefined);
  const leave = () => setAt(undefined);
  return (
    <section className="rc-status-where" aria-labelledby="rc-status-where-title">
      <h2 className="rc-t-head rc-status-where-title" id="rc-status-where-title">
        {t('ax-status-404-businesses', { defaultValue: 'Our businesses' })}
      </h2>
      <div className="rc-status-ribbon">
        <ArcRibbon
          className="rc-scene--fill"
          current={at}
          p={at === undefined ? 0.5 : at / (BUSINESS_IDS.length - 1)}
          distance={2.4}
        />
      </div>
      <ol className="rc-status-stations">
        {BUSINESS_IDS.map((id, i) => (
          <li key={id} className="rc-status-station" data-on={at === i ? '' : undefined}>
            <CapLink
              to={`/rmh-capital/businesses/${id}`}
              className="rc-status-station-link rc-t-small"
              onPointerEnter={() => setAt(i)}
              onPointerLeave={leave}
              onFocus={() => setAt(i)}
              onBlur={leave}
            >
              {businessName(t, id)}
            </CapLink>
          </li>
        ))}
      </ol>
    </section>
  );
}

/** The one screen both pages share: the heading block on the start side, the businesses on the arc on the end side. */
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
          {t('ax-status-error-line', {
            defaultValue: 'This page failed to load. Try again, or start again from the first page.',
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
          {t('ax-status-404-line', {
            defaultValue: 'There is no page at this address. It may have moved, or it never existed.',
          })}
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
