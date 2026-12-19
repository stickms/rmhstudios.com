// @vitest-environment node
/**
 * The room's route table covers the microsite: every route file under app/routes/rmh-research has a row, every row
 * names a real route, and each row agrees with the page keys (page-keys.ts) on the page's key and its section. A
 * route without a row would open as a guest sheet at the wrong level.
 */
import { readdirSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { describe, expect, it } from 'vitest';
import { pageKeyFor, SECTION_OF, SECTIONS } from '../../page-keys';
import { inRoom, ROOM_ROUTES, ROOM_STATUS, roomRouteFor, sideOf, staleTarget, tripBetween, under, type TripTarget } from '../room-routes';

const ROUTES = join(__dirname, '..', '..', '..', '..', 'app', 'routes', 'rmh-research');

function files(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const full = join(dir, name);
    return statSync(full).isDirectory() ? files(full) : /\.tsx?$/.test(name) ? [full] : [];
  });
}

/** The router's id for a route file: `fields/index.tsx` is `/rmh-research/fields/`, `paper/doi/$.tsx` is `/rmh-research/paper/doi/$`. */
function routeId(file: string): string {
  const path = relative(ROUTES, file)
    .replace(/\\/g, '/')
    .replace(/\.tsx?$/, '')
    .replace(/_\.(\w+)$/, '_/$1');
  if (path === 'index') return '/rmh-research/';
  return `/rmh-research/${path.replace(/(^|\/)index$/, '$1')}`;
}

describe('the room’s route table', () => {
  const ids = files(ROUTES).map(routeId);

  it('has a row for every route file under app/routes/rmh-research', () => {
    expect(ids.length).toBeGreaterThan(15);
    expect(ids.filter((id) => !ROOM_ROUTES[id])).toEqual([]);
  });

  it('has no row for a route that does not exist', () => {
    expect(Object.keys(ROOM_ROUTES).filter((id) => !ids.includes(id))).toEqual([]);
  });

  it('agrees with the page keys on each page’s key and section', () => {
    for (const [id, row] of Object.entries(ROOM_ROUTES)) {
      expect(row.key, id).toBe(pageKeyFor(id));
      expect(row.section, id).toBe(SECTION_OF[row.key] ?? null);
    }
  });

  it('hangs a section’s pages in that section’s stack, one level above its index', () => {
    for (const [id, row] of Object.entries(ROOM_ROUTES)) {
      if (row.sectionIndex === null) continue;
      expect(row.section, id).not.toBeNull();
      expect(SECTIONS[row.sectionIndex], id).toBe(row.section);
      expect(row.level, id).toBe(row.sectionIndex + 1);
    }
  });

  it('hangs every page that draws a sheet in a stack: nothing hangs under the ring any more', () => {
    for (const [id, row] of Object.entries(ROOM_ROUTES)) {
      if (row.key === 'home' || row.redirect) continue;
      expect(row.sectionIndex, id).not.toBeNull();
      expect(row.from, id).not.toBe('below');
    }
  });

  it('puts the six stacks in ring order and hangs the secondary pages where the plan says', () => {
    expect(SECTIONS).toEqual(['search', 'fields', 'register', 'reports', 'reader', 'library']);
    const section = (id: string) => ROOM_ROUTES[id]?.section;
    expect(section('/rmh-research/topics')).toBe('fields');
    expect(section('/rmh-research/r-index')).toBe('register');
    for (const id of ['/rmh-research/sources', '/rmh-research/psychology', '/rmh-research/reports/feature-leak', '/rmh-research/reports/optimization'])
      expect(section(id), id).toBe('reports');
    expect(ROOM_ROUTES['/rmh-research/reports/feature-leak']).toMatchObject({ key: 'leak', level: 4, from: 'record' });
  });

  it('marks the credits address and the archive as redirects, and keeps the page keys free of credits', () => {
    expect(ROOM_ROUTES['/rmh-research/credits']).toMatchObject({ redirect: true });
    expect(ROOM_ROUTES['/rmh-research/archive']).toMatchObject({ redirect: true });
    expect(pageKeyFor('/rmh-research/credits')).toBe('other');
  });

  it('keeps `under` for the lately row', () => {
    expect(under('paper')).toMatchObject({ sectionIndex: null, level: 0, from: 'below' });
  });

  it('keeps the room’s level on home, and gives an unknown address a guest sheet where the room is', () => {
    expect(roomRouteFor('/rmh-research/')).toMatchObject({ key: 'home', level: null, from: 'none' });
    expect(roomRouteFor('/rmh-research/nowhere')).toBe(ROOM_STATUS);
    expect(roomRouteFor(undefined)).toBe(ROOM_STATUS);
    expect(ROOM_STATUS).toMatchObject({ key: 'status', level: null, from: 'guest' });
  });

  it('knows an address inside the microsite from one outside it', () => {
    expect(inRoom('/rmh-research')).toBe(true);
    expect(inRoom('/rmh-research/paper/W1')).toBe(true);
    expect(inRoom('/rmh-researchers')).toBe(false);
    expect(inRoom('/settings/appearance')).toBe(false);
  });
});

