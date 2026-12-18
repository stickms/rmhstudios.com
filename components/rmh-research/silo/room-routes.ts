/**
 * Where each RMH Research page hangs in the room (Room.tsx reads this; it imports nothing but the page keys, so a
 * test can read it too). One row for every route under /rmh-research.
 *
 * A level is a section's index plus one; 0 is the ring at eye level. A page of one of the six sections hangs in that
 * section's stack and the room comes to its level. A secondary page hangs in the row under the ring, seen by looking
 * down, at level 0. Home is the room itself and keeps the level its history entry had.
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
const under = (key: PageKey, section: SectionId | null = null): RoomRoute => ({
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
  // Topics falls under Fields in the sheet's head; its sheet hangs in the row under the ring.
  '/rmh-research/topics': under('topic', 'fields'),
  '/rmh-research/authors/': inSection('authors', 'register', 'door'),
  '/rmh-research/authors/$authorId': inSection('author', 'register', 'record', 'works'),
  '/rmh-research/r-index': inSection('rindex', 'rindex', 'record'),
  '/rmh-research/read/': inSection('reader', 'reader', 'door'),
  '/rmh-research/read/$paperId': inSection('reader', 'reader', 'record'),
  '/rmh-research/library': inSection('library', 'library', 'door'),
  '/rmh-research/sources': under('sources'),
  '/rmh-research/credits': under('credits'),
  '/rmh-research/psychology': under('psychology'),
  '/rmh-research/reports/feature-leak': under('leak'),
  '/rmh-research/reports/optimization': under('optimization'),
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
