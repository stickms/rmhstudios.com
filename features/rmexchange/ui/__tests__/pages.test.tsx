// @vitest-environment node
/**
 * RMexcHange's pages: `/rmexchange` (trade) and the leaderboard, street, account and API pages are child routes of
 * one layout that owns the exchange store. A memory router built from the route modules' own components renders
 * each deep link inside the shell, marks its nav tab, and walks back and forward. The suite is `node` (no DOM), so
 * markup is asserted through `renderToString`.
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
import { SIDEBAR_NAV } from '@/lib/sidebar-nav';
import { SERVICES } from '@/components/hubs/identities';
import { MENU_DESTINATIONS } from '@/components/hubs/menu-data';
import { ConfirmProvider } from '@/components/ui/confirm-dialog';
import RmExchangeLayout, { RMX_PAGES, rmxPageOf } from '../RmExchangeLayout';
import { Route as TradeRoute } from '../../../../app/routes/rmexchange/index';
import { Route as LeaderboardRoute } from '../../../../app/routes/rmexchange/leaderboard';
import { Route as StreetRoute } from '../../../../app/routes/rmexchange/street';
import { Route as AccountRoute } from '../../../../app/routes/rmexchange/account';
import { Route as ApiRoute } from '../../../../app/routes/rmexchange/api';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: Record<string, unknown>) =>
      String(o?.defaultValue ?? _k).replace(/\{\{(\w+)\}\}/g, (_, n: string) => String(o?.[n] ?? '')),
    i18n: { language: 'en' },
  }),
}));

// The provider reads `?symbol=` and the saved chart interval from the window on its first render.
vi.stubGlobal('window', { location: { search: '' }, localStorage: { getItem: () => null, setItem: () => undefined } });

const PAGES: [string, AnyRoute, string][] = [
  ['/rmexchange', TradeRoute as unknown as AnyRoute, 'Order book'],
  ['/rmexchange/leaderboard', LeaderboardRoute as unknown as AnyRoute, 'Leaderboard'],
  ['/rmexchange/street', StreetRoute as unknown as AnyRoute, 'Street'],
  ['/rmexchange/account', AccountRoute as unknown as AnyRoute, 'Account'],
  ['/rmexchange/api', ApiRoute as unknown as AnyRoute, 'API'],
];

function memoryRouter(path: string) {
  const root = createRootRoute({ component: Outlet });
  const layout = createRoute({
    getParentRoute: () => root,
    path: '/rmexchange',
    component: () => (
      <RmExchangeLayout>
        <Outlet />
      </RmExchangeLayout>
    ),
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
  return { router, history };
}

async function render(router: ReturnType<typeof memoryRouter>['router']) {
  await router.load();
  return renderToString(
    <ConfirmProvider>
      <RouterProvider router={router} />
    </ConfirmProvider>,
  );
}

/** The nav tab marked as the current page. */
const current = (html: string) => html.match(/<a[^>]*aria-current="page"[^>]*>(?:<[^>]+>)*([^<]+)/)?.[1];

describe('RMexcHange pages', () => {
  it.each(PAGES)('deep link %s renders its page in the shell with its tab current', async (path, _route, marker) => {
    const { router } = memoryRouter(path);
    const html = await render(router);
    expect(html).toContain('RMexcHange');
    expect(html).toContain(marker);
    expect(current(html)).toBe(path === '/rmexchange' ? 'Trade' : marker);
    // Every page links to every other.
    for (const p of RMX_PAGES) expect(html).toContain(`href="${p}"`);
  });

  it('walks back and forward between pages', async () => {
    const { router, history } = memoryRouter('/rmexchange');
    await router.load();
    // A server-side router does not push on navigate(); drive the history as the browser's buttons would.
    history.push('/rmexchange/leaderboard');
    history.push('/rmexchange/street');
    await router.load();
    expect(router.state.location.pathname).toBe('/rmexchange/street');
    history.back();
    await router.load();
    expect(router.state.location.pathname).toBe('/rmexchange/leaderboard');
    expect(current(await render(router))).toBe('Leaderboard');
    history.forward();
    await router.load();
    expect(router.state.location.pathname).toBe('/rmexchange/street');
  });

  it('gives each page its own title', () => {
    const titles = PAGES.map(([, route]) => {
      const head = route.options.head?.({} as never) as { meta?: { title?: string }[] } | undefined;
      return head?.meta?.find((m) => m.title)?.title;
    });
    expect(titles.every(Boolean)).toBe(true);
    expect(new Set(titles).size).toBe(PAGES.length);
  });

  it('maps a path to its nav item', () => {
    expect(rmxPageOf('/rmexchange/street/')).toBe('/rmexchange/street');
    expect(rmxPageOf('/rmexchange')).toBe('/rmexchange');
  });

  // Owner, 2026-12-15: "remove 'rmhexchange' out of the main sidebar and out of the globe, and keep it in services".
  it('is a listing on the Services hub, whose menu names its real pages, and not a place in the site nav', () => {
    expect(SIDEBAR_NAV.some((n) => 'href' in n && n.href.startsWith('/rmexchange'))).toBe(false);
    const listing = SERVICES.find((s) => s.href === '/rmexchange');
    expect(listing).toBeDefined();
    const menu = MENU_DESTINATIONS[listing!.chip];
    expect(menu.root).toBe('/rmexchange');
    for (const p of menu.pages) expect(RMX_PAGES as readonly string[]).toContain(p.href);
  });
});
