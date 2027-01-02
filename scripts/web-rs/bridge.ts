/**
 * Writes `.output/server/web-rs.json`: what the Rust web server (web-rs/, docs/web-rs.md) needs from the Vite build. The
 * two draw pages side by side until the last React page is gone, so the stylesheets' hashed names, the pre-paint
 * script, the security headers and the translations have one source, here.
 *
 * Usage, after `vite build`: pnpm exec tsx scripts/web-rs/bridge.ts [<.output dir>]
 */
import { createHash } from 'node:crypto';
import { registerHooks } from 'node:module';
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import * as React from 'react';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { TitleArt, CAPSULE_SIZES } from '@/components/steam/TitleArt';
import { arcadeLists } from './arcade-lists';
import { keyArt } from './key-art';
import { AchievementIcon } from '@/components/steam/AchievementIcon';
import { WideArt } from '@/components/steam/WideCapsule';
import { OptimizedImage } from '@/components/ui/OptimizedImage';
import { CardArt } from '@/components/steam/CardArt';
import { GameHero } from '@/components/steam/GameHero';
import { apps as catalogApps, games as catalogGames } from '@/lib/catalog';
import { ACHIEVEMENTS } from '@/lib/achievements/catalog';
import { achievementsForTitle } from '@/lib/games/achievement-groups';
import { storeCategories } from '@/lib/games/store-categories';
import { ASSIST_CAPABLE, OWN_ASSIST_IMPLEMENTATION } from '@/lib/game/assist';
import { writePlay } from './play';
import { playLists } from './play-lists';
import { hueFromString, listCuratedBuilds, type CuratedBuild } from '@/lib/builds/curated';
import { capabilitiesFor } from '@/lib/game-capabilities';
import type { TFunction } from 'i18next';
import sites from '@/data/medschools/program-sites.json';
import mdphdPrograms from '@/data/medschools/mdphd-programs.json';
import schoolPages from '@/data/medschools/school-pages.json';
import { programLinksOf } from '@/features/medschools/api/program-links.server';
import { releaseZoneOf } from '@/features/medschools/engine/release-times';
import {
  CURRICULUM_KIND_IDS,
  FACT_KIND_IDS,
  MSAR_PAGE_URL,
  MSAR_REPORTS,
  PROFILE_KIND_IDS,
} from '@/features/medschools/engine/school-facts';
import { THEME_IDS } from '@/features/medschools/engine/secondaries/theme-ids';
import { HOME_STATE_CODES } from '@/features/medschools/engine/tracker';
import { categoryLabel, toolCopy } from '@/components/toolbox/tool-copy';
import { TOOL_CATEGORIES, TOOLS } from '@/lib/toolbox/catalog';
import { downloadPath } from '@/lib/games/downloads';
import { ACCESS_OPTIONS, matchesAccess, PLAY_OPTIONS } from '@/lib/games/access-filter';
import { breadcrumbSchema } from '@/lib/schema';
import { catalogItemListSchema } from '@/lib/seo-catalog';
import { DEFAULT_FONTS, FONT_CATALOGUE } from '@/lib/appearance/fonts';
import { buildCspPolicy, FRAME_ANCESTORS, REPORTING_ENDPOINTS } from '@/lib/csp/policy.server';
import { cookieScript, CSS_COOKIE, cssVersionOf } from '@/lib/critical-css/transform';
import { LOCALES } from '@/lib/i18n/config';
import { OAUTH_APPS } from '@/lib/auth/oauth-clients';
import { speedBudgets } from '@/lib/ops/site-pages';
import { STATIC_ROUTES, catalogRoutes } from '@/lib/sitemap';
import { localizedPageOf } from '@/lib/i18n/localized-paths';
import { cardVersionFor, OG_CARD_VERSION, STATIC_CARD_INDEX } from '@/lib/og/static-card-index';
import { STATIC_CARDS } from '@/lib/og/static-cards';
import { catalogStatsFor } from '@/lib/og/catalog-stats';
import { buildPrepaintConfig, PREPAINT_BODY_SCRIPT, serializePrepaintConfig } from '@/lib/prepaint/config';
import { PREPAINT_CODE } from '@/lib/prepaint/generated';
import { PROTOCOL_VERSION } from '@/lib/shared/realtime/protocol';
import { jsonLdScript, organizationSchema, websiteSchema } from '@/lib/schema';
import { NOTICE_TEMPLATES } from '@/lib/notifications/notice-keys';
import { QUESTS } from '@/lib/quests/catalog';
import { POOL as ARCADE_POOL } from '@/lib/quests/arcade';
import { GAME_SCORE_RULES } from '@/lib/game/registry';
import { HONOURED_SETTINGS } from '@/lib/game/assist';
import { INSTRUMENTS } from '@features/rmexchange/engine/instruments';
import { ACHIEVEMENT_GROUP_BY_GAME_ID } from '@/lib/games/achievement-groups';
import { SEASON_EPOCH, SEASON_MS } from '@/lib/seasons/clock';
import { SHARED_SAVE_GAMES } from '@/lib/game-saves/registry';
import { COIN_FLOWS, supplyShape } from '@/lib/economy/flows';
import { isTrackableTitle } from '@/lib/games/route-match';
import { BUSINESS_IDS, BUSINESSES } from '@/lib/businesses';
import { EMAIL_REWRITE, SAFETY_FRAME, systemFor } from '@/lib/ai/prompts';
import { BRAND } from '@/lib/email/brand';
import { SITE_URL } from '@/lib/seo';
import { catalogIconPath } from '@/lib/catalog/icons';
import { iconVariantUrl } from '@/lib/images/icon-variants.gen';
import { variantUrl } from '@/lib/images/variants.gen';
import { SITE_SHORTCUTS } from '@/lib/shortcuts/registry';
import { BUILTIN_QOTD_PROMPTS } from '@/lib/posts-plus/qotd-builtin';
import { SHOP_ITEMS } from '@/lib/shop/catalog';
import { METRIC_ALARMS } from '@/lib/ops/alarm-rules';
import { PLAIN_CHARTS } from '@/lib/ops/series';
import { REPORT_ENTITY_TYPES } from '@/lib/moderation/report-constants';
import { cardName, SET_SIZE } from '@/lib/cards/cards';
import { OFFICIAL_SITE_THEMES, officialThemeView } from '@/lib/themes/official';
import { DEFAULT_THEME_TOKENS } from '@/lib/themes/tokens';
import { resolveEquippedCosmetics } from '@/lib/shop/equipped';
import { STATIC_DOCUMENT_SPECULATION_RULES, STATIC_DOCUMENT_VIEW_TRANSITION_CSS } from '@/lib/static-document-head';
import { ERROR_CODES, type ErrorCodeDef } from '@/lib/errors/codes';
import { ENDPOINTS } from '@/lib/api/registry';
import { buildOpenApiDocument } from '@/lib/api/openapi';
import { ALL_SCOPES, DEFAULT_SCOPES, SCOPES } from '@/lib/api/scopes';
import { tierMinuteLimit } from '@/lib/api/tier-limits';
import { DEFAULT_STATUS, ERROR_TYPES } from '@/lib/api/errors';
import { listCatalogGames } from '@/lib/api/games-serializers.server';
import { WEBHOOK_EVENT_NAMES } from '@/lib/webhooks/events';
import { gameTitleOf } from '@/lib/webhooks/game-events';
import { COMPUTE_PACKS, MAX_PACKS_PER_MONTH } from '@/lib/datacenter/compute';
import namespaces from '@/web-rs/crates/ui/namespaces.json';
import { RUST_ONLY_SHEETS } from '@/lib/rust-only/sheets';
import { RUST_ONLY } from '@/lib/rust-only/roots';

