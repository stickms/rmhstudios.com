/**
 * RMH Capital layout — the Palazzo. Scopes the whole system under `.rmhc-root`
 * (its own palette, type and ornament; it ignores the main site's Day and
 * Night editions and uses none of its UI), and renders the shared ornament
 * defs, the nav and menu, the route-change curtain, the page and the footer.
 * `children` stands in for the page when the route's error or not-found page renders.
 */
import type { ReactNode } from 'react';
import { Outlet } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { CapitalDefs } from './ornament';
import { Curtain, Footer, Nav } from './shared';

export default function RmhCapitalLayout({ children }: { children?: ReactNode }) {
  const { t } = useTranslation('c-rmh-capital');
  return (
    <div className="rmhc-root">
      <CapitalDefs />
      <a className="skip-link" href="#main">
        {t('skip-to-content', { defaultValue: 'Skip to content' })}
      </a>
      <Nav />
      <Curtain />
      <main id="main">{children ?? <Outlet />}</main>
      <Footer />
    </div>
  );
}
