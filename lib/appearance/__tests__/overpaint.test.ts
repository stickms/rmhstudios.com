// @vitest-environment node
/** Something else that darkens light pages: how it is noticed, and what the reader gets (lib/appearance/overpaint.ts). */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { runPrepaint } from '@/lib/__tests__/prepaint-harness';
import { ROOT_META } from '@/lib/root-head';
import { NIGHT_KEY, nightForNow, setByHand } from '../night-key';
import { lightness, paintsGround } from '../overpaint';

const rules = (...all: [string, string][]) =>
  all.map(([selectorText, colour]) => ({ selectorText, style: { getPropertyValue: () => colour } }));

describe('what repaints a page', () => {
  it('tells a light ground from a dark one in every notation a browser answers in', () => {
    for (const light of ['rgb(239, 238, 234)', 'oklab(0.87 0.01 0.02)', 'lab(90 1 2)', 'color(srgb 0.9 0.8 0.75)'])
      expect(lightness(light), light).toBeGreaterThan(0.5);
    for (const dark of ['rgb(40, 60, 80)', 'oklab(0.3 -0.01 2e-7)', 'lch(20 4 60)', 'color(srgb 0.2 0.1 0.1)'])
      expect(lightness(dark), dark).toBeLessThan(0.5);
  });

  it('knows a sheet that paints the ground from one that does not, and from ours', () => {
    expect(paintsGround(rules(['.card', '#222'], ['html, body', '#1a2a3a']))).toBe(true);
    expect(paintsGround(rules(['*', '#111']))).toBe(true);
    expect(paintsGround(rules(['html[data-dark] body', 'var(--darkreader-background-ffffff)']))).toBe(true);
    expect(paintsGround(rules(['body .card', '#222'], ['.body', '#222'], ['body-like', '#222']))).toBe(false);
    expect(paintsGround(rules(['html[data-set] body', 'var(--ground)'], ['body', 'var(--site-bg)']))).toBe(false);
  });
});

describe('Night for a reader whose page something else darkens', () => {
  const kept = new Map<string, string>();
  const heard = vi.fn();
  beforeEach(() => {
    kept.clear();
    vi.stubGlobal('localStorage', { getItem: (k: string) => kept.get(k) ?? null, setItem: kept.set.bind(kept) });
    vi.stubGlobal('dispatchEvent', heard);
  });
  afterEach(() => vi.unstubAllGlobals());

  it('lasts a day, and a choice made by hand ends it', () => {
    expect(nightForNow()).toBe(false);
    kept.set(NIGHT_KEY, String(Date.now() + 6e4));
    expect(nightForNow()).toBe(true);
    expect(heard).not.toHaveBeenCalled();
    setByHand();
    expect(nightForNow()).toBe(false);
    expect(-Number(kept.get(NIGHT_KEY))).toBeGreaterThan(Date.now());
    expect(heard).toHaveBeenCalledOnce();
    kept.set(NIGHT_KEY, String(Date.now() - 1));
    expect(nightForNow()).toBe(false);
  });

  const theme = JSON.stringify({ id: 'official:x', bg: '#ffffff', vars: { '--site-bg': '#ffffff' } });
  const until = String(Date.now() + 6e4);

  it('is on the next page from the first paint, and the saved choice stays as it was', () => {
    const page = runPrepaint({ storage: { 'rmh-style': 'default', 'rmh-user-theme': theme, [NIGHT_KEY]: until } });
    expect(page.classes.has('style-graphite')).toBe(true);
    expect(page.html.style.colorScheme).toBe('dark');
    expect(page.meta.content).toBe('#0a0c0f');
    expect(page.attrs.has('data-user-theme') || page.props.has('--site-bg')).toBe(false);
    expect([page.stored.get('rmh-style'), page.stored.get('rmh-user-theme')]).toEqual(['default', theme]);
  });

  it('is over when its time is, and never reaches a page with colours of its own', () => {
    for (const time of [String(Date.now() - 1), `-${until}`, 'nonsense'])
      expect(
        runPrepaint({ storage: { 'rmh-style': 'default', [NIGHT_KEY]: time } }).classes.has('style-graphite'),
      ).toBe(false);
    const game = runPrepaint({ path: '/slice-it', storage: { [NIGHT_KEY]: until } });
    expect(game.classes.has('style-graphite')).toBe(false);
  });
});

it('every document says that the site has a dark theme of its own', () => {
  expect(ROOT_META).toContainEqual({ name: 'color-scheme', content: 'light dark' });
  expect(ROOT_META).toContainEqual({ name: 'darkreader-lock', content: '' });
});
