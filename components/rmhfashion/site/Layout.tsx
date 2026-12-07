/**
 * RMH Fashion layout shell: scopes the microsite under `.rmhf-root`, writes the page's scene (`data-scene`, read
 * from the leaf route so it is in server HTML and there is no flash) and renders the woven-label nav, the route
 * stitch, the page and the care-label footer. `children` stands in for the page when the route's error or
 * not-found page renders.
 *
 * Scenes: each redesigned page has its own palette group in fashion-house.css. Pages of a later chunk are
 * `legacy` and keep their old silk-and-gilt body under the new frame.
 */
import type { ReactNode } from 'react';
import { Outlet, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Footer, Nav, RouteStitch } from './shared';
import { OrnamentDefs } from './ornament';
import { FashionErrorPage, FashionNotFoundPage } from './StatusPage';

const ALBUMS: Record<string, string> = {
  'galerie-des-glaces': 'album-glaces',
  'petit-trianon': 'album-trianon',
  'fetes-de-nuit': 'album-nuit',
  orangerie: 'album-orangerie',
};

/** The scene a pathname is dressed in. Unknown collection ids fall to the status scene (the route 404s them). */
export function sceneFor(pathname: string): string {
  const path = pathname.replace(/\/+$/, '') || '/';
  if (path === '/rmh-fashion') return 'index';
  if (path === '/rmh-fashion/collections') return 'plan';
  if (path === '/rmh-fashion/maison') return 'maison';
  const album = /^\/rmh-fashion\/collections\/([^/]+)$/.exec(path);
  if (album) return ALBUMS[album[1]!] ?? 'status';
  return 'legacy';
}

export default function RmhFashionLayout({ children }: { children?: ReactNode }) {
  const { t } = useTranslation('c-rmhfashion');
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const scene = children ? 'status' : sceneFor(pathname);
  return (
    <div className="rmhf-root" data-scene={scene}>
      <OrnamentDefs />
      <a className="fskip" href="#main">
        {t('skip', { defaultValue: 'Skip to content' })}
      </a>
      <Nav />
      <RouteStitch />
      <main id="main">{children ?? <Outlet />}</main>
      <Footer />
    </div>
  );
}

/** The route's error and not-found components: the same shell around the status page (lazy-loaded by the route). */
export function FashionErrorRoute({ error, reset }: { error: unknown; reset: () => void }) {
  return (
    <RmhFashionLayout>
      <FashionErrorPage error={error} reset={reset} />
    </RmhFashionLayout>
  );
}

/**
 * An unmatched child renders inside the layout's own `<Outlet/>`, so the shell (nav, footer) is already there: this
 * adds only the status scene around the page, not a second shell.
 */
export function FashionNotFoundRoute() {
  return (
    <div className="rmhf-root fx-status-scene" data-scene="status">
      <FashionNotFoundPage />
    </div>
  );
}
