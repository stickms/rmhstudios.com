import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { loadDraft, presetOn, saveDraft, switchPreset } from '../local-drafts';

beforeEach(() => {
  const kept = new Map<string, string>();
  const storage = {
    getItem: (k: string) => kept.get(k) ?? null,
    setItem: (k: string, v: string) => void kept.set(k, v),
    removeItem: (k: string) => void kept.delete(k),
  };
  vi.stubGlobal('localStorage', storage);
  vi.stubGlobal('window', { localStorage: storage });
});
afterEach(() => vi.unstubAllGlobals());

it('a loadout preset keeps what it held, each class its own', () => {
  const a = { primary: { item: 1 } };
  const b = { primary: { item: 2 } };
  expect(presetOn('scout')).toBe(0);
  expect(switchPreset('scout', 1, a)).toBeNull();
  expect(presetOn('scout')).toBe(1);
  expect(presetOn('heavy')).toBe(0);
  expect(switchPreset('scout', 1, b)).toBe(b);
  expect(switchPreset('scout', 0, b)).toEqual(a);
  expect(switchPreset('scout', 1, a)).toEqual(b);
});

it('a list under a key does not swallow what is saved later', () => {
  localStorage.setItem('rmh-tf2-loadout-drafts', '[]');
  localStorage.setItem('rmh-tf2-loadout-presets', '[]');
  saveDraft('scout', { primary: { item: 1 } });
  expect(loadDraft('scout')).toEqual({ primary: { item: 1 } });
  switchPreset('scout', 2, {});
  expect(presetOn('scout')).toBe(2);
});
