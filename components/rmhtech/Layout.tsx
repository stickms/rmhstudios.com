/**
 * Adaptive Intelligence layout. The brand thread only: the skip link, the 56px aluminium bar, the keynote band under every
 * page but the index (keynote/PageBand), the leather footer. Everything inside `<main>` is the page's own figure (each page wraps itself in `AiPage` and names its
 * ground). `children` stands in for the page when the
 * route's error or not-found page renders.
 */
import type { ReactNode } from 'react';
import { Outlet, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Bar, Footer } from './Shell';
import { PageBand } from './keynote/PageBand';
import { pageFor } from './registry';

export default function AiLayout({ children }: { children?: ReactNode }) {
  const { t } = useTranslation('c-rmhtech');
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  // The page's ground, from the route, on the root: shell.css and rmhtech.css colour the bar, the root and the document
  // from this attribute. It used to be a `:has(.ai-page[data-ground])` rule, which made every DOM write on the page
  // re-match it (about 8ms of style work per readout update, measured).
  const ground = children ? 'paper' : (pageFor(pathname)?.page.ground ?? 'paper');
  return (
    <div className="tmc-root" data-ai-ground={ground}>
      <a className="ai-skip" href="#main">
        {t('skip-to-content', { defaultValue: 'Skip to content' })}
      </a>
      <Bar />
      <main id="main">
        {children ?? <Outlet />}
        {children ? null : <PageBand />}
      </main>
      <Footer />
    </div>
  );
}
