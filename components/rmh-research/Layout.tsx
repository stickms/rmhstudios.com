/**
 * RMH Research layout shell — the academy's own site. Scopes the system under
 * `.rmhr-root` (vellum and walnut, its own palette and faces; it ignores the
 * main site's editions and uses none of its chrome) and renders the skip link,
 * the bar, the route-change leaf, the page and the footer. `children` stands in
 * for the page when the route's error or not-found page renders.
 *
 * The entrance reveals of every page (`data-rv`, motion/reveals.ts) are wired
 * here once, on `main`, and re-wired on each route change.
 */
import type { ReactNode } from 'react';
import { Outlet } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useReveals } from './motion/reveals';
import { Footer, Nav, PageWipe } from './shared';

export default function RmhResearchLayout({ children }: { children?: ReactNode }) {
  const { t } = useTranslation('c-rmh-research');
  const main = useReveals<HTMLElement>();
  return (
    <div className="rmhr-root">
      <a className="skip-link" href="#main">
        {t('skip-to-content', { defaultValue: 'Skip to content' })}
      </a>
      <Nav />
      <PageWipe />
      <main id="main" ref={main}>
        {children ?? <Outlet />}
      </main>
      <Footer />
    </div>
  );
}