// tsx compiles a component's JSX to `React.createElement`, which Vite's build would import for it.
Object.assign(globalThis, { React });

// The components data.ts draws import their stylesheets, which the Vite build already has.
registerHooks({
  load: (url, context, next) =>
    url.endsWith('.css') ? { format: 'module', source: '', shortCircuit: true } : next(url, context),
});

const output = resolve(process.argv[2] ?? '.output');
const assets = readdirSync(join(output, 'public/assets'));

/** The URL of the one built file called `<name>-<hash>.<extension>`, among those that begin with `start`. */
function asset(name: string, extension: string, start = ''): string {
  const pattern = new RegExp(`^${name}-[\\w-]{8}\\.${extension}$`);
  const found = assets.filter(
    (file) => pattern.test(file) && readFileSync(join(output, 'public/assets', file), 'utf8').startsWith(start),
  );
  if (found.length !== 1)
    throw new Error(`expected one built ${name}.${extension}, found: ${found.join(', ') || 'none'}`);
  return `/assets/${found[0]}`;
}

const HEAD_SHEETS: Record<string, string[]> = {
  '/_site/services/': ['hub-chips', 'hubs', 'services'],
  '/_site/ventures': ['hub-chips', 'hubs', 'ventures'],
};

/** Each site route's stylesheets, in the order React links them: the site's, then each layout's, then its own. */
async function stylesheets(): Promise<Record<string, string[]>> {
  const server = join(output, 'server');
  const file = readdirSync(server).find((name) => name.startsWith('_tanstack-start-manifest_v-'));
  if (!file) throw new Error(`no route manifest in ${server}`);
  const module = (await import(pathToFileURL(join(server, file)).href)) as Record<string, unknown>;
  const read = Object.values(module).find((value) => typeof value === 'function') as () => {
    routes: Record<string, { css?: string[]; children?: string[] }>;
  };
  const { routes } = read();
  const out: Record<string, string[]> = {};
  const visit = (id: string, above: string[]) => {
    const css = [...above, ...(routes[id]?.css ?? [])];
    if (id.startsWith('/_site/') || id.startsWith('/adaptive-intelligence')) out[id] = [...new Set(css)];
    // The games library is its own frame, on the app tier's sheet (lib/native-material-routes.ts), with the sheet its
    // `/games` route links in `head()`.
    if (id === '/games/_library/')
      out[id] = [...new Set([asset('app-tier', 'css'), asset('steam', 'css'), ...css.slice(1)])];
    // The Arcade tab wears the same frame, outside `/games`.
    if (id === '/arcade') out[id] = [...new Set([asset('app-tier', 'css'), asset('steam', 'css'), ...css.slice(1)])];
    // The pages of an invite to a world, outside the frame and on the site's sheet (`SITE_SHEET_ROUTES`).
    if (id === '/join' || id === '/join_/$code') out[id] = [...new Set(css)];
    // The daily hub is a full-screen page of the app tier (web-rs/crates/pages/play/src/daily_connections.rs).
    if (id === '/daily/') out[id] = [...new Set([asset('app-tier', 'css'), ...css.slice(1)])];
    // Standalone top-level routes outside SITE_SHEET_ROUTES serve app-tier plus root/route stylesheets.
    if (id === '/design' || id === '/ref/$code')
      out[id] = [...new Set([asset('app-tier', 'css'), ...css.slice(1)])];
    for (const child of routes[id]?.children ?? []) visit(child, css);
  };
  visit('__root__', [asset('site-tier', 'css')]);
  // /med (web-rs/crates/med) is a top-level route that links its own sheet in `head()`, on the site's.
  // Its menus are `AnchoredMenu`s, whose sheet React loads with their chunk.
  out['/med'] = [asset('site-tier', 'css'), asset('medschools', 'css'), asset('anchored-menu', 'css')];
  // Slice It's artist and player pages are part of the game: the sheet their layout links in `head()`
  // (app/routes/slice-it.tsx) gives them its faces, tokens and material.
  for (const id of ['/slice-it/artist/$key', '/slice-it/player/$handle'])
    out[id] = [asset('site-tier', 'css'), asset('slice-it', 'css')];
  // Adaptive Intelligence's layout links its faces and its two sheets in `head()`.
  const ai = [asset('adaptive-intelligence', 'css', '@font-face'), asset('venture-fx', 'css'), asset('rmhtech', 'css')];
  for (const [id, sheets] of Object.entries(out))
    if (id.startsWith('/adaptive-intelligence')) sheets.splice(1, 0, ...ai);
  // Top-level pages the Rust server draws: the site's sheet for the invites, the app tier's for the controller.
  out['/im/join'] = out['/im/join_/$code'] = [asset('site-tier', 'css')];
  out['/controller/$code'] = [asset('app-tier', 'css')];
  // Sheets a route links from its `head` are not in the manifest. React puts them right after the site's own.
  for (const [id, names] of Object.entries(HEAD_SHEETS)) out[id]?.splice(1, 0, ...names.map((n) => asset(n, 'css')));
  // RMH Elections is a site of its own, on the app tier's sheet, with the sheets its routes link in `head()`
  // (app/routes/elections.tsx, components/elections/pages/assets.ts).
  const elections = [
    asset('app-tier', 'css'),
    ...(routes['__root__']?.css ?? []),
    asset('elections', 'css', '@font-face'),
    asset('elections', 'css', '.el-root'),
    asset('chrome', 'css', '.el-root'),
    asset('status', 'css', '[data-page=status]'),
    asset('base', 'css', '.pg'),
  ];
  for (const page of ['calendar', 'methodology']) {
    out[`/elections/${page}`] = [...elections, asset(page, 'css', `[data-page=${page}]`)];
  }
  // The not-found page links none of the pages' sheets.
  out['/elections/404'] = elections.slice(0, -1);
  // RMH Deadlock is its own frame on the site tier's sheet, with the two sheets its layout route links in `head()`
  // (app/routes/deadlock.tsx): Valve's faces and the tracker's own look.
  const deadlock = [
    asset('app-tier', 'css'),
    ...(routes['__root__']?.css ?? []),
    asset('deadlock', 'css', '@font-face'),
    asset('deadlock', 'css', '.app-theme'),
  ];
  for (const page of [
    'stack',
    'heroes/',
    'heroes/$heroId',
    'items',
    'builds',
    'leaderboard',
    'patches',
    'match/$matchId',
  ])
    out[`/deadlock/${page}`] = deadlock;
  // RMH Research is a site of its own, on the app tier's sheet, with the sheets its layout route links in `head()`
  // (app/routes/rmh-research.tsx).
  out['/rmh-research'] = [
    asset('app-tier', 'css'),
    asset('rmh-research', 'css', '@font-face'),
    asset('room', 'css'),
    asset('silo', 'css'),
    asset('paper', 'css'),
  ];
  brandRoutes(routes, out);
  return out;
}

