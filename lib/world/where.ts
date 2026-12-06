/**
 * Where the world opens by default (docs/world.md): the feed-like pages, not their detail pages. A page the reader
 * switched back to flat is remembered for the browser session, per page. A tiny pure module: only `lib/core/persist`.
 */
import { readJson, writeJson } from '../core/persist';

const FLAT_KEY = 'rmh-world-flat';

const OPENS = [/^\/$/, /^\/u\/[^/]+$/, /^\/c\/[^/]+$/, /^\/tag\/[^/]+$/, /^\/feeds\/[^/]+$/, /^\/lists\/[^/]+$/, /^\/news$/, /^\/saves$/];

/** The page a path belongs to: the pathname without a trailing slash (`/` stays `/`). */
export function pageKey(pathname: string): string {
  return pathname.length > 1 ? pathname.replace(/\/+$/, '') || '/' : pathname;
}

export function isWorldRoute(pathname: string): boolean {
  const key = pageKey(pathname);
  return OPENS.some((re) => re.test(key));
}

function flatPages(): string[] {
  return readJson<string[]>(FLAT_KEY, [], {
    storage: 'session',
    validate: (v) => (Array.isArray(v) && v.every((x) => typeof x === 'string') ? v : undefined),
  });
}

export function isMarkedFlat(pathname: string): boolean {
  return flatPages().includes(pageKey(pathname));
}

export function markFlat(pathname: string): void {
  const key = pageKey(pathname);
  const pages = flatPages();
  if (!pages.includes(key)) writeJson(FLAT_KEY, [...pages, key], { storage: 'session' });
}

export function clearFlat(pathname: string): void {
  const key = pageKey(pathname);
  const pages = flatPages();
  if (pages.includes(key)) writeJson(FLAT_KEY, pages.filter((p) => p !== key), { storage: 'session' });
}

/**
 * Whether the world opens by itself on arriving at a page: a feed-like page the reader has not switched back to flat,
 * with no search (`q`), on a wide window with motion on. `?world` in the address opens it on any page, flat or with
 * motion off, but on a wide window only: there is no world on phones or narrow windows.
 */
export function opensOnArrival(pathname: string, search: string, env: { wide: boolean; still: boolean }): boolean {
  const params = new URLSearchParams(search);
  if (params.has('world')) return env.wide;
  return isWorldRoute(pathname) && !isMarkedFlat(pathname) && !params.get('q') && env.wide && !env.still;
}

/** The world closed: Back, Escape and `~` ('leave') read this one page flat for the session; following a link does not. */
export function worldClosed(how: 'leave' | 'follow', pathname: string): void {
  if (how === 'leave') markFlat(pathname);
}
