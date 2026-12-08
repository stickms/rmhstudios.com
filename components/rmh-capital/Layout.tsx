/**
 * RMH Capital's layout. Scopes the whole system under `.rmhc-root` (its own tokens, one family, one scheme; it
 * ignores the main site's Day and Night editions and uses none of its UI): the skip link first, the top bar, and
 * the page. Every page renders its own `<Tape>`, which holds the sideways scroller, the footer and the axis rail.
 * `children` stands in for the page when the route's error or not-found page renders. The router renders a
 * not-found page for an unknown child address inside this layout's own outlet, so a layout already inside one
 * renders only its page: never a second top bar.
 *
 * The journey (Journey.tsx) is rendered here, not by its routes: whenever the matched route is one of its four
 * addresses (journey/paths.ts) the layout renders `<Journey>` in the same place, and those routes render nothing.
 * Moving between the four addresses (the address following the tape, a link's travel, Back and Forward) therefore
 * never remounts it. Every other page comes through the `<Outlet>` as before.
 */
import { createContext, useContext } from 'react';
import type { ReactNode } from 'react';
import { Outlet, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { TopBar } from './chrome/TopBar';
import { GlassFilters } from './glass/GlassFilters';
import { InkProvider } from './ink/InkProvider';
import Journey from './Journey';
import { journeyChapterOf, journeyChapterOfRoute } from './journey/paths';

const InLayout = createContext(false);

export default function RmhCapitalLayout({ children }: { children?: ReactNode }) {
  const nested = useContext(InLayout);
  const { t } = useTranslation('c-rmh-capital');
  // The matched leaf route decides (it changes when the new page is ready, not when the address does, so a link
  // from the journey to a deal keeps the journey on screen until the deal page can replace it).
  const chapter = useRouterState({
    select: (s) => {
      const matches = (s as { matches?: { routeId: string }[] }).matches;
      return matches?.length
        ? journeyChapterOfRoute(matches[matches.length - 1]!.routeId)
        : journeyChapterOf(s.location.pathname);
    },
  });
  if (nested) return <>{children ?? <Outlet />}</>;
  return (
    <InLayout.Provider value>
      <div className="rmhc-root">
        <a className="rc-skip" href="#main">
          {t('skip-to-content', { defaultValue: 'Skip to content' })}
        </a>
        <TopBar />
        <main id="main">
          {children ?? (
            <>
              {chapter ? <Journey chapter={chapter} /> : null}
              <Outlet />
            </>
          )}
        </main>
        <GlassFilters />
        <InkProvider />
      </div>
    </InLayout.Provider>
  );
}
