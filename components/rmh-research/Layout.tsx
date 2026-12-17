/**
 * RMH Research layout: one room, and every page a sheet of paper held in it. Scopes the design system under `.rr`,
 * writes the page's key and its kind on it (`data-rr-page`, `data-rr-kind`: object, concept, function or none,
 * page-keys.ts) with where the sheet is (`data-room-phase`, silo/RoomHost.tsx), and renders the skip link, the room's
 * slot, the sheet and the phone dock slot. The sheet (`.rr-paper`, room.css) carries its own head, corner and foot
 * (sheet-chrome.tsx): there is no bar and no footer. Home is the room itself (silo/SiloHome.tsx) and has no sheet.
 * The three pages that still wear the old folio sheet are wrapped in `.rmhr-root`, the scope `legacy.css` is written
 * for. `children` stands in for the page when the route's error or not-found page renders.
 *
 * The server sends every page but home as a held sheet, so with no script the page is a sheet in flow on the room's
 * ground.
 *
 * The chrome is drawn once. An unknown address under /rmh-research renders the not-found page in this layout's own
 * Outlet, and the route still wraps it in a layout for the cases where this one is not mounted (a failed load that
 * replaced it). A layout inside a layout therefore renders only its page, and the outer one marks itself `status`.
 */
import { createContext, useContext, useEffect, useRef, type ReactNode } from 'react';
import { Outlet, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { DockHost } from './chrome';
import { KIND_OF, LEGACY_KEYS, pageKeyFor } from './page-keys';
import { BrowserKeepsSync } from './SaveControl';
import { SheetCorner, SheetFoot, SheetHead } from './sheet-chrome';
import { RoomHost, useRoom } from './silo/RoomHost';

/** True inside a layout, so a status page wrapped in a second layout does not draw a second sheet around itself. */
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
  // Home is the room itself; every other page is a sheet held in it.
  const bare = key === 'home';
  const room = useRoom();
  const rootRef = useRef<HTMLDivElement>(null);
  // The scripted effects (the loupe), loaded after the page so they stay off the critical path. They delegate on the
  // document.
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
  const body = LEGACY_KEYS.has(key) ? (
    <div className="rmhr-root" data-rmhr-page={key}>
      {page}
    </div>
  ) : (
    page
  );
  return (
    <div ref={rootRef} className="rr" data-rr-page={key} data-rr-kind={KIND_OF[key]} data-room-phase={bare ? 'room' : room.phase}>
      <InsideLayout.Provider value>
        <DockHost>
          <a className="rr-skip" href="#main">
            {t('skip-to-content', { defaultValue: 'Skip to content' })}
          </a>
          <RoomHost />
          <main id="main" className="rr-main" tabIndex={-1}>
            {bare ? (
              body
            ) : (
              <div className="rr-paper">
                <SheetHead page={key} />
                <div className="rr-paper-page">{body}</div>
                <SheetCorner />
                <SheetFoot page={key} />
                <span className="rr-paper-veil" aria-hidden="true" />
              </div>
            )}
          </main>
          {/* Papers kept in this browser go into the library on sign-in (SaveControl.tsx). */}
          <BrowserKeepsSync />
        </DockHost>
      </InsideLayout.Provider>
    </div>
  );
}
