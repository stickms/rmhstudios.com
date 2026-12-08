// @vitest-environment node
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  armsOnArrival,
  asksOnArrival,
  clearFlat,
  deviceCarries,
  deviceTraits,
  FACE_TEXTURE,
  isMarkedFlat,
  isWorldRoute,
  markFlat,
  worldClosed,
} from '../where';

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
  const env = { carries: true, still: false };
  beforeEach(() => {
    const m = new Map<string, string>();
    vi.stubGlobal('sessionStorage', {
      getItem: (k: string) => m.get(k) ?? null,
      setItem: (k: string, v: string) => void m.set(k, v),
      removeItem: (k: string) => void m.delete(k),
    });
  });
  afterEach(() => vi.unstubAllGlobals());
  it('arms at /', () => expect(armsOnArrival('/', '', env)).toBe(true));
  it('arms every feed page, never a detail page or /explore', () => {
    for (const p of ['/u/alice', '/c/makers', '/tag/art', '/feeds/abc', '/lists/xyz', '/news', '/saves']) {
      expect(armsOnArrival(p, '', env)).toBe(true);
    }
    for (const p of ['/explore', '/u/alice/post/123', '/news/some-story']) expect(armsOnArrival(p, '', env)).toBe(false);
  });
  it('Back marks the page flat, and a return does not arm', () => {
    worldClosed('leave', '/');
    expect(isMarkedFlat('/')).toBe(true);
    expect(armsOnArrival('/', '', env)).toBe(false);
  });
  it('closing for Explore on ~ does not mark, so the page stays armed', () => {
    worldClosed('yield', '/');
    expect(isMarkedFlat('/')).toBe(false);
    expect(armsOnArrival('/', '', env)).toBe(true);
  });
  it('following a link does not mark, so a return is armed again', () => {
    worldClosed('follow', '/');
    expect(isMarkedFlat('/')).toBe(false);
    expect(armsOnArrival('/', '', env)).toBe(true);
  });
  it('Back on one page leaves the others armed', () => {
    worldClosed('leave', '/');
    expect(armsOnArrival('/news', '', env)).toBe(true);
  });
  it('"Open in 3D" clears the mark, so the page arms again', () => {
    worldClosed('leave', '/u/alice');
    clearFlat('/u/alice');
    expect(armsOnArrival('/u/alice', '', env)).toBe(true);
  });
  it('a q param blocks arming', () => expect(armsOnArrival('/', '?q=art', env)).toBe(false));
  it('a device that cannot carry the world blocks it', () =>
    expect(armsOnArrival('/', '', { carries: false, still: false })).toBe(false));
  it('motion off (reduced motion, Globe motion Still) blocks it', () =>
    expect(armsOnArrival('/', '', { carries: true, still: true })).toBe(false));
  it('?world does not arm a page that is not a feed', () => expect(armsOnArrival('/explore', '?world', env)).toBe(false));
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
  it('asks anywhere and at any width, even on a page read flat', () => {
    worldClosed('leave', '/');
    expect(asksOnArrival('?world')).toBe(true);
    expect(asksOnArrival('?world=1')).toBe(true);
  });
  it('a plain address asks for nothing', () => expect(asksOnArrival('?q=art')).toBe(false));
});

describe('who gets the world (owner, 2026-12-06: "ensure the 3d works fully on mobile")', () => {
  it('a device that reports nothing carries it, at any width', () => expect(deviceCarries({})).toBe(true));
  it('no WebGL, or a failed context, does not', () => expect(deviceCarries({ webgl: false })).toBe(false));
  it('2 GiB of memory or less does not; more does', () => {
    expect(deviceCarries({ deviceMemory: 2 })).toBe(false);
    expect(deviceCarries({ deviceMemory: 0.5 })).toBe(false);
    expect(deviceCarries({ deviceMemory: 4 })).toBe(true);
  });
  it('asking to save data does not', () => expect(deviceCarries({ saveData: true })).toBe(false));
  it('textures smaller than a face needs do not', () => {
    expect(deviceCarries({ webgl: true, maxTextureSize: FACE_TEXTURE / 2 })).toBe(false);
    expect(deviceCarries({ webgl: true, maxTextureSize: FACE_TEXTURE })).toBe(true);
    expect(deviceCarries({ webgl: true, maxTextureSize: 16384 })).toBe(true);
  });
  it('reads memory and data saving from navigator, where reported', () => {
    expect(deviceTraits({ deviceMemory: 2, connection: { saveData: true } })).toEqual({ deviceMemory: 2, saveData: true });
    expect(deviceTraits({})).toEqual({ deviceMemory: undefined, saveData: false });
    expect(deviceTraits(undefined)).toEqual({ deviceMemory: undefined, saveData: false });
    expect(deviceCarries(deviceTraits({ deviceMemory: 8, connection: { saveData: false } }))).toBe(true);
  });
});
