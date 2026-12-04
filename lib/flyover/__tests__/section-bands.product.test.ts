/**
 * The reading surfaces' section bands (Sprint 16, 26; FR-3): an `h2` makes a section on a page without stations, a page
 * with stations gets only its opening, nothing is counted twice, and the opening's name is translatable. Pure functions on
 * synthetic planes.
 */
import { afterEach, describe, expect, it } from 'vitest';
import { BAND_SOURCES } from '../band-sources';
import { MIN_SECTIONS, sectionBands, setSectionBandLabels } from '../bands/section-bands';
import type { Plane, PlaneKind } from '../types';

let nextId = 1;
function plane(y: number, kind: PlaneKind, tag: string, text = '', h = 40): Plane {
  return {
    id: nextId++,
    el: { tagName: tag, textContent: text } as unknown as HTMLElement,
    kind,
    rect: { x: 0, y, w: 600, h },
    pose: { lift: 0, stand: 0, yaw: 0, raise: 0 },
    band: -1,
    meta: { interactive: false },
  };
}

afterEach(() => setSectionBandLabels({}));

describe('section bands without stations (news front, library, my reading)', () => {
  const page = [
    plane(0, 'title', 'H1', 'Library'),
    plane(100, 'heading', 'H2', 'Curated', 30),
    plane(140, 'row', 'DIV', '', 400),
    plane(560, 'heading', 'H2', '  Community   uploads ', 30),
    plane(600, 'row', 'DIV', '', 300),
    plane(920, 'heading', 'H2', 'Playlists', 30),
    plane(960, 'row', 'DIV', '', 200),
  ];

  it('runs a band from each h2 to the next and the last to the foot of the last plane', () => {
    const bands = sectionBands(page);
    expect(bands.map((b) => [b.label, b.start, b.end, b.tone])).toEqual([
      ['Curated', 100, 560, 0],
      ['Community uploads', 560, 920, 1],
      ['Playlists', 920, 1160, 0],
    ]);
    expect(new Set(bands.map((b) => b.id)).size).toBe(3);
  });

  it('ignores an h3, the title and an h2 with no words; it needs two sections to divide a page', () => {
    expect(MIN_SECTIONS).toBe(2);
    expect(
      sectionBands([plane(0, 'title', 'H1', 'News'), plane(80, 'heading', 'H2', 'Latest'), plane(120, 'row', 'DIV')]),
    ).toEqual([]);
    const withNoise = [plane(0, 'heading', 'H3', 'Aside'), plane(60, 'heading', 'H2', ''), ...page];
    expect(sectionBands(withNoise)).toHaveLength(3);
  });

  it('orders by position whatever order the planes come in, and is empty for no planes', () => {
    expect(sectionBands([...page].reverse()).map((b) => b.label)).toEqual([
      'Curated',
      'Community uploads',
      'Playlists',
    ]);
    expect(sectionBands([])).toEqual([]);
  });
});

describe('a page with stations (an article, the site history)', () => {
  const article = [
    plane(0, 'title', 'H1', 'A Log'),
    plane(80, 'row', 'DIV', '', 120),
    plane(220, 'prose', 'P', '', 100),
    plane(340, 'prose', 'P', '', 100),
    plane(480, 'station', 'H2', 'First', 30),
    plane(530, 'prose', 'P', '', 100),
    plane(900, 'station', 'H2', 'Second', 30),
  ];

  it('adds only the opening: the prose above the first station, ending where the first station begins', () => {
    expect(sectionBands(article)).toEqual([
      { id: 'section-intro', start: 220, end: 480, label: 'Introduction', tone: 1 },
    ]);
  });

  it('adds nothing when no prose precedes the first station, nor when a station is first', () => {
    expect(sectionBands(article.filter((p) => p.kind !== 'prose' || p.rect.y > 480))).toEqual([]);
    expect(sectionBands([plane(0, 'station', 'H2', 'March 2026'), plane(40, 'row', 'ARTICLE', '', 300)])).toEqual([]);
  });

  it('never repeats a section the stations already make: h2 headings on such a page are not bands', () => {
    const mixed = [...article, plane(1000, 'heading', 'H2', 'Stray')];
    expect(sectionBands(mixed).map((b) => b.id)).toEqual(['section-intro']);
  });

  it('counts only prose inside the surface that holds the first station, not the page header above it', () => {
    const inside = new Set<unknown>();
    const root = { contains: (el: unknown) => inside.has(el) };
    const inSurface = (p: Plane): Plane => {
      inside.add(p.el);
      return p;
    };
    const station = inSurface(plane(480, 'station', 'H2', 'First', 30));
    (station.el as unknown as { closest: () => unknown }).closest = () => root;
    const header = plane(220, 'prose', 'DETAILS', 'Contents', 60);
    expect(sectionBands([plane(0, 'title', 'H1', 'A Log'), header, station])).toEqual([]);
    const lead = inSurface(plane(300, 'prose', 'P', '', 100));
    expect(sectionBands([header, lead, station])).toEqual([
      { id: 'section-intro', start: 300, end: 480, label: 'Introduction', tone: 1 },
    ]);
  });

  it('takes the opening’s name from the labels the app loaded, keeping English for a missing key', () => {
    setSectionBandLabels({ 'reading-band-intro': 'Einführung' });
    expect(sectionBands(article)[0]?.label).toBe('Einführung');
    setSectionBandLabels({ 'reading-band-intro': '' });
    expect(sectionBands(article)[0]?.label).toBe('Introduction');
  });
});

describe('the registry', () => {
  it('registers sectionBands for the reading kind only', () => {
    expect(BAND_SOURCES.reading).toBe(sectionBands);
    expect(BAND_SOURCES.feed).not.toBe(sectionBands);
  });
});