describe('staleTarget: the scene holds something else than the page that resolved', () => {
  it('is stale when a sheet is held where home resolved, or none where a page did', () => {
    expect(staleTarget('/rmh-research/paper/W1', '/rmh-research', 'home')).toBe(true);
    expect(staleTarget(null, '/rmh-research', 'home')).toBe(false);
    expect(staleTarget(null, '/rmh-research/paper/W1', 'paper')).toBe(true);
  });

  it('is stale when a redirect landed on another address, and not when the address is the one held', () => {
    expect(staleTarget('/rmh-research/r-index', '/rmh-research/authors/A1', 'author')).toBe(true);
    expect(staleTarget('/rmh-research/authors/A1', '/rmh-research/authors/A1', 'author')).toBe(false);
  });
});

describe('the two new places', () => {
  it('have rows, keys and sections', () => {
    expect(ROOM_ROUTES['/rmh-research/reports/']).toMatchObject({ key: 'reports', section: 'reports', placeKind: 'place' });
    expect(ROOM_ROUTES['/rmh-research/authors/$authorId_/works']).toMatchObject({ key: 'works', section: 'register', placeKind: 'place' });
  });
  it('mark each route as a place, a leaf, or by its address', () => {
    expect(ROOM_ROUTES['/rmh-research/']!.placeKind).toBe('place');
    for (const id of ['/rmh-research/topics', '/rmh-research/library', '/rmh-research/read/']) expect(ROOM_ROUTES[id]!.placeKind, id).toBe('varies');
    for (const id of ['/rmh-research/paper/$paperId', '/rmh-research/authors/$authorId', '/rmh-research/sources', '/rmh-research/r-index']) expect(ROOM_ROUTES[id]!.placeKind, id).toBe('leaf');
  });
});

