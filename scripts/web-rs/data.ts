/**
 * The lists and drawings the Rust pages take from the React app's own modules, so that each has one source. `bridge.ts`
 * puts them in `web-rs.json`; a page names the one it is drawn from (`Page::data`).
 */
import { noticeText } from '@/components/feed/notice-previews';
import { reportKindLabel } from '@/components/feed/report-kind-label';
import { NOTICE_TEMPLATES, noticeParamNames } from '@/lib/notifications/notice-keys';
import { MEMBER_FEATURES } from '@/lib/entitlements/features';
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
import { PET_ART_IDS, PetArt } from '@/components/shop/art/PetArt';
import { topFourChoices } from '@/lib/profile/top-four';
import { ItemPicture } from '@/components/shop/ItemPicture';
import { isTradable, MAX_PRICE, minPriceFor } from '@/lib/market/tradable';
import { ThemeMiniShell } from '@/components/themes/ThemeMiniShell';
import { RARITY_COLORS, RARITY_ORDER, SHOP_ITEMS } from '@/lib/shop/catalog';
import { OFFICIAL_ID_PREFIX, OFFICIAL_SITE_THEMES } from '@/lib/themes/official';
import { getPremiumTheme } from '@/lib/shop/themes';
import { deriveAppliedTheme } from '@/lib/themes/tokens';
import { SECURITY_CATEGORIES, SECURITY_SEVERITIES } from '@/lib/security-report-schema';
import { DEVELOPER_DOCS_URL, docsUrl } from '@/lib/docs-site';
import { endpointsByGroup } from '@/lib/api/registry';
import { DEFAULT_SCOPES, scopesByGroup, WILDCARD_SCOPES } from '@/lib/api/scopes';
import { docsPathForGroup, exampleBody, hasRequestBody } from '@/lib/developer/explorer';
import { WEBHOOK_EVENTS } from '@/lib/webhooks/events';
import { DEFAULT_FONTS, MONO_FONT_IDS, TEXT_FONT_IDS } from '@/lib/appearance/fonts';
import { games, apps } from '@/lib/catalog';
import { IMAGE_VARIANTS } from '@/lib/images/variants.gen';
import { LOCALES } from '@/lib/i18n/config';
import { categorize, EMOJI_CATEGORIES } from '@/lib/emoji/catalog';
import shortcodes from '@/lib/emoji/shortcodes.json';
import { SITE_DESTINATIONS } from '@/lib/search/catalog';
import { SITE_STYLES } from '@/stores/themeStore';

const draw = renderToStaticMarkup;

/** /developer and /developer/webhooks: what a key can be granted and what an endpoint can subscribe to. */
function developer() {
  return {
    docs: DEVELOPER_DOCS_URL,
    groups: scopesByGroup().map((g) => ({
      group: g.group,
      scopes: g.scopes.map((s) => ({ id: s.id, explicit: s.explicit ?? false })),
    })),
    all: WILDCARD_SCOPES,
    defaults: DEFAULT_SCOPES,
    events: WEBHOOK_EVENTS.map(({ name, group }) => ({ name, group: group ?? '' })),
  };
}

/** /developer/explorer: every endpoint of the registry, as its list and its form show it. */
function explorer() {
  return {
    groups: endpointsByGroup().map(({ group, endpoints }) => {
      const page = docsPathForGroup(group);
      return {
        group,
        docs: page ? docsUrl(page) : null,
        endpoints: endpoints.map((e) => ({
          op: e.operationId,
          method: e.method,
          path: e.path,
          summary: e.summary,
          description: e.description,
          scope: e.scope,
          params: (e.params ?? []).map((p) => ({
            name: p.name,
            in: p.in,
            type: p.type,
            required: p.required ?? false,
            description: p.description,
          })),
          body: hasRequestBody(e) ? exampleBody(e) : null,
        })),
      };
    }),
  };
}

/** /credits: the rows by kind, each with its licence's page, and every count as each language writes it. */
function credits() {
  const rows = CREDIT_ROWS.map(({ k, n, a, l, lu, u }) => ({
    k,
    n,
    a,
    l,
    u,
    lu: licencePage({ l, lu }),
  }));
  const kinds = CREDIT_KINDS.map((kind) => ({
    kind,
    rows: rows.filter((row) => row.k === kind),
  })).filter((group) => group.rows.length > 0);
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
      return [
        id,
        {
          viewBox,
          inner: svg.slice(svg.indexOf('>') + 1, svg.lastIndexOf('</svg>')),
        },
      ];
    }),
  );
}

/**
 * A profile: the badges of its posts, the equipped pet's picture, and what a Top four pick can name (the games and
 * apps as `resolveTopFour` reads them, by `kind:id`).
 */
function profile() {
  return {
    badges: badges(),
    pets: Object.fromEntries(PET_ART_IDS.map((id) => [id, draw(createElement(PetArt, { id, size: 28 }))])),
    picks: Object.fromEntries(
      topFourChoices().map(({ kind, id, title, href, imagePath }) => [
        `${kind}:${id}`,
        { title, href, image: imagePath },
      ]),
    ),
  };
}

/**
 * The notifications inbox: each site-written notice as the catalog names it (its namespace, key and English), taken by
 * asking `noticeText` with a `t` that only listens, so the Rust page cannot say what React would not.
 */
