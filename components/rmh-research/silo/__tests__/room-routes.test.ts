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
import { inRoom, ROOM_ROUTES, ROOM_STATUS, roomRouteFor } from '../room-routes';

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

  it('hangs every other page in the row under the ring, at level 0', () => {
    for (const [id, row] of Object.entries(ROOM_ROUTES)) {
      if (row.sectionIndex !== null || row.key === 'home' || row.redirect) continue;
      expect(row.from, id).toBe('below');
      expect(row.level, id).toBe(0);
    }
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
