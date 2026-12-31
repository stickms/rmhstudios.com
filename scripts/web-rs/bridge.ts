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
import { keyArt } from './key-art';
import { AchievementIcon } from '@/components/steam/AchievementIcon';
import { WideArt } from '@/components/steam/WideCapsule';
import { OptimizedImage } from '@/components/ui/OptimizedImage';
import { CardArt } from '@/components/steam/CardArt';
import { GameHero } from '@/components/steam/GameHero';
import { SET_SIZE } from '@/lib/cards/cards';
import { apps as catalogApps, games as catalogGames } from '@/lib/catalog';
import { ACHIEVEMENTS } from '@/lib/achievements/catalog';
import { achievementsForTitle } from '@/lib/games/achievement-groups';
import { storeCategories } from '@/lib/games/store-categories';
import { ASSIST_CAPABLE, OWN_ASSIST_IMPLEMENTATION } from '@/lib/game/assist';
import { writePlay } from './play';
import { hueFromString, listCuratedBuilds, type CuratedBuild } from '@/lib/builds/curated';
import { capabilitiesFor } from '@/lib/game-capabilities';
import type { TFunction } from 'i18next';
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
import { localizedPageOf } from '@/lib/i18n/localized-paths';
import { cardVersionFor, OG_CARD_VERSION, STATIC_CARD_INDEX } from '@/lib/og/static-card-index';
import { buildPrepaintConfig, PREPAINT_BODY_SCRIPT, serializePrepaintConfig } from '@/lib/prepaint/config';
import { PREPAINT_CODE } from '@/lib/prepaint/generated';
import { PROTOCOL_VERSION } from '@/lib/shared/realtime/protocol';
import { jsonLdScript, organizationSchema, websiteSchema } from '@/lib/schema';
import { STATIC_DOCUMENT_SPECULATION_RULES, STATIC_DOCUMENT_VIEW_TRANSITION_CSS } from '@/lib/static-document';
import { ERROR_CODES, type ErrorCodeDef } from '@/lib/errors/codes';
import namespaces from '@/web-rs/crates/ui/namespaces.json';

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
    for (const child of routes[id]?.children ?? []) visit(child, css);
  };
  visit('__root__', [asset('site-tier', 'css')]);
  // Slice It's artist and player pages are part of the game: the sheet their layout links in `head()`
  // (app/routes/slice-it.tsx) gives them its faces, tokens and material.
  for (const id of ['/slice-it/artist/$key', '/slice-it/player/$handle'])
    out[id] = [asset('site-tier', 'css'), asset('slice-it', 'css')];
  // Adaptive Intelligence's layout links its faces and its two sheets in `head()`.
  const ai = [
    asset('adaptive-intelligence', 'css', '@font-face'),
    asset('venture-fx', 'css'),
    asset('rmhtech', 'css'),
  ];
  for (const [id, sheets] of Object.entries(out))
    if (id.startsWith('/adaptive-intelligence')) sheets.splice(1, 0, ...ai);
  // Sheets a route links from its `head` are not in the manifest. React puts them right after the site's own.
  for (const [id, names] of Object.entries(HEAD_SHEETS)) out[id]?.splice(1, 0, ...names.map((n) => asset(n, 'css')));
  // RMH Elections is a site of its own, on the app tier's sheet, with the sheets its routes link in `head()`
  // (app/routes/elections.tsx, components/elections/pages/assets.ts).
  const elections = [
    asset('app-tier', 'css'),
    asset('elections', 'css', '@font-face'),
    asset('elections', 'css', '.el-root'),
    asset('chrome', 'css', '.el-root'),
    asset('status', 'css', '[data-page=status]'),
    asset('base', 'css', '.pg'),
  ];
  for (const page of ['methodology']) {
    out[`/elections/${page}`] = [...elections, asset(page, 'css', `[data-page=${page}]`)];
  }
  return out;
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

const hash = (script: string) => createHash('sha256').update(script).digest('base64');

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
  csp: {
    enforced: FRAME_ANCESTORS,
    // These pages run the same inline scripts, the same bytes on every request, so each is named by its hash. With no
    // nonce the whole document is the same on every request too, and is drawn once.
    reportOnly: buildCspPolicy({
      hashes: [hash(STATIC_DOCUMENT_SPECULATION_RULES), hash(cssCookie.script)],
    }),
    reportingEndpoints: REPORTING_ENDPOINTS,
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
  catalogs: catalogs(),
  days: days(),
  games: await games(),
  store: store(),
  tools: tools(),
  data: {
    ...(await import('./data')).pageData({ ...sheets(false), ...sheets(true) }),
    // The painter of Explore's sky (components/explore/nebula/widget.ts): only that page asks for it.
    'explore-nebula': { src: widget('components/explore/nebula/widget.ts') },
    // The bridge a running vibe talks to (components/rmhvibe/feed-widget.ts): asked for at a card's first Run.
    'vibe-feed': { src: widget('components/rmhvibe/feed-widget.ts') },
    // Anchoring, passage links, Listen and the reading clock on a news article written for the site.
    'news-reading': { src: widget('components/reading/rust-widget.ts') },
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
