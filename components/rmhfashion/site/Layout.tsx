/**
 * RMH Fashion layout shell: scopes the microsite under `.rmhf-root` (its own light "Versailles atelier" palette;
 * it ignores the site's Day and Night editions) and renders the nav, the route-change curtain, the page and the
 * footer. `children` stands in for the page when the route's error or not-found page renders.
 */
import type { ReactNode } from 'react';
import { Outlet } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Footer, Nav, PageWipe } from './shared';
import { OrnamentDefs } from './ornament';

export default function RmhFashionLayout({ children }: { children?: ReactNode }) {
  const { t } = useTranslation('c-rmhfashion');
  return (
    <div className="rmhf-root">
      <OrnamentDefs />
      <a className="fskip" href="#main">
        {t('skip', { defaultValue: 'Skip to content' })}
      </a>
      <Nav />
      <PageWipe />
      <main id="main">{children ?? <Outlet />}</main>
      <Footer />
    </div>
  );
}