/**
 * The brand sites have a frame, sheets and faces of their own. Their routes link them from `head()`, which the manifest
 * does not list, so they are read from the route files: the `?url` imports, in the order the links name them. A site
 * whose React routes are gone has them in `lib/rust-only/sheets.ts`, by the same route ids.
 */
const BRANDS = ['/deeplink', '/adaptive-intelligence'];
/** The faces each brand route preloads, by route id (`Page::route`). */
const routeFonts: Record<string, string[]> = {};

function brandRoutes(routes: Record<string, { css?: string[]; children?: string[] }>, out: Record<string, string[]>) {
  // By the source's path in the repository; Vite names some of them in full and some from the root.
  const built = Object.fromEntries(
    Object.entries(
      JSON.parse(readFileSync(join(output, 'public/brand-assets.json'), 'utf8')) as Record<string, string>,
    ).map(([source, url]) => [source.replace(`${process.cwd()}/`, ''), url]),
  );
  const linked = (id: string) => {
    const file = [`app/routes${id}.tsx`, `app/routes${id}index.tsx`].find((name) => existsSync(name));
    const sheets: string[] = [];
    const fonts: string[] = [];
    if (!file) return { sheets, fonts };
    const source = readFileSync(file, 'utf8');
    const imports = new Map([...source.matchAll(/^import (\w+) from '@\/([^']+)\?url';/gm)].map((m) => [m[1], m[2]]));
    const url = (name: string) => {
      const from = imports.get(name);
      if (!from) return null;
      const found = built[from];
      if (!found) throw new Error(`${file} links ${from}, which the client build did not emit`);
      return found;
    };
    for (const [, name] of source.matchAll(/rel: 'stylesheet', href: (\w+)/g)) {
      const sheet = url(name!);
      if (sheet && !sheets.includes(sheet)) sheets.push(sheet);
    }
    for (const [, name] of source.matchAll(/preloadFont\((\w+)\)/g)) {
      const font = url(name!);
      if (font) fonts.push(font);
    }
    return { sheets, fonts };
  };
  const visit = (id: string, above: { sheets: string[]; fonts: string[] }) => {
    const own = linked(id);
    const here = {
      sheets: [...above.sheets, ...own.sheets, ...(routes[id]?.css ?? [])],
      fonts: [...above.fonts, ...own.fonts],
    };
    out[id] = [...new Set(here.sheets)];
    routeFonts[id] = [...new Set(here.fonts)];
    for (const child of routes[id]?.children ?? []) visit(child, here);
  };
  const root = { sheets: [asset('app-tier', 'css')], fonts: [] };
  const url = (source: string) => {
    const found = built[source];
    if (!found) throw new Error(`lib/rust-only/sheets.ts names ${source}, which the client build did not emit`);
    return found;
  };
  const gone = Object.entries(RUST_ONLY_SHEETS);
  for (const [id] of gone) {
    const of = gone.filter(
      ([above]) => id === above || (RUST_ONLY.some((root) => root === above) && id.startsWith(`${above}/`)),
    );
    out[id] = [...root.sheets, ...of.flatMap(([, { sheets = [] }]) => sheets.map(url))];
    routeFonts[id] = of.flatMap(([, { fonts = [] }]) => fonts.map(url));
  }
  for (const id of routes['__root__']?.children ?? [])
    if (BRANDS.some((brand) => id === brand || id.startsWith(`${brand}/`))) visit(id, root);
}

/** The namespaces the Rust pages read, in every language with an address. A missing one is drawn in English. */
function catalogs() {
  const out: Record<string, Record<string, Record<string, string>>> = {};
  for (const locale of LOCALES) {
    if (locale === 'en') continue;
    out[locale] = {};
    for (const namespace of namespaces) {
      const file = join('locales', locale, `${namespace}.json`);
      if (!existsSync(file)) continue;
      const strings = JSON.parse(readFileSync(file, 'utf8')) as Record<string, unknown>;
      out[locale][namespace] = Object.fromEntries(
        Object.entries(strings).filter((entry): entry is [string, string] => typeof entry[1] === 'string'),
      );
    }
  }
  return out;
}

/** How each language writes a day, month by month, with `{d}` and `{y}` for the numbers (`Day` in `src/dates.rs`). */
const days = () => {
  const forms: Intl.DateTimeFormatOptions[] = [
    { month: 'short', day: 'numeric' },
    { dateStyle: 'medium' },
    { dateStyle: 'long' },
    { year: 'numeric', month: 'long' },
  ];
  const write = (locale: string, form: Intl.DateTimeFormatOptions, month: number) =>
    new Intl.DateTimeFormat(locale, { ...form, timeZone: 'UTC' })
      .formatToParts(Date.UTC(2026, month, 22))
      .map(({ type, value }) => (type === 'day' ? '{d}' : type === 'year' ? '{y}' : value))
      .join('');
  return Object.fromEntries(
    LOCALES.filter((locale) => locale !== 'en').map((locale) => [
      locale,
      forms.map((form) => Array.from({ length: 12 }, (_, month) => write(locale, form, month))),
    ]),
  );
};

/**
 * The games library's titles as the Rust page draws and filters them: A to Z, with the place each has in the catalog
 * (the order Favorites lists them in), the access options it satisfies, and its art drawn by the component React uses.
 */
async function games() {
  const titles = listCuratedBuilds();
  const art = (build: CuratedBuild, props: { width: number; height: number; sizes?: string; icon?: boolean }) =>
    renderToStaticMarkup(createElement(TitleArt, { build, ...props }));
  const met = <T extends string>(id: string, options: readonly T[], filter: (option: T) => [T[], T[]]) =>
    options.filter((option) => {
      const [play, access] = filter(option);
      return matchesAccess(capabilitiesFor(id), { play, access } as Parameters<typeof matchesAccess>[1]);
    });
  const arts = await Promise.all(titles.map((build) => keyArt(build.bannerUrl, build.hue)));
  return {
    items: [...titles]
      .sort((a, b) => a.title.localeCompare(b.title))
      .map((build) => ({
        id: build.id,
        title: build.title,
        game: build.kind === 'game',
        // Its page has an address per language.
        localized: localizedPageOf(`/games/${build.id}`) !== null,
        at: titles.indexOf(build),
        // What the search looks through (`filterRail`): the title and each tag, on a line of its own.
        words: [build.title, ...build.tags].join('\n').toLowerCase(),
        play: met(build.id, PLAY_OPTIONS, (option) => [[option], []]),
        access: met(build.id, ACCESS_OPTIONS, (option) => [[], [option]]),
        capsule: art(build, { width: 240, height: 360, sizes: CAPSULE_SIZES }),
        // What the marquee says under the name, and where its Play leads.
        href: build.downloads ? downloadPath(build.id) : build.href,
        // Its button downloads it.
        get: !!build.downloads,
        about: build.description,
        status: build.status ?? '',
        genre: build.tags.slice(0, 2),
        // The stage behind the marquee: its key art and the hue it is lit in.
        ...arts[titles.indexOf(build)],
      })),
    ...titlePages(),
    jsonLd: [
      catalogItemListSchema('game'),
      catalogItemListSchema('app'),
      breadcrumbSchema([{ name: 'Games', path: '/games' }]),
    ],
  };
}

/** Every title by its id: its name, hue and cards' names, and its place among the names. Equal names have one place. */
function titles() {
  const names = [...new Set(listCuratedBuilds().map((build) => build.title))].sort((a, b) => a.localeCompare(b));
  const place = (title: string) => names.findIndex((name) => name.localeCompare(title) === 0);
  return Object.fromEntries(
    listCuratedBuilds().map(({ id, title, hue }) => [
      id,
      {
        title,
        hue,
        place: place(title),
        cards: Array.from({ length: SET_SIZE }, (_, card) => cardName(id, card)),
      },
    ]),
  );
}

/**
 * What a title's library page draws with React's components: each title's hero and its six trading cards (missing,
 * held, and held in foil alone), and each achievement's badge, locked and unlocked.
 */
function titlePages() {
  const once = (element: Parameters<typeof renderToStaticMarkup>[0], prefix: string) =>
    renderToStaticMarkup(element, {
      identifierPrefix: prefix.replace(/\W/g, '-'),
    });
  return {
    pages: Object.fromEntries(
      [...catalogGames, ...catalogApps].map((entry) => {
        const hue = hueFromString(entry.id);
        const hero = renderToStaticMarkup(
          createElement(GameHero, {
            title: entry.title,
            image: entry.imagePath ?? null,
            bannerUrl: entry.bannerPath ?? null,
            logoUrl: entry.logoPath ?? null,
            hue,
          }),
        );
        const cards = Array.from({ length: SET_SIZE }, (_, cardIndex) =>
          [
            { owned: false, foil: false },
            { owned: true, foil: false },
            { owned: true, foil: true },
          ].map((state, at) =>
            once(
              createElement(CardArt, {
                gameId: entry.id,
                title: entry.title,
                hue,
                cardIndex,
                width: 104,
                ...state,
              }),
              `${entry.id}-${cardIndex}-${at}`,
            ),
          ),
        );
        return [entry.id, { hero, cards }] as const;
      }),
    ),
    badges: Object.fromEntries(
      ACHIEVEMENTS.map((a) => [
        a.id,
        [false, true].map((unlocked) =>
          once(
            createElement(AchievementIcon, {
              id: a.id,
              tier: a.tier,
              unlocked,
              target: a.target,
              size: 56,
            }),
            `${a.id}-${unlocked ? 'on' : 'off'}`,
          ),
        ),
      ]),
    ),
  };
}

/**
 * What the Rust Store pages draw from the Vite build: each title's art as the React Store draws it (`SIZES` where the
 * page writes the slot's width), what it says it supports, the category tiles and the achievement badges.
 */
function store() {
  const builds = listCuratedBuilds();
  const badges: Record<string, string> = {};
  const titles = builds.map((build) => {
    const shown = achievementsForTitle(
      build.id,
      ACHIEVEMENTS.filter((a) => !a.secret),
    ).slice(0, 4);
    for (const a of shown) {
      badges[a.id] = renderToStaticMarkup(
        createElement(AchievementIcon, {
          id: a.id,
          tier: a.tier,
          unlocked: true,
          target: a.target,
          size: 48,
        }),
        { identifierPrefix: a.id.replace(/\W/g, '-') },
      );
    }
    const caps = capabilitiesFor(build.id);
    return [
      build.id,
      {
        wide: renderToStaticMarkup(
          createElement(WideArt, {
            build: { ...build, logoUrl: build.logoUrl ?? null },
            sizes: 'SIZES',
          }),
        ),
        tall: renderToStaticMarkup(
          build.thumbnailUrl
            ? createElement(OptimizedImage, {
                src: build.thumbnailUrl,
                alt: '',
                width: 390,
                height: 585,
                sizes: 'SIZES',
                className: 'stm-art',
              })
            : createElement(TitleArt, { build, width: 390, height: 585 }),
        ),
        ...(caps && {
          caps: {
            ...caps,
            sharedAssists: ASSIST_CAPABLE.has(build.id),
            ownAssists: OWN_ASSIST_IMPLEMENTATION.has(build.id),
          },
        }),
      },
    ] as const;
  });
  // "a or b" and "a, b, or c" as each language writes them, with the names left out (`PlayingThisGame.tsx`).
  const either = LOCALES.map((code) => {
    const list = new Intl.ListFormat(code, { type: 'disjunction' });
    return [code, [list.format(['{0}', '{1}']), list.format(['{0}', '{1}', '{2}'])]] as const;
  });
  return {
    titles: Object.fromEntries(titles),
    categories: storeCategories(builds),
    badges,
    either: Object.fromEntries(either),
  };
}

/**
 * The toolbox as the Rust index draws and filters it: each name and line as its translation key and English, which is
 * what `toolCopy` asks a translator for, and its icon drawn by the component React uses.
 */
function tools() {
  const t = ((key: string, options: { defaultValue: string }) => [key, options.defaultValue]) as unknown as TFunction;
  return {
    // The libraries some tools load when they are first needed (components/toolbox/widgets/register.ts).
    widgets: Object.fromEntries(
      ['codeformat', 'sql', 'ffmpeg', 'metadata', 'ocr', 'pdf'].flatMap((name) => {
        const src = widget(`components/toolbox/widgets/${name}.ts`);
        return src ? [[name, src]] : [];
      }),
    ),
    categories: TOOL_CATEGORIES.map((category) => ({
      id: category,
      label: categoryLabel(t, category),
    })),
    items: TOOLS.map((tool) => {
      const { name, description, icon } = toolCopy(t, tool.slug);
      return {
        slug: tool.slug,
        category: tool.category,
        name,
        description,
        keywords: tool.keywords.join(' '),
        icon: renderToStaticMarkup(createElement(icon, { className: 'size-5', 'aria-hidden': true })),
      };
    }),
  };
}

function optionalFontSheet(id: string): string {
  try {
    return asset(id, 'css', '@font-face');
  } catch {
    return '';
  }
}
const sheets = (mono: boolean) =>
  Object.fromEntries(
    FONT_CATALOGUE.filter((font) => (font.kind === 'mono') === mono).map((font) => [
      font.id,
      // A page's own sheet may share a font's name (`charter`); only the font's is a list of faces.
      font.id === DEFAULT_FONTS[mono ? 'mono' : 'main'] ? '' : asset(font.id, 'css', '@font-face'),
    ]),
  );

/** Each typeface's sheet and Latin file, as built. `font-assets.gen.ts` imports them as Vite does, so it is read. */
function faces() {
  const source = readFileSync('lib/appearance/font-assets.gen.ts', 'utf8');
  const paths = source.matchAll(/^ {2}'([\w-]+)': \{ sheet: '[^']+', latin: '[^']*\/([^'/]+)\.woff2' \}/gm);
  const sheet = { ...sheets(false), ...sheets(true) };
  const all = Object.fromEntries(
    [...paths].map(([, id, latin]) => [id, { sheet: sheet[id!]!, latin: asset(latin!, 'woff2') }]),
  );
  if (Object.keys(all).length !== FONT_CATALOGUE.length) throw new Error('font-assets.gen.ts does not list every face');
  return all;
}

const siteSheet = asset('site-tier', 'css');
const cssVersion = cssVersionOf(`<link rel="stylesheet" href="${siteSheet}">`)!;
const cssCookie = {
  value: `${CSS_COOKIE}=${cssVersion}`,
  script: cookieScript(cssVersion),
};

/** The address of a widget of the island build (vite.islands.config.ts), or null on a build without its islands. */
function widget(source: string): string | null {
  const manifest = resolve('dist-islands/.vite/widgets-manifest.json');
  if (!existsSync(manifest)) return null;
  const built = JSON.parse(readFileSync(manifest, 'utf8')) as Record<
    string,
    { file: string; imports?: string[]; isEntry?: boolean }
  >;
  const entry = built[source];
  if (!entry) return null;
  // A chunk that imports another widget would start it on every page.
  const reached = new Set<string>();
  const visit = (key: string) => {
    if (reached.has(key)) return;
    reached.add(key);
    built[key]?.imports?.forEach(visit);
  };
  entry.imports?.forEach(visit);
  const other = [...reached].find((key) => built[key]?.isEntry);
  if (other) throw new Error(`${source} would start ${other} too`);
  return `/islands/${entry.file}`;
}

/** What the endpoints say of the site's games and apps. An id that both have is the game's. */
function catalogue() {
  type Entry = (typeof catalogGames)[number] & { hidden?: boolean };
  const listed = (entries: readonly Entry[]) =>
    entries.filter((entry) => !entry.unlisted && !entry.hidden && !entry.service);
  const leaf = ({ id, title, href, imagePath }: Entry) => ({
    key: id,
    title,
    href,
    image: imagePath ? (variantUrl(imagePath, 160) ?? imagePath) : null,
  });
  // The first of two that share an id, as `find` has it.
  const byId = (entries: readonly Entry[]) => [...entries].reverse().map((entry) => [entry.id, entry] as const);
  const all = new Map([...byId(catalogApps), ...byId(catalogGames)]);
  const gameIds = new Set(catalogGames.map((game) => game.id));
  return {
    games: Object.fromEntries(
      byId(catalogGames).map(([id, { title, href, imagePath }]) => [id, { title, href, image: imagePath ?? null }]),
    ),
    // What is new on the site (`releasesFromNotes` in lib/home-updates.server.ts).
    releases: Object.fromEntries(
      [...all].flatMap(([id, entry]) => {
        if (entry.hidden || entry.unlisted || !entry.href.startsWith('/')) return [];
        const icon = catalogIconPath(entry);
        const { title, description, href } = entry;
        return [
          [
            id,
            {
              isGame: gameIds.has(id),
              title,
              line: description,
              href,
              icon: icon ? iconVariantUrl(icon, 160) : null,
            },
          ],
        ];
      }),
    ),
    // Explore's map and its column (lib/explore-index.server.ts, `getOfficialBuilds` in lib/sidebar-data.ts).
    mapGames: listed(catalogGames).map(leaf),
    mapApps: listed(catalogApps).map(leaf),
    officialBuilds: [
      ...catalogGames.filter((game) => !game.unlisted).slice(0, 2),
      ...catalogApps.filter((app) => !app.hidden && !app.unlisted).slice(0, 2),
    ].map(({ id, title, imagePath, href, status }) => ({
      id,
      title,
      thumbnailUrl: imagePath || null,
      href,
      status,
    })),
  };
}

/** `\p{Diacritic}` as this Node knows it, by the first and last character of each run. */
function diacritics(): [number, number][] {
  const runs: [number, number][] = [];
  for (let c = 0; c <= 0x10ffff; c += 1) {
    if (!/\p{Diacritic}/u.test(String.fromCodePoint(c))) continue;
    const last = runs.at(-1);
    if (last?.[1] === c - 1) last[1] = c;
    else runs.push([c, c]);
  }
  return runs;
}

/** The time zones `Intl` knows by three letters, which Postgres would take for abbreviations: each as its place. */
function zones(): Record<string, string> {
  const letters = [...'ABCDEFGHIJKLMNOPQRSTUVWXYZ'];
  const names = letters.flatMap((a) => letters.flatMap((b) => letters.map((c) => a + b + c)));
  const place = (timeZone: string) => {
    try {
      return new Intl.DateTimeFormat('en', { timeZone }).resolvedOptions().timeZone;
    } catch {
      return null;
    }
  };
  return Object.fromEntries(names.map((name) => [name, place(name)] as const).filter((entry) => entry[1])) as Record<
    string,
    string
  >;
}

/**
 * What `withDeveloperApi` takes from the TypeScript catalogues: the endpoints a test key is answered for, the scopes a
 * wildcard never grants, a tier's limit and each refusal code's kind and status.
 */
function developer() {
  return {
    endpoints: ENDPOINTS.map(({ method, path, operationId, status, paginated, responseExample }) => ({
      method,
      path,
      operationId,
      status,
      paginated,
      example: responseExample,
    })),
    openapi: JSON.stringify(buildOpenApiDocument(), null, 2),
    explicitScopes: SCOPES.filter((scope) => scope.explicit).map((scope) => scope.id),
    minuteLimits: Object.fromEntries(['free', 'starter', 'pro', 'enterprise'].map((t) => [t, tierMinuteLimit(t)])),
    errorTypes: ERROR_TYPES,
    errorStatuses: DEFAULT_STATUS,
    games: listCatalogGames(),
    allScopes: ALL_SCOPES,
    defaultScopes: DEFAULT_SCOPES,
    webhookEvents: WEBHOOK_EVENT_NAMES,
    trackable: [...catalogGames, ...catalogApps].map((entry) => entry.id).filter(isTrackableTitle),
    gameTitles: Object.fromEntries([...catalogGames, ...catalogApps].map(({ id }) => [id, gameTitleOf(id)])),
    achievementGroups: Object.entries(ACHIEVEMENT_GROUP_BY_GAME_ID),
  };
}

const hash = (script: string) => createHash('sha256').update(script).digest('base64');

/** The catalog and the copy of the section cards, for the share cards (`Data` in web-rs/crates/cards). */
function shareCards() {
  const files = new Set(STATIC_CARD_INDEX.map(([, file]) => file));
  const kinds = ['post', 'story', 'profile', 'med-school', 'deadlock-player', 'deadlock-match'];
  return {
    statics: STATIC_CARDS,
    stats: Object.fromEntries(
      STATIC_CARDS.flatMap((card) => {
        const stats = catalogStatsFor(card.file);
        return stats ? [[card.file, stats]] : [];
      }),
    ),
    index: STATIC_CARD_INDEX,
    versions: Object.fromEntries([
      ['', OG_CARD_VERSION],
      ...[...files, ...kinds].map((name) => [name, cardVersionFor(name)]),
    ]),
    games: catalogGames,
    apps: catalogApps,
  };
}

/** The cards of the site's games and apps in the feed, as `buildStaticAnnouncementItems` (lib/feed/timeline.ts) makes them. */
function announcements() {
  const card = (type: string) => (entry: (typeof catalogGames)[number] | (typeof catalogApps)[number]) => {
    const icon = catalogIconPath(entry);
    const { id, title, description, href, imagePath, bannerPath, tags, gradient, iconName } = entry;
    const [createdAt, iconPath] = ['2025-01-01T00:00:00.000Z', icon ? iconVariantUrl(icon, 160) : undefined];
    const what = {
      title,
      description,
      href,
      imagePath,
      bannerPath,
      iconPath,
      tags,
      gradient,
      iconName,
    };
    return { id: `build:${id}`, type, createdAt, ...what };
  };
  return {
    games: catalogGames.map(card('game_announcement')),
    apps: catalogApps.filter((app) => !app.hidden).map(card('app_announcement')),
  };
}

/** What the Med Schools endpoints take from the feature's catalogues and data files. */
function medSchools() {
  const slugs = new Set([
    ...Object.keys(sites.sites),
    ...Object.keys(sites.mdphd),
    ...schoolPages.schools.map((school) => school.slug),
    ...mdphdPrograms.schools.map((school) => school.slug),
  ]);
  return {
    factKinds: FACT_KIND_IDS,
    curriculumKinds: CURRICULUM_KIND_IDS,
    profileKinds: PROFILE_KIND_IDS,
    msarReports: MSAR_REPORTS,
    msarPageUrl: MSAR_PAGE_URL,
    themeIds: THEME_IDS,
    links: Object.fromEntries([...slugs].map((slug) => [slug, programLinksOf(slug)])),
    stateZones: Object.fromEntries(HOME_STATE_CODES.map((state) => [state, releaseZoneOf(state)])),
  };
}

const pages = (await import('./data')).pageData({
  ...sheets(false),
  ...sheets(true),
});

const bridge = {
  siteSheet,
  // What a browser with the current sheets says, and the script that makes it say so (lib/critical-css).
  cssCookie,
  latinFont: asset(`${DEFAULT_FONTS.main}-latin-400-normal`, 'woff2'),
  boldFont: asset(`${DEFAULT_FONTS.main}-latin-700-normal`, 'woff2'),
  css: await stylesheets(),
  // The faces Adaptive Intelligence's pages paint first (`font-display: optional`: preloaded or not at all).
  adaptiveFonts: ['inter-latin-wght-normal', 'dm-mono-latin-400-normal', 'dm-mono-latin-500-normal'].map((name) =>
    asset(name, 'woff2'),
  ),
  routeFonts,
  // The returns edition's headline face, preloaded on `/elections*` (`app/routes/elections.tsx`).
  electionsFonts: ['libre-franklin-latin-wght-normal'].map((name) => asset(name, 'woff2')),
  // Valve's two faces, preloaded on `/deadlock*` (`app/routes/deadlock.tsx`).
  deadlockFonts: ['valve-pulp-bold', 'valve-oracle-semibold'].map((name) => asset(name, 'woff2')),
  // What React loads with chunks of its own, so that no route lists it: for a page with script, and for a member's.
  scriptedSheets: [asset('Altimeter', 'css'), asset('dialog', 'css'), asset('spine', 'css')],
  memberSheets: [asset('AccountMenu', 'css')],
  prepaint: {
    config: serializePrepaintConfig(buildPrepaintConfig({ fonts: { t: sheets(false), m: sheets(true) } })),
    head: PREPAINT_CODE,
    body: PREPAINT_BODY_SCRIPT,
  },
  jsonLd: jsonLdScript([organizationSchema(), websiteSchema()]).children,
  speculationRules: STATIC_DOCUMENT_SPECULATION_RULES,
  viewTransitionCss: STATIC_DOCUMENT_VIEW_TRANSITION_CSS,
  cards: Object.fromEntries(STATIC_CARD_INDEX.map(([path, file]) => [path, { file, version: cardVersionFor(file) }])),
  cardVersion: OG_CARD_VERSION,
  // What the share cards in Rust draw from (web-rs/crates/cards).
  shareCards: shareCards(),
  csp: {
    enforced: FRAME_ANCESTORS,
    // These pages run the same inline scripts, the same bytes on every request, so each is named by its hash. With no
    // nonce the whole document is the same on every request too, and is drawn once.
    reportOnly: buildCspPolicy({
      hashes: [hash(STATIC_DOCUMENT_SPECULATION_RULES), hash(cssCookie.script)],
    }),
    reportingEndpoints: REPORTING_ENDPOINTS,
    // What a route that is no page of React's is sent with, before its nonce (crates/server/src/affairs.rs).
    bare: buildCspPolicy({}),
  },
  // The cookie notice says more where the build serves ads (`ADSENSE_CLIENT_ID` in lib/ads/adsense.ts).
  ads: Boolean(process.env.VITE_ADSENSE_CLIENT_ID?.trim()),
  idle: widget('features/mjify/idle/widget.ts'),
  planet: widget('lib/planet/widget.ts'),
  ad: process.env.VITE_ADSENSE_CLIENT_ID?.trim() ? widget('lib/ads/widget.entry.ts') : null,
  // Voice calls on a member's page (lib/shared/realtime/client.ts); none on a build without a hub.
  hub: process.env.VITE_SOCKET_URL ? { url: process.env.VITE_SOCKET_URL, protocol: PROTOCOL_VERSION } : null,
  // A refused request's sentence, by its code: the browser asks for the one it needs (crates/server/src/refusal.rs).
  refusals: Object.fromEntries(
    Object.entries<ErrorCodeDef>(ERROR_CODES).map(([code, { i18n, text, withDate }]) => [
      code,
      { i18n, text, withDate },
    ]),
  ),
  // What the API's endpoints in Rust need of the build (`Build` in crates/api/src/lib.rs).
  api: {
    faces: faces(),
    cosmetics: Object.fromEntries(SHOP_ITEMS.map((item) => [item.id, resolveEquippedCosmetics([item.id])])),
    announcements: announcements(),
    postCard: cardVersionFor('post'),
    tools: TOOLS.map((tool) => tool.slug),
    exchangeInstruments: INSTRUMENTS.map(({ symbol, name, kind }) => ({
      symbol,
      name,
      kind,
    })),
    alarms: METRIC_ALARMS,
    plainCharts: PLAIN_CHARTS,
    reportKinds: REPORT_ENTITY_TYPES,
    shop: SHOP_ITEMS,
    themes: {
      official: Object.fromEntries(Object.keys(OFFICIAL_SITE_THEMES).map((id) => [id, officialThemeView(id)])),
      fallback: DEFAULT_THEME_TOKENS,
    },
    titles: titles(),
    shortcuts: SITE_SHORTCUTS.map((shortcut) => shortcut.id),
    keymap: SITE_SHORTCUTS.map(({ id, keys, scope }) => ({ id, keys, scope })),
    qotdPrompts: BUILTIN_QOTD_PROMPTS,
    dailyQuests: QUESTS.filter((quest) => quest.period === 'daily').map((quest) => quest.id),
    assistedGames: [...ASSIST_CAPABLE].sort(),
    storyCard: cardVersionFor('story'),
    businesses: BUSINESS_IDS,
    mail: {
      site: SITE_URL,
      brand: BRAND,
      rewrite: systemFor(EMAIL_REWRITE),
      rewriteId: EMAIL_REWRITE.id,
      rewriteVersion: EMAIL_REWRITE.version,
      rewriteMost: EMAIL_REWRITE.maxChars,
      safety: SAFETY_FRAME,
    },
    publishing: {
      games: catalogGames.map((g) => [g.id, g.title]),
      businesses: BUSINESSES.map((b) => [b.id, b.name]),
    },
    savedGames: SHARED_SAVE_GAMES,
    play: playLists(),
    scoreRules: GAME_SCORE_RULES,
    pageSpeed: speedBudgets(),
    // What the desk's insights name: the site's pages by their first segment, and its languages.
    knownRoutes: [
      ...new Set(
        [...STATIC_ROUTES, ...catalogRoutes()].map((entry) =>
          entry.loc === '/' ? '/' : `/${entry.loc.split('/').filter(Boolean)[0]}`,
        ),
      ),
    ],
    locales: LOCALES,
    oauthApps: Object.fromEntries(OAUTH_APPS.map((app) => [app.clientId, app.name])),
    achievements: ACHIEVEMENTS,
    arcade: arcadeLists(),
    cdn: (process.env.VITE_CDN_BASE_URL ?? '').replace(/\/+$/, ''),
    ...catalogue(),
    zones: zones(),
    diacritics: diacritics(),
    developer: developer(),
    computePacks: COMPUTE_PACKS,
    mostComputePacks: MAX_PACKS_PER_MONTH,
    med: medSchools(),
    // What the desk's economy page and census name (lib/economy/flows.ts, `catalogue` in lib/admin/census.server.ts).
    coinFlows: COIN_FLOWS,
    supplyShape: supplyShape(),
    censusCatalogue: [
      ...catalogGames.map((g) => ({
        id: g.id,
        title: g.title,
        kind: 'game',
        href: g.href,
      })),
      ...catalogApps.map((a) => ({
        id: a.id,
        title: a.title,
        kind: 'app',
        href: a.href,
      })),
    ].map((e) => ({ ...e, tracked: isTrackableTitle(e.id) })),
    notices: NOTICE_TEMPLATES,
    progress: {
      quests: QUESTS,
      arcade: ARCADE_POOL,
      scoreRules: GAME_SCORE_RULES,
      achievementGames: Object.fromEntries(
        Object.entries(ACHIEVEMENT_GROUP_BY_GAME_ID).map(([gameId, group]) => [group, gameId]),
      ),
      assistHonoured: HONOURED_SETTINGS,
      seasonEpoch: SEASON_EPOCH,
      seasonMs: SEASON_MS,
    },
  },
  catalogs: catalogs(),
  days: days(),
  games: await games(),
  store: store(),
  tools: tools(),
  data: {
    ...pages,
    // A Log: what its related posts are drawn with, and the reading tools' widget.
    'blog-page': {
      ...pages.feed,
      tools: widget('components/reading/rust-widget.ts'),
    },
    // RMH Elections' headline face, fetched with its pages (`preloadFont` in app/routes/elections.tsx).
    elections: { font: asset('libre-franklin-latin-wght-normal', 'woff2') },
    // RMH Deadlock: numbers as each language writes them, and the version of its share cards.
    deadlock: {
      ...(await import('./deadlock')).deadlockData(),
      // Valve's two faces, which every screen opens on: preloaded, as the React layout route preloads them.
      fonts: ['valve-pulp-bold', 'valve-oracle-semibold'].map((name) => asset(name, 'woff2')),
    },
    // RMH Deeplink's pages, drawn by its React components.
    ...(await (await import('./deeplink')).deeplinkData()),
    // The painter of Explore's sky (components/explore/nebula/widget.ts): only that page asks for it.
    'explore-nebula': { src: widget('components/explore/nebula/widget.ts') },
    // The bridge a running vibe talks to (components/rmhvibe/feed-widget.ts): asked for at a card's first Run.
    'vibe-feed': { src: widget('components/rmhvibe/feed-widget.ts') },
    // Anchoring, passage links, Listen and the reading clock on a news article written for the site.
    'news-reading': { src: widget('components/reading/rust-widget.ts') },
    // The citation formats of RMH Research, for its search and paper pages.
    'rr-cite': { src: widget('components/rmh-research/rust-cite.ts') },
    // The reader of a picked book, for /library's upload dialog.
    'library-analyze': { src: widget('components/library/analyze.widget.ts') },
    // The book reader's programs of others (pdf.js, epub-ts) and the faces a book may be set in.
    'book-reader': {
      src: widget('components/library/rust-reader.ts'),
      tools: widget('components/reading/rust-widget.ts'),
      faces: FONT_CATALOGUE.filter((font) => font.kind !== 'mono').map(({ id, label, family, kind }) => ({
        id,
        label,
        family,
        kind,
        // The default face is also inside the site's sheet: a build that emits no file of its own goes on without.
        sheet: id === DEFAULT_FONTS.main ? optionalFontSheet(id) : asset(id, 'css', '@font-face'),
      })),
    },
  },
};

const file = join(output, 'server/web-rs.json');
writeFileSync(file, JSON.stringify(bridge));
console.log(`[web-rs] wrote ${file}: ${Object.keys(bridge.css).length} routes`);
await writePlay(join(output, 'server'));
