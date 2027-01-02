/** The way from a page React draws to one Rust draws (lib/router/rust-pages.ts). */
import { describe, expect, it, vi } from 'vitest';

import * as rust from '../../../web-rs/crates/client/pages.js';
import { drawnByRust, followToRustPages } from '../rust-pages';

const lists = {
  languages: ['ar', 'es'],
  pages: ['/', '/u/:userid', '/library'],
  members: ['/terms'],
  visitors: [],
};

describe('a page drawn by Rust', () => {
  it('is told by the same rule as in the pages themselves', () => {
    for (const path of [
      '/',
      '/ar',
      '/es/library',
      '/library/',
      '/u/',
      '/u/ann',
      '/u/ann/x',
      '/arcade',
      '/terms',
      '/fr',
    ])
      expect(drawnByRust(path, lists.pages, lists.languages), path).toBe(
        rust.drawnByRust(path, lists.pages, lists.languages),
      );
  });
});

describe('a press on a link', () => {
  const setUp = async (ok = true) => {
    const listeners: ((event: unknown) => void)[] = [];
    vi.stubGlobal('window', {
      addEventListener: (_: string, fn: (event: unknown) => void) => listeners.push(fn),
    });
    vi.stubGlobal('location', { href: 'https://rmhstudios.com/hunt?week=2' });
    const attributes = new Set<string>();
    vi.stubGlobal('document', {
      documentElement: { hasAttribute: (name: string) => attributes.has(name) },
    });
    vi.stubGlobal('fetch', async () => ({ ok, json: async () => lists }));
    const navigate = vi.fn();
    const moves: ((event: unknown) => void)[] = [];
    const subscribe = (_: string, fn: (event: unknown) => void) => moves.push(fn);
    await followToRustPages({ navigate, subscribe } as never);
    const press = (href: string, more = {}, link = {}) => {
      const anchor = {
        href: new URL(href, 'https://rmhstudios.com').href,
        target: '',
        hasAttribute: () => false,
        ...link,
      };
      const event = {
        button: 0,
        target: { closest: () => anchor },
        preventDefault: vi.fn(),
        ...more,
      };
      for (const listener of listeners) listener(event);
      return event.preventDefault.mock.calls.length > 0;
    };
    return { press, navigate, attributes, moves };
  };

  it('loads a page Rust draws, through the router, which asks a page with unsaved changes', async () => {
    const { press, navigate } = await setUp();
    expect(press('/es/library?tab=saved#top')).toBe(true);
    expect(navigate).toHaveBeenCalledWith({
      href: '/es/library?tab=saved#top',
      reloadDocument: true,
    });
  });

  it('is left alone where the page is React’s, or this one, or somewhere else, or the press is not a plain one', async () => {
    const { press, navigate } = await setUp();
    expect(press('/wallet')).toBe(false);
    expect(press('/hunt?week=1')).toBe(false);
    expect(press('https://example.com/library')).toBe(false);
    expect(press('/library', { metaKey: true })).toBe(false);
    expect(press('/library', {}, { target: '_blank' })).toBe(false);
    expect(navigate).not.toHaveBeenCalled();
  });

  it('loads a page only Rust draws when code moves there, with or without Rust in front', async () => {
    for (const ok of [true, false]) {
      const { moves } = await setUp(ok);
      const assign = vi.fn();
      vi.stubGlobal('window', { location: { assign } });
      const move = (pathname: string, pathChanged = true) =>
        moves.forEach((fn) => fn({ pathChanged, toLocation: { pathname, publicHref: `/es${pathname}` } }));
      move('/library');
      move('/rmh-capitalist');
      move('/rmh-capital/deals', false);
      expect(assign).not.toHaveBeenCalled();
      move('/rmh-capital/deals');
      expect(assign.mock.calls).toEqual([['/es/rmh-capital/deals']]);
    }
  });

  it('is left alone on a call, and where there is no Rust in front', async () => {
    const one = await setUp();
    one.attributes.add('data-on-call');
    expect(one.press('/library')).toBe(false);
    const two = await setUp(false);
    expect(two.press('/library')).toBe(false);
  });
});
