/**
 * RMH Capital's layout. Scopes the whole system under `.rmhc-root` (its own tokens, one family, one scheme; it
 * ignores the main site's Day and Night editions and uses none of its UI): the skip link first, the top bar, and
 * the page. Every page renders its own `<Tape>`, which holds the sideways scroller, the footer and the axis rail.
 * `children` stands in for the page when the route's error or not-found page renders. The router renders a
 * not-found page for an unknown child address inside this layout's own outlet, so a layout already inside one
 * renders only its page: never a second top bar.
 */
import { createContext, useContext } from 'react';
import type { ReactNode } from 'react';
import { Outlet } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { TopBar } from './chrome/TopBar';

const InLayout = createContext(false);

export default function RmhCapitalLayout({ children }: { children?: ReactNode }) {
  const nested = useContext(InLayout);
  const { t } = useTranslation('c-rmh-capital');
  if (nested) return <>{children ?? <Outlet />}</>;
  return (
    <InLayout.Provider value>
      <div className="rmhc-root">
        <a className="rc-skip" href="#main">
          {t('skip-to-content', { defaultValue: 'Skip to content' })}
        </a>
        <TopBar />
        <main id="main">{children ?? <Outlet />}</main>
      </div>
    </InLayout.Provider>
  );
}
