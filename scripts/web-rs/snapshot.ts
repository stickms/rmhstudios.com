/**
 * The keys of `web-rs.json` that a build cannot change, committed as `web-rs/data/<key>.json`, so that Rust can read
 * them once the Vite build goes (docs/no-react.md, task 1). Nothing reads them yet.
 *
 * Every key is kept or excluded here, with why; a key in neither list is an error. After a build, with the build's own
 * Node (`.nvmrc`; `Intl` writes some of these):
 *
 *   pnpm exec tsx scripts/web-rs/snapshot.ts [--check] [--from <web-rs.json>]
 *
 * `--check` writes nothing and fails on any difference. `__tests__/snapshot.test.ts` holds the money values (shop,
 * pass, score rules) and the drawn pages' data to their sources without a build.
 */
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { isDeepStrictEqual } from 'node:util';

type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any
/** What is kept of a key's value. */
type Keep = (value: Json, bridge: Json) => Json;

const whole: Keep = (value) => value;
const without =
  (...names: string[]): Keep =>
  (value) =>
    Object.fromEntries(Object.entries(value).filter(([name]) => !names.includes(name)));
/** `without`, for parts another file already holds: a part that stops being the same is an error, not lost. */
const sharing =
  (parts: Record<string, (bridge: Json) => Json>): Keep =>
  (value, bridge) => {
    for (const [name, other] of Object.entries(parts))
      if (!isDeepStrictEqual(value[name], other(bridge))) throw new Error(`${name} is no longer the same as its copy`);
    return without(...Object.keys(parts))(value, bridge);
  };

export const KEPT: Record<string, Keep> = {
  refusals: whole,
  jsonLd: whole,
  speculationRules: whole,
  viewTransitionCss: whole,
  cards: whole,
  cardVersion: whole,
  // `reportOnly` names the hash of the script that carries the stylesheets' hashed version.
  csp: without('reportOnly'),
  // `config` names the fonts' hashed sheets.
  prepaint: without('config'),
  days: whole,
  // The key art and its hue are read from pictures made in the image build.
  games: (games) => ({ ...games, items: games.items.map(without('art', 'widths', 'hue')) }),
  // `widgets` are hashed addresses of the island build.
  tools: without('widgets'),
  'api.cosmetics': whole,
  'api.postCard': whole,
  'api.tools': whole,
  'api.shop': whole,
  'api.themes': whole,
  'api.titles': whole,
  'api.shortcuts': whole,
  'api.assistedGames': whole,
  'api.storyCard': whole,
  'api.businesses': whole,
  'api.savedGames': whole,
  'api.play': whole,
  'api.scoreRules': whole,
  'api.achievements': whole,
  // Seasons are listed up to four years past the day of the build. What a tier costs does not move.
  'api.arcade': (arcade) => ({ ...arcade, battlePass: without('seasons')(arcade.battlePass, null) }),
  'api.games': whole,
  'api.mapGames': whole,
  'api.mapApps': whole,
  'api.officialBuilds': whole,
  'api.zones': whole,
  'api.diacritics': whole,
  // `sheets` are hashed addresses.
  'data.shell': without('sheets'),
  'data.emoji': whole,
  'data.password-words': whole,
  'data.post-badges': whole,
  'data.profile': sharing({ badges: (b) => b.data['post-badges'] }),
  'data.device-data': whole,
  'data.credits': whole,
  'data.roadmap': whole,
  // A recording's address begins with `VITE_CDN_BASE_URL`: only what follows the origin is kept.
  'data.history': (history) => ({
    ...history,
    entries: history.entries.map((entry: Json) => {
      if (!entry.archive) return entry;
      const { pathname, search } = new URL(entry.archive.src);
      return {
        ...entry,
        archive: { ...entry.archive, src: pathname.slice(pathname.indexOf('/site-archive/')) + search },
      };
    }),
  }),
  'data.store': whole,
  'data.profile-settings': sharing(
    Object.fromEntries(
      ['art', 'rarity', 'floors', 'maxPrice', 'features'].map((name) => [name, (b: Json) => b.data.store[name]]),
    ),
  ),
  'data.inbox': whole,
  'data.security': whole,
  // The footer says the year it is drawn in: `{year}` stands for it.
  'data.black-lives-matter': ({ body }) => {
    const year = /© \d{4} RMH Studios/;
    if (!year.test(body)) throw new Error('the year of the BLM page was not found');
    return { body: body.replace(year, '© {year} RMH Studios') };
  },
  'data.sign-in': whole,
  'data.security-options': whole,
  'data.developer': whole,
  'data.explorer': whole,
  'data.arena': whole,
  'data.services': whole,
  'data.ventures': whole,
  'data.arcade': whole,
};

