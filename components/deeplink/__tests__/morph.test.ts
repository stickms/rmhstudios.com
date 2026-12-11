// @vitest-environment node
/**
 * The morph asks for a transition only between two Deeplink addresses, in a browser that is not WebKit, and never under
 * the Still motion setting. The direction is the type: `dl-open` into a page, `dl-back` onto the walk.
 */
import { afterEach, describe, expect, it, vi } from 'vitest';

const still = vi.hoisted(() => ({ on: false }));
vi.mock('@/lib/appearance/prefs', () => ({ motionStill: () => still.on }));
vi.mock('@tanstack/react-router', () => ({ useRouter: () => ({ options: {} }) }));

const { morphTypes } = await import('../clinic/morph');

const chrome = 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36';
const safari = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.2 Safari/605.1.15';
const go = (from: string, to: string, pathChanged = true) => morphTypes({ fromLocation: { pathname: from }, toLocation: { pathname: to }, pathChanged });

afterEach(() => {
  still.on = false;
  vi.unstubAllGlobals();
});

describe('the morph types', () => {
  it('opens into a page and backs onto the walk', () => {
    vi.stubGlobal('navigator', { userAgent: chrome });
    expect(go('/deeplink', '/deeplink/charter')).toEqual(['dl-open']);
    expect(go('/deeplink/charter', '/deeplink/')).toEqual(['dl-back']);
  });
  it('stays out of navigations that leave the microsite or stay on a page', () => {
    vi.stubGlobal('navigator', { userAgent: chrome });
    expect(go('/deeplink', '/rmh-capital')).toBe(false);
    expect(go('/ventures', '/deeplink')).toBe(false);
    expect(go('/deeplink/charter', '/deeplink/charter', false)).toBe(false);
    expect(go('/deeplink/charter', '/deeplink/methods')).toBe(false);
  });
  it('cuts under Still and on WebKit', () => {
    vi.stubGlobal('navigator', { userAgent: chrome });
    still.on = true;
    expect(go('/deeplink', '/deeplink/charter')).toBe(false);
    still.on = false;
    vi.stubGlobal('navigator', { userAgent: safari });
    expect(go('/deeplink', '/deeplink/charter')).toBe(false);
  });
});
