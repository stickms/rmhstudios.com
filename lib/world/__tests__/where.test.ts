// @vitest-environment node
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { clearFlat, isMarkedFlat, isWorldRoute, markFlat, opensOnArrival, worldClosed } from '../where';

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

describe('opening on arrival', () => {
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
  it('opens at /', () => expect(opensOnArrival('/', '', wide)).toBe(true));
  it('does not open on /explore', () => expect(opensOnArrival('/explore', '', wide)).toBe(false));
  it('Back marks the page flat, and a return does not open', () => {
    worldClosed('leave', '/');
    expect(isMarkedFlat('/')).toBe(true);
    expect(opensOnArrival('/', '', wide)).toBe(false);
  });
  it('following a link does not mark', () => {
    worldClosed('follow', '/');
    expect(isMarkedFlat('/')).toBe(false);
    expect(opensOnArrival('/', '', wide)).toBe(true);
  });
  it('Back on one page leaves the others opening', () => {
    worldClosed('leave', '/');
    expect(opensOnArrival('/news', '', wide)).toBe(true);
  });
  it('a q param blocks the open', () => expect(opensOnArrival('/', '?q=art', wide)).toBe(false));
  it('a narrow window blocks it', () => expect(opensOnArrival('/', '', { wide: false, still: false })).toBe(false));
  it('motion off blocks it', () => expect(opensOnArrival('/', '', { wide: true, still: true })).toBe(false));
  it('?world opens anywhere, even flat or with motion off, but never on a narrow window', () => {
    worldClosed('leave', '/');
    expect(opensOnArrival('/explore', '?world', { wide: true, still: true })).toBe(true);
    expect(opensOnArrival('/', '?world=1', wide)).toBe(true);
    expect(opensOnArrival('/explore', '?world', { wide: false, still: false })).toBe(false);
    expect(opensOnArrival('/', '?world', { wide: false, still: true })).toBe(false);
  });
});
