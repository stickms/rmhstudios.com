/**
 * RMH Research layout shell: the institution's chrome around pages that are
 * each their own room. Scopes the system under `.rmhr-root`, writes the
 * page's key on it (`data-rmhr-page`, see page-keys.ts) so the page's sheet
 * can define its palette as one scoped variable group, and renders the skip
 * link, the bar, the page and the footer. `children` stands in for the page
 * when the route's error or not-found page renders.
 *
 * The entrance reveals of the pages not yet redesigned (`data-rv`,
 * motion/reveals.ts) are wired here once, on `main`, and re-wired on each
 * route change.
 */
import type { ReactNode } from 'react';
import { Outlet, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { pageKeyFor } from './page-keys';
import { useReveals } from './motion/reveals';
import { Footer, Nav } from './shared';

export default function RmhResearchLayout({ children }: { children?: ReactNode }) {
  const { t } = useTranslation('c-rmh-research');
  const main = useReveals<HTMLElement>();
  const leaf = useRouterState({
    select: (s) => {
      const match = s.matches.at(-1);
      const params = match?.params as { section?: string } | undefined;
      return pageKeyFor(match?.routeId, params?.section);
    },
  });
  const key = children ? 'status' : leaf;
  return (
    <div className="rmhr-root" data-rmhr-page={key}>
      <a className="skip-link" href="#main">
        {t('skip-to-content', { defaultValue: 'Skip to content' })}
      </a>
      <Nav />
      <main id="main" ref={main}>
        {children ?? <Outlet />}
      </main>
      <Footer />
    </div>
  );
}
