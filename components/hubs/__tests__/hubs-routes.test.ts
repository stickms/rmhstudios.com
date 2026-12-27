// @vitest-environment node
/**
 * The two hub routes: old `?tab=` links still land (a Services showcase redirects to its own site, every other tab to
 * its entry's anchor), unknown tabs are dropped, and both pages hydrate, with their own canonical URL.
 */
import { describe, expect, it, vi } from 'vitest';

vi.mock('@tanstack/react-router', () => ({
  createFileRoute: () => (config: unknown) => ({ options: config }),
  redirect: (opts: unknown) => ({ redirect: opts }),
}));
vi.mock('@/components/hubs/VenturesPage', () => ({ VenturesPage: () => null }));
vi.mock('@/components/hubs/ServicesPage', () => ({ ServicesPage: () => null }));
vi.mock('@/app/styles/hub-chips.css?url', () => ({ default: '/hub-chips.css' }));
vi.mock('@/components/hubs/hubs.css?url', () => ({ default: '/hubs.css' }));
vi.mock('@/components/hubs/ventures.css?url', () => ({ default: '/ventures.css' }));
vi.mock('@/components/hubs/services.css?url', () => ({ default: '/services.css' }));

import { Route as Ventures } from '@/app/routes/_site/ventures';
import { Route as Services } from '@/app/routes/_site/services/index';
import { SERVICE_TABS, VENTURE_TABS } from '../identities';

type Options = {
  staticData?: { staticDocument?: boolean };
  head: () => { links: { rel: string; href: string }[] };
  validateSearch: (s: Record<string, unknown>) => { tab?: string };
  beforeLoad: (a: { search: { tab?: string } }) => void;
};
const v = (Ventures as unknown as { options: Options }).options;
const s = (Services as unknown as { options: Options }).options;

/** What beforeLoad threw, or undefined when it let the page render. */
function thrown(o: Options, tab?: string): unknown {
  try {
    o.beforeLoad({ search: tab ? { tab } : {} });
  } catch (e) {
    return (e as { redirect: unknown }).redirect;
  }
  return undefined;
}

describe('/ventures', () => {
  it('keeps a known tab and drops anything else', () => {
    for (const tab of VENTURE_TABS) expect(v.validateSearch({ tab })).toEqual({ tab });
    expect(v.validateSearch({ tab: 'nope' })).toEqual({});
    expect(v.validateSearch({})).toEqual({});
  });
  it('lands an old tab link on its folder', () => {
    expect(thrown(v)).toBeUndefined();
    for (const tab of VENTURE_TABS) expect(thrown(v, tab)).toEqual({ to: '/ventures', hash: tab, replace: true });
  });
  it('renders the page for an unknown tab rather than redirecting to its fragment', () => {
    for (const tab of ['bogus', '<b>', 'homes']) expect(thrown(v, tab)).toBeUndefined();
  });
  // A static document ships no script, and the drawer's wheel, swipe and keys are script (use-drawer.ts).
  it('hydrates, with its own stylesheets and canonical URL', () => {
    expect(v.staticData?.staticDocument).toBeUndefined();
    const hrefs = v.head().links.map((l) => l.href);
    expect(hrefs).toEqual(expect.arrayContaining(['/hub-chips.css', '/hubs.css', '/ventures.css']));
    expect(v.head().links.some((l) => l.rel === 'canonical' && l.href.endsWith('/ventures'))).toBe(true);
  });
});

describe('/services', () => {
  it('keeps a known tab and drops anything else', () => {
    for (const tab of SERVICE_TABS) expect(s.validateSearch({ tab })).toEqual({ tab });
    expect(s.validateSearch({ tab: 'nope' })).toEqual({});
  });
  it('sends a showcase tab to its own site and every other tab to its entry', () => {
    expect(thrown(s)).toBeUndefined();
    expect(thrown(s, 'cars')).toEqual({ to: '/rmh-cars/models', replace: true });
    expect(thrown(s, 'fashion')).toEqual({ to: '/rmh-fashion', replace: true });
    for (const tab of SERVICE_TABS.filter((t) => t !== 'cars' && t !== 'fashion')) {
      expect(thrown(s, tab)).toEqual({ to: '/services', hash: tab, replace: true });
    }
  });
  it('renders the page for an unknown tab rather than redirecting to its fragment', () => {
    for (const tab of ['bogus', '<b>', 'rmh-capital']) expect(thrown(s, tab)).toBeUndefined();
  });
  // Hydrated for the one IntersectionObserver that gives a touch screen the tricks a pointer gets by hovering.
  it('hydrates, and loads no font of its own', () => {
    expect(s.staticData?.staticDocument).toBeUndefined();
    const links = s.head().links;
    expect(links.map((l) => l.href)).toEqual(expect.arrayContaining(['/hub-chips.css', '/hubs.css', '/services.css']));
    expect(links.some((l) => l.rel === 'preload')).toBe(false);
  });
});
