// @vitest-environment node
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { armsOnArrival, asksOnArrival, clearFlat, isMarkedFlat, isWorldRoute, markFlat, worldClosed } from '../where';

describe('isWorldRoute', () => {
  it.each(['/', '/u/alice', '/c/makers', '/tag/art', '/feeds/abc', '/lists/xyz', '/news', '/saves'])('%s opens', (p) =>
    expect(isWorldRoute(p)).toBe(true));
  it.each(['/explore', '/u/alice/post/123', '/settings', '/news/some-story', '/c/makers/wiki', '/games'])(
    '%s stays flat', (p) => expect(isWorldRoute(p)).toBe(false));
  it('ignores a trailing slash', () => expect(isWorldRoute('/u/alice/')).toBe(true));
});
describe('flat marks', () => {
  beforeEach(() => {
    const m = new Map<string, string>();
    vi.stubGlobal('sessionStorage', {
      getItem: (k: string) => m.get(k) ?? null,
      setItem: (k: string, v: string) => void m.set(k, v),
      removeItem: (k: string) => void m.delete(k),
    });
  });
  afterEach(() => vi.unstubAllGlobals());
  it('marks one page only', () => {
    markFlat('/u/alice');
    expect(isMarkedFlat('/u/alice')).toBe(true);
    expect(isMarkedFlat('/u/bob')).toBe(false);
  });
  it('treats a trailing slash as the same page', () => {
    markFlat('/u/alice/');
    expect(isMarkedFlat('/u/alice')).toBe(true);
  });
  it('clears', () => {
    markFlat('/');
    clearFlat('/');
    expect(isMarkedFlat('/')).toBe(false);
  });
  it('nothing is marked until markFlat is called', () => expect(isMarkedFlat('/')).toBe(false));
});

describe('arriving armed (owner, 2026-12-06: the feed starts 2D and becomes 3D as the reader scrolls)', () => {
  const wide = { wide: true, still: false };
  beforeEach(() => {
    const m = new Map<string, string>();
    vi.stubGlobal('sessionStorage', {
      getItem: (k: string) => m.get(k) ?? null,
      setItem: (k: string, v: string) => void m.set(k, v),
      removeItem: (k: string) => void m.delete(k),
    });
  });
  afterEach(() => vi.unstubAllGlobals());
  it('arms at /', () => expect(armsOnArrival('/', '', wide)).toBe(true));
  it('arms every feed page, never a detail page or /explore', () => {
    for (const p of ['/u/alice', '/c/makers', '/tag/art', '/feeds/abc', '/lists/xyz', '/news', '/saves']) {
      expect(armsOnArrival(p, '', wide)).toBe(true);
    }
    for (const p of ['/explore', '/u/alice/post/123', '/news/some-story']) expect(armsOnArrival(p, '', wide)).toBe(false);
  });
  it('Back marks the page flat, and a return does not arm', () => {
    worldClosed('leave', '/');
    expect(isMarkedFlat('/')).toBe(true);
    expect(armsOnArrival('/', '', wide)).toBe(false);
  });
  it('closing for Explore on ~ does not mark, so the page stays armed', () => {
    worldClosed('yield', '/');
    expect(isMarkedFlat('/')).toBe(false);
    expect(armsOnArrival('/', '', wide)).toBe(true);
  });
  it('following a link does not mark, so a return is armed again', () => {
    worldClosed('follow', '/');
    expect(isMarkedFlat('/')).toBe(false);
    expect(armsOnArrival('/', '', wide)).toBe(true);
  });
  it('Back on one page leaves the others armed', () => {
    worldClosed('leave', '/');
    expect(armsOnArrival('/news', '', wide)).toBe(true);
  });
  it('"Open in 3D" clears the mark, so the page arms again', () => {
    worldClosed('leave', '/u/alice');
    clearFlat('/u/alice');
    expect(armsOnArrival('/u/alice', '', wide)).toBe(true);
  });
  it('a q param blocks arming', () => expect(armsOnArrival('/', '?q=art', wide)).toBe(false));
  it('a narrow window blocks it', () => expect(armsOnArrival('/', '', { wide: false, still: false })).toBe(false));
  it('motion off (reduced motion, Globe motion Still) blocks it', () =>
    expect(armsOnArrival('/', '', { wide: true, still: true })).toBe(false));
  it('?world does not arm a page that is not a feed', () => expect(armsOnArrival('/explore', '?world', wide)).toBe(false));
});

describe('asking by address (?world)', () => {
  beforeEach(() => {
    const m = new Map<string, string>();
    vi.stubGlobal('sessionStorage', {
      getItem: (k: string) => m.get(k) ?? null,
      setItem: (k: string, v: string) => void m.set(k, v),
      removeItem: (k: string) => void m.delete(k),
    });
  });
  afterEach(() => vi.unstubAllGlobals());
  it('asks anywhere, even on a page read flat or with motion off, but never on a narrow window', () => {
    worldClosed('leave', '/');
    expect(asksOnArrival('?world', { wide: true, still: true })).toBe(true);
    expect(asksOnArrival('?world=1', { wide: true, still: false })).toBe(true);
    expect(asksOnArrival('?world', { wide: false, still: false })).toBe(false);
    expect(asksOnArrival('?world', { wide: false, still: true })).toBe(false);
  });
  it('a plain address asks for nothing', () => expect(asksOnArrival('?q=art', { wide: true, still: false })).toBe(false));
});