function inbox() {
  const heard: [string, string, string][] = [];
  const t = ((key: string, options: { ns: string; defaultValue: string }) => {
    heard.push([options.ns, key, options.defaultValue]);
    return key;
  }) as unknown as Parameters<typeof noticeText>[0];
  const notices = Object.fromEntries(
    Object.entries(NOTICE_TEMPLATES).map(([key, template]) => {
      const params = Object.fromEntries(noticeParamNames(template).map((name) => [name, 'x']));
      noticeText(t, key, params, (at) => at);
      return [key, heard.at(-1)!];
    }),
  );
  const named = (ids: string[], say: (id: string) => unknown) =>
    Object.fromEntries(
      ids.map((id) => {
        say(id);
        return [id, heard.at(-1)!];
      }),
    );
  // The words a notice borrows: what was reported, and which daily puzzle.
  const kinds = named(
    [
      'rmhark',
      'comment',
      'user',
      'build',
      'dm',
      'song',
      'stamp',
      'webring',
      'ladder-interview',
      'music-score',
      'music-song',
      'music-share',
      'jam-feedback',
      'build-comment',
      'build-issue',
      'lights-out-board',
    ],
    (id) => {
      // It names every kind it knows on each call; the one asked for is the one it returns.
      const said = reportKindLabel(t, id);
      heard.push(heard.findLast(([, key]) => key === said)!);
    },
  );
  // A reviewed puzzle report says its mode and its outcome through keys of their own, asked for before the sentence.
  const reviewed = (mode: string, outcome: string) => {
    heard.length = 0;
    noticeText(t, 'puzzle-report-reviewed', { mode, dateKey: 'x', outcome, note: '' }, (at) => at);
    return { outcome: heard[0]!, mode: heard[1]! };
  };
  const modes = Object.fromEntries(
    ['alibi', 'spectrum', 'outcast', 'chainlink', 'impostor'].map((mode) => [mode, reviewed(mode, 'fault').mode]),
  );
  const outcomes = Object.fromEntries(['fault', 'stands'].map((o) => [o, reviewed('alibi', o).outcome]));
  return { notices, kinds, modes, outcomes, games: Object.fromEntries(games.map((g) => [g.id, g.title])) };
}

/**
 * /store: each item's picture as the React grid draws it (a name colour is drawn by the page, which has its words), a
 * profile theme's accent, and a site theme's large preview with the blob that applies it.
 */
function store() {
  const art = Object.fromEntries(
    SHOP_ITEMS.filter((item) => item.kind !== 'NAME_COLOR').map((item) => {
      const palette = item.kind === 'THEME' ? getPremiumTheme(item.data.themeId) : undefined;
      const id = item.kind === 'SITE_THEME' ? (item.data.siteThemeId ?? '') : '';
      const theme = OFFICIAL_SITE_THEMES[id];
      return [
        item.id,
        {
          picture: draw(createElement(ItemPicture, { kind: item.kind, art: item.data })),
          ...(palette ? { accent: [palette.accent, palette.accentFg] } : {}),
          ...(theme
            ? {
                stage: draw(
                  createElement(ThemeMiniShell, {
                    tokens: theme.tokens,
                    size: 'lg',
                    className: 'mx-auto w-full max-w-80',
                  }),
                ),
                apply: deriveAppliedTheme(`${OFFICIAL_ID_PREFIX}${id}`, theme.tokens),
              }
            : {}),
        },
      ];
    }),
  );
  // What may be listed on the market, with each one's lowest price.
  const floors = Object.fromEntries(SHOP_ITEMS.filter((i) => isTradable(i.id)).map((i) => [i.id, minPriceFor(i.id)]));
  return {
    art,
    rarity: RARITY_ORDER.map((r) => [r, RARITY_COLORS[r]]),
    floors,
    maxPrice: MAX_PRICE,
    // The gated features the Membership tab lists, each with the plan it starts at.
    features: MEMBER_FEATURES.map((f) => [f.id, f.minTier]),
  };
}

/** `sheets`: where the build put each font's stylesheet ('' for one the site's own sheet carries). */
export function pageData(sheets: Record<string, string>) {
  return {
    shell: { ...shell(), sheets },
    emoji: emoji(),
    'post-badges': badges(),
    profile: profile(),
    // The home feed's rows: the badges, and the smaller copies of the releases' art.
    feed: { badges: badges(), images: IMAGE_VARIANTS },
    credits: credits(),
    store: store(),
    inbox: inbox(),
    security: { body: draw(createElement(SecurityBody)) },
    // What the lists of the report form offer, fetched by the browser.
    'security-options': {
      category: SECURITY_CATEGORIES.map(({ value, label }) => [value, label]),
      severity: SECURITY_SEVERITIES.map(({ value, label }) => [value, label]),
    },
    developer: developer(),
    explorer: explorer(),
    services: {
      sprite: draw(createElement(WordmarkSprite, { chips: SERVICES.map((s) => s.chip) })),
      entries: wordmarks(SERVICES).map((entry) => ({
        ...entry,
        art: draw(
          createElement(Thing, {
            id: entry.id as (typeof SERVICES)[number]['id'],
          }),
        ),
      })),
    },
    ventures: {
      sprite: draw(createElement(WordmarkSprite, { chips: VENTURES.map((v) => v.chip) })),
      entries: wordmarks(VENTURES).map((entry) => ({
        ...entry,
        art: draw(
          createElement(Scene, {
            id: entry.id as (typeof VENTURES)[number]['id'],
          }),
        ),
      })),
    },
  };
}
