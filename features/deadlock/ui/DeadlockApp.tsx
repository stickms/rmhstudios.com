/**
 * The tracker's full-screen frame: the Deadlock palette (deadlock.css), the header with the wordmark, the nav and
 * the player lookup, and the footer that credits the data. Rendered by the layout route `app/routes/deadlock.tsx`.
 */
import type * as React from 'react';
import type { ReactNode } from 'react';
import { Link, useLocation } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import AppShell from '@/components/shared/AppShell';
import { ART_BASE } from '@features/deadlock/engine/art';
import { LookupBox } from './LookupBox';

/**
 * The card frame's two masks (deadlock.css `.dl-portrait`), as variables: in production the art is on the CDN
 * (`asset()`), and a stylesheet cannot ask where.
 */
const FRAME_VARS = {
  '--dl-frame-backer': `url("${ART_BASE}/frame/card-backer.webp")`,
  '--dl-frame-border': `url("${ART_BASE}/frame/card-border.webp")`,
} as React.CSSProperties;

export function DeadlockApp({ children }: { children: ReactNode }) {
  const { t } = useTranslation('deadlock');
  const path = useLocation({ select: (l) => l.pathname.replace(/\/+$/, '') });
  return (
    <AppShell appClassName="dl-app">
      <div className="app-page dl-page" style={FRAME_VARS}>
        <a className="dl-skip" href="#main-content">
          {t('skip', { defaultValue: 'Skip to content' })}
        </a>
        <header className="dl-header">
          <div className="dl-wrap dl-header__row">
            <Link
              to="/deadlock"
              className="dl-mark"
              aria-label={t('home-label-rmhlock', { defaultValue: 'RMHLOCK, the stack' })}
            >
              <span className="dl-mark__name">{t('wordmark', { defaultValue: 'RMHLOCK' })}</span>
            </Link>
            <nav className="dl-nav" aria-label={t('nav-label', { defaultValue: 'Tracker' })}>
              {/* Exact: the router otherwise marks /deadlock current on every page under it. */}
              <Link
                to="/deadlock"
                activeOptions={{ exact: true }}
                aria-current={path === '/deadlock' ? 'page' : undefined}
              >
                {t('nav-stack', { defaultValue: 'The Stack' })}
              </Link>
              <Link to="/deadlock/stack" aria-current={path === '/deadlock/stack' ? 'page' : undefined}>
                {t('nav-members', { defaultValue: 'Members' })}
              </Link>
            </nav>
            <div className="dl-header__end">
              <LookupBox />
            </div>
          </div>
        </header>
        <main id="main-content" className="dl-wrap dl-main">
          {children}
        </main>
        <footer className="dl-footer">
          <div className="dl-wrap">
            <p>
              {t('footer-data', {
                defaultValue:
                  'Match data from the community Deadlock API, read every 15 minutes and kept by RMH Studios.',
              })}{' '}
              <a href="https://deadlock-api.com" rel="noopener noreferrer" target="_blank">
                deadlock-api.com
              </a>
            </p>
            <p>
              {t('footer-valve', {
                defaultValue:
                  'Deadlock and its heroes, ranks and items belong to Valve. RMH Studios is not affiliated with Valve.',
              })}
            </p>
          </div>
        </footer>
      </div>
    </AppShell>
  );
}
