/**
 * Images from other origins inside the captured square (spec 8.2). The page's content security policy lets scripts
 * fetch only from the site itself, so the capture cannot read them where they live; the site's image proxy serves
 * the same picture from our origin. A capture asks for the largest few, starts the requests before the clone so
 * they overlap with it, and leaves the ones that are late or fail as a transparent pixel.
 */
import { VARIANT_MAX_DIMENSION } from '@/lib/images/variant-params';
import { CAPTURE_PROXY_CACHE_MAX, CAPTURE_PROXY_MAX, CAPTURE_PROXY_TIMEOUT_MS } from '../engine/constants';

export const TRANSPARENT_PIXEL = 'data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7';

/** An <img> on the page: its absolute URL, its box in CSS pixels and the picture's own size. */
export interface CaptureImageSource {
  url: string;
  width: number;
  height: number;
  naturalWidth: number;
  naturalHeight: number;
}

/** What the fetch needs from the browser; injected so the plan and the cache are unit-tested. */
export interface ImageFetchDeps {
  fetch(path: string): Promise<Response>;
  readDataUrl(blob: Blob): Promise<string>;
  setTimeout(fn: () => void, ms: number): unknown;
  origin: string;
  baseUrl: string;
}

/** Data URLs by proxy path, for this page load. A failed load is forgotten so a later capture tries again. */
const cache = new Map<string, Promise<string | null>>();

/** Test seam: drops every remembered image. */
export function forgetProxiedImages(): void {
  cache.clear();
}

/** Which proxy request each cross-origin image gets: source URL to same-origin path, largest boxes first. */
export function planProxied(
  sources: readonly CaptureImageSource[],
  origin: string,
  scale: number,
): Map<string, string> {
  const wanted = new Map<string, { width: number; area: number }>();
  for (const s of sources) {
    let u: URL;
    try {
      u = new URL(s.url);
    } catch {
      continue;
    }
    // The proxy fetches https only.
    if (u.protocol !== 'https:' || u.origin === origin) continue;
    // object-fit: cover can crop the sides, so the box's height may be what sets the width that is needed.
    const ratio = s.naturalWidth > 0 && s.naturalHeight > 0 ? s.naturalWidth / s.naturalHeight : 1;
    let width = Math.ceil(Math.max(s.width, s.height * ratio) * scale);
    if (s.naturalWidth > 0) width = Math.min(width, s.naturalWidth);
    width = Math.max(1, Math.min(width, VARIANT_MAX_DIMENSION));
    const prev = wanted.get(u.href);
    wanted.set(u.href, {
      width: Math.max(width, prev?.width ?? 0),
      area: Math.max(s.width * s.height, prev?.area ?? 0),
    });
  }
  const largest = [...wanted].sort((a, b) => b[1].area - a[1].area).slice(0, CAPTURE_PROXY_MAX);
  return new Map(
    largest.map(([href, w]) => [
      href,
      `/api/image-proxy?${new URLSearchParams({ url: href, w: String(w.width), f: 'webp' }).toString()}`,
    ]),
  );
}

/** The loaded <img> elements whose box touches the square. */
export function collectImageSources(square: { left: number; top: number; size: number }): CaptureImageSource[] {
  const out: CaptureImageSource[] = [];
  for (const img of document.body.querySelectorAll('img')) {
    const url = img.currentSrc || img.src;
    // A picture that has not loaded shows nothing on the page either.
    if (!url || !img.complete || img.naturalWidth === 0) continue;
    const r = img.getBoundingClientRect();
    if (r.width <= 0 || r.height <= 0) continue;
    if (r.right <= square.left || r.left >= square.left + square.size) continue;
    if (r.bottom <= square.top || r.top >= square.top + square.size) continue;
    out.push({
      url,
      width: r.width,
      height: r.height,
      naturalWidth: img.naturalWidth,
      naturalHeight: img.naturalHeight,
    });
  }
  return out;
}

