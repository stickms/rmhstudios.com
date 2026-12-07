import { describe, expect, it } from 'vitest';
import { COURSES, MENU_PRICE_SEK as MENU_FROM_MENU } from '@/lib/rebar-rutabaga/menu';
import { COURSE_IDS, isCourseId, rebarSitemapRoutes } from '@/lib/rebar-rutabaga/course-ids';
import { JUICE_PAIRING_SEK, MENU_PRICE_SEK, WINE_PAIRING_SEK } from '@/lib/rebar-rutabaga/prices';
import { LEAVES_PASS_MIN, SEATING_MIN } from '../KitchenPage';

describe('the course allow-list', () => {
  it('is the menu, in running order', () => {
    expect([...COURSE_IDS]).toEqual(COURSES.map((c) => c.id));
    expect(COURSES.map((c) => c.no)).toEqual([1, 2, 3, 4, 5, 6, 7, 8, 9]);
  });

  it('accepts the nine ids and refuses anything else', () => {
    for (const id of COURSE_IDS) expect(isCourseId(id)).toBe(true);
    for (const bad of ['', 'Gravel', 'gravel/', '../gravel', 'rutabaga', 'constructor', 'toString']) {
      expect(isCourseId(bad)).toBe(false);
    }
  });

  it('gives each course one sitemap entry under the new address', () => {
    const locs = rebarSitemapRoutes().map((r) => r.loc);
    expect(locs).toHaveLength(9);
    expect(locs).toContain('/rebar-rutabaga/menu/rutabaga-400');
    expect(locs.every((l) => l.startsWith('/rebar-rutabaga/menu/'))).toBe(true);
  });

  it('has exactly one signature course', () => {
    expect(COURSES.filter((c) => c.signature).map((c) => c.id)).toEqual(['rutabaga-400']);
  });
});

describe('prices', () => {
  it('are one set of numbers, re-exported by menu.ts', () => {
    expect(MENU_FROM_MENU).toBe(MENU_PRICE_SEK);
    expect([MENU_PRICE_SEK, WINE_PAIRING_SEK, JUICE_PAIRING_SEK]).toEqual([1450, 950, 650]);
  });
});

describe('the service clock', () => {
  it('sends nine courses in order, inside the 2 h 50 min seating', () => {
    expect(LEAVES_PASS_MIN).toHaveLength(COURSES.length);
    for (let i = 1; i < LEAVES_PASS_MIN.length; i++)
      expect(LEAVES_PASS_MIN[i]!).toBeGreaterThan(LEAVES_PASS_MIN[i - 1]!);
    expect(LEAVES_PASS_MIN.at(-1)!).toBeLessThan(SEATING_MIN);
    expect(SEATING_MIN).toBe(170);
  });
});
