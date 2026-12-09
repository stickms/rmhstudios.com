// @vitest-environment node
/**
 * A `_site` page whose pending view drew its own title and tab strip (the study section's, `/create`'s child routes)
 * arrives with the title and strip held: only what replaced the skeleton fades (lib/route-arrival.ts, `'held'`). The
 * generic pending view replaced the whole column and faded it back from 40%, undoing the strip's glide.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  ARRIVE_PART,
  arrivingParts,
  markRouteArrival,
  pendingPlaceArrives,
  pendingPlaceLeaves,
  placeShown,
} from '../route-arrival';

interface FakeEl {
  name: string;
  held: boolean;
  children: FakeEl[];
  style: Record<string, string>;
  classes: Set<string>;
  classList: { add(c: string): void; remove(c: string): void; contains(c: string): boolean };
  matches(sel: string): boolean;
  querySelector(sel: string): FakeEl | null;
  querySelectorAll(sel: string): FakeEl[];
}

function el(name: string, children: FakeEl[] = [], held = false): FakeEl {
  const classes = new Set<string>();
  const self: FakeEl = {
    name,
    held,
    children,
    style: {},
    classes,
    classList: {
      add: (c) => void classes.add(c),
      remove: (c) => void classes.delete(c),
      contains: (c) => classes.has(c),
    },
    matches: () => self.held,
    querySelector: () => {
      const find = (e: FakeEl): FakeEl | null => {
        for (const c of e.children) {
          if (c.held) return c;
          const deep = find(c);
          if (deep) return deep;
        }
        return null;
      };
      return find(self);
    },
    querySelectorAll: () => [],
  };
  return self;
}

/** `#main-content` > column > [title, strip, rows], the shape of a study page. */
function studyColumn() {
  const title = el('title', [], true);
  const strip = el('strip', [], true);
  const rows = el('rows');
  const notice = el('notice');
  const column = el('column', [title, strip, notice, rows]);
  const main = el('main', [column]);
  return { main, column, title, strip, rows, notice };
}

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("page arrival 'held': the chrome that was on screen through the load stays put", () => {
  it('splits the column around its held title and strip, so only the rest fades', () => {
    const { main } = studyColumn();
    expect(arrivingParts(main as unknown as Element).map((e) => (e as unknown as FakeEl).name)).toEqual([
      'notice',
      'rows',
    ]);
  });

  it('a column with no held chrome fades whole, as a site arrival does', () => {
    const column = el('column', [el('a'), el('b')]);
    const main = el('main', [column]);
    expect(arrivingParts(main as unknown as Element).map((e) => (e as unknown as FakeEl).name)).toEqual(['column']);
  });

  it('stamps the parts for the window, then takes the stamp off', async () => {
    vi.useFakeTimers();
    const { main, rows, title, strip } = studyColumn();
    const root = { dataset: {} as Record<string, string>, getAttribute: () => null };
    vi.stubGlobal('document', { documentElement: root, getElementById: () => main, body: main });
    vi.stubGlobal('MutationObserver', class { observe() {} disconnect() {} });
    markRouteArrival('held');
    expect(root.dataset.routeArrival).toBe('held');
    await Promise.resolve();
    expect(rows.classes.has(ARRIVE_PART)).toBe(true);
    expect(title.classes.has(ARRIVE_PART)).toBe(false);
    expect(strip.classes.has(ARRIVE_PART)).toBe(false);
    vi.advanceTimersByTime(320);
    expect(root.dataset.routeArrival).toBeUndefined();
    expect(rows.classes.has(ARRIVE_PART)).toBe(false);
  });

  it('runs the page fade on the parts alone, and nothing under Still', () => {
    const css = readFileSync(join(__dirname, '../../app/globals/components-reveal.css'), 'utf8');
    expect(css).toMatch(/html\[data-route-arrival='held'\] \.route-arrive-part \{\s*animation: route-arrive/);
    expect(css).not.toMatch(/html\[data-route-arrival='held'\] #main-content > \*/);
  });
});

describe('a held pending view reached from another place is the place arriving', () => {
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });
  const stub = (pathname: string) => {
    vi.useFakeTimers();
    const root = { dataset: {} as Record<string, string>, getAttribute: () => null };
    vi.stubGlobal('document', { documentElement: root, getElementById: () => null, body: null });
    vi.stubGlobal('location', { pathname });
    return root;
  };

  it('fades as it appears, then lands held, with no second fade from the shell', () => {
    const root = stub('/study');
    placeShown('news');
    pendingPlaceArrives('study');
    expect(root.dataset.routeArrival).toBe('site');
    vi.advanceTimersByTime(320);
    pendingPlaceLeaves('study');
    expect(root.dataset.routeArrival).toBe('held');
    expect(placeShown('study')).toBe(true);
  });

  it('within its own place, the view takes no fade of its own', () => {
    const root = stub('/study/browse');
    placeShown('study');
    pendingPlaceArrives('study');
    expect(root.dataset.routeArrival).toBeUndefined();
    pendingPlaceLeaves('study');
    expect(placeShown('study')).toBe(false);
  });

  it('a navigation that went elsewhere leaves no claim for a later arrival', () => {
    stub('/news');
    placeShown('news');
    pendingPlaceArrives('study');
    pendingPlaceLeaves('study');
    expect(placeShown('study')).toBe(false);
  });
});

describe('the study section and /create keep their title and strip through a slow load', () => {
  const read = (p: string) => readFileSync(join(__dirname, '../..', p), 'utf8');
  it('each study route with a strip has its own pending view, loaded lazily', () => {
    for (const [route, name] of [
      ['app/routes/_site/study/index.tsx', 'StudyDecksPending'],
      ['app/routes/_site/study/browse.tsx', 'StudyBrowsePending'],
      ['app/routes/_site/study/stats.tsx', 'StudyStatsPending'],
    ]) {
      expect(read(route)).toContain(`pendingComponent: studyPending('${name}')`);
    }
    const pending = read('components/feed/StudyPending.tsx');
    expect(pending).toContain('<StudyTabs active={active} />');
    expect(pending).toContain("pendingPlaceArrives('study');");
    expect(pending).toContain("return () => pendingPlaceLeaves('study');");
  });

  it('their pending views load at startup, so none can suspend out of the shell', () => {
    const router = read('app/router.tsx');
    expect(router).toContain('void heldBodyPending.preload?.();');
    expect(router).toContain('void preloadStudyPending();');
    const route = read('components/feed/study-pending-route.ts');
    for (const name of ['StudyDecksPending', 'StudyBrowsePending', 'StudyStatsPending']) {
      expect(route).toContain(`${name}: lazyRouteComponent(load, '${name}')`);
    }
  });

  it('the strips are held, and /create’s child routes draw rows only under the layout', () => {
    expect(read('components/feed/StudyTabs.tsx')).toMatch(/<PageTabs\s+held/);
    expect(read('components/create/StudioTabs.tsx')).toMatch(/<PageTabs\s+held/);
    expect(read('components/feed/PageTabs.tsx')).toContain("data-route-held={held ? '' : undefined}");
    for (const child of ['index', 'builds', 'personas', 'earnings']) {
      expect(read(`app/routes/_site/create/${child}.tsx`)).toContain('pendingComponent: heldBodyPending');
    }
  });
});
