// @vitest-environment node
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { LATELY_KEY, LATELY_MAX, isLatelyHref, pushLately, readLately, validLately, withLately, type LatelyEntry } from '../paper/lately';

const entry = (n: number, over: Partial<LatelyEntry> = {}): LatelyEntry => ({
  href: `/rmh-research/paper/W${n}`,
  kind: 'Paper',
  title: `Title ${n}`,
  meta: `Meta ${n}`,
  ...over,
});

describe('which addresses are kept', () => {
  it('keeps sheets and drops the room, result lists and the redirects', () => {
    expect(isLatelyHref('/rmh-research/paper/W1')).toBe(true);
    expect(isLatelyHref('/rmh-research/search?q=a')).toBe(false);
    expect(isLatelyHref('/rmh-research')).toBe(false);
    expect(isLatelyHref('/rmh-research/archive')).toBe(false);
    expect(isLatelyHref('/rmh-research/credits')).toBe(false);
    expect(isLatelyHref('https://example.com/rmh-research/x')).toBe(false);
  });
});

describe('the list', () => {
  it('puts a sheet held again first, not twice', () => {
    const list = withLately([entry(1), entry(2)], entry(2, { title: 'Again' }));
    expect(list.map((e) => e.href)).toEqual([entry(2).href, entry(1).href]);
    expect(list[0].title).toBe('Again');
  });

  it('keeps six, newest first', () => {
    let list: LatelyEntry[] = [];
    for (let i = 1; i <= 9; i++) list = withLately(list, entry(i));
    expect(list).toHaveLength(LATELY_MAX);
    expect(list[0].href).toBe(entry(9).href);
  });

  it('refuses a stored list of the wrong shape', () => {
    expect(validLately('x')).toBeUndefined();
    expect(validLately([entry(1), { href: 1 }, entry(1), entry(2, { title: ' ' })])).toEqual([entry(1)]);
  });
});

describe('storage', () => {
  beforeEach(() => {
    const data = new Map<string, string>();
    vi.stubGlobal('localStorage', {
      getItem: (k: string) => data.get(k) ?? null,
      setItem: (k: string, v: string) => void data.set(k, v),
      removeItem: (k: string) => void data.delete(k),
    });
  });

  it('writes and reads back under the registered key', () => {
    expect(readLately()).toEqual([]);
    pushLately(entry(1));
    pushLately(entry(2));
    expect(readLately().map((e) => e.href)).toEqual([entry(2).href, entry(1).href]);
    expect(localStorage.getItem(LATELY_KEY)).toContain('Title 1');
  });
});
