/**
 * Eligibility (Sprint 16, 03; plan §Eligibility): every reason in order, the page override, the URL parameter, and the
 * browser read. Pure logic in node; the browser's pieces are small fakes.
 */
import { afterEach, describe, expect, it } from 'vitest';
import {
  getPageOverride,
  parseFlyoverParam,
  readEligibilityInput,
  resolveFlyover,
  setPageOverride,
  type EligibilityInput,
} from '../eligibility';

const GOOD: EligibilityInput = {
  supports3d: true,
  appRoute: false,
  surface: true,
  reducedMotion: false,
  still: false,
  forcedColors: false,
  setting: 'on',
  pageOverride: null,
  failed: false,
};
const r = (over: Partial<EligibilityInput>) => resolveFlyover({ ...GOOD, ...over });

afterEach(() => setPageOverride(null));

describe('resolveFlyover', () => {
  it('is on when nothing says otherwise', () => {
    expect(r({})).toEqual({ on: true, reason: null });
  });

  it('names each reason on its own', () => {
    expect(r({ supports3d: false })).toEqual({ on: false, reason: 'unsupported' });
    expect(r({ appRoute: true })).toEqual({ on: false, reason: 'app-route' });
    expect(r({ surface: false })).toEqual({ on: false, reason: 'not-a-surface' });
    expect(r({ reducedMotion: true })).toEqual({ on: false, reason: 'reduced-motion' });
    expect(r({ still: true })).toEqual({ on: false, reason: 'still' });
    expect(r({ forcedColors: true })).toEqual({ on: false, reason: 'forced-colors' });
    expect(r({ setting: 'off' })).toEqual({ on: false, reason: 'setting' });
    expect(r({ pageOverride: 'off' })).toEqual({ on: false, reason: 'page-toggle' });
    expect(r({ failed: true })).toEqual({ on: false, reason: 'failed' });
  });

  it('reports the first reason in the plan order when several apply', () => {
    const all: EligibilityInput = {
      supports3d: false,
      appRoute: true,
      surface: false,
      reducedMotion: true,
      still: true,
      forcedColors: true,
      setting: 'off',
      pageOverride: 'off',
      failed: true,
    };
    const order: Array<[keyof EligibilityInput, boolean | string, string]> = [
      ['supports3d', true, 'app-route'],
      ['appRoute', false, 'not-a-surface'],
      ['surface', true, 'reduced-motion'],
      ['reducedMotion', false, 'still'],
      ['still', false, 'forced-colors'],
      ['forcedColors', false, 'setting'],
      ['setting', 'on', 'page-toggle'],
      ['pageOverride', null as unknown as string, 'failed'],
    ];
    expect(resolveFlyover(all).reason).toBe('unsupported');
    let cur: EligibilityInput = all;
    for (const [field, fix, next] of order) {
      cur = { ...cur, [field]: fix } as EligibilityInput;
      expect(resolveFlyover(cur).reason).toBe(next);
    }
    expect(resolveFlyover({ ...cur, failed: false })).toEqual({ on: true, reason: null });
  });

  it('a page override of on beats the stored Off, and only that', () => {
    expect(r({ setting: 'off', pageOverride: 'on' })).toEqual({ on: true, reason: null });
    // What the device asked for is never overridden by a page.
    expect(r({ setting: 'off', pageOverride: 'on', reducedMotion: true }).reason).toBe('reduced-motion');
    expect(r({ pageOverride: 'on', still: true }).reason).toBe('still');
    expect(r({ pageOverride: 'on', forcedColors: true }).reason).toBe('forced-colors');
    expect(r({ pageOverride: 'on', surface: false }).reason).toBe('not-a-surface');
    expect(r({ pageOverride: 'on', failed: true }).reason).toBe('failed');
  });

  it('a page override of off turns an On setting off for the page', () => {
    expect(r({ setting: 'on', pageOverride: 'off' }).reason).toBe('page-toggle');
    expect(r({ setting: 'off', pageOverride: 'off' }).reason).toBe('setting');
  });
});

