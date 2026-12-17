/**
 * RMH Research layout: the microsite's chrome around every page. Scopes the design system under `.rr`, writes the
 * page's key and its kind on it (`data-rr-page`, `data-rr-kind`: object, concept, function or none, page-keys.ts),
 * and renders the skip link, the running head, the page, the colophon and the phone dock slot. Home is a full-screen
 * room (silo/SiloHome.tsx) and draws neither the head nor the colophon: its own sheets lead to every section, to
 * Sources and to Credits. The three pages that
 * still wear the old folio sheet are wrapped in `.rmhr-root`, the scope `legacy.css` is written for.
 * `children` stands in for the page when the route's error or not-found page renders.
 *
 * The chrome is drawn once. An unknown address under /rmh-research renders the not-found page in this layout's own
 * Outlet, and the route still wraps it in a layout for the cases where this one is not mounted (a failed load that
 * replaced it). A layout inside a layout therefore renders only its page, and the outer one marks itself `status`.
 */
import { createContext, useContext, useEffect, useRef, type ReactNode } from 'react';
import { Outlet, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Bar, DockHost, Foot } from './chrome';
import { ColophonProvider } from './colophon';
import { KIND_OF, LEGACY_KEYS, pageKeyFor } from './page-keys';
import { BrowserKeepsSync } from './SaveControl';

/** True inside a layout, so a status page wrapped in a second layout does not draw a second head and colophon. */
const InsideLayout = createContext(false);

export default function RmhResearchLayout({ children }: { children?: ReactNode }) {
  const nested = useContext(InsideLayout);
  return nested ? <>{children ?? <Outlet />}</> : <Chrome>{children}</Chrome>;
}

function Chrome({ children }: { children?: ReactNode }) {
  const { t } = useTranslation('c-rmh-research');
  const leaf = useRouterState({
    select: (s) =>
      // an unknown address (the router marks the parent `_notFound`) or a failed match shows a status page here
      s.matches.some((m) => m._notFound || m.status === 'notFound' || m.status === 'error')
        ? 'status'
        : pageKeyFor(s.matches.at(-1)?.routeId),
  });
  const key = children ? 'status' : leaf;
  const page = children ?? <Outlet />;
  // Home fills the screen itself; every other page sits between the running head and the colophon.
  const bare = key === 'home';
  const rootRef = useRef<HTMLDivElement>(null);
  // The scripted effects (the reading stroke's ticks, the judgement in the head, the loupe), loaded after the page
  // so they stay off the critical path. They delegate on the document and watch the page for route changes.
  useEffect(() => {
    let off: (() => void) | undefined;
    let gone = false;
    void import('./effects').then(({ installEffects }) => {
      if (!gone && rootRef.current) off = installEffects(rootRef.current);
    });
    return () => {
      gone = true;
      off?.();
    };
  }, []);
  return (
    <div ref={rootRef} className="rr" data-rr-page={key} data-rr-kind={KIND_OF[key]}>
      <InsideLayout.Provider value>
        <ColophonProvider>
          <DockHost>
            <a className="rr-skip" href="#main">
              {t('skip-to-content', { defaultValue: 'Skip to content' })}
            </a>
            {bare ? null : <Bar page={key} />}
            <main id="main" className="rr-main" tabIndex={-1}>
              {LEGACY_KEYS.has(key) ? (
                <div className="rmhr-root" data-rmhr-page={key}>
                  {page}
                </div>
              ) : (
                page
              )}
            </main>
            {bare ? null : <Foot />}
            {/* Papers kept in this browser go into the library on sign-in (SaveControl.tsx). */}
            <BrowserKeepsSync />
          </DockHost>
        </ColophonProvider>
      </InsideLayout.Provider>
    </div>
  );
}
