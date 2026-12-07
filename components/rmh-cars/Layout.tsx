/**
 * The Royal Mews shell: scopes the system under `.rmhc-root` (dark lacquer only,
 * whatever the site's edition), and renders the gilt gradients, the nav, the
 * coach-door wipe, the page and the footer. `children` stands in for the page
 * when the layout route's error or not-found page renders.
 */
import type { ReactNode } from 'react';
import { Outlet } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { GiltDefs } from './ornament';
import { Footer, Nav, PageWipe } from './shared';

export default function RmhCarsLayout({ children }: { children?: ReactNode }) {
  const { t } = useTranslation('c-rmh-cars');
  return (
    <div className="rmhc-root">
      <GiltDefs />
      <a className="rmhc-skip" href="#rmhc-main">
        {t('skip-to-content', { defaultValue: 'Skip to content' })}
      </a>
      <Nav />
      <PageWipe />
      <main id="rmhc-main">{children ?? <Outlet />}</main>
      <Footer />
    </div>
  );
}
