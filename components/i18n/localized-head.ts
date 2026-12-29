import type { RouterManagedTag } from '@tanstack/react-router';
import { gameDescription } from '@/components/steam/game-descriptions';
import { games } from '@/lib/catalog';
import type { LocaleBundle } from '@/lib/i18n/resources';
import { alternatesFor, localizedPageOf, type LocalizedPage } from '@/lib/i18n/localized-paths';
import { URL_LOCALES, type UrlLocale, withUrlLocale } from '@/lib/i18n/url-locale';
import { SITE_URL } from '@/lib/seo';

/**
 * The head of a page at its own language's URL (docs/translations.md).
 *
 * Routes write one head, in English, for the unprefixed address. This turns that into the head of `/es/games`: its
 * canonical and `og:url` are its own address, its title and description are translated, `og:locale` and the structured
 * data say which language it is in, and it lists every other language's address. It works on the finished tags, in the
 * one place that renders them (components/SiteHeadContent.tsx), so no route has to know that languages have URLs.
 *
 * Which page it is comes from the canonical link, not the address bar: a page whose canonical is another page's (an
 * app's library page), a 404 and a page with one URL are all left exactly as their route wrote them.
 */

/**
 * `og:locale` takes a territory. Portuguese is Brazilian and Chinese is Simplified here, as everywhere on the site
 * (lib/i18n/config.ts).
 */
const OG_LOCALE: Readonly<Record<UrlLocale, string>> = {
  zh: 'zh_CN',
  ar: 'ar_AR',
  hi: 'hi_IN',
  es: 'es_ES',
  fr: 'fr_FR',
  pt: 'pt_BR',
  ru: 'ru_RU',
  ja: 'ja_JP',
};

type Translate = (key: string, options: { defaultValue: string; title?: string }) => string;
type Copy = { title: string; description: string };

/** The `seo` namespace as `t()`: the head renders above the i18next provider, so it reads the root loader's bundle. */
function translator(copy: LocaleBundle[string] | undefined): Translate {
  const strings = (copy ?? {}) as Record<string, unknown>;
  return (key, { defaultValue, title = '' }) => {
    const own = strings[key.replace(/^seo:/, '')];
    return (typeof own === 'string' && own ? own : defaultValue).replace('{{title}}', () => title);
  };
}

/** Each page's title and description. The English is its route's, held equal by components/i18n/localized-head.test.ts. */
const COPY: Readonly<Record<Exclude<LocalizedPage, 'game'>, (t: Translate) => Copy>> = {
  home: (t) => ({
    title: t('seo:home-about-title', { defaultValue: 'RMH Studios' }),
    description: t('seo:home-about-description', {
      defaultValue:
        'A social-first home for original games, creative tools, music, learning, and the people making them.',
    }),
  }),
  games: (t) => ({
    title: t('seo:games-title', { defaultValue: 'Games and apps | RMH Studios' }),
    description: t('seo:games-description', {
      defaultValue:
        'Every game and app made at RMH Studios: party games, puzzles, city builders, racers, multiplayer arenas, and tools to watch, listen, study, type and code. Free to play in the browser, no install.',
    }),
  }),
  library: (t) => ({
    title: t('seo:library-title', { defaultValue: 'Library | RMH Studios' }),
    description: t('seo:library-description', {
      defaultValue: 'Browse and read the RMH Studios library: a shelf of documents, theses, and plans.',
    }),
  }),
  privacy: (t) => ({
    title: t('seo:privacy-title', { defaultValue: 'Privacy Policy | RMH Studios' }),
    description: t('seo:privacy-description', {
      defaultValue:
        'What personal data RMH Studios collects, how it is used and stored, and the rights you have over it.',
    }),
  }),
  terms: (t) => ({
    title: t('seo:terms-title', { defaultValue: 'Terms of Use | RMH Studios' }),
    description: t('seo:terms-description', {
      defaultValue: 'The Terms of Use governing your access to RMH Studios websites, products and services.',
    }),
  }),
  cookies: (t) => ({
    title: t('seo:cookies-title', { defaultValue: 'Cookie Policy | RMH Studios' }),
    description: t('seo:cookies-description', {
      defaultValue: 'The cookies and similar technologies RMH Studios uses, what each is for, and how to control them.',
    }),
  }),
  copyright: (t) => ({
    title: t('seo:copyright-title', { defaultValue: 'Copyright | RMH Studios' }),
    description: t('seo:copyright-description', {
      defaultValue: 'Copyright, DMCA takedown and counter-notice procedures for content on RMH Studios.',
    }),
  }),
};

/** The title and description of the localized page at an unprefixed `path`. */
export function localizedCopy(page: LocalizedPage, path: string, copy?: LocaleBundle[string]): Copy {
  const t = translator(copy);
  if (page !== 'game') return COPY[page](t);
  const id = path.slice('/games/'.length);
  return {
    title: t('seo:game-title', {
      defaultValue: '{{title}}: reviews, guides & leaderboard | RMH Studios',
      title: games.find((g) => g.id === id)?.title ?? '',
    }),
    description: gameDescription(t, id) ?? '',
  };
}

