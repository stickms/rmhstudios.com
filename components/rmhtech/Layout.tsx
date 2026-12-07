/**
 * Adaptive Intelligence layout. The brand thread only: the skip link, the 56px ink bar, the route wipe and the footer
 * colophon. Everything inside `<main>` is the page's own (each page wraps itself in `AiPage` with its own palette).
 * `.tmc-root` still scopes the stylesheet the pages not yet redrawn read. `children` stands in for the page when the
 * route's error or not-found page renders.
 */
import type { ReactNode } from 'react';
import { Outlet } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Bar, Footer, RouteWipe } from './Shell';

export default function AiLayout({ children }: { children?: ReactNode }) {
  const { t } = useTranslation('c-rmhtech');
  return (
    <div className="tmc-root">
      <a className="ai-skip" href="#main">
        {t('skip-to-content', { defaultValue: 'Skip to content' })}
      </a>
      <Bar />
      <RouteWipe />
      <main id="main">{children ?? <Outlet />}</main>
      <Footer />
    </div>
  );
}
