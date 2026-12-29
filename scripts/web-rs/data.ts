/**
 * The lists and drawings the Rust pages take from the React app's own modules, so that each has one source. `bridge.ts`
 * puts them in `web-rs.json`; a page names the one it is drawn from (`Page::data`).
 */
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { CREDIT_KINDS, licencePage } from '@/components/credits/credit-types';
import { CREDIT_RECORDS, CREDIT_ROWS } from '@/components/credits/credits.gen';
import { SERVICES, VENTURES } from '@/components/hubs/identities';
import { Scene } from '@/components/hubs/scenes';
import { Thing } from '@/components/hubs/things';
import { Wordmark, WordmarkSprite } from '@/components/hubs/Wordmark';
import { SecurityBody } from '@/components/security/SecurityPage';
import { BADGE_ART_IDS, BadgeArt } from '@/components/shop/art/BadgeArt';
import { SECURITY_CATEGORIES, SECURITY_SEVERITIES } from '@/lib/security-report-schema';
import { DEVELOPER_DOCS_URL } from '@/lib/docs-site';
import { DEFAULT_FONTS, MONO_FONT_IDS, TEXT_FONT_IDS } from '@/lib/appearance/fonts';
import { games, apps } from '@/lib/catalog';
import { IMAGE_VARIANTS } from '@/lib/images/variants.gen';
import { LOCALES } from '@/lib/i18n/config';
import { categorize, EMOJI_CATEGORIES } from '@/lib/emoji/catalog';
import shortcodes from '@/lib/emoji/shortcodes.json';
import { SITE_DESTINATIONS } from '@/lib/search/catalog';
import { SITE_STYLES } from '@/stores/themeStore';

const draw = renderToStaticMarkup;

/** /credits: the rows by kind, each with its licence's page, and every count as each language writes it. */
function credits() {
  const rows = CREDIT_ROWS.map(({ k, n, a, l, lu, u }) => ({ k, n, a, l, u, lu: licencePage({ l, lu }) }));
  const kinds = CREDIT_KINDS.map((kind) => ({ kind, rows: rows.filter((row) => row.k === kind) })).filter(
    (group) => group.rows.length > 0,
  );
  const totals = [rows.length, ...kinds.map((group) => group.rows.length)];
  const numbers = Object.fromEntries(
    LOCALES.map((locale) => [locale, totals.map((n) => new Intl.NumberFormat(locale).format(n))]),
  );
  return { kinds, records: CREDIT_RECORDS, numbers };
}

const wordmarks = (entries: typeof SERVICES | typeof VENTURES) =>
  entries.map(({ id, chip, href, name }) => ({
    id,
    chip,
    href,
    name,
    wordmark: draw(createElement(Wordmark, { chip, name })),
  }));

/**
 * What the shell's script asks for when it first needs it (`/assets/rs/shell.json`): the command palette's catalogue
 * (components/site/CommandPalette.tsx), the editions, and the fonts an account can have chosen.
 */
function shell() {
  const entry = ({ id, title, href, tags, description }: (typeof games)[number]) => ({
    id,
    title,
    href,
    keywords: `${tags.join(' ')} ${description}`,
  });
  return {
    pages: SITE_DESTINATIONS.map(({ id, title, href, iconName, keywords, requiresAuth }) => ({
      id,
      title,
      href,
      icon: iconName,
      keywords,
      member: requiresAuth ?? false,
    })),
    games: games.filter((game) => !game.unlisted).map(entry),
    apps: apps.filter((app) => !app.hidden && !app.unlisted).map(entry),
    styles: SITE_STYLES,
    fonts: {
      defaults: DEFAULT_FONTS,
      text: TEXT_FONT_IDS,
      mono: MONO_FONT_IDS,
    },
  };
}

/**
 * What the composer's `:code:` and emoji picker ask for (`/assets/rs/emoji.json`): every shortcode with its character and
 * picker category. The first two categories are not of emoji (the most used, installed packs).
 */
function emoji() {
  const unicode = EMOJI_CATEGORIES.slice(2);
  return Object.entries(shortcodes).map(([name, char]) => [name, char, unicode.indexOf(categorize(char))]);
}

/** The badges a post's author can wear, drawn once: each `svg`'s inside, without its title. */
function badges() {
  return Object.fromEntries(
    BADGE_ART_IDS.map((id) => {
      const svg = draw(createElement(BadgeArt, { id, size: 16 }));
      const viewBox = /viewBox="([^"]*)"/.exec(svg)?.[1] ?? '';
      return [id, { viewBox, inner: svg.slice(svg.indexOf('>') + 1, svg.lastIndexOf('</svg>')) }];
    }),
  );
}

/** `sheets`: where the build put each font's stylesheet ('' for one the site's own sheet carries). */
export function pageData(sheets: Record<string, string>) {
  return {
    shell: { ...shell(), sheets },
    emoji: emoji(),
    'post-badges': badges(),
    // The home feed's rows: the badges, and the smaller copies of the releases' art.
    feed: { badges: badges(), images: IMAGE_VARIANTS },
    credits: credits(),
    security: { body: draw(createElement(SecurityBody)) },
    // What the lists of the report form offer, fetched by the browser.
    'security-options': {
      category: SECURITY_CATEGORIES.map(({ value, label }) => [value, label]),
      severity: SECURITY_SEVERITIES.map(({ value, label }) => [value, label]),
    },
    developer: { docs: DEVELOPER_DOCS_URL },
    services: {
      sprite: draw(createElement(WordmarkSprite, { chips: SERVICES.map((s) => s.chip) })),
      entries: wordmarks(SERVICES).map((entry) => ({
        ...entry,
        art: draw(createElement(Thing, { id: entry.id as (typeof SERVICES)[number]['id'] })),
      })),
    },
    ventures: {
      sprite: draw(createElement(WordmarkSprite, { chips: VENTURES.map((v) => v.chip) })),
      entries: wordmarks(VENTURES).map((entry) => ({
        ...entry,
        art: draw(createElement(Scene, { id: entry.id as (typeof VENTURES)[number]['id'] })),
      })),
    },
  };
}
