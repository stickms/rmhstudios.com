/**
 * The sidebar's local slot (`components/shell/sidebar-slot.tsx`), where Explore puts its sections' index under its
 * word. The suite is `node` (no DOM), so the server's HTML is asserted through `renderToString`, the slot's moves
 * through the pure rules the provider and `SidebarLocal` delegate to, the current row through `trackSections` with a
 * fake observer, and the reserved room through the stylesheets.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { createElement, type ReactNode } from 'react';
import { renderToString } from 'react-dom/server';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { HUB_IDS } from '@/lib/explore-index';

const state = vi.hoisted(() => ({ pathname: '/explore', rendered: '/explore' }));

vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, children, ...rest }: { to: string; children?: ReactNode } & Record<string, unknown>) => {
    const { search: _search, activeProps: _a, ...props } = rest;
    return createElement('a', { href: to, ...props }, children);
  },
  useNavigate: () => () => {},
  useRouter: () => ({ preloadRoute: () => Promise.resolve() }),
  useMatches: ({ select }: { select?: (matches: unknown[]) => unknown } = {}) => (select ? select([]) : []),
  // The URL and the page on screen differ while a navigation is pending.
  useRouterState: ({ select }: { select: (s: unknown) => unknown }) =>
    select({
      location: { pathname: state.pathname, href: state.pathname },
      resolvedLocation: { pathname: state.rendered, href: state.rendered },
    }),
}));
vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (key: string, opts?: Record<string, unknown>) =>
      String((opts?.defaultValue as string | undefined) ?? (opts?.defaultValue_other as string | undefined) ?? key),
  }),
}));
vi.mock('@/components/Providers', () => ({
  useSession: () => ({ data: null, isPending: false }),
  useResolvedUser: () => ({ resolved: null, refresh: () => {} }),
}));
vi.mock('@/hooks/useUnreadCount', () => ({ useUnreadCount: () => 0 }));
vi.mock('@/hooks/useNotificationCount', () => ({ useNotificationCount: () => ({ count: 0 }) }));
vi.mock('@/hooks/useMediaQuery', () => ({ useMediaQuery: () => false }));

const { SiteShell } = await import('../SiteShell');
const { SidebarLocal, SidebarLocalRoom, nextSlot, slotFor } = await import('../sidebar-slot');
const { trackSections } = await import('@/components/explore/rail');

const ROOT = join(__dirname, '../../..');
const read = (p: string) => readFileSync(join(ROOT, p), 'utf8');

function shell(url: string, rendered = url): string {
  state.pathname = url;
  state.rendered = rendered;
  const page = (
    <div>
      <SidebarLocalRoom rows={6} />
      <SidebarLocal section="explore">
        <div className="xs-rail">index</div>
      </SidebarLocal>
    </div>
  );
  return renderToString(
    createElement(QueryClientProvider, { client: new QueryClient() }, createElement(SiteShell, null, page)),
  );
}

/** The sidebar `<li>` whose link goes to `href`, as rendered. */
function itemFor(html: string, href: string): string {
  const at = html.indexOf(`<a href="${href}" class="site-sidebar__link"`);
  expect(at).toBeGreaterThan(-1);
  return html.slice(html.lastIndexOf('<li', at), html.indexOf('</li>', at) + 5);
}

describe('the slot in the server’s HTML', () => {
  it('is an empty box under the word of the section on screen, with the page’s marker in the page', () => {
    const html = shell('/explore');
    expect(itemFor(html, '/explore')).toContain('<div class="site-sidebar__local"></div>');
    expect(html.match(/site-sidebar__local/g)).toHaveLength(1);
    // The portal fills only on the client; the room is reserved by the marker meanwhile.
    expect(html).not.toContain('xs-rail');
    expect(html).toContain('<span hidden="" data-shell-sidebar-local="6"></span>');
  });

  it('stays under the page on screen while the URL has already moved on', () => {
    const pending = shell('/', '/explore');
    expect(itemFor(pending, '/explore')).toContain('site-sidebar__local');
    expect(itemFor(pending, '/')).not.toContain('site-sidebar__local');
    const arrived = shell('/', '/');
    expect(itemFor(arrived, '/')).toContain('site-sidebar__local');
    expect(itemFor(arrived, '/explore')).not.toContain('site-sidebar__local');
  });
});

