// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { worldAvailable } from '../open';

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
