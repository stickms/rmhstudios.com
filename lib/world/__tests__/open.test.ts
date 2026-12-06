// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { WORLD_MIN_WIDTH, worldAvailable } from '../open';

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
