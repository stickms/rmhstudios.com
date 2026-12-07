// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { armableNow, worldAvailable, worldStill, worldWide } from '../open';

/** A page as `worldAvailable` reads it: the root's class list and the main column. */
const page = (o: { appRoute?: boolean; main?: boolean }) =>
  ({
    documentElement: { classList: { contains: (c: string) => c === 'app-route' && !!o.appRoute } },
    querySelector: (sel: string) => (sel === '#main-content' && o.main !== false ? {} : null),
  }) as unknown as Document;

describe('worldAvailable', () => {
  it('opens on a site page at every width, phones included (owner, 2026-12-06: "ensure the 3d works fully on mobile")', () =>
    expect(worldAvailable(page({}))).toBe(true));
  it('never in a full-screen app, nor on a page without a main column', () => {
    expect(worldAvailable(page({ appRoute: true }))).toBe(false);
    expect(worldAvailable(page({ main: false }))).toBe(false);
  });
  it('without a document, no', () => expect(worldAvailable(undefined)).toBe(false));
});

/** A page as the arming checks read it: the window's width, reduced motion, and the flyover setting on the root. */
const env = (o: { width: number; reduced?: boolean; flyover?: string }) =>
  ({
    documentElement: {
      classList: { contains: () => false },
      getAttribute: (a: string) => (a === 'data-flyover' ? (o.flyover ?? null) : null),
    },
    querySelector: (sel: string) => (sel === '#main-content' ? {} : null),
    defaultView: {
      innerWidth: o.width,
      matchMedia: (q: string) => {
        const min = /min-width:\s*(\d+)px/.exec(q);
        return { matches: min ? o.width >= Number(min[1]) : q.includes('reduced-motion') ? !!o.reduced : false };
      },
    },
  }) as unknown as Document;

describe('armableNow: asked again at each first scroll of an armed page', () => {
  it('bends a page with motion on at every width, a phone\'s included', () => {
    for (const width of [360, 390, 768, 1024, 1440]) {
      expect(worldWide()).toBe(true);
      expect(armableNow(env({ width }))).toBe(true);
    }
  });
  it('not once reduced motion, the flyover setting off or Globe motion Still (which sets it) is on', () => {
    expect(worldStill(env({ width: 390, reduced: true }))).toBe(true);
    expect(worldStill(env({ width: 1280, flyover: 'off' }))).toBe(true);
    expect(armableNow(env({ width: 390, reduced: true }))).toBe(false);
    expect(armableNow(env({ width: 1280, flyover: 'off' }))).toBe(false);
  });
  it('without a document, no', () => expect(armableNow(undefined)).toBe(false));
});
