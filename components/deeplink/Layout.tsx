/**
 * RMH Deeplink's shell: the chrome (`Chrome.tsx`) around one page. Each page is its own room: the layout writes the
 * leaf route's key on `.dl-root` (`data-dl-page`) and the page's sheet binds its palette and type to it. Pages that have
 * not been redesigned yet carry `data-dl-legacy` and keep `legacy.css`. `children` stands in for the page when the
 * route's error or not-found page renders.
 */
import type { ReactNode } from 'react';
import { Outlet, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Footer, Nav } from './Chrome';

/** Leaf route id to page key, for the pages that have their own palette. Anything else is legacy. */
const PAGE_KEYS: Readonly<Record<string, string>> = {
  '/deeplink/': 'index',
  '/deeplink/bibliography': 'bib',
  '/deeplink/glossary': 'gloss',
  '/deeplink/charter': 'charter',
};

export default function DeeplinkLayout({ children }: { children?: ReactNode }) {
  const { t } = useTranslation('c-deeplink');
  const leaf = useRouterState({ select: (s) => s.matches.at(-1)?.routeId });
  const key = children ? 'status' : (PAGE_KEYS[leaf ?? ''] ?? 'legacy');
  return (
    <div className="dl-root" data-dl-page={key} data-dl-legacy={key === 'legacy' ? '' : undefined}>
      <a className="dl-skip" href="#main">
        {t('skip', { defaultValue: 'Skip to content' })}
      </a>
      <Nav />
      <main id="main">{children ?? <Outlet />}</main>
      <Footer />
    </div>
  );
}
