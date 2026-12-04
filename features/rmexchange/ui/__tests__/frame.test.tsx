// @vitest-environment node
/**
 * The server-drawn first paint: `/rmexchange`'s layout route renders, on the server, the shell and the page over a
 * store that never starts (`RmExchangeLayout live={false}`), so the chrome is there with every data cell loading. It
 * used to be a blank `h-dvh` div. Rendered to markup with no DOM, as the server does, through the route modules' own
 * components.
 */
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import {
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
  Outlet,
  RouterProvider,
  type AnyRoute,
} from '@tanstack/react-router';
import { ConfirmProvider } from '@/components/ui/confirm-dialog';
import { Route as LayoutRoute } from '../../../../app/routes/rmexchange/route';
import { Route as TradeRoute } from '../../../../app/routes/rmexchange/index';
import { Route as LeaderboardRoute } from '../../../../app/routes/rmexchange/leaderboard';
import { Route as StreetRoute } from '../../../../app/routes/rmexchange/street';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: Record<string, unknown>) =>
      String(o?.defaultValue ?? _k).replace(/\{\{(\w+)\}\}/g, (_, n: string) => String(o?.[n] ?? '')),
    i18n: { language: 'en' },
  }),
}));

const PAGES: [string, AnyRoute][] = [
  ['/rmexchange', TradeRoute as unknown as AnyRoute],
  ['/rmexchange/leaderboard', LeaderboardRoute as unknown as AnyRoute],
  ['/rmexchange/street', StreetRoute as unknown as AnyRoute],
];

async function serverRender(path: string) {
  const root = createRootRoute({ component: Outlet });
  const layout = createRoute({
    getParentRoute: () => root,
    path: '/rmexchange',
    component: (LayoutRoute as unknown as AnyRoute).options.component,
  });
  const children = PAGES.map(([p, route]) =>
    createRoute({
      getParentRoute: () => layout,
      path: p === '/rmexchange' ? '/' : p.slice('/rmexchange/'.length),
      component: route.options.component,
    }),
  );
  const history = createMemoryHistory({ initialEntries: [path] });
  const router = createRouter({ routeTree: root.addChildren([layout.addChildren(children)]), history });
  await router.load();
  return renderToString(
    <ConfirmProvider>
      <RouterProvider router={router} />
    </ConfirmProvider>,
  );
}

describe('RMexcHange first paint', () => {
  it('draws the trading screen chrome: wordmark, page tabs, symbol picker, column heads and the ticket', async () => {
    const html = await serverRender('/rmexchange');
    expect(html).toContain('RMexcHange');
    for (const tab of ['Trade', 'Leaderboard', 'Street', 'Account', 'API']) expect(html).toContain(`>${tab}<`);
    expect(html).toContain('PEAR · ');
    expect(html).toContain('Watchlist');
    expect(html).toContain('Spread');
    expect(html).toContain('data-rmx-ticket');
  });

  it('emits both trade layouts and lets CSS pick one at the app breakpoint', async () => {
    const html = await serverRender('/rmexchange');
    expect(html).toContain('hidden min-h-0 flex-1 flex-col xl:flex');
    expect(html).toContain('xl:hidden');
    expect(html).toContain('min-h-dvh xl:h-dvh');
  });

  it('is a loading state, never an empty one', async () => {
    const html = await serverRender('/rmexchange');
    expect(html).toContain('aria-busy="true"');
    expect(html).toContain('Loading the exchange…');
    expect(html).toContain('data-slot="skeleton"');
    expect(html).not.toContain('No positions yet');
    expect(html).not.toContain('No news yet');
  });

  it.each(['/rmexchange/leaderboard', '/rmexchange/street'])(
    '%s draws its title and table head over skeleton rows',
    async (path) => {
      const html = await serverRender(path);
      expect(html).toContain('<h1');
      expect(html).toContain('<thead');
      expect(html).toContain('data-slot="skeleton"');
      expect(html).toContain('Loading the exchange…');
    },
  );
});
