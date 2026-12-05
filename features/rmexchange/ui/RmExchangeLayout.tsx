/**
 * RMexcHange's shell, around every `/rmexchange/*` page: the exchange store (so moving between pages keeps the
 * stream and its state), the top nav, and the offline state. Full-screen, outside the site shell. The pages
 * (trade, leaderboard, street, account, API) are child routes, each code-split, rendered as `children`.
 */
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Link, useLocation } from '@tanstack/react-router';
import { EmptyState } from '@/components/ui/empty-state';
import { Tabs } from '@/components/ui/tabs';
import { useMediaQuery } from '@/hooks/useMediaQuery';
import { ExchangeProvider, useExchange, useExchangeLive } from './context';

/** The pages, in nav order. `/rmexchange` itself is the trading screen. */
export const RMX_PAGES = ['/rmexchange', '/rmexchange/leaderboard', '/rmexchange/street', '/rmexchange/account', '/rmexchange/api'] as const;
export type RmxPage = (typeof RMX_PAGES)[number];

/** The nav item a path belongs to (a trailing slash is the same page). */
export function rmxPageOf(pathname: string): RmxPage {
  const path = pathname.replace(/\/+$/, '') || '/';
  return RMX_PAGES.find((p) => p === path) ?? '/rmexchange';
}

/** The page ships before the engine runs: a 503 or a dead stream shows this instead of empty panels. */
export function ExchangeOffline() {
  const { t } = useTranslation('rmexchange');
  return (
    <div role="status" className="flex flex-1 items-center justify-center px-3 py-16">
      <EmptyState
        title={t('offline.title', { defaultValue: 'Exchange offline — opening soon' })}
        description={t('offline.body', {
          defaultValue: 'The markets are not trading yet. This page reconnects by itself when the exchange opens.',
        })}
      />
    </div>
  );
}

function Shell({ children }: { children: ReactNode }) {
  const { t } = useTranslation('rmexchange');
  const page = rmxPageOf(useLocation({ select: (l) => l.pathname }));
  const desktop = useMediaQuery('(min-width: 1280px)');
  // The API page is documentation and stays readable while the exchange is down.
  const offline = useExchange((s) => s.status === 'offline') && page !== '/rmexchange/api';
  const trade = page === '/rmexchange';
  // The server-drawn frame does not know the width: the trading screen takes the viewport's height from 1280px up.
  const frame = !useExchangeLive();
  const height = trade && frame ? 'min-h-dvh xl:h-dvh' : desktop && trade && !offline ? 'h-dvh' : 'min-h-dvh';
  return (
    <div className={`flex flex-col overflow-x-clip bg-site-bg text-site-text ${height}`}>
      <div className="surface-chrome flex flex-wrap items-center gap-x-6 gap-y-1 border-b border-site-border px-3 pt-[env(safe-area-inset-top)]">
        <span className="t-heading py-2">RMexcHange</span>
        <Tabs
          sheet={false}
          size="sm"
          aria-label={t('nav.label', { defaultValue: 'RMexcHange views' })}
          value={page}
          tabs={[
            { id: '/rmexchange', label: t('nav.trade', { defaultValue: 'Trade' }) },
            { id: '/rmexchange/leaderboard', label: t('nav.leaderboard', { defaultValue: 'Leaderboard' }) },
            { id: '/rmexchange/street', label: t('nav.street', { defaultValue: 'Street' }) },
            { id: '/rmexchange/account', label: t('nav.account', { defaultValue: 'Account' }) },
            { id: '/rmexchange/api', label: t('nav.api', { defaultValue: 'API' }) },
          ]}
          renderTab={(tab, props) => (
            // A bare <Link> wearing Tabs' own tab class (its 44px touch floor included). `exact`: a Link marks itself
            // aria-current when its route is active, and /rmexchange is active under every page.
            <Link
              to={tab.id}
              activeOptions={{ exact: true }}
              id={props.id}
              aria-current={props['aria-current']}
              className={props.className}
            >
              {props.children}
            </Link>
          )}
        />
      </div>
      <main id="main" aria-busy={frame || undefined} className="flex min-h-0 flex-1 flex-col">
        {frame && (
          <span role="status" className="sr-only">
            {t('frame.loading', { defaultValue: 'Loading the exchange…' })}
          </span>
        )}
        {offline ? <ExchangeOffline /> : children}
      </main>
    </div>
  );
}

/**
 * `live={false}` is the server-drawn first paint, shown until the app hydrates: the same shell and page over a store
 * that never starts, so every data cell is its loading skeleton. The live layout then mounts over it with the same
 * cells still loading, so nothing moves.
 */
export default function RmExchangeLayout({ children, live = true }: { children: ReactNode; live?: boolean }) {
  return (
    <ExchangeProvider live={live}>
      <Shell>{children}</Shell>
    </ExchangeProvider>
  );
}