const HASHED = 'hashed file names of the build';
const WIDGET = 'the hashed address of a widget of the island build';
const ENV = "read from the build's environment";
const DATED = "depends on today's date, the CDN's address or pictures made in the image build";

export const EXCLUDED: Record<string, string> = {
  siteSheet: HASHED,
  cssCookie: HASHED,
  latinFont: HASHED,
  boldFont: HASHED,
  css: `${HASHED}; sheet-list.json lists them without`,
  scriptedSheets: HASHED,
  memberSheets: HASHED,
  ads: ENV,
  hub: ENV,
  idle: WIDGET,
  planet: WIDGET,
  ad: WIDGET,
  catalogs: 'read from locales/, which is pulled and not committed',
  'api.faces': HASHED,
  'api.announcements': DATED,
  'api.releases': DATED,
  'api.articleAds': ENV,
  'api.cdn': ENV,
  'data.feed': 'a copy of data.post-badges and of lib/images/variants.gen.ts, which the image build writes again',
  'data.explore-nebula': WIDGET,
  'data.homes-plat': WIDGET,
  'data.cars-map': WIDGET,
  'data.vibe-feed': WIDGET,
  'data.news-reading': WIDGET,
  'data.library-analyze': WIDGET,
};

/** `web-rs.json` by the names of the two lists: `api` and `data` one level down. */
function flat(bridge: Json): [string, Json][] {
  return Object.entries(bridge).flatMap(([key, value]) =>
    key === 'api' || key === 'data'
      ? Object.entries(value as object).map(([name, inner]): [string, Json] => [`${key}.${name}`, inner])
      : [[key, value] as [string, Json]],
  );
}

/** What is committed of `bridge`, by key, as JSON holds it. */
export function snapshot(bridge: Json): Record<string, Json> {
  const out: Record<string, Json> = {};
  for (const [key, value] of flat(bridge)) {
    if (key in EXCLUDED) continue;
    const keep = KEPT[key];
    if (!keep) throw new Error(`web-rs.json has ${key}, which is neither kept nor excluded in snapshot.ts`);
    out[key] = JSON.parse(JSON.stringify(keep(value, bridge)));
  }
  return out;
}

export const DATA = resolve(import.meta.dirname, '../../web-rs/data');

function main(args: string[]) {
  const at = args.indexOf('--from');
  const from = resolve(at < 0 ? '.output/server/web-rs.json' : args[at + 1]!);
  const fresh = snapshot(JSON.parse(readFileSync(from, 'utf8')));
  const gone = Object.keys(KEPT).filter((key) => !(key in fresh));
  if (gone.length) throw new Error(`${from} has no ${gone.join(', ')}`);
  const stray = existsSync(DATA)
    ? readdirSync(DATA).filter((file) => file.endsWith('.json') && !(file.slice(0, -5) in fresh))
    : [];

  if (args.includes('--check')) {
    const differ = Object.entries(fresh).filter(([key, value]) => {
      const file = join(DATA, `${key}.json`);
      return !existsSync(file) || JSON.stringify(JSON.parse(readFileSync(file, 'utf8'))) !== JSON.stringify(value);
    });
    for (const [key] of differ) console.error(`[snapshot] ${key} differs from web-rs/data/${key}.json`);
    for (const file of stray) console.error(`[snapshot] web-rs/data/${file} is of no kept key`);
    process.stdout.write(`[snapshot] ${Object.keys(fresh).length} keys, ${differ.length + stray.length} differ\n`);
    process.exitCode = differ.length + stray.length ? 1 : 0;
    return;
  }
  mkdirSync(DATA, { recursive: true });
  for (const file of stray) rmSync(join(DATA, file));
  for (const [key, value] of Object.entries(fresh))
    writeFileSync(join(DATA, `${key}.json`), `${JSON.stringify(value, null, 1)}\n`);
  process.stdout.write(`[snapshot] wrote ${Object.keys(fresh).length} keys to ${DATA}\n`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main(process.argv.slice(2));
