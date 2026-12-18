/**
 * Where each RMH Research page hangs in the room (Room.tsx reads this; it imports nothing but the page keys, so a
 * test can read it too). One row for every route under /rmh-research.
 *
 * A level is a section's index plus one; 0 is the ring at eye level. Every page hangs in a section's stack and the
 * room comes to its level (the reports, the r-index method and topics are sheets in Reports, Researchers and Fields).
 * The row under the ring holds the sheets held lately (`under`). Home is the room itself and keeps the level its
 * history entry had.
 *
 * `from` says which sheet makes the trip. `door`: the sheet at the end of a section's stack that opens the section's
 * own page (the ring sheets bring a stack down; they do not travel). `record`: the page's own sheet when one is hung,
 * otherwise a guest sheet hung for the trip. `below`: its sheet in the row under the ring. `ring`: the blank sheet,
 * which is where a typed question leaves from. `guest`: always a guest, at the level the room is at.
 *
 * `wall` says what the page's section shows while the page is open and after it: `results` the first eleven results
 * of the question, `papers` the field's papers, `works` the researcher's works; `same` leaves the wall as it was.
 */
import { SECTIONS, type PageKey, type SectionId } from '../page-keys';

export type RoomFrom = 'none' | 'door' | 'record' | 'below' | 'ring' | 'guest';
export type RoomWall = 'same' | 'results' | 'papers' | 'works';

export interface RoomRoute {
  key: PageKey;
  /** The section the page falls in (`SECTION_OF`), or null. */
  section: SectionId | null;
  /** The stack the sheet hangs in. null: the row under the ring, or wherever the room is (`guest`, home). */
  sectionIndex: number | null;
  /** The level the room rests at. null keeps the level it has. */
  level: number | null;
  from: RoomFrom;
  wall: RoomWall;
  /** The route only redirects and never draws a sheet. */
  redirect?: true;
}

const inSection = (key: PageKey, section: SectionId, from: RoomFrom, wall: RoomWall = 'same'): RoomRoute => {
  const sectionIndex = SECTIONS.indexOf(section);
  return { key, section, sectionIndex, level: sectionIndex + 1, from, wall };
};
/** A page that hangs in the row of sheets held lately and in no stack. Kept for the lately row (Room.tsx). */
export const under = (key: PageKey, section: SectionId | null = null): RoomRoute => ({
  key,
  section,
  sectionIndex: null,
  level: 0,
  from: 'below',
  wall: 'same',
});

/** Keyed by router route id. */
export const ROOM_ROUTES: Readonly<Record<string, RoomRoute>> = {
  '/rmh-research/': { key: 'home', section: null, sectionIndex: null, level: null, from: 'none', wall: 'same' },
  '/rmh-research/search': inSection('search', 'search', 'ring', 'results'),
  '/rmh-research/paper/$paperId': inSection('paper', 'search', 'record'),
  '/rmh-research/paper/doi/$': inSection('paper', 'search', 'record'),
  '/rmh-research/fields/': inSection('fields', 'fields', 'door'),
  '/rmh-research/fields/$fieldId': inSection('field', 'fields', 'record', 'papers'),
  // Topics is a sheet in the Fields stack.
  '/rmh-research/topics': inSection('topic', 'fields', 'record'),
  '/rmh-research/authors/': inSection('authors', 'register', 'door'),
  '/rmh-research/authors/$authorId': inSection('author', 'register', 'record', 'works'),
  // The r-index is the method sheet of the Researchers stack. `?id=` redirects to the researcher (routes/r-index.tsx).
  '/rmh-research/r-index': inSection('rindex', 'register', 'record'),
  '/rmh-research/read/': inSection('reader', 'reader', 'door'),
  '/rmh-research/read/$paperId': inSection('reader', 'reader', 'record'),
  '/rmh-research/library': inSection('library', 'library', 'door'),
  '/rmh-research/sources': inSection('sources', 'reports', 'record'),
  '/rmh-research/psychology': inSection('psychology', 'reports', 'record'),
  '/rmh-research/reports/feature-leak': inSection('leak', 'reports', 'record'),
  '/rmh-research/reports/optimization': inSection('optimization', 'reports', 'record'),
  // Redirects: each only sends the reader on and never draws a sheet. `/credits` is part of `/sources`.
  '/rmh-research/credits': { key: 'other', section: null, sectionIndex: null, level: null, from: 'none', wall: 'same', redirect: true },
  '/rmh-research/archive': { key: 'other', section: null, sectionIndex: null, level: null, from: 'none', wall: 'same', redirect: true },
};

/** A not-found or failed page, and any route the table does not know: a guest sheet where the room is. */
export const ROOM_STATUS: RoomRoute = { key: 'status', section: null, sectionIndex: null, level: null, from: 'guest', wall: 'same' };

export function roomRouteFor(routeId: string | undefined): RoomRoute {
  return (routeId && ROOM_ROUTES[routeId]) || ROOM_STATUS;
}

/** True for an address inside the microsite. */
export function inRoom(pathname: string): boolean {
  return pathname === '/rmh-research' || pathname.startsWith('/rmh-research/');
}

// ── a navigation, and what the scene does about it ──────────────────────────

/** Where the travelling sheet is (`RoomPhase` in RoomHost.tsx, written here so this file imports nothing heavy). */
export type TripPhase = 'room' | 'leaving' | 'turning' | 'arriving' | 'held';

/**
 * What the scene does for a navigation.
 *  - `none`: the same sheet (a filter, a page number, an anchor), a redirect, or the sheet the scene already holds.
 *  - `level`: the room is already where it should be; only the level the history entry had is restored.
 *  - `hold`: take the destination's sheet to the reader.
 *  - `release`: send the held sheet back to the wall.
 * `storeLevel` says the navigation leaves home, so the level at the eye is kept for that history entry.
 */
export interface Trip {
  act: 'none' | 'level' | 'hold' | 'release';
  storeLevel: boolean;
}

/**
 * The decision Room.tsx makes before every navigation, kept pure so the cases that went wrong can be tested.
 *
 * `targetHref` is the address (pathname) the scene was last told to hold, or null when it was last told to go to the
 * room. `paths` are the pathnames being left and entered. At rest a navigation to the sheet already held is no trip.
 * While a trip is under way (`leaving`, `turning`, `arriving`) nothing is skipped: Back to the address that is being
 * left, or a second click on another sheet, always tells the scene where the sheet is to go, even when the pathname
 * equals the one being left, because the scene is not at either place yet.
 */
export function tripFor(fromKey: PageKey, toRow: RoomRoute, phase: TripPhase, targetHref: string | null, paths: { from: string; to: string }): Trip {
  const storeLevel = fromKey === 'home';
  if (toRow.redirect) return { act: 'none', storeLevel: false };
  const moving = phase !== 'room' && phase !== 'held';
  if (!moving && paths.from === paths.to) return { act: 'none', storeLevel: false };
  if (toRow.key === 'home') return { act: targetHref === null ? 'level' : 'release', storeLevel };
  if (!moving && targetHref === paths.to) return { act: 'none', storeLevel };
  return { act: 'hold', storeLevel };
}

/**
 * True when the scene is holding something other than the page that resolved: a different address (a redirect landed
 * elsewhere, a Back arrived while a trip was under way), a sheet where home resolved, or no sheet where a page did.
 * Room.tsx then puts the scene right at once, without a trip, before the sheet is shown.
 */
export function staleTarget(targetHref: string | null, resolvedPath: string, resolvedKey: PageKey): boolean {
  if (resolvedKey === 'home') return targetHref !== null;
  return targetHref !== resolvedPath;
}
