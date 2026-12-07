/**
 * RMH Deeplink's shell: the chrome (`Chrome.tsx`) around one page. Each page is its own room: the layout writes the
 * leaf route's key on `.dl-root` (`data-dl-page`) and the page's sheet binds its palette and type to it. `children` is the page (the route's `<Outlet />`, or its
 * error or not-found page, which also pass `status` for the 404 palette).
 */
import type { ReactNode } from 'react';
import { Outlet, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Footer, Nav } from './Chrome';

/** Leaf route id to page key: each page has its own palette. Anything else is an error or not-found page. */
const PAGE_KEYS: Readonly<Record<string, string>> = {
  '/deeplink/': 'index',
  '/deeplink/bibliography': 'bib',
  '/deeplink/glossary': 'gloss',
  '/deeplink/charter': 'charter',
  '/deeplink/atlas/': 'atlas',
  '/deeplink/atlas/$region': 'region',
  '/deeplink/capabilities/': 'caps',
  '/deeplink/capabilities/$id': 'cap',
  '/deeplink/co-scientist': 'cosci',
  '/deeplink/instrument': 'instrument',
  '/deeplink/methods': 'methods',
  '/deeplink/ethics': 'ethics',
  '/deeplink/open-problems': 'open',
};

const LAPIS_PAGES: ReadonlySet<string> = new Set(['index', 'atlas', 'region', 'bib', 'gloss', 'charter', 'status', 'caps', 'cap', 'cosci', 'instrument', 'methods', 'ethics', 'open']);
/** Lapis-0, no bloom: the Atlas sky and the 404. */
const DEEP_PAGES: ReadonlySet<string> = new Set(['atlas', 'status']);

export default function DeeplinkLayout({ children, status = false }: { children?: ReactNode; status?: boolean }) {
  const { t } = useTranslation('c-deeplink');
  const leaf = useRouterState({ select: (s) => s.matches.at(-1)?.routeId });
  const key = status ? 'status' : (PAGE_KEYS[leaf ?? ''] ?? 'status');
  // The pages of the first chunk, and the error pages, are on the lapis scheme; the rest bind their own palettes for now.
  const lapis = LAPIS_PAGES.has(key);
  return (
    <div className="dl-root" data-dl-page={key} data-dl-scheme={lapis ? 'lapis' : 'legacy'} data-dl-ground={DEEP_PAGES.has(key) ? 'deep' : undefined}>
      <a className="dl-skip" href="#main">
        {t('skip', { defaultValue: 'Skip to content' })}
      </a>
      <Nav />
      <main id="main">{children ?? <Outlet />}</main>
      <Footer />
    </div>
  );
}
