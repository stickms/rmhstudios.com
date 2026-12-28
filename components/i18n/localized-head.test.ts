/**
 * The head of a page at its own language's URL (components/i18n/localized-head.ts): each version is canonical to itself,
 * lists the others, and says its language everywhere a crawler looks.
 */
import type { RouterManagedTag } from '@tanstack/react-router';
import { describe, expect, it, vi } from 'vitest';
import { localizedCopy, localizeHead, withAlternates } from '@/components/i18n/localized-head';
import { DESCRIBED_GAMES } from '@/components/steam/game-descriptions';
import { games } from '@/lib/catalog';
import { alternatesFor, localizedPageOf, localizedPaths } from '@/lib/i18n/localized-paths';
import { URL_LOCALES, withUrlLocale } from '@/lib/i18n/url-locale';
import { breadcrumbSchema, jsonLdScript, organizationSchema, videoGameSchema, websiteSchema } from '@/lib/schema';
import { buildCanonical, buildMeta, SITE_URL } from '@/lib/seo';

// The route modules import their loaders, and those the database client. No loader runs here.
vi.mock('@/lib/db.server', () => ({ db: {}, dbReplica: {} }));

/** A route's head as the router hands it over: one tag each. */
function tagsOf(head: {
  meta?: readonly object[];
  links?: readonly object[];
  scripts?: readonly object[];
}): RouterManagedTag[] {
  const tags: RouterManagedTag[] = [];
  for (const m of (head.meta ?? []) as Record<string, string>[]) {
    tags.push(m.title ? { tag: 'title', children: m.title } : { tag: 'meta', attrs: m });
  }
  for (const l of head.links ?? []) tags.push({ tag: 'link', attrs: l });
  for (const { children, ...attrs } of (head.scripts ?? []) as Record<string, string>[]) {
    tags.push({ tag: 'script', attrs, children });
  }
  return tags;
}

const attr = (tags: RouterManagedTag[], name: string) =>
  tags
    .filter((t) => t.tag === 'meta' && (t.attrs?.property === name || t.attrs?.name === name))
    .map((t) => t.attrs?.content);
const links = (tags: RouterManagedTag[], rel: string) => tags.filter((t) => t.tag === 'link' && t.attrs?.rel === rel);
type JsonLdNode = Record<string, unknown>;
const jsonLd = (tags: RouterManagedTag[]) =>
  tags.filter((t) => t.tag === 'script').flatMap((t) => JSON.parse(t.children as string) as JsonLdNode[]);

const page = (path: string, extra: object[] = []) =>
  tagsOf({
    meta: [...buildMeta({ title: 'Title', description: 'Description', path }), ...extra],
    links: [buildCanonical(path)],
    scripts: [jsonLdScript([organizationSchema(), websiteSchema()])],
  });

describe('a page in its own language', () => {
  const copy = {
    'games-title': 'Juegos | RMH Studios',
    'games-description': 'Todos los juegos.',
    'games-crumb': 'Juegos',
  };

  it('is canonical to itself and lists every version, on every page and in every language', () => {
    for (const path of localizedPaths()) {
      const expected = alternatesFor(path).map((a) => [a.hreflang, a.href]);
      const alternates = (tags: RouterManagedTag[]) =>
        links(tags, 'alternate').map((t) => [t.attrs?.hrefLang, t.attrs?.href]);

      const english = withAlternates(page(path));
      expect(links(english, 'canonical').map((t) => t.attrs?.href)).toEqual([SITE_URL + path]);
      expect(alternates(english), path).toEqual(expected);

      for (const locale of URL_LOCALES) {
        const tags = localizeHead(page(path), locale);
        const url = SITE_URL + withUrlLocale(locale, path);
        expect(links(tags, 'canonical').map((t) => t.attrs?.href)).toEqual([url]);
        expect(attr(tags, 'og:url')).toEqual([url]);
        expect(alternates(tags), `${locale} ${path}`).toEqual(expected);
      }
    }
  });

  it('has its title and description translated wherever they appear', () => {
    const tags = localizeHead(page('/games'), 'es', copy);
    expect(tags.find((t) => t.tag === 'title')?.children).toBe('Juegos | RMH Studios');
    for (const name of ['og:title', 'twitter:title']) expect(attr(tags, name)).toEqual(['Juegos | RMH Studios']);
    for (const name of ['description', 'og:description', 'twitter:description']) {
      expect(attr(tags, name)).toEqual(['Todos los juegos.']);
    }
  });

  it('says its language to cards and to structured data', () => {
    const tags = localizeHead(page('/games'), 'pt', copy);
    expect(attr(tags, 'og:locale')).toEqual(['pt_BR']);
    expect(attr(tags, 'og:locale:alternate')).toEqual([
      'en_US',
      'zh_CN',
      'ar_AR',
      'hi_IN',
      'es_ES',
      'fr_FR',
      'ru_RU',
      'ja_JP',
    ]);
    expect(jsonLd(tags).find((n) => n['@type'] === 'WebPage')).toMatchObject({
      url: `${SITE_URL}/pt/games`,
      inLanguage: 'pt',
      name: 'Juegos | RMH Studios',
    });
  });

  it('points its structured data at the pages of its language, and leaves the site nodes alone', () => {
    const tags = localizeHead(
      tagsOf({
        meta: buildMeta({ title: 'x', description: 'x', path: '/games/altair' }),
        links: [buildCanonical('/games/altair')],
        scripts: [
          jsonLdScript([organizationSchema(), websiteSchema()]),
          jsonLdScript([
            videoGameSchema({ name: 'Altair', description: 'English', path: '/games/altair' }),
            breadcrumbSchema([
              { name: 'Games', path: '/games' },
              { name: 'Slice It!', path: '/games/slice-it' },
              { name: 'Altair', path: '/games/altair' },
            ]),
          ]),
        ],
      }),
      'es',
      { ...copy, 'game-description-altair': 'Sobrevive </script>' },
    );
    const nodes = jsonLd(tags);
    const byType = (type: string) => nodes.find((n) => n['@type'] === type)!;
    expect(byType('Organization')).toEqual(organizationSchema());
    expect(byType('WebSite')).toEqual(websiteSchema());
    expect(byType('VideoGame')).toMatchObject({
      url: `${SITE_URL}/es/games/altair`,
      description: 'Sobrevive </script>',
    });
    const crumbs = byType('BreadcrumbList').itemListElement as { name: string; item: string }[];
    expect(crumbs.map((c) => [c.name, c.item])).toEqual([
      ['Juegos', `${SITE_URL}/es/games`],
      ['Slice It!', `${SITE_URL}/games/slice-it`],
      ['Altair', `${SITE_URL}/es/games/altair`],
    ]);
    for (const t of tags) expect(t.children ?? '').not.toContain('</script');
  });
});

