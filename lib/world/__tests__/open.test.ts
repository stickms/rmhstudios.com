// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { armableNow, WORLD_MIN_WIDTH, worldAvailable, worldStill, worldWide } from '../open';

/** A page as `worldAvailable` reads it: the root's class list, the main column, and the window's width query. */
const page = (o: { appRoute?: boolean; main?: boolean; wide?: boolean | null }) => {
  const asked: string[] = [];
  const doc = {
    documentElement: { classList: { contains: (c: string) => c === 'app-route' && !!o.appRoute } },
    querySelector: (sel: string) => (sel === '#main-content' && o.main !== false ? {} : null),
    defaultView:
      o.wide === null
        ? undefined
        : {
            matchMedia: (q: string) => {
              asked.push(q);
              return { matches: !!o.wide };
            },
          },
  } as unknown as Document;
  return { doc, asked };
};

describe('worldAvailable', () => {
  it('opens on a site page 1024px or wider', () => {
    const { doc, asked } = page({ wide: true });
    expect(worldAvailable(doc)).toBe(true);
    expect(asked).toEqual([WORLD_MIN_WIDTH]);
    expect(WORLD_MIN_WIDTH).toBe('(min-width: 1024px)');
  });
  it('never on a phone or a narrow window, whoever asks (`~`, `?world`, the button)', () =>
    expect(worldAvailable(page({ wide: false }).doc)).toBe(false));
  it('never in a full-screen app, nor on a page without a main column', () => {
    expect(worldAvailable(page({ wide: true, appRoute: true }).doc)).toBe(false);
    expect(worldAvailable(page({ wide: true, main: false }).doc)).toBe(false);
  });
  it('without a document, no', () => expect(worldAvailable(undefined)).toBe(false));
});

/** A page as the arming checks read it: wide or not, reduced motion, and the flyover setting on the root. */
const env = (o: { wide: boolean; reduced?: boolean; flyover?: string }) =>
  ({
    documentElement: {
      classList: { contains: () => false },
      getAttribute: (a: string) => (a === 'data-flyover' ? (o.flyover ?? null) : null),
    },
    querySelector: (sel: string) => (sel === '#main-content' ? {} : null),
    defaultView: { matchMedia: (q: string) => ({ matches: q === WORLD_MIN_WIDTH ? o.wide : q.includes('reduced-motion') ? !!o.reduced : false }) },
  }) as unknown as Document;

describe('armableNow: asked again at each first scroll of an armed page', () => {
  it('bends a wide page with motion on', () => expect(armableNow(env({ wide: true }))).toBe(true));
  it('not once the window has gone under 1024px', () => {
    expect(worldWide(env({ wide: false }))).toBe(false);
    expect(armableNow(env({ wide: false }))).toBe(false);
  });
  it('not once reduced motion, the flyover setting off or Globe motion Still (which sets it) is on', () => {
    expect(worldStill(env({ wide: true, reduced: true }))).toBe(true);
    expect(worldStill(env({ wide: true, flyover: 'off' }))).toBe(true);
    expect(armableNow(env({ wide: true, reduced: true }))).toBe(false);
    expect(armableNow(env({ wide: true, flyover: 'off' }))).toBe(false);
  });
  it('without a document, no', () => expect(armableNow(undefined)).toBe(false));
});
