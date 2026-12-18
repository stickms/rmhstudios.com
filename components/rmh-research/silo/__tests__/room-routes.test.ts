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
import { inRoom, ROOM_ROUTES, ROOM_STATUS, roomRouteFor, staleTarget, tripFor, under } from '../room-routes';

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
    .replace(/\.tsx?$/, '');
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

describe('tripFor: what the scene does for a navigation', () => {
  const paper = ROOM_ROUTES['/rmh-research/paper/$paperId']!;
  const fieldsRow = ROOM_ROUTES['/rmh-research/fields/']!;
  const home = ROOM_ROUTES['/rmh-research/']!;
  const A = '/rmh-research/paper/W1';
  const B = '/rmh-research/paper/W2';

  it('does nothing for a filter, a page number or an anchor at rest', () => {
    expect(tripFor('paper', paper, 'held', A, { from: A, to: A }).act).toBe('none');
    expect(tripFor('home', home, 'room', null, { from: '/rmh-research', to: '/rmh-research' }).act).toBe('none');
  });

  it('does nothing for a redirect', () => {
    expect(tripFor('home', ROOM_ROUTES['/rmh-research/credits']!, 'room', null, { from: '/rmh-research', to: '/rmh-research/credits' })).toEqual({ act: 'none', storeLevel: false });
  });

  it('holds a sheet from home, keeping the level the history entry had', () => {
    expect(tripFor('home', paper, 'room', null, { from: '/rmh-research', to: A })).toEqual({ act: 'hold', storeLevel: true });
  });

  it('holds the next sheet page to page, and releases to home', () => {
    expect(tripFor('paper', fieldsRow, 'held', A, { from: A, to: '/rmh-research/fields' })).toEqual({ act: 'hold', storeLevel: false });
    expect(tripFor('paper', home, 'held', A, { from: A, to: '/rmh-research' })).toEqual({ act: 'release', storeLevel: false });
  });

  it('only restores the level when home is reached with the room already where it should be', () => {
    expect(tripFor('fields', home, 'room', null, { from: '/rmh-research/fields', to: '/rmh-research' }).act).toBe('level');
  });

  it('does not repeat a trip to the sheet the scene already holds', () => {
    expect(tripFor('paper', paper, 'held', B, { from: A, to: B }).act).toBe('none');
  });

  for (const phase of ['leaving', 'turning', 'arriving'] as const) {
    it(`sends the sheet home when Back is pressed during ${phase}`, () => {
      // the scene was told to hold A; the reader goes Back to home before it landed
      expect(tripFor('paper', home, phase, A, { from: A, to: '/rmh-research' }).act).toBe('release');
    });

    it(`holds again when Back returns to the address being left during ${phase}`, () => {
      // the scene was told to go home from A and is on its way; Back is pressed to A, the same pathname as the one left
      expect(tripFor('home', paper, phase, null, { from: A, to: A }).act).toBe('hold');
    });

    it(`holds the second sheet when another is clicked during ${phase}`, () => {
      expect(tripFor('paper', paper, phase, A, { from: A, to: B }).act).toBe('hold');
      // even the same address again: the scene is not at it yet
      expect(tripFor('paper', paper, phase, B, { from: A, to: B }).act).toBe('hold');
    });

    it(`leaves a trip to home alone during ${phase} when the scene is already going to the room`, () => {
      expect(tripFor('paper', home, phase, null, { from: A, to: '/rmh-research' }).act).toBe('level');
    });
  }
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
