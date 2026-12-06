/**
 * RMH Datacenter layout shell — scopes the Cathedral of compute under `.rmhdc-root` (one dark scheme; it ignores the
 * main site's Day and Night editions) and renders the bar, the route-change wipe, the page and the footer. `children`
 * stands in for the page when the route's error or not-found page renders.
 */
import type { ReactNode } from 'react';
import { Outlet } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Footer, Nav, PageWipe } from './shared';

export default function RmhDatacenterLayout({ children }: { children?: ReactNode }) {
  const { t } = useTranslation('c-rmh-datacenter');
  return (
    <div className="rmhdc-root">
      <a className="dc-skip" href="#main">
        {t('skip-to-content', { defaultValue: 'Skip to content' })}
      </a>
      <Nav />
      <PageWipe />
      <main id="main">{children ?? <Outlet />}</main>
      <Footer />
    </div>
  );
}