describe('parseFlyoverParam', () => {
  it('reads on and off, and nothing else', () => {
    expect(parseFlyoverParam('?flyover=on')).toBe('on');
    expect(parseFlyoverParam('?a=1&flyover=off')).toBe('off');
    expect(parseFlyoverParam('flyover=on')).toBe('on');
    for (const q of ['', '?', '?flyover=', '?flyover=1', '?flyover=ON', '?flyover=true', '?other=on'])
      expect(parseFlyoverParam(q)).toBeNull();
  });
});

describe('readEligibilityInput', () => {
  interface Fake {
    search?: string;
    pathname?: string;
    surface?: boolean;
    appRoute?: boolean;
    jelly?: string | null;
    reduced?: boolean;
    forced?: boolean;
    stored?: string | null;
    failed?: string | null;
    supports3d?: boolean;
    storageThrows?: boolean;
  }
  function env(f: Fake = {}) {
    const doc = {
      documentElement: {
        classList: { contains: (c: string) => c === 'app-route' && !!f.appRoute },
        getAttribute: (k: string) => (k === 'data-jelly-motion' ? (f.jelly ?? null) : null),
      },
      querySelector: (sel: string) => (sel === '[data-flyover-surface]' && f.surface !== false ? {} : null),
    } as unknown as Document;
    const store = (value: string | null | undefined) =>
      f.storageThrows
        ? new Proxy(
            {},
            {
              get: () => () => {
                throw new Error('blocked');
              },
            },
          )
        : { getItem: () => value ?? null };
    const win = {
      location: { search: f.search ?? '', pathname: f.pathname ?? '/' },
      CSS: { supports: () => f.supports3d !== false },
      matchMedia: (q: string) => ({
        matches: q.includes('reduced-motion') ? !!f.reduced : q.includes('forced-colors') ? !!f.forced : false,
      }),
      localStorage: store(f.stored),
      sessionStorage: store(f.failed),
    } as unknown as Window;
    return readEligibilityInput(doc, win);
  }

  it('reads a plain page: every signal at its quiet value', () => {
    // `/` is a surface row, not enabled until Wave 2: without `?flyover=on` it is not a surface yet.
    const i = env();
    expect(i).toMatchObject({
      supports3d: true,
      appRoute: false,
      reducedMotion: false,
      still: false,
      forcedColors: false,
      setting: 'on',
      pageOverride: null,
      failed: false,
    });
  });

  it('the QA override forces a marked page to be a surface, and is the page override', () => {
    const i = env({ search: '?flyover=on' });
    expect(i.surface).toBe(true);
    expect(i.pageOverride).toBe('on');
    expect(env({ search: '?flyover=off' }).pageOverride).toBe('off');
  });

  it('a page without the marker is never a surface, even forced', () => {
    expect(env({ search: '?flyover=on', surface: false }).surface).toBe(false);
  });

  it('reads the device: reduced motion, forced colours, Still, the app-route class', () => {
    expect(env({ reduced: true }).reducedMotion).toBe(true);
    expect(env({ forced: true }).forcedColors).toBe(true);
    expect(env({ jelly: 'still' }).still).toBe(true);
    expect(env({ jelly: null }).still).toBe(false);
    expect(env({ appRoute: true }).appRoute).toBe(true);
    expect(env({ supports3d: false }).supports3d).toBe(false);
  });

  it('reads the stored setting (off only) and the failed flag', () => {
    expect(env({ stored: 'off' }).setting).toBe('off');
    expect(env({ stored: 'on' }).setting).toBe('on');
    expect(env({ stored: 'junk' }).setting).toBe('on');
    expect(env({ failed: '1' }).failed).toBe(true);
    expect(env({ failed: '0' }).failed).toBe(false);
  });

  it('blocked storage reads as the defaults, never throws', () => {
    expect(() => env({ storageThrows: true })).not.toThrow();
    expect(env({ storageThrows: true })).toMatchObject({ setting: 'on', failed: false });
  });

  it('the toggle outranks the URL, and is cleared by setPageOverride(null)', () => {
    expect(getPageOverride()).toBeNull();
    setPageOverride('off');
    expect(env({ search: '?flyover=on' }).pageOverride).toBe('off');
    setPageOverride(null);
    expect(env({ search: '?flyover=on' }).pageOverride).toBe('on');
  });
});
