/**
 * What each RMH Research page is in the room (Room.tsx reads this; it imports nothing but the page keys and place.ts, so
 * a test can read it too). One row for every route under /rmh-research.
 *
 * A route is a `place` (a list the wall hangs), a `leaf` (a sheet taken to the reader and read), or `varies` by its
 * address (`classifyAddress`: the library with a view is a leaf, without one a place). `section` is the ring section the
 * page falls in (`SECTION_OF`), for the head's name of it. A redirect only sends the reader on and never draws a sheet.
 */
import { SECTION_OF, type PageKey, type SectionId } from '../page-keys';
import { addressOf, classifyAddress, type PlaceQuery } from './place';

/** What the route is in the scene: `place` a list on the wall, `leaf` a sheet held, `varies` by its address (`classifyAddress`). */
export type PlaceKind = 'place' | 'leaf' | 'varies';

export interface RoomRoute {
  key: PageKey;
  placeKind: PlaceKind;
  /** The section the page falls in (`SECTION_OF`), or null. */
  section: SectionId | null;
  /** The route only redirects and never draws a sheet. */
  redirect?: true;
}

const row = (key: PageKey, placeKind: PlaceKind = 'leaf'): RoomRoute => ({ key, placeKind, section: SECTION_OF[key] ?? null });
const redirect = (): RoomRoute => ({ key: 'other', placeKind: 'leaf', section: null, redirect: true });

/** Keyed by router route id. */
export const ROOM_ROUTES: Readonly<Record<string, RoomRoute>> = {
  '/rmh-research/': row('home', 'place'),
  '/rmh-research/search': row('search', 'place'),
  '/rmh-research/paper/$paperId': row('paper'),
  '/rmh-research/paper/doi/$': row('paper'),
  '/rmh-research/fields/': row('fields', 'place'),
  '/rmh-research/fields/$fieldId': row('field', 'place'),
  '/rmh-research/topics': row('topic', 'varies'),
  '/rmh-research/authors/': row('authors', 'place'),
  '/rmh-research/authors/$authorId': row('author'),
  // The router id of a `$authorId_.works.tsx` file is `$authorId_/works`.
  '/rmh-research/authors/$authorId_/works': row('works', 'place'),
  '/rmh-research/reports/': row('reports', 'place'),
  // The r-index is the method sheet of the Researchers section. `?id=` redirects to the researcher (routes/r-index.tsx).
  '/rmh-research/r-index': row('rindex'),
  '/rmh-research/read/': row('reader', 'varies'),
  '/rmh-research/read/$paperId': row('reader'),
  '/rmh-research/library': row('library', 'varies'),
  '/rmh-research/sources': row('sources'),
  '/rmh-research/psychology': row('psychology'),
  '/rmh-research/reports/feature-leak': row('leak'),
  '/rmh-research/reports/optimization': row('optimization'),
  // Redirects: each only sends the reader on and never draws a sheet. `/credits` is part of `/sources`.
  '/rmh-research/credits': redirect(),
  '/rmh-research/archive': redirect(),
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

/** A not-found or failed page, and any route the table does not know: a leaf with a guest sheet. */
export const ROOM_STATUS: RoomRoute = { key: 'status', placeKind: 'leaf', section: null };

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