function load(path: string, deps: ImageFetchDeps): Promise<string | null> {
  const hit = cache.get(path);
  if (hit) return hit;
  const pending = (async () => {
    try {
      const res = await deps.fetch(path);
      if (!res.ok) return null;
      const blob = await res.blob();
      if (!blob.type.startsWith('image/')) return null;
      return await deps.readDataUrl(blob);
    } catch {
      return null;
    }
  })();
  cache.set(path, pending);
  // Map keeps insertion order, so the first key is the oldest.
  while (cache.size > CAPTURE_PROXY_CACHE_MAX) cache.delete(cache.keys().next().value!);
  void pending.then((value) => {
    if (value === null && cache.get(path) === pending) cache.delete(path);
  });
  return pending;
}

const CSS_URL = /url\((['"]?)([^'")]+)\1\)/g;

/**
 * The addresses of the images that the rules of a sheet draw with the given properties, each once: not a data URL,
 * and not a reference into the document (`url("#clip")`).
 */
export function cssImageUrls(css: string, properties: readonly string[]): string[] {
  const urls = new Set<string>();
  for (const [, property, value] of css.matchAll(/([a-z-]+)\s*:\s*([^;{}]*url\([^;{}]*)/g)) {
    if (!properties.includes(property!)) continue;
    for (const [, , url] of value!.matchAll(CSS_URL)) {
      if (!url!.startsWith('data:') && !url!.startsWith('#')) urls.add(url!);
    }
  }
  return [...urls];
}

/**
 * A sheet with the images of its rules as data URLs. The library embeds the images of a clone's own style; the
 * style of a generated box is a rule in the picture's sheet, which it leaves alone, and a picture cannot load an
 * address: a `::before` with a background image came out empty. `fetchImage` is the capture's (see
 * createImageFetch); what it leaves to the library is loaded here. An image that does not load keeps its address.
 */
export async function embedCssImages(
  css: string,
  properties: readonly string[],
  fetchImage: (url: string) => Promise<string | false>,
  deps: ImageFetchDeps = browserDeps(),
): Promise<string> {
  const urls = cssImageUrls(css, properties);
  if (!urls.length) return css;
  const loaded = await Promise.all(
    urls.map(async (url) => {
      const given = await fetchImage(url);
      if (given !== false) return given;
      try {
        return await load(new URL(url, deps.baseUrl).href, deps);
      } catch {
        return null;
      }
    }),
  );
  const data = new Map(urls.map((url, i) => [url, loaded[i]]));
  return css.replace(CSS_URL, (whole, _quote: string, url: string) => {
    const image = data.get(url);
    return image ? `url("${image}")` : whole;
  });
}

function browserDeps(): ImageFetchDeps {
  return {
    fetch: (path) => fetch(path),
    readDataUrl: (blob) =>
      new Promise((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(reader.result as string);
        reader.onerror = () => reject(reader.error ?? new Error('unreadable image'));
        reader.readAsDataURL(blob);
      }),
    setTimeout: (fn, ms) => window.setTimeout(fn, ms),
    origin: location.origin,
    baseUrl: location.href,
  };
}

/**
 * The capture library's `fetchFn`: false lets the library fetch the URL itself (same origin, data and blob URLs);
 * a string is the image as a data URL. Creating it starts the proxy requests.
 */
export function createImageFetch(
  sources: readonly CaptureImageSource[],
  scale: number,
  deps: ImageFetchDeps = browserDeps(),
): (url: string) => Promise<string | false> {
  const started = new Map<string, Promise<string | null>>();
  for (const [source, path] of planProxied(sources, deps.origin, scale)) started.set(source, load(path, deps));
  // One deadline for the whole capture, so slow images cannot hold the takeover back one after another.
  const deadline = new Promise<null>((resolve) => {
    deps.setTimeout(() => resolve(null), CAPTURE_PROXY_TIMEOUT_MS);
  });
  return async (url) => {
    let abs: URL;
    try {
      abs = new URL(url, deps.baseUrl);
    } catch {
      // An unparseable URL cannot be fetched either.
      return TRANSPARENT_PIXEL;
    }
    if (abs.protocol === 'data:' || abs.protocol === 'blob:' || abs.origin === deps.origin) return false;
    const pending = started.get(abs.href);
    if (!pending) return TRANSPARENT_PIXEL;
    return (await Promise.race([pending, deadline])) ?? TRANSPARENT_PIXEL;
  };
}
