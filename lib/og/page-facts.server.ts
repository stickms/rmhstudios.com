/**
 * What a page says about itself: the title, the description and the picture its card is drawn from.
 *
 * Read from the page, not from a list. A list of card copy covers the pages someone remembered (142 of 215 fixed pages
 * shared a section's card, 2026-12-28); the page's own `<head>` covers every page there is, and can't disagree with it.
 *
 * The page is rendered in this process by the site's own server entry, with no socket and no cookie, so what the card
 * can show is what a signed-out visitor is shown.
 */
import { apps, games } from '@/lib/catalog';
import { SITE_URL } from '@/lib/seo';

export interface PageFacts {
  title: string;
  description: string;
  /** Pictures the page could be known by, best first. The caller takes the first that is large enough. */
  pictures: string[];
}

/** A page's HTML past this is not read: the pictures that matter are near the top. */
const MAX_HTML = 600_000;
const RENDER_TIMEOUT_MS = 8_000;

/** Headers that would make the page someone's own, or answer with something other than the English page. */
const PRIVATE_HEADERS = [
  'cookie',
  'authorization',
  'accept-encoding',
  'accept-language',
  'range',
  'if-none-match',
  'if-modified-since',
];

const ENTITIES: Record<string, string> = { amp: '&', lt: '<', gt: '>', quot: '"', '#x27': "'", '#39': "'" };
const decode = (s: string) => s.replace(/&(amp|lt|gt|quot|#x27|#39);/g, (_, name: string) => ENTITIES[name]!);

function metaContent(head: string, name: string): string {
  for (const [tag] of head.matchAll(/<meta\s[^>]*>/g)) {
    if (tag.includes(` name="${name}"`)) return decode(/ content="([^"]*)"/.exec(tag)?.[1] ?? '');
  }
  return '';
}

/** Parts of a page that are not its subject: marks, crests, page furniture and the small sizes of a responsive image. */
const NOT_THE_SUBJECT = /favicon|\/logos\/|\/crests\/|\/chrome\/|avatar|icon|-(?:\d{2}|[12]\d{2}|3[01]\d)\.webp$/;

/** A picture file of our own under `public/`; never an upload, whose own page decides who may see it. */
const isSitePicture = (src: string) =>
  /^\/(?!api\/|uploads\/|\/)[\w./@-]+\.(?:webp|jpe?g|png)$/.test(src) &&
  !src.includes('..') &&
  !NOT_THE_SUBJECT.test(src);

/** The pictures named in a page's HTML: the ones it preloads (its first screen), then the ones it shows. */
export function picturesIn(html: string): string[] {
  const found: string[] = [];
  for (const [tag] of html.matchAll(/<(?:link|img)\s[^>]*>/g)) {
    if (tag.startsWith('<link') && !tag.includes('as="image"')) continue;
    // The largest of a responsive set, else the one address.
    const set = / image(?:srcset|SrcSet)="([^"]+)"| srcset="([^"]+)"| srcSet="([^"]+)"/.exec(tag);
    const largest = (set?.[1] ?? set?.[2] ?? set?.[3])?.split(',').at(-1)?.trim().split(/\s+/)[0];
    for (const src of [largest, / (?:href|src)="([^"]+)"/.exec(tag)?.[1]]) {
      if (src && isSitePicture(src) && !found.includes(src)) found.push(src);
    }
  }
  return found.slice(0, 6);
}

/** The catalog entry a path is about (`/altair`, `/games/store/altair`, `/builds/altair`), for its key art. */
function catalogArt(path: string): string | null {
  const segments = path.split('/');
  // Only under the catalog's own addresses: `/rmh-fashion/studio` is not the app called Studio.
  const listed = /^\/(?:games|builds|discord)\//.test(path);
  const entry = [...games, ...apps].find(
    (e) => e.href === path || path.startsWith(`${e.href}/`) || (listed && segments.includes(e.id)),
  );
  return entry?.imagePath ?? null;
}

/** Title, description and pictures out of a rendered page. Exported for tests. */
export function pageFactsFrom(path: string, html: string): PageFacts | null {
  const title = decode(/<title[^>]*>([^<]*)/.exec(html)?.[1] ?? '').trim();
  if (!title) return null;
  const art = catalogArt(path);
  return {
    title,
    description: metaContent(html, 'description').trim(),
    // Every page of the games library lists the catalog beside its own subject, so a picture on it may be another
    // game's: there, only the entry's own art will do.
    pictures: art ? [art] : path === '/games' || path.startsWith('/games/') ? [] : picturesIn(html),
  };
}

/** `null` when the path is not a page a signed-out visitor can open. */
export async function readPageFacts(path: string, from: Request): Promise<PageFacts | null> {
  const headers = new Headers(from.headers);
  for (const name of PRIVATE_HEADERS) headers.delete(name);
  headers.set('accept', 'text/html');

  // Imported here: the server entry loads the router, which loads the API this file is part of.
  const { default: server } = await import('@tanstack/react-start/server-entry');
  const signal = AbortSignal.timeout(RENDER_TIMEOUT_MS);
  const ask = (at: string) => server.fetch(new Request(new URL(at, SITE_URL), { headers, signal }));
  let page = await ask(path);
  // A page that reads its query sends a reader without one to the same address with it left empty (`?post=`).
  const to = page.status === 307 ? new URL(page.headers.get('location') ?? '', SITE_URL) : null;
  if (to && to.pathname === path && to.search) {
    await page.body?.cancel();
    page = await ask(path + to.search);
  }
  if (page.status !== 200 || !page.headers.get('content-type')?.includes('text/html')) {
    await page.body?.cancel();
    return null;
  }
  return pageFactsFrom(path, await readUpTo(page, MAX_HTML));
}

async function readUpTo(response: Response, limit: number): Promise<string> {
  if (!response.body) return '';
  let text = '';
  const decoder = new TextDecoder();
  for await (const chunk of response.body as unknown as AsyncIterable<Uint8Array>) {
    text += decoder.decode(chunk, { stream: true });
    if (text.length >= limit) break;
  }
  return text;
}
