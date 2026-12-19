/**
 * Where each RMH Research page hangs in the room (Room.tsx reads this; it imports nothing but the page keys and place.ts, so a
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
import { addressOf, classifyAddress, type PlaceQuery } from './place';

export type RoomFrom = 'none' | 'door' | 'record' | 'below' | 'ring' | 'guest';
export type RoomWall = 'same' | 'results' | 'papers' | 'works';

/** What the route is in the scene: `place` a list on the wall, `leaf` a sheet held, `varies` by its address (`classifyAddress`). */
export type PlaceKind = 'place' | 'leaf' | 'varies';

export interface RoomRoute {
  key: PageKey;
  /** Place or leaf. S0b makes the other fields of the old wall model go. */
  placeKind: PlaceKind;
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

const inSection = (key: PageKey, section: SectionId, from: RoomFrom, wall: RoomWall = 'same', placeKind: PlaceKind = 'leaf'): RoomRoute => {
  const sectionIndex = SECTIONS.indexOf(section);
  return { key, placeKind, section, sectionIndex, level: sectionIndex + 1, from, wall };
};
/** A page that hangs in the row of sheets held lately and in no stack. Kept for the lately row (Room.tsx). */
export const under = (key: PageKey, section: SectionId | null = null): RoomRoute => ({
  key,
  placeKind: 'leaf',
  section,
  sectionIndex: null,
  level: 0,
  from: 'below',
  wall: 'same',
});

/** Keyed by router route id. */
export const ROOM_ROUTES: Readonly<Record<string, RoomRoute>> = {
  '/rmh-research/': { key: 'home', placeKind: 'place', section: null, sectionIndex: null, level: null, from: 'none', wall: 'same' },
  '/rmh-research/search': inSection('search', 'search', 'ring', 'results', 'place'),
  '/rmh-research/paper/$paperId': inSection('paper', 'search', 'record'),
  '/rmh-research/paper/doi/$': inSection('paper', 'search', 'record'),
  '/rmh-research/fields/': inSection('fields', 'fields', 'door', 'same', 'place'),
  '/rmh-research/fields/$fieldId': inSection('field', 'fields', 'record', 'papers', 'place'),
  // Topics is a sheet in the Fields stack.
  '/rmh-research/topics': inSection('topic', 'fields', 'record', 'same', 'varies'),
  '/rmh-research/authors/': inSection('authors', 'register', 'door', 'same', 'place'),
  '/rmh-research/authors/$authorId': inSection('author', 'register', 'record', 'works'),
  // The two places the plan adds. The router id of a `$authorId_.works.tsx` file is `$authorId_/works`.
  '/rmh-research/authors/$authorId_/works': inSection('works', 'register', 'record', 'works', 'place'),
  '/rmh-research/reports/': inSection('reports', 'reports', 'door', 'same', 'place'),
  // The r-index is the method sheet of the Researchers stack. `?id=` redirects to the researcher (routes/r-index.tsx).
  '/rmh-research/r-index': inSection('rindex', 'register', 'record'),
  '/rmh-research/read/': inSection('reader', 'reader', 'door', 'same', 'varies'),
  '/rmh-research/read/$paperId': inSection('reader', 'reader', 'record'),
  '/rmh-research/library': inSection('library', 'library', 'door', 'same', 'varies'),
  '/rmh-research/sources': inSection('sources', 'reports', 'record'),
  '/rmh-research/psychology': inSection('psychology', 'reports', 'record'),
  '/rmh-research/reports/feature-leak': inSection('leak', 'reports', 'record'),
  '/rmh-research/reports/optimization': inSection('optimization', 'reports', 'record'),
  // Redirects: each only sends the reader on and never draws a sheet. `/credits` is part of `/sources`.
  '/rmh-research/credits': { key: 'other', placeKind: 'leaf', section: null, sectionIndex: null, level: null, from: 'none', wall: 'same', redirect: true },
  '/rmh-research/archive': { key: 'other', placeKind: 'leaf', section: null, sectionIndex: null, level: null, from: 'none', wall: 'same', redirect: true },
};

/**
 * The routes whose page publishes its place (`usePublishPlace`, RoomHost.tsx). A navigation to one is a travel of the
 * wall; a place route not listed here is still drawn as a held sheet (a leaf for the room) until its sprint adds it.
 */
export const PLACES_LIVE: ReadonlySet<string> = new Set([
  '/rmh-research/',
  '/rmh-research/fields/',
  '/rmh-research/fields/$fieldId',
  '/rmh-research/reports/',
  '/rmh-research/topics',
  '/rmh-research/authors/',
  '/rmh-research/authors/$authorId_/works',
  '/rmh-research/search',
  '/rmh-research/read/',
  '/rmh-research/library',
]);

/** A not-found or failed page, and any route the table does not know: a guest sheet where the room is. */
export const ROOM_STATUS: RoomRoute = { key: 'status', placeKind: 'leaf', section: null, sectionIndex: null, level: null, from: 'guest', wall: 'same' };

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
 *  - `none`: the same sheet (a filter, a page number, an anchor), a redirect, or the place or sheet the scene already holds.
 *  - `hold`: take the destination's sheet to the reader.
 *  - `release`: send the held sheet back to the wall, over the place it hangs in.
 *  - `travel`: go to another place (a held leaf returns to the wall in the same motion).
 * `storeLevel` says a place is being left, so the row at the eye is kept for that history entry.
 */
export interface Trip {
  act: 'none' | 'hold' | 'release' | 'travel';
  storeLevel: boolean;
}

/**
 * True when the scene is holding something other than the page that resolved: a different address (a redirect landed
 * elsewhere, a Back arrived while a trip was under way), a sheet where home resolved, or no sheet where a page did.
 * Room.tsx then puts the scene right at once, without a trip, before the sheet is shown.
 */
export function staleTarget(
  targetHref: string | null,
  resolvedPath: string,
  resolvedKey: PageKey,
  places?: { targetPlaceId: string | null; resolvedPlaceId: string | null },
): boolean {
  // With places: a place resolved is stale when the scene shows another place or holds a leaf; a leaf resolved only
  // when the scene holds another leaf (the place under it is not the scene's to correct).
  if (places) return places.resolvedPlaceId === null ? targetHref !== resolvedPath : places.targetPlaceId !== places.resolvedPlaceId || targetHref !== null;
  if (resolvedKey === 'home') return targetHref !== null;
  return targetHref !== resolvedPath;
}

// ── trips between places and leaves ─────────────────────────────────────────

/** One end of a navigation: the page key, its `placeIdOf` (null for a leaf) and its canonical address (`addressOf`). */
export interface TripSide {
  key: PageKey;
  placeId: string | null;
  address: string;
}

/** What the scene was last told: the leaf it holds (its address, or null) and the place it shows (or null before the first). */
export interface TripTarget {
  leaf: string | null;
  placeId: string | null;
}

/** The side of a location: `sideOf(key, pathname, search)`. An address outside the microsite is a leaf at its pathname. */
export function sideOf(key: PageKey, pathname: string, search?: PlaceQuery): TripSide {
  const c = classifyAddress(pathname, search);
  return { key, placeId: c?.kind === 'place' ? c.address : null, address: addressOf(pathname, search) ?? pathname };
}

/**
 * The decision for a navigation, with places. Pure.
 *  - a redirect: `none`.
 *  - to a leaf: `hold`, except at rest when it is the leaf already held or the page already there (`none`).
 *  - to a place: `none` when the scene already shows it (or is on its way to it) with no leaf out; `release` when a
 *    leaf is out over that same place (the sheet goes back to the wall); otherwise `travel`. A leaf held over another
 *    place returns in the same motion as the travel.
 * While a trip is under way (`leaving`, `turning`, `arriving`) a leaf is never skipped (the scene is not at either
 * address yet), and a place is judged against `target`, which is what the scene was last told: Back during a travel
 * to the place being left is a travel, a second click on the place being reached is nothing.
 * `storeLevel` says a place is being left, so the row at the eye is kept for that history entry.
 */
export function tripBetween(from: TripSide, toRow: RoomRoute, to: TripSide, phase: TripPhase, target: TripTarget): Trip {
  if (toRow.redirect) return { act: 'none', storeLevel: false };
  const moving = phase !== 'room' && phase !== 'held';
  const storeLevel = from.placeId !== null && from.address !== to.address;
  if (to.placeId === null) {
    if (!moving && (from.address === to.address || target.leaf === to.address)) return { act: 'none', storeLevel: false };
    return { act: 'hold', storeLevel };
  }
  if (target.placeId === to.placeId) {
    if (target.leaf !== null) return { act: 'release', storeLevel };
    return { act: 'none', storeLevel: false };
  }
  return { act: 'travel', storeLevel };
}
