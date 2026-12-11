// @vitest-environment node
/** The navigation data: every page is listed once in the sections and once in the reading order, and previous and next agree. */
import { describe, expect, it } from 'vitest';
import { CAPABILITY_IDS, DEEPLINK_PAGES, REGION_IDS } from '@/lib/deeplink/site';
import { NAV_PAGES, NAV_SECTIONS, READING_ORDER, adjacentPages, crumbsOf, sectionOfPath, sectionPages } from '@/lib/deeplink/nav';

const everyPage = [
  ...DEEPLINK_PAGES.map((p) => `/deeplink/${p}`),
  ...CAPABILITY_IDS.map((c) => `/deeplink/capabilities/${c}`),
  ...REGION_IDS.map((r) => `/deeplink/atlas/${r}`),
].sort();

describe('the navigation data', () => {
  it('lists every page exactly once in the sections', () => {
    expect([...NAV_PAGES].sort()).toEqual(everyPage);
  });
  it('lists every page exactly once in the reading order', () => {
    expect([...READING_ORDER].sort()).toEqual(everyPage);
  });
  it('gives every section at least one page and a group no page of its own', () => {
    for (const s of NAV_SECTIONS) expect(s.items.length + (s.to ? 1 : 0), s.id).toBeGreaterThan(0);
    expect(NAV_SECTIONS.filter((s) => !s.to).map((s) => s.id)).toEqual(['research', 'about']);
  });
  it('makes previous and next symmetric along the whole order', () => {
    READING_ORDER.forEach((p, i) => {
      const { prev, next } = adjacentPages(p);
      expect(prev, p).toBe(READING_ORDER[i - 1]);
      expect(next, p).toBe(READING_ORDER[i + 1]);
      if (next) expect(adjacentPages(next).prev, p).toBe(p);
      if (prev) expect(adjacentPages(prev).next, p).toBe(p);
    });
    expect(adjacentPages('/deeplink/overview').prev).toBeUndefined();
    expect(adjacentPages('/deeplink/glossary').next).toBeUndefined();
  });
  it('puts every page in a section and gives children a crumb under their section', () => {
    for (const p of everyPage) expect(sectionOfPath(p), p).toBeDefined();
    expect(crumbsOf('/deeplink/capabilities/signal-quality')).toMatchObject({ section: { id: 'capabilities' }, page: '/deeplink/capabilities/signal-quality' });
    expect(crumbsOf('/deeplink/capabilities/')?.page).toBeUndefined();
    expect(crumbsOf('/deeplink/nowhere')).toBeUndefined();
  });
  it('lists a section\'s pages only where it has several', () => {
    expect(sectionPages('/deeplink/methods')?.pages).toHaveLength(3);
    expect(sectionPages('/deeplink/instrument')).toBeUndefined();
    expect(sectionPages('/deeplink/atlas/motor')?.pages).toHaveLength(REGION_IDS.length + 1);
  });
});