describe('the slot on the client', () => {
  const a = { id: 'a' } as unknown as HTMLElement;
  const b = { id: 'b' } as unknown as HTMLElement;
  const empty = { node: null, section: null };

  it('takes the node its ref is given, under that section', () => {
    expect(nextSlot(empty, a, 'explore')).toEqual({ node: a, section: 'explore' });
  });

  it('moves with the section on screen, whichever order React detaches and attaches in', () => {
    const atExplore = nextSlot(empty, a, 'explore');
    // Detach first, then attach.
    expect(nextSlot(nextSlot(atExplore, null, 'explore'), b, 'front')).toEqual({ node: b, section: 'front' });
    // Attach first, then a late detach of the old one: the new slot stays.
    expect(nextSlot(nextSlot(atExplore, b, 'front'), null, 'explore')).toEqual({ node: b, section: 'front' });
  });

  it('keeps the same state object when nothing changed, so the page does not re-render', () => {
    const slot = nextSlot(empty, a, 'explore');
    expect(nextSlot(slot, a, 'explore')).toBe(slot);
  });

  it('gives a page’s index a place only under its own section’s word', () => {
    expect(slotFor({ node: a, section: 'explore' }, 'explore')).toBe(a);
    expect(slotFor({ node: b, section: 'front' }, 'explore')).toBeNull();
    expect(slotFor(empty, 'explore')).toBeNull();
  });
});

describe('the current section (trackSections)', () => {
  afterEach(() => vi.unstubAllGlobals());

  it('is written on the sections’ root, so a row that mounts later is marked by the stylesheet', () => {
    let fire: (records: { target: unknown; isIntersecting: boolean }[]) => void = () => {};
    vi.stubGlobal(
      'IntersectionObserver',
      class {
        constructor(cb: typeof fire) {
          fire = cb;
        }
        observe() {}
        disconnect() {}
      },
    );
    vi.stubGlobal('innerHeight', 800);
    const games = { dataset: { hub: 'games' }, getBoundingClientRect: () => ({ top: -100 }) };
    const apps = { dataset: { hub: 'apps' }, getBoundingClientRect: () => ({ top: 300 }) };
    // The rail's rows, mounted now: marked on themselves too, for a browser without `:has()`.
    const rows = [
      { dataset: { hub: 'games' } as Record<string, string> },
      { dataset: { hub: 'apps' } as Record<string, string> },
    ];
    const root = {
      dataset: {} as Record<string, string>,
      querySelectorAll: () => [games, apps],
      ownerDocument: { querySelectorAll: () => rows },
    };
    const stop = trackSections(root as unknown as HTMLElement)!;
    fire([{ target: games, isIntersecting: true }]);
    expect(root.dataset.current).toBe('games');
    expect(rows.map((r) => 'current' in r.dataset)).toEqual([true, false]);
    fire([
      { target: games, isIntersecting: false },
      { target: apps, isIntersecting: true },
    ]);
    expect(root.dataset.current).toBe('apps');
    expect(rows.map((r) => 'current' in r.dataset)).toEqual([false, true]);
    stop();
    expect(root.dataset.current).toBeUndefined();
    expect(rows.map((r) => 'current' in r.dataset)).toEqual([false, false]);
  });

  it('has a rule for every hub that marks its row from the root', () => {
    const css = read('components/explore/explore-sections.css');
    for (const hub of HUB_IDS) {
      expect(css).toContain(
        `.site-shell:has(.xs[data-current='${hub}']) .xs-rail li[data-hub='${hub}'] .xi-index__row`,
      );
    }
  });
});

describe('the reserved room (editions.css)', () => {
  const css = read('components/shell/editions.css');

  it('is keyed on the page’s marker, which is in the server’s HTML, not on the portal’s contents', () => {
    expect(css).toContain('.site-shell:has([data-shell-sidebar-local]) .site-sidebar__inner {');
    expect(css).not.toContain('.site-sidebar__local:not(:empty)');
  });

  it('makes the slot as tall as the index will be, for every number of hubs', () => {
    for (let rows = 1; rows <= HUB_IDS.length; rows++) {
      expect(css).toMatch(
        new RegExp(
          `\\.site-shell:has\\(\\[data-shell-sidebar-local='${rows}'\\]\\) \\.site-sidebar__local \\{\\s*min-block-size: ${rows * 24 + 8}px;`,
        ),
      );
    }
  });
});
