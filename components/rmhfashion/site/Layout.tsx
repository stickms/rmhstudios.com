/**
 * RMH Fashion layout shell: scopes the microsite under `.rmhf-root`, writes the page's scene (`data-scene`, read
 * from the leaf route so it is in server HTML and there is no flash) and renders the woven-label nav, the route
 * stitch, the page and the care-label footer. `children` stands in for the page when the route's error or
 * not-found page renders.
 *
 * Scenes are hooks, not palettes: the site has one scheme (fashion-house.css); a scene names the page for its own figures,
 * and an album scene carries its dye tint. An address that is no page falls to `status`.
 */
import type { ReactNode } from 'react';
import { Outlet, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Footer, Nav, RouteStitch } from './shared';
import { FashionPlateDefs } from './FashionPlate';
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
  if (path === '/rmh-fashion/lookbook') return 'lookbook';
  if (path === '/rmh-fashion/atelier') return 'atelier';
  if (path === '/rmh-fashion/appointments') return 'board';
  if (path === '/rmh-fashion/studio') return 'studio';
  const album = /^\/rmh-fashion\/collections\/([^/]+)$/.exec(path);
  if (album) return ALBUMS[album[1]!] ?? 'status';
  return 'status';
}

export default function RmhFashionLayout({ children }: { children?: ReactNode }) {
  const { t } = useTranslation('c-rmhfashion');
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const scene = children ? 'status' : sceneFor(pathname);
  return (
    <div className="rmhf-root" data-scene={scene}>
      <FashionPlateDefs />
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
