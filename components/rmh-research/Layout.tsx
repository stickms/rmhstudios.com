/**
 * RMH Research layout: one room, and every page a sheet of paper held in it. Scopes the design system under `.rr`,
 * writes the page's key on it (`data-rr-page`, page-keys.ts) with where the sheet is (`data-room-phase`,
 * silo/RoomHost.tsx), and renders the skip link, the room's slot and the sheet. The sheet (`.rr-paper`, room.css) carries its own head, corner and foot
 * (sheet-chrome.tsx): there is no bar and no footer. The corner follows the head in the document, so the keyboard
 * reaches it before the page. Home is the room itself (silo/SiloHome.tsx) and has no sheet.
 * `children` stands in for the page when the route's error or not-found page renders.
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
import { createContext, useContext, useState, type ReactNode } from 'react';
import { CatchBoundary, Outlet, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { pageKeyFor } from './page-keys';
import { SheetFirstSlot } from './paper/FirstAct';
import { BrowserKeepsSync } from './SaveControl';
import { SheetCorner, SheetFoot, SheetHead } from './sheet-chrome';
import { ResearchErrorPage } from './StatusPage';
import { RoomHost, RoomProvider, useRoom } from './silo/RoomHost';
import { placeIdOf } from './silo/place';
import { PLACES_LIVE } from './silo/room-routes';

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
  // The page is a place the room draws as a list on its wall (silo/room-routes.ts), and not a held sheet.
  // An address on such a route can still be a leaf (a library view, a PDF of your own): placeIdOf says which.
  // Read from the committed address (`resolvedLocation`): `location` moves when a navigation starts, the matches when it ends.
  const placeRoute = useRouterState({
    select: (s) => {
      const at = s.resolvedLocation ?? s.location;
      return PLACES_LIVE.has(s.matches.at(-1)?.routeId ?? '') && placeIdOf(at.pathname, at.search) !== null;
    },
  });
  // The boundary below starts clean when the address changes, and again when the matches it holds are replaced: going
  // back from a page that failed changes the address first, while the failed match is still mounted, so the address
  // alone would reset it onto the same error and leave it there when the new page arrives.
  const href = useRouterState({ select: (s) => `${s.location.href}\n${s.matches.map((m) => `${m.id}:${m.status}`).join('|')}` });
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
  // With the room running, a place's head, corner and foot are not drawn at all: they are the paper's chrome, which the
  // wall has no use for, and rendered they would take focus with nothing to show it.
  const wall = !children && key !== 'status' && placeRoute && room.mode === 'scene';
  // Where the page's first act is drawn again, in the sheet's foot (paper/FirstAct.tsx).
  const [firstSlot, setFirstSlot] = useState<HTMLElement | null>(null);
  return (
    <div
      className="rr"
      data-rr-page={key}
      data-rr-place={!children && key !== 'home' && key !== 'status' && placeRoute ? '' : undefined}
      // Home is the room. Once the room runs, the phase is the scene's own on every page, home included.
      data-room-phase={bare && room.mode !== 'scene' ? 'room' : room.phase}
      // Absent until it is known whether the room runs here: then `scene` or `flat` (silo/RoomHost.tsx).
      data-room={room.mode === 'pending' ? undefined : room.mode}
    >
      <InsideLayout.Provider value>
          <a className="rr-skip" href="#main">
            {t('skip-to-content', { defaultValue: 'Skip to content' })}
          </a>
          <RoomHost />
          <main id="main" className="rr-main" tabIndex={-1}>
            {bare ? (
              page
            ) : (
              <SheetFirstSlot.Provider value={firstSlot}>
                <div className="rr-paper">
                  {wall ? null : <SheetHead page={key} />}
                  {wall ? null : <SheetCorner />}
                  <div className="rr-paper-page">{page}</div>
                  {wall ? null : <SheetFoot page={key} slotRef={setFirstSlot} />}
                  <span className="rr-paper-veil" aria-hidden="true" />
                </div>
              </SheetFirstSlot.Provider>
            )}
          </main>
          {/* Papers kept in this browser go into the library on sign-in (SaveControl.tsx). */}
          <BrowserKeepsSync />
      </InsideLayout.Provider>
    </div>
  );
}
