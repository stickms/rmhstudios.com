/**
 * Where the world is armed by default (docs/world.md): the feed-like pages, not their detail pages. They arrive flat,
 * and the reader's first scroll down bends them into the world (owner, 2026-12-06). A page the reader switched back to
 * flat with Back is remembered for the browser session, per page. A tiny pure module: only `lib/core/persist`.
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

/** What the window allows: a wide one (1024px or more), and whether motion is off (reduced motion, Globe motion Still). */
export interface WorldEnv {
  wide: boolean;
  still: boolean;
}

/**
 * Whether a page arrives armed: flat, with the world prepared out of sight once the page is idle, so that the reader's
 * first scroll down bends the page into it. A feed-like page the reader has not switched back to flat, with no search
 * (`q`), on a wide window with motion on. Arrival never opens the world by itself (owner, 2026-12-06: "i want the feed
 * to start 2d, and smoothly become 3d as the user begins to scroll as loading the initial 3d causes a jitter").
 */
export function armsOnArrival(pathname: string, search: string, env: WorldEnv): boolean {
  const params = new URLSearchParams(search);
  return isWorldRoute(pathname) && !isMarkedFlat(pathname) && !params.get('q') && env.wide && !env.still;
}

/**
 * Whether the address asks for the world (`?world`): it opens on the clock on any page, flat or with motion off (then
 * as a short fade, with no bend), but on a wide window only: there is no world on phones or narrow windows.
 */
export function asksOnArrival(search: string, env: WorldEnv): boolean {
  return new URLSearchParams(search).has('world') && env.wide;
}

/**
 * The world closed: Back ('leave') reads this one page flat for the session. Following a link ('follow') and closing
 * for Explore on `~` ('yield') do not. Scrolling back to flat is not a close.
 */
export function worldClosed(how: 'leave' | 'follow' | 'yield', pathname: string): void {
  if (how === 'leave') markFlat(pathname);
}