const link = (attrs: Record<string, string>): RouterManagedTag => ({ tag: 'link', attrs });
const meta = (property: string, content: string): RouterManagedTag => ({ tag: 'meta', attrs: { property, content } });

/** The unprefixed path of the localized page these tags describe, or null when they describe anything else. */
function localizedPathOf(tags: readonly RouterManagedTag[]): string | null {
  const canonical = tags.find((t) => t.tag === 'link' && t.attrs?.rel === 'canonical')?.attrs?.href;
  if (typeof canonical !== 'string' || !canonical.startsWith(`${SITE_URL}/`)) return null;
  const noindex = tags.some(
    (t) => t.tag === 'meta' && t.attrs?.name === 'robots' && String(t.attrs.content).includes('noindex'),
  );
  const path = canonical.slice(SITE_URL.length);
  return !noindex && localizedPageOf(path) ? path : null;
}

/**
 * The hreflang links, added to an unprefixed page's head. Server render only (components/SiteHeadContent.tsx): a crawler
 * reads them in the document it fetched, and the browser has no use for them.
 */
export function withAlternates(tags: RouterManagedTag[]): RouterManagedTag[] {
  const path = localizedPathOf(tags);
  return path ? [...tags, ...alternateLinks(path)] : tags;
}

const alternateLinks = (path: string) =>
  alternatesFor(path).map(({ hreflang, href }) => link({ rel: 'alternate', hrefLang: hreflang, href }));

/** The tags of a document at `/<locale>/…`. `copy` is the language's `seo` namespace, absent until it is translated. */
export function localizeHead(
  tags: RouterManagedTag[],
  locale: UrlLocale,
  copy?: LocaleBundle[string],
): RouterManagedTag[] {
  const path = localizedPathOf(tags);
  const page = path && localizedPageOf(path);
  if (!path || !page) return tags;
  const url = SITE_URL + withUrlLocale(locale, path);
  const { title, description } = localizedCopy(page, path, copy);
  const values: Record<string, string> = {
    description,
    'og:title': title,
    'og:description': description,
    'og:url': url,
    'og:locale': OG_LOCALE[locale],
    'twitter:title': title,
    'twitter:description': description,
  };

  const out = tags.map((tag): RouterManagedTag => {
    if (tag.tag === 'title') return { ...tag, children: title };
    if (tag.tag === 'link' && tag.attrs?.rel === 'canonical') return { ...tag, attrs: { ...tag.attrs, href: url } };
    if (tag.tag === 'meta') {
      const content = values[String(tag.attrs?.property ?? tag.attrs?.name)];
      return content === undefined ? tag : { ...tag, attrs: { ...tag.attrs, content } };
    }
    if (tag.tag === 'script' && tag.attrs?.type === 'application/ld+json' && tag.children) {
      return { ...tag, children: localizeJsonLd(tag.children, locale, description, translator(copy)) };
    }
    return tag;
  });

  return [
    ...out,
    meta('og:locale:alternate', 'en_US'),
    ...URL_LOCALES.filter((l) => l !== locale).map((l) => meta('og:locale:alternate', OG_LOCALE[l])),
    ...alternateLinks(path),
    {
      tag: 'script',
      attrs: { type: 'application/ld+json' },
      children: escapeJson({
        '@context': 'https://schema.org',
        '@type': 'WebPage',
        '@id': url,
        url,
        name: title,
        description,
        inLanguage: locale,
        isPartOf: { '@type': 'WebSite', url: SITE_URL },
      }),
    },
  ];
}

const escapeJson = (value: unknown) => JSON.stringify(value).replace(/</g, '\\u003c');

/**
 * The route's structured data in this language: the addresses of pages that have a URL in it, the breadcrumb's words and
 * the game's description. The site-wide Organization and WebSite nodes describe the site, not this page, and stay.
 */
function localizeJsonLd(json: string, locale: UrlLocale, description: string, t: Translate): string {
  const address = (value: unknown) => {
    if (typeof value !== 'string' || !value.startsWith(`${SITE_URL}/`)) return value;
    const path = value.slice(SITE_URL.length);
    return localizedPageOf(path) ? SITE_URL + withUrlLocale(locale, path) : value;
  };
  const walk = (node: unknown): unknown => {
    if (Array.isArray(node)) return node.map(walk);
    if (!node || typeof node !== 'object') return node;
    const o = node as Record<string, unknown>;
    const type = o['@type'];
    if (type === 'Organization' || type === 'WebSite') return o;
    const next = Object.fromEntries(
      Object.entries(o).map(([k, v]) => [k, k === 'url' || k === 'item' ? address(v) : walk(v)]),
    );
    if (type === 'VideoGame') next.description = description;
    if (type === 'ListItem' && o.item === `${SITE_URL}/games`)
      next.name = t('seo:games-crumb', { defaultValue: 'Games' });
    return next;
  };
  try {
    return escapeJson(walk(JSON.parse(json)));
  } catch {
    return json;
  }
}
