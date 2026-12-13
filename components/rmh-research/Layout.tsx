/**
 * RMH Research layout: the bench's chrome around every page. Scopes the design system under `.rr`, writes the page's
 * key on it (`data-rr-page`, page-keys.ts), and renders the skip link, the bar, the page and the footer. The three
 * pages that still wear the old folio sheet are wrapped in `.rmhr-root`, the scope `legacy.css` is written for.
 * `children` stands in for the page when the route's error or not-found page renders.
 */
import type { ReactNode } from 'react';
import { Outlet, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Bar, Foot } from './chrome';
import { LEGACY_KEYS, pageKeyFor } from './page-keys';

export default function RmhResearchLayout({ children }: { children?: ReactNode }) {
  const { t } = useTranslation('c-rmh-research');
  const leaf = useRouterState({ select: (s) => pageKeyFor(s.matches.at(-1)?.routeId) });
  const key = children ? 'status' : leaf;
  const page = children ?? <Outlet />;
  return (
    <div className="rr" data-rr-page={key}>
      <a className="rr-skip" href="#main">
        {t('skip-to-content', { defaultValue: 'Skip to content' })}
      </a>
      <Bar page={key} />
      <main id="main" className="rr-main" tabIndex={-1}>
        {LEGACY_KEYS.has(key) ? (
          <div className="rmhr-root" data-rmhr-page={key}>
            {page}
          </div>
        ) : (
          page
        )}
      </main>
      <Foot />
    </div>
  );
}
