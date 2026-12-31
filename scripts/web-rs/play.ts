/**
 * What the Rust web server needs to draw the page of a game in Rust (`web-rs/crates/server/src/play.rs`), taken from
 * where React's page has it: the head, the catalog's entry and the words. The game's own sheet is made here too. Written
 * by `scripts/web-rs/bridge.ts` into `.output/server/play/`:
 *
 *   play.json                    each game's page
 *   words/<language>/<ns>.json   read when somebody asks for a game in that language
 *   files/<name>-<hash>.<ext>    what the sheets name: the faces
 */
import { createHash } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { basename, dirname, extname, join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { build } from 'esbuild';
import type { FeatureManifest } from '@/lib/core/feature';
import { matchCatalogRoute } from '@/lib/games/route-match';
import { LOCALES } from '@/lib/i18n/config';
import { renderHead, type HeadInput } from '@/lib/islands/head';
import { prepaintHeadScripts } from '@/lib/prepaint/config';
import { ROOT_LINKS, ROOT_META } from '@/lib/root-head';
import { breadcrumbSchema, jsonLdScript, organizationSchema, websiteSchema } from '@/lib/schema';
import { buildCanonical, buildMeta, noindexHead } from '@/lib/seo';
import { appRouteHead, gameRouteHead } from '@/lib/seo-catalog';
import { sharedDefine } from '../../vite.shared';

const ROOT = join(import.meta.dirname, '../..');
const GAMES = join(ROOT, 'web-rs/games');
/** Where `rmh-web` serves `files/`. */
const FILES = '/assets/rs/play/';

/** `web-rs/games/<id>/page.json`: what of a page no other file says. */
interface PageFile {
  /** The page's colours until its sheet draws, and the loading frame's. */
  ground: string;
  ink: string;
  /** The faces the first screen is set in, by file name: asked for with the page. One of `public/` by its address. */
  fonts?: string[];
  /** The folder of `public/` its sounds or pictures are in, which a CDN may serve (`lib/storage/asset.ts`). */
  assets?: string;
  /** For an app that is not under `features/` yet: what its `feature.ts` would say. */
  app?: { path: string; namespaces: string[]; /** Where its way out leads, if not to /games (rust-games.mjs). */ back?: string };
  /** Only members are drawn it; anybody else gets React's, which sends them to sign in. */
  members?: boolean;
  /**
   * The addresses drawn, for one with several (`$x` stands for a segment); all others are React's. `noindex` is the
   * title of a page kept out of the index, as its React route says it, and `head` what the route gives `buildMeta`;
   * without either the page has the catalog's head. `crumbs` are the pages above it. One that `waits` for something is
   * React's until then; `WEB_RS_WAITING=1` draws it, to work on it.
   */
  pages?: {
    path: string;
    noindex?: string;
    description?: string;
    head?: { title: string; description: string };
    crumbs?: { name: string; path: string }[];
    waits?: string;
  }[];
}

/** The head of one address, where it is not the catalog's. */
function pageHead({ path, noindex, description, head, crumbs }: NonNullable<PageFile['pages']>[number]): HeadInput | null {
  if (noindex) return noindexHead(noindex, description);
  if (!head) return null;
  return {
    meta: buildMeta({ ...head, path }),
    links: [buildCanonical(path)],
    scripts: crumbs ? [jsonLdScript([breadcrumbSchema(crumbs)])] : [],
  };
}

/** What goes before a path of `public/<dir>/`: nothing without a CDN, as `asset()` has it. */
function cdn(dir: string): string {
  const define = sharedDefine();
  const base = (JSON.parse(define.__CDN_BASE__!) as string).replace(/\/+$/, '');
  const version = (JSON.parse(define.__STATIC_ASSET_VERSIONS__!) as Record<string, string>)[dir];
  return base && version ? `${base}/static/${version}` : base;
}

export const playGames = () => readdirSync(GAMES).filter((id) => existsSync(join(GAMES, id, 'page.json')));

/** A sheet that uses Tailwind, compiled from the classes the game's sources name. */
async function tailwind(file: string): Promise<string> {
  // Both come with @tailwindcss/vite, which the site is built with.
  const from = createRequire(createRequire(import.meta.url).resolve('@tailwindcss/vite'));
  const { compile } = (await import(pathToFileURL(from.resolve('@tailwindcss/node')).href)) as {
    compile: (
      css: string,
      options: { base: string; shouldRewriteUrls: boolean; onDependency: () => void },
    ) => Promise<{ sources: unknown[]; build: (candidates: string[]) => string }>;
  };
  const { Scanner } = from('@tailwindcss/oxide') as {
    Scanner: new (options: { sources: unknown[] }) => { scan: () => string[] };
  };
  const compiler = await compile(readFileSync(file, 'utf8'), {
    base: dirname(file),
    // It draws the imported sheets into one, and the faces they name stay where they are.
    shouldRewriteUrls: true,
    onDependency: () => {},
  });
  return compiler.build(new Scanner({ sources: compiler.sources }).scan());
}

/** The game's sheet after the kit's, small, with the files it names beside it. */
export async function sheet(id: string, files: Map<string, Buffer>): Promise<string> {
  const own = join(GAMES, id, 'game.css');
  const text = readFileSync(own, 'utf8');
  const css = /@import ['"]tailwindcss/.test(text) ? await tailwind(own) : text;
  const built = await build({
    stdin: {
      // In a layer: a game's own rules, and Tailwind's utilities, go before the kit's whatever their selectors.
      contents: `@import ${JSON.stringify(join(GAMES, 'kit/base.css'))} layer(kit);\n@import "game";`,
      loader: 'css',
      resolveDir: GAMES,
    },
    bundle: true,
    minify: true,
    write: false,
    outdir: '/',
    logLevel: 'error',
    legalComments: 'none',
    assetNames: '[name]-[hash]',
    publicPath: FILES,
    external: ['/images/*', '/tf2-hud/*'],
    loader: { '.woff2': 'file', '.webp': 'file', '.svg': 'file', '.png': 'file' },
    plugins: [
      {
        name: 'game',
        setup(to) {
          to.onResolve({ filter: /^game$/ }, () => ({ path: own, namespace: 'game' }));
          to.onLoad({ filter: /.*/, namespace: 'game' }, () => ({
            contents: css,
            loader: 'css',
            resolveDir: dirname(own),
          }));
        },
      },
    ],
  });
  let out = '';
  for (const file of built.outputFiles) {
    if (file.path.endsWith('.css')) out = file.text;
    else files.set(basename(file.path), Buffer.from(file.contents));
  }
  return out.trim().replaceAll('</style', '<\\/style');
}

/** What goes before `/<folder>/…`, as `asset()` of lib/storage/asset.ts puts it in the React build. */
async function assetBase(folder: string): Promise<string> {
  const base = (process.env.VITE_CDN_BASE_URL ?? '').replace(/\/+$/, '');
  if (!base) return '';
  const { sharedDefine } = await import(pathToFileURL(join(ROOT, 'vite.shared.ts')).href);
  const version = (JSON.parse(sharedDefine().__STATIC_ASSET_VERSIONS__) as Record<string, string>)[folder];
  return version ? `${base}/static/${version}` : base;
}

async function page(id: string, files: Map<string, Buffer>) {
  const own = JSON.parse(readFileSync(join(GAMES, id, 'page.json'), 'utf8')) as PageFile;
  const feature = own.app
    ? { basePath: own.app.path, namespaces: own.app.namespaces, kind: 'app' as const }
    : (
        (await import(pathToFileURL(join(ROOT, 'features', id, 'feature.ts')).href)) as { default: FeatureManifest }
      ).default;
  const root: HeadInput = {
    meta: ROOT_META,
    links: [...ROOT_LINKS],
    scripts: [...prepaintHeadScripts({}), jsonLdScript([organizationSchema(), websiteSchema()])],
  };
  const css = await sheet(id, files);
  const cover = join(GAMES, id, 'cover.html');
  const assets = own.assets
    ? `<meta name="asset-base" content="${(await assetBase(own.assets)).replaceAll('"', '&quot;')}">`
    : '';
  const listed = feature.kind === 'app' ? appRouteHead(id) : gameRouteHead(id);
  return {
    id,
    path: feature.basePath,
    head: renderHead([root, listed]) + assets,
    members: own.members ?? false,
    pages: (own.pages ?? []).filter((page) => !page.waits || process.env.WEB_RS_WAITING === '1').map((page) => ({
      path: page.path,
      head: renderHead([root, pageHead(page) ?? listed]) + assets,
      title: matchCatalogRoute(page.path),
    })),
    title: matchCatalogRoute(feature.basePath),
    // `shared` has the words of the loading frame, `games-hub` those of a card drop.
    namespaces: [...new Set([...feature.namespaces, 'shared', 'games-hub'])],
    assets: own.assets ? cdn(own.assets) : '',
    ground: own.ground,
    ink: own.ink,
    preload: (own.fonts ?? []).map((name) => {
      if (name.startsWith('/')) return name;
      const file = [...files.keys()].find((built) => built.startsWith(`${name}-`));
      if (!file) throw new Error(`${id}: its sheet has no face called ${name}`);
      return FILES + file;
    }),
    css,
    cover: existsSync(cover) ? readFileSync(cover, 'utf8') : '',
  };
}

/** Writes `play/` beside `web-rs.json`. */
export async function writePlay(server: string): Promise<number> {
  const out = join(server, 'play');
  rmSync(out, { recursive: true, force: true });
  mkdirSync(join(out, 'files'), { recursive: true });
  const files = new Map<string, Buffer>();
  const games = [];
  for (const id of playGames()) games.push(await page(id, files));
  for (const [name, bytes] of files) writeFileSync(join(out, 'files', name), bytes);
  for (const locale of LOCALES) {
    if (locale === 'en') continue;
    mkdirSync(join(out, 'words', locale), { recursive: true });
    for (const namespace of new Set(games.flatMap((game) => game.namespaces))) {
      const file = join(ROOT, 'locales', locale, `${namespace}.json`);
      if (existsSync(file)) cpSync(file, join(out, 'words', locale, `${namespace}.json`));
    }
  }
  const text = JSON.stringify(games);
  writeFileSync(join(out, 'play.json'), text);
  const hash = createHash('sha256').update(text).digest('hex').slice(0, 8);
  console.log(
    `[web-rs] wrote ${out}: ${games.length} games (${hash}), ${[...files.keys()].filter((f) => extname(f)).length} files`,
  );
  return games.length;
}
