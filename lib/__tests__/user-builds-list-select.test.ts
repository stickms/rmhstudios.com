/**
 * WS4 — the build-card list routes select card columns, not whole rows.
 *
 * `GET /api/user-builds` and `/featured` used `include`, which pulls every
 * scalar including the markdown `readme`. The routes' mappers define what a card
 * reads; this test pins the select to exactly that set so a field added to the
 * response without being selected (it would silently become `undefined`) fails
 * here.
 */
import { describe, it, expect } from 'vitest';
import { readFileSync } from 'node:fs';
import { buildCardSelect, cardGatedLinks } from '@/lib/user-builds-list';

const ROUTES = ['lib/api/routes/user-builds.server.ts', 'lib/api/routes/user-builds.featured.server.ts'];

describe('build card select', () => {
  it('never selects the readme or admin bookkeeping', () => {
    const keys = Object.keys(buildCardSelect(null));
    for (const heavy of ['readme', 'isCurated', 'position', 'updatedAt']) {
      expect(keys).not.toContain(heavy);
    }
  });

  it('includes the viewer like and unlock lookups only for a signed-in viewer', () => {
    expect('likes' in buildCardSelect(null)).toBe(false);
    expect('unlocks' in buildCardSelect(null)).toBe(false);
    expect(buildCardSelect('u1').likes).toEqual({ where: { userId: 'u1' }, select: { id: true } });
    expect(buildCardSelect('u1').unlocks).toEqual({ where: { userId: 'u1' }, select: { id: true } });
  });

  it('selects what the marketplace gate reads', () => {
    const keys = Object.keys(buildCardSelect(null));
    for (const field of ['price', 'userId', 'repoUrl', 'demoUrl']) expect(keys).toContain(field);
  });

  describe('a paid build card carries no repo or demo link unless the viewer may see them', () => {
    const links = { repoUrl: 'https://git.example/r', demoUrl: 'https://demo.example' };
    const paid = { userId: 'owner', price: 50, ...links };

    it('hides them from an anonymous viewer and from a member who has not unlocked', () => {
      expect(cardGatedLinks(paid, null)).toEqual({ repoUrl: null, demoUrl: null });
      expect(cardGatedLinks({ ...paid, unlocks: [] }, 'someone')).toEqual({ repoUrl: null, demoUrl: null });
    });

    it('shows them to the owner and to a buyer', () => {
      expect(cardGatedLinks({ ...paid, unlocks: [] }, 'owner')).toEqual(links);
      expect(cardGatedLinks({ ...paid, unlocks: [{ id: 'u' }] }, 'buyer')).toEqual(links);
    });

    it('shows a free build to everyone', () => {
      expect(cardGatedLinks({ ...paid, price: null }, null)).toEqual(links);
      expect(cardGatedLinks({ ...paid, price: 0 }, null)).toEqual(links);
    });
  });

  it.each(ROUTES)('%s: the card mapper never copies the paid links straight off the row', (route) => {
    const src = readFileSync(route, 'utf8');
    // The mapper alone: the create response further down is the owner's own build.
    const start = Math.max(src.indexOf('.map((build: any)'), src.indexOf('function cardOf(build: any'));
    const end = src.indexOf('export const route');
    const mapper = end > start ? src.slice(start, end) : src.slice(start);
    expect(mapper).not.toMatch(/\b(repoUrl|demoUrl):\s*build\.(repoUrl|demoUrl)/);
    expect(mapper).toContain('cardGatedLinks(build');
  });

  it.each(ROUTES)('%s: every build.<field> the mapper reads is selected', (route) => {
    const src = readFileSync(route, 'utf8');
    // Restrict to the mapper: an inline `.map((build: any) =>`, or the list route's `cardOf(build: any`,
    // which both of its sorts share.
    const start = Math.max(
      src.indexOf('.map((build: any)'),
      src.indexOf('function cardOf(build: any'),
    );
    expect(start).toBeGreaterThan(-1);
    const mapper = src.slice(start);
    const read = new Set([...mapper.matchAll(/\bbuild\.(\w+)/g)].map((m) => m[1]));
    expect(read.size).toBeGreaterThan(10);
    const selected = new Set(Object.keys(buildCardSelect('u1')));
    for (const field of read) expect(selected, `${route} reads build.${field}`).toContain(field);
  });
});
