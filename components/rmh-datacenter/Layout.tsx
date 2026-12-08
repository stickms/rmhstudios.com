/**
 * RMH Datacenter layout shell. It renders the bar, the route-change line, the page and the footer, and sets
 * `data-dcp="<page>"` on the root from the leaf route, so the page's own scoped palette (`--dcp-*`, pages/<page>.css)
 * is in force from the first server-rendered byte: no flash, no class swap after hydration. `children` stands in for
 * the page when the route's error or not-found page renders, and those keep the neutral chrome ground.
 */
import { createContext, useContext, useRef } from 'react';
import type { ReactNode } from 'react';
import { Outlet, useMatches } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Footer, Nav, RouteLine, useLightOnView } from './chrome';

/** Each page's route id and the palette it sets (`data-dcp`, pages/<page>.css). */
const PAGE_OF_ROUTE: Record<string, string> = {
  '/rmh-datacenter/': 'index',
  '/rmh-datacenter/facilities/': 'facilities',
  '/rmh-datacenter/facilities/$campus': 'campus',
  '/rmh-datacenter/power': 'power',
  '/rmh-datacenter/sla': 'sla',
  '/rmh-datacenter/network': 'network',
  '/rmh-datacenter/platform': 'platform',
  '/rmh-datacenter/sustainability': 'sustainability',
  '/rmh-datacenter/cooling': 'cooling',
  '/rmh-datacenter/tour': 'tour',
  '/rmh-datacenter/contact': 'contact',
};

/** True inside a rendered layout: an unmatched address renders the not-found page within the layout's own outlet. */
const InsideLayout = createContext(false);

export default function RmhDatacenterLayout({ children }: { children?: ReactNode }) {
  const { t } = useTranslation('c-rmh-datacenter');
  const inside = useContext(InsideLayout);
  const leaf = useMatches({ select: (ms) => ms[ms.length - 1]?.routeId ?? '' });
  const rootRef = useRef<HTMLDivElement>(null);
  useLightOnView(rootRef, leaf);
  const page = children ? 'chrome' : (PAGE_OF_ROUTE[leaf] ?? 'chrome');
  if (inside) return <>{children}</>;
  return (
    <InsideLayout.Provider value>
      <div className="rmhdc-root" data-dcp={page} ref={rootRef}>
        <a className="dcb-skip" href="#main">
          {t('skip-to-content', { defaultValue: 'Skip to content' })}
        </a>
        <Nav />
        <RouteLine />
        <main id="main">{children ?? <Outlet />}</main>
        <Footer />
      </div>
    </InsideLayout.Provider>
  );
}
