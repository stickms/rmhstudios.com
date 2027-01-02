/**
 * Every page has its own title, description and share picture (design.md §7, docs/open-graph.md §0).
 *
 * Read off the built server, for every page the sitemap lists and every fixed page it leaves out that a signed-out
 * visitor can open, so a new page is held to the rule without being listed anywhere. It is also the check that every
 * page renders at all: a page that throws is served as the error page, which has the site's title (2026-12-27, when the
 * production build broke the heads of a hundred pages and no test opened one of them).
 */
import { beforeAll, describe, expect, it } from 'vitest';
import { EXCLUDED_ROUTES } from '@/lib/sitemap';
import { ROOT_META } from '@/lib/root-head';
import { BASE_URL } from './lib/client';
import { MEDSCHOOL_FIXTURE_SLUG } from './lib/medschools-fixture';

interface Preview {
  path: string;
  title: string;
  description: string;
  image: string;
  url: string;
}

const SITE_TITLE = ROOT_META.find((m) => m.title)!.title!;
const SITE_DESCRIPTION = ROOT_META.find((m) => m.name === 'description')!.content!;

/** Written by members, who may post the same words twice. Their cards are the post's and the profile's own. */
const WRITTEN_BY_MEMBERS = /^\/(u|thread|builds|study|jams|tournaments)\/./;

/** How often a page that could not be drawn (503) is asked again, and how long it is given each time. */
const AGAIN = 6;
const AGAIN_MS = 10_000;

/**
 * `fetch` to the server itself, eight at a time, waiting out the per-address limit all of CI shares. A page is a 503
 * when one of its answers failed. The Deadlock pages read another site's API and share a limit of 60 a minute, so theirs
 * can fail for a moment: it is asked again for a minute. A page that is broken stays broken.
 */
async function get(path: string): Promise<Response> {
  for (let broken = 0; ;) {
    const res = await fetch(BASE_URL + path, { redirect: 'manual' });
    if (res.status === 503 && broken++ < AGAIN) {
      await res.body?.cancel();
      await new Promise((r) => setTimeout(r, AGAIN_MS));
      continue;
    }
    if (res.status !== 429) return res;
    await res.body?.cancel();
    await new Promise((r) => setTimeout(r, 1000 * Math.min(20, Number(res.headers.get('retry-after')) || 2)));
  }
}

async function each<T, R>(items: T[], run: (item: T) => Promise<R>): Promise<R[]> {
  const out: R[] = [];
  let next = 0;
  await Promise.all(
    Array.from({ length: 8 }, async () => {
      while (next < items.length) {
        const i = next++;
        out[i] = await run(items[i]!);
      }
    }),
  );
  return out;
}

const locs = (xml: string) => [...xml.matchAll(/<loc>([^<]+)<\/loc>/g)].map((m) => new URL(m[1]!).pathname);

async function sitemapPaths(): Promise<string[]> {
  const chunks = locs(await (await get('/sitemap.xml')).text()).filter((p) => p.endsWith('.xml'));
  const pages = await each(chunks, async (chunk) => locs(await (await get(chunk)).text()));
  // The temporary school is covered by medschools-public.test.ts. Its row is removed by that file's afterAll, so a
  // parallel sitemap crawl can observe its cached URL after the fixture has gone.
  return pages
    .flat()
    .filter((p) => p !== `/med/${MEDSCHOOL_FIXTURE_SLUG}` && !/^\/(zh|ar|hi|es|fr|pt|ru|ja)(\/|$)/.test(p));
}

const decode = (s: string) =>
  s
    .replaceAll('&lt;', '<')
    .replaceAll('&gt;', '>')
    .replaceAll('&quot;', '"')
    .replaceAll('&#x27;', "'")
    .replaceAll('&amp;', '&');

function previewIn(path: string, html: string): Preview {
  const tags = [...html.matchAll(/<meta\s[^>]*>/g)].map((m) => m[0]);
  const read = (key: string) => {
    const found = tags.filter((t) => t.includes(`"${key}"`));
    expect(found.length, `${path} has one ${key}`).toBeLessThanOrEqual(1);
    return decode(/content="([^"]*)"/.exec(found[0] ?? '')?.[1] ?? '');
  };
  return {
    path,
    title: read('og:title'),
    description: read('og:description'),
    image: read('og:image'),
    url: read('og:url'),
  };
}

/** The pages that share a value, by the value. */
function shared(pages: Preview[], value: (p: Preview) => string): string[] {
  return [...Map.groupBy(pages, value)]
    .filter(([, same]) => same.length > 1)
    .map(([key, same]) => `${key}: ${same.map((p) => p.path).join(' ')}`);
}

describe('every page has its own link preview', () => {
  let pages: Preview[] = [];
  let ours: Preview[] = [];

  beforeAll(async () => {
    const fixed = Object.keys(EXCLUDED_ROUTES).filter((p) => !p.includes('$') && !p.startsWith('/api'));
    const paths = [...new Set([...(await sitemapPaths()), ...fixed])];
    const read = await each(paths, async (path) => {
      const res = await get(path);
      if (res.status !== 200 || !res.headers.get('content-type')?.includes('text/html')) {
        await res.body?.cancel();
        // A page left out of the sitemap may send a visitor to sign in. A page in it may not.
        expect(fixed.includes(path) || res.status < 400, `${path} answered ${res.status}`).toBe(true);
        return null;
      }
      return previewIn(path, await res.text());
    });
    // Two addresses of one page (an app and its library page) name one `og:url`, and are one page here.
    pages = [...new Map(read.filter((p) => p !== null).map((p) => [p.url || p.path, p])).values()];
    ours = pages.filter((p) => !WRITTEN_BY_MEMBERS.test(p.path));
  }, 300_000);

  it('opens the whole site', () => {
    expect(pages.length).toBeGreaterThan(400);
  });

  it('has a title no other page has', () => {
    expect(ours.filter((p) => !p.title || p.title === SITE_TITLE).map((p) => p.path)).toEqual([]);
    expect(shared(ours, (p) => p.title)).toEqual([]);
  });

  it('has a description of its own, of a length a preview shows whole', () => {
    const site = ours.filter((p) => p.path !== '/' && (!p.description || p.description === SITE_DESCRIPTION));
    expect(site.map((p) => p.path)).toEqual([]);
    expect(shared(ours, (p) => p.description)).toEqual([]);
    const odd = ours.filter((p) => p.description.length < 30 || p.description.length > 200);
    expect(odd.map((p) => `${p.path} (${p.description.length}): ${p.description}`)).toEqual([]);
  });

  it('has a share picture no other page has', () => {
    expect(pages.filter((p) => !p.image.startsWith('https://')).map((p) => p.path)).toEqual([]);
    expect(shared(pages, (p) => p.image)).toEqual([]);
  });

  it('draws the picture', async () => {
    // One page of each part of the site: enough to run every renderer a page card has.
    const sample = [...Map.groupBy(ours, (p) => p.path.split('/')[1]!).values()].map((group) => group.at(-1)!);
    const failed = await each(sample, async ({ path, image }) => {
      const { pathname, search } = new URL(image);
      if (new URL(image).host !== 'rmhstudios.com') return null;
      const res = await get(pathname + search);
      const type = res.headers.get('content-type') ?? '';
      const size = (await res.arrayBuffer()).byteLength;
      return res.status === 200 && type.startsWith('image/') && size > 5_000
        ? null
        : `${path}: ${res.status} ${type} ${size}`;
    });
    expect(failed.filter(Boolean)).toEqual([]);
  }, 120_000);
});
