// @vitest-environment node
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { clearFlat, isMarkedFlat, isWorldRoute, markFlat } from '../where';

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
