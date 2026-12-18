/**
 * RMH Research layout: one room, and every page a sheet of paper held in it. Scopes the design system under `.rr`,
 * writes the page's key and its kind on it (`data-rr-page`, `data-rr-kind`: object, concept, function or none,
 * page-keys.ts) with where the sheet is (`data-room-phase`, silo/RoomHost.tsx), and renders the skip link, the room's
 * slot, the sheet and the phone dock slot. The sheet (`.rr-paper`, room.css) carries its own head, corner and foot
 * (sheet-chrome.tsx): there is no bar and no footer. The corner follows the head in the document, so the keyboard
 * reaches it before the page. Home is the room itself (silo/SiloHome.tsx) and has no sheet.
 * The three pages that still wear the old folio sheet are wrapped in `.rmhr-root`, the scope `legacy.css` is written
 * for. `children` stands in for the page when the route's error or not-found page renders.
 *
 * The server sends every page but home as a held sheet, so with no script the page is a sheet in flow on the room's
 * ground. `RoomProvider` (silo/RoomHost.tsx) keeps the one room for as long as this layout is mounted and loads the
 * rest of it lazily (silo/Room.tsx); with the room running, a navigation is the sheet's trip (Room.tsx).
 *
 * The chrome is drawn once. An unknown address under /rmh-research renders the not-found page in this layout's own
 * Outlet, and a page that fails is caught round that Outlet, so both stay on a sheet in the same room. The route
 * still wraps its own error and not-found pages in a layout for the cases where this one is not mounted (a page's
 * loader that answers not-found replaces it, and a new room is made). A layout inside a layout therefore renders
 * only its page, and the outer one marks itself `status`.
 */
import { createContext, useContext, useEffect, useRef, useState, type ReactNode } from 'react';
import { CatchBoundary, Outlet, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { DockHost } from './chrome';
import { KIND_OF, LEGACY_KEYS, pageKeyFor } from './page-keys';
import { SheetFirstSlot } from './paper/FirstAct';
import { BrowserKeepsSync } from './SaveControl';
import { SheetCorner, SheetFoot, SheetHead } from './sheet-chrome';
import { ResearchErrorPage } from './StatusPage';
import { RoomHost, RoomProvider, useRoom } from './silo/RoomHost';

/** True inside a layout, so a status page wrapped in a second layout does not draw a second sheet around itself. */
const InsideLayout = createContext(false);

export default function RmhResearchLayout({ children }: { children?: ReactNode }) {
  const nested = useContext(InsideLayout);
  // The room lives here, above the pages, so it stays through every navigation inside the microsite.
  return nested ? (
    <>{children ?? <Outlet />}</>
  ) : (
    <RoomProvider>
      <Chrome>{children}</Chrome>
    </RoomProvider>
  );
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
  const href = useRouterState({ select: (s) => s.location.href });
  // A page that fails is caught here, on its sheet, and not by the route above: that one would take this layout down
  // and the room with it. The next address starts clean.
  const page = children ?? (
    <CatchBoundary getResetKey={() => href} errorComponent={ResearchErrorPage}>
      <Outlet />
    </CatchBoundary>
  );
  // Home is the room itself; every other page is a sheet held in it.
  const bare = key === 'home';
  const room = useRoom();
  const rootRef = useRef<HTMLDivElement>(null);
  // Where the page's first act is drawn again, in the sheet's foot (paper/FirstAct.tsx).
  const [firstSlot, setFirstSlot] = useState<HTMLElement | null>(null);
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
    <div
      ref={rootRef}
      className="rr"
      data-rr-page={key}
      data-rr-kind={KIND_OF[key]}
      // Home is the room. Once the room runs, the phase is the scene's own on every page, home included.
      data-room-phase={bare && room.mode !== 'scene' ? 'room' : room.phase}
      // Absent until it is known whether the room runs here: then `scene` or `flat` (silo/RoomHost.tsx).
      data-room={room.mode === 'pending' ? undefined : room.mode}
    >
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
              <SheetFirstSlot.Provider value={firstSlot}>
                <div className="rr-paper">
                  <SheetHead page={key} />
                  <SheetCorner />
                  <div className="rr-paper-page">{body}</div>
                  <SheetFoot page={key} slotRef={setFirstSlot} />
                  <span className="rr-paper-veil" aria-hidden="true" />
                </div>
              </SheetFirstSlot.Provider>
            )}
          </main>
          {/* Papers kept in this browser go into the library on sign-in (SaveControl.tsx). */}
          <BrowserKeepsSync />
        </DockHost>
      </InsideLayout.Provider>
    </div>
  );
}
