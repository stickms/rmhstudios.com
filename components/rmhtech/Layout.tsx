/**
 * Adaptive Intelligence layout shell. Scopes the microsite under `.tmc-root`
 * ("Theatrum Machinae Cerebri": black lacquer, verdigris, brass gears, Jacquard
 * cards and ink-drawn neurons) and renders its own nav, the page, its own footer
 * and the route-change bloom. Nothing of the main site's shell is used.
 * `children` stands in for the page when the route's error or not-found page renders.
 */
import type { ReactNode } from 'react';
import { Outlet } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Footer, Nav, PageBloom } from './shared';

export default function AiLayout({ children }: { children?: ReactNode }) {
  const { t } = useTranslation('c-rmhtech');
  return (
    <div className="tmc-root">
      <a className="k-skip" href="#main">
        {t('skip-to-content', { defaultValue: 'Skip to content' })}
      </a>
      <Nav />
      <PageBloom />
      <main id="main">{children ?? <Outlet />}</main>
      <Footer />
    </div>
  );
}
