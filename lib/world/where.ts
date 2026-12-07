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

/**
 * What a device tells about whether it can carry the world (docs/world.md "Who gets it"), each only where the browser
 * reports it: `navigator.deviceMemory` (GiB), `navigator.connection.saveData`, and, once a renderer exists, whether
 * WebGL came up and its `MAX_TEXTURE_SIZE`.
 */
export interface DeviceTraits {
  deviceMemory?: number;
  saveData?: boolean;
  webgl?: boolean;
  maxTextureSize?: number;
}

/** The largest side a face's texture is drawn at (engine.ts `blockTexture`): a device whose textures are smaller cannot carry the world. */
export const FACE_TEXTURE = 2048;

/**
 * Whether a device can carry the world (owner, 2026-12-06: "ensure the 3d works fully on mobile"): every width can, but
 * not a device without WebGL or whose context failed, with 2 GiB of memory or less, asking to save data, or whose
 * textures are smaller than a face needs. What a browser does not report counts for nothing. Such a reader stays flat
 * quietly, as when building fails.
 */
export function deviceCarries(d: DeviceTraits): boolean {
  if (d.webgl === false) return false;
  if (typeof d.deviceMemory === 'number' && d.deviceMemory <= 2) return false;
  if (d.saveData === true) return false;
  if (typeof d.maxTextureSize === 'number' && d.maxTextureSize < FACE_TEXTURE) return false;
  return true;
}

/** What `navigator` reports of `DeviceTraits` before any renderer exists (memory and data saving). */
export function deviceTraits(nav: unknown): DeviceTraits {
  const n = (nav ?? {}) as { deviceMemory?: unknown; connection?: { saveData?: unknown } };
  return {
    deviceMemory: typeof n.deviceMemory === 'number' ? n.deviceMemory : undefined,
    saveData: n.connection?.saveData === true,
  };
}

/** What the reader and the device allow: whether motion is off (reduced motion, Globe motion Still), and whether the device can carry the world. */
export interface WorldEnv {
  still: boolean;
  carries: boolean;
}

/**
 * Whether a page arrives armed: flat, with the world prepared out of sight once the page is idle, so that the reader's
 * first scroll down bends the page into it. A feed-like page the reader has not switched back to flat, with no search
 * (`q`), at any width (owner, 2026-12-06: "ensure the 3d works fully on mobile"), with motion on, on a device that can
 * carry it (`deviceCarries`). Arrival never opens the world by itself (owner, 2026-12-06: "i want the feed to start
 * 2d, and smoothly become 3d as the user begins to scroll as loading the initial 3d causes a jitter").
 */
export function armsOnArrival(pathname: string, search: string, env: WorldEnv): boolean {
  const params = new URLSearchParams(search);
  return isWorldRoute(pathname) && !isMarkedFlat(pathname) && !params.get('q') && env.carries && !env.still;
}

/**
 * Whether the address asks for the world (`?world`): it opens on the clock on any page and at any width, flat or with
 * motion off (then as a short fade, with no bend). The reader asked, so a device's memory or data saving does not stop
 * it; one without WebGL says it cannot open.
 */
export function asksOnArrival(search: string): boolean {
  return new URLSearchParams(search).has('world');
}

/**
 * The world closed: Back ('leave') reads this one page flat for the session. Following a link ('follow') and closing
 * for Explore on `~` ('yield') do not. Scrolling back to flat is not a close.
 */
export function worldClosed(how: 'leave' | 'follow' | 'yield', pathname: string): void {
  if (how === 'leave') markFlat(pathname);
}