describe('tripBetween: the trip table', () => {
  const row = (id: string) => ROOM_ROUTES[id]!;
  const lobby = sideOf('home', '/rmh-research');
  const fields = sideOf('fields', '/rmh-research/fields');
  const field = sideOf('field', '/rmh-research/fields/17');
  const paperA = sideOf('paper', '/rmh-research/paper/W1');
  const paperB = sideOf('paper', '/rmh-research/paper/W2');
  const results = sideOf('search', '/rmh-research/search', '?q=cats');
  const resultsSorted = sideOf('search', '/rmh-research/search', '?q=cats&sort=cited');
  const R = {
    home: row('/rmh-research/'),
    fields: row('/rmh-research/fields/'),
    field: row('/rmh-research/fields/$fieldId'),
    paper: row('/rmh-research/paper/$paperId'),
    search: row('/rmh-research/search'),
  };
  const at = (placeId: string | null, leaf: string | null = null): TripTarget => ({ placeId, leaf });

  it('place to a different place is a travel, and stores the row left', () => {
    expect(tripBetween(lobby, R.fields, fields, 'room', at(lobby.placeId))).toEqual({ act: 'travel', storeLevel: true });
    expect(tripBetween(fields, R.field, field, 'room', at(fields.placeId)).act).toBe('travel');
    expect(tripBetween(results, R.search, resultsSorted, 'room', at(results.placeId)).act).toBe('travel');
  });

  it('held leaf to a place travels; over the same place it only releases', () => {
    expect(tripBetween(paperA, R.fields, fields, 'held', at(lobby.placeId, paperA.address))).toEqual({ act: 'travel', storeLevel: false });
    expect(tripBetween(paperA, R.home, lobby, 'held', at(lobby.placeId, paperA.address)).act).toBe('release');
  });

  it('anything to a leaf holds', () => {
    expect(tripBetween(lobby, R.paper, paperA, 'room', at(lobby.placeId)).act).toBe('hold');
    expect(tripBetween(paperA, R.paper, paperB, 'held', at(lobby.placeId, paperA.address)).act).toBe('hold');
    expect(tripBetween(fields, R.paper, paperA, 'room', at(fields.placeId))).toEqual({ act: 'hold', storeLevel: true });
  });

  it('the same place, or the leaf already held, is nothing', () => {
    expect(tripBetween(lobby, R.home, lobby, 'room', at(lobby.placeId)).act).toBe('none');
    expect(tripBetween(paperA, R.paper, paperA, 'held', at(lobby.placeId, paperA.address)).act).toBe('none');
    expect(tripBetween(paperA, R.paper, paperB, 'held', at(lobby.placeId, paperB.address)).act).toBe('none');
    // a search address with no q is the lobby
    expect(tripBetween(lobby, R.search, sideOf('search', '/rmh-research/search'), 'room', at(lobby.placeId)).act).toBe('none');
  });

  it('a redirect is nothing, in any phase', () => {
    const credits = ROOM_ROUTES['/rmh-research/credits']!;
    for (const phase of ['room', 'held', 'leaving', 'arriving'] as const)
      expect(tripBetween(lobby, credits, sideOf('other', '/rmh-research/credits'), phase, at(lobby.placeId))).toEqual({ act: 'none', storeLevel: false });
  });

  for (const phase of ['leaving', 'turning', 'arriving'] as const) {
    it(`Back during a travel (${phase}) travels again to the place being left`, () => {
      // lobby to Fields: the scene was told Fields; Back to the lobby
      expect(tripBetween(fields, R.home, lobby, phase, at(fields.placeId)).act).toBe('travel');
    });
    it(`a second click on the place being reached is nothing (${phase})`, () => {
      expect(tripBetween(lobby, R.fields, fields, phase, at(fields.placeId)).act).toBe('none');
    });
    it(`a click on another place during a travel (${phase}) travels`, () => {
      expect(tripBetween(fields, R.field, field, phase, at(fields.placeId)).act).toBe('travel');
    });
    it(`a leaf is held again during ${phase} even at the address being left`, () => {
      expect(tripBetween(paperA, R.paper, paperA, phase, at(lobby.placeId, null)).act).toBe('hold');
      expect(tripBetween(paperA, R.paper, paperB, phase, at(lobby.placeId, paperB.address)).act).toBe('hold');
    });
  }

  it('staleTarget compares the place', () => {
    const p = (targetPlaceId: string | null, resolvedPlaceId: string | null) => ({ targetPlaceId, resolvedPlaceId });
    expect(staleTarget(null, fields.address, 'fields', p(lobby.placeId, fields.placeId))).toBe(true);
    expect(staleTarget(null, fields.address, 'fields', p(fields.placeId, fields.placeId))).toBe(false);
    // a leaf is still held where a place resolved
    expect(staleTarget(paperA.address, fields.address, 'fields', p(fields.placeId, fields.placeId))).toBe(true);
    // a leaf resolved: only the held leaf counts
    expect(staleTarget(paperA.address, paperA.address, 'paper', p(fields.placeId, null))).toBe(false);
    expect(staleTarget(paperA.address, paperB.address, 'paper', p(fields.placeId, null))).toBe(true);
    // a redirect that landed elsewhere: the scene was sent to the old address's place
    expect(staleTarget(null, results.address, 'search', p(lobby.placeId, results.placeId))).toBe(true);
  });

});
