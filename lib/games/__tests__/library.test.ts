import { describe, expect, it } from 'vitest';
import { listCuratedBuilds, type CuratedBuild } from '@/lib/builds/curated';
import { filterRail, groupRail, heroSource, isOffSite, splitByKind } from '@/lib/games/library';

const build = (
  over: Partial<CuratedBuild> & {
    id: string;
  },
): CuratedBuild => ({
  slug: over.id,
  title: over.id,
  description: '',
  longDescription: '',
  thumbnailUrl: null,
  bannerUrl: null,
  href: `/${over.id}`,
  tags: [],
  kind: 'game',
  hue: 10,
  ...over,
});

const items = [
  build({
    id: 'zeta',
    title: 'Zeta Racer',
    tags: ['Racing'],
  }),
  build({
    id: 'alpha',
    title: 'Alpha Quest',
    tags: ['RPG'],
  }),
  build({
    id: 'beta',
    title: 'Beta Notes',
    kind: 'app',
    tags: ['Notes', 'Productivity'],
  }),
];

describe('filterRail', () => {
  it('filters by kind', () => {
    expect(
      filterRail(items, {
        kind: 'app',
        search: '',
      }).map((b) => b.id),
    ).toEqual(['beta']);
    expect(
      filterRail(items, {
        kind: 'game',
        search: '',
      }).map((b) => b.id),
    ).toEqual(['zeta', 'alpha']);
    expect(
      filterRail(items, {
        kind: 'all',
        search: '',
      }),
    ).toHaveLength(3);
  });

  it('searches title and tags, ignoring case and surrounding space', () => {
    expect(
      filterRail(items, {
        kind: 'all',
        search: '  ALPHA ',
      }).map((b) => b.id),
    ).toEqual(['alpha']);
    expect(
      filterRail(items, {
        kind: 'all',
        search: 'productiv',
      }).map((b) => b.id),
    ).toEqual(['beta']);
    expect(
      filterRail(items, {
        kind: 'all',
        search: 'nothing-matches',
      }),
    ).toEqual([]);
  });
});

describe('groupRail', () => {
  it('puts recents first in the order given and the rest A-Z by title', () => {
    const { recent, rest } = groupRail(items, ['zeta', 'missing', 'beta']);
    expect(recent.map((b) => b.id)).toEqual(['zeta', 'beta']);
    expect(rest.map((b) => b.id)).toEqual(['alpha']);
  });

  it('lists everything A-Z when there are no recents', () => {
    expect(groupRail(items, []).rest.map((b) => b.id)).toEqual(['alpha', 'beta', 'zeta']);
  });
});

describe('heroSource', () => {
  it('prefers the banner, then the cropped card image, then the hue tile', () => {
    expect(
      heroSource(
        build({
          id: 'a',
          bannerUrl: '/b.webp',
          thumbnailUrl: '/c.webp',
        }),
      ),
    ).toEqual({
      kind: 'banner',
      src: '/b.webp',
      hue: 10,
    });
    expect(
      heroSource(
        build({
          id: 'a',
          thumbnailUrl: '/c.webp',
        }),
      ),
    ).toEqual({
      kind: 'cropped-card',
      src: '/c.webp',
      hue: 10,
    });
    expect(
      heroSource(
        build({
          id: 'a',
        }),
      ),
    ).toEqual({
      kind: 'tile',
      src: null,
      hue: 10,
    });
  });
});

describe('isOffSite', () => {
  it('is true for an absolute URL and false for a site path', () => {
    expect(isOffSite('https://discord.gg/ZdfhdAKVSf')).toBe(true);
    expect(isOffSite('http://example.com/play')).toBe(true);
    expect(isOffSite('//cdn.example.com/x')).toBe(true);
    expect(isOffSite('/altair')).toBe(false);
    expect(isOffSite('/rmhtube/abc')).toBe(false);
  });
});

describe('splitByKind', () => {
  it('sorts titles into games and apps and keeps the order it was given', () => {
    const { games, apps } = splitByKind(items);
    expect(games.map((b) => b.id)).toEqual(['zeta', 'alpha']);
    expect(apps.map((b) => b.id)).toEqual(['beta']);
  });

  it('puts every listed title in exactly one of the two', () => {
    const listed = listCuratedBuilds();
    const { games, apps } = splitByKind(listed);
    expect(games.length + apps.length).toBe(listed.length);
    expect(games.length).toBeGreaterThan(0);
    expect(apps.length).toBeGreaterThan(0);
  });
});

describe('what the library lists', () => {
  it('leaves services to /services', () => {
    const ids = listCuratedBuilds().map((b) => b.id);
    expect(ids).not.toContain('rmhhomes');
    expect(ids).not.toContain('rmexchange');
  });

  it('lists Team Fortress 2, its HUD editor and its loadout previewer as titles of their own', () => {
    const byId = new Map(listCuratedBuilds().map((b) => [b.id, b]));
    expect([byId.get('rmh-tf2')?.kind, byId.get('rmh-tf2')?.href]).toEqual(['game', '/tf2/play']);
    expect([byId.get('rmh-tf2-hud')?.kind, byId.get('rmh-tf2-hud')?.href]).toEqual(['app', '/tf2/hud-editor']);
    expect([byId.get('rmh-tf2-loadout')?.kind, byId.get('rmh-tf2-loadout')?.href]).toEqual(['app', '/tf2/loadout']);
  });
});