describe('any other head is left as its route wrote it', () => {
  it.each([
    ['a page with one URL', page('/wallet')],
    ['a page that is not indexed', page('/games/altair', [{ name: 'robots', content: 'noindex, follow' }])],
    ['a head with no canonical (a 404)', tagsOf({ meta: [{ title: 'Not found' }] })],
    [
      'a canonical on another site',
      tagsOf({ links: [{ rel: 'canonical', href: 'https://rmhstudios.com.evil.example/games' }] }),
    ],
  ])('%s', (_name, tags) => {
    expect(localizeHead(tags, 'es')).toBe(tags);
    expect(withAlternates(tags)).toBe(tags);
  });
});

/** The English beside each `t()` call is the route's own head, or a translation would be of something else. */
describe('the English copy is the pages’ own', () => {
  const ROUTES = {
    '/': () => import('@/app/routes/_site/index'),
    '/games': () => import('@/app/routes/games/_library/index'),
    '/library': () => import('@/app/routes/_site/library/index'),
    '/privacy': () => import('@/app/routes/_site/privacy'),
    '/terms': () => import('@/app/routes/_site/terms'),
    '/cookies': () => import('@/app/routes/_site/cookies'),
    '/copyright': () => import('@/app/routes/_site/copyright'),
  } as Record<string, () => Promise<{ Route: unknown }>>;

  it('covers every page that is not a game', () => {
    expect(Object.keys(ROUTES).sort()).toEqual(
      localizedPaths()
        .filter((p) => localizedPageOf(p) !== 'game')
        .sort(),
    );
  });

  // The time goes to importing the route: 1.5 s for the home page alone, and past the default 5 s on a busy machine.
  it.each(Object.keys(ROUTES))('%s', { timeout: 30_000 }, async (path) => {
    const route = (await ROUTES[path]()).Route as {
      options: { head: (ctx: object) => { meta: { title?: string }[] } };
    };
    const tags = tagsOf(route.options.head({ matches: [], params: {}, loaderData: undefined }) as never);
    const { title, description } = localizedCopy(localizedPageOf(path)!, path);
    expect(tags.find((t) => t.tag === 'title')?.children).toBe(title);
    expect(attr(tags, 'description')).toEqual([description]);
  });

  it('every game page', async () => {
    const { Route } = await import('@/app/routes/games/_library/$gameId');
    const head = Route.options.head as unknown as (ctx: object) => object;
    const paths = localizedPaths().filter((p) => localizedPageOf(p) === 'game');
    expect([...DESCRIBED_GAMES].sort()).toEqual(paths.map((p) => p.slice('/games/'.length)).sort());
    for (const path of paths) {
      const game = games.find((g) => `/games/${g.id}` === path)!;
      const loaderData = {
        kind: 'game',
        title: game.title,
        description: game.description,
        tags: [],
        agg: { count: 0 },
      };
      const tags = tagsOf(head({ params: { gameId: game.id }, loaderData }));
      const { title, description } = localizedCopy('game', path);
      expect(tags.find((t) => t.tag === 'title')?.children).toBe(title);
      expect(attr(tags, 'description')).toEqual([description]);
    }
  });
});
