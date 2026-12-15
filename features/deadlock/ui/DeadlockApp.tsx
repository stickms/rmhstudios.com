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

/** The tabs, in order. `exact` for a page that has others under its path; `also` for pages that belong to a tab. */
const NAV: readonly { to: NavPath; exact: boolean; also?: readonly string[] }[] = [
  { to: '/deadlock', exact: true },
  { to: '/deadlock/stack', exact: true },
  { to: '/deadlock/heroes', exact: false },
  { to: '/deadlock/items', exact: false },
  { to: '/deadlock/builds', exact: false, also: ['/deadlock/b'] },
  { to: '/deadlock/my-builds', exact: false, also: ['/deadlock/editor'] },
  { to: '/deadlock/ask', exact: false },
  { to: '/deadlock/leaderboard', exact: false },
  { to: '/deadlock/patches', exact: false },
];

type NavPath =
  | '/deadlock'
  | '/deadlock/stack'
  | '/deadlock/heroes'
  | '/deadlock/items'
  | '/deadlock/builds'
  | '/deadlock/my-builds'
  | '/deadlock/ask'
  | '/deadlock/leaderboard'
  | '/deadlock/patches';

const under = (path: string, base: string) => path === base || path.startsWith(`${base}/`);

export function DeadlockApp({ children }: { children: ReactNode }) {
  const { t } = useTranslation('deadlock');
  const path = useLocation({ select: (l) => l.pathname.replace(/\/+$/, '') });
  const labels: Record<NavPath, string> = {
    '/deadlock': t('nav-stack', { defaultValue: 'The Stack' }),
    '/deadlock/stack': t('nav-members', { defaultValue: 'Members' }),
    '/deadlock/heroes': t('nav-heroes', { defaultValue: 'Heroes' }),
    '/deadlock/items': t('nav-items', { defaultValue: 'Items' }),
    '/deadlock/builds': t('nav-builds', { defaultValue: 'Builds' }),
    '/deadlock/my-builds': t('nav-my-builds', { defaultValue: 'My builds' }),
    '/deadlock/ask': t('nav-ask', { defaultValue: 'Ask' }),
    '/deadlock/leaderboard': t('nav-leaderboard', { defaultValue: 'Leaderboard' }),
    '/deadlock/patches': t('nav-patches', { defaultValue: 'Patches' }),
  };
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
            <div className="dl-header__end">
              <LookupBox />
            </div>
          </div>
          <nav className="dl-wrap dl-nav" aria-label={t('nav-label', { defaultValue: 'Tracker' })}>
            {NAV.map((n) => {
              const current =
                (n.exact ? path === n.to : under(path, n.to)) || (n.also ?? []).some((a) => under(path, a));
              return (
                // Matched here, not by the router, which marks /deadlock current on every page under it.
                <Link key={n.to} to={n.to} activeOptions={{ exact: true }} aria-current={current ? 'page' : undefined}>
                  {labels[n.to]}
                </Link>
              );
            })}
          </nav>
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
