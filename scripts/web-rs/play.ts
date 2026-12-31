/**
 * What the Rust web server needs to draw the page of a game in Rust (`web-rs/crates/server/src/play.rs`), taken from
 * where React's page has it: the head, the catalog's entry and the words. The game's own sheet is made here too. Written
 * by `scripts/web-rs/bridge.ts` into `.output/server/play/`:
 *
 *   play.json                    each game's page
 *   words/<language>/<ns>.json   read when somebody asks for a game in that language
 *   files/<name>-<hash>.<ext>    what the sheets name: the faces
 *   files/<name>-<hash>.js(.br)  the libraries a game loads when it first needs them (`chunk` in its page.json)
 */
import { createHash } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { brotliCompressSync } from 'node:zlib';
import { basename, dirname, extname, join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { build } from 'esbuild';
import type { FeatureManifest } from '@/lib/core/feature';
import { matchCatalogRoute } from '@/lib/games/route-match';
import { LOCALES } from '@/lib/i18n/config';
import { renderHead, type HeadInput } from '@/lib/islands/head';
import { prepaintHeadScripts } from '@/lib/prepaint/config';
import { ROOT_LINKS, ROOT_META } from '@/lib/root-head';
import { sharedResultHead } from '@/lib/rmhmusic/social/share-head';
import { jsonLdScript, organizationSchema, websiteSchema } from '@/lib/schema';
import { noindexHead } from '@/lib/seo';
import { appRouteHead, gameRouteHead } from '@/lib/seo-catalog';

const ROOT = join(import.meta.dirname, '../..');
const GAMES = join(ROOT, 'web-rs/games');
/** Where `rmh-web` serves `files/`. */
const FILES = '/assets/rs/play/';

/** `web-rs/games/<id>/page.json`: what of a page no other file says. */
interface PageFile {
  /** The page's colours until its sheet draws, and the loading frame's. */
  ground: string;
  ink: string;
  /** The faces the first screen is set in, by file name: asked for with the page. */
  fonts?: string[];
  /** For an app that is not under `features/` yet: what its `feature.ts` would say. */
  app?: { path: string; namespaces: string[] };
  /** Only members are drawn it; anybody else gets React's, which sends them to sign in. */
  members?: boolean;
  /**
   * A script of the game's for libraries it has in JavaScript (`js/<name>.ts`), loaded when a screen first asks. The page
   * says where it is: a `meta name="play-chunk"`.
   */
  chunk?: string;
  /** The folder of `public/` whose files the game fetches (`music`): the page names where they are, the CDN or here. */
  assets?: string;
  /**
   * The addresses drawn, for one with several (`$x` stands for a segment); all others are React's. `noindex` is the
   * title of a page kept out of the index, as its React route says it; without it the page has the catalog's head.
   * `react` leaves an address to React that a `$` one after it would take. `members` says it for one address alone. `share` is
   * the public page of an RMH Music result, headed by its link.
   */
  pages?: { path: string; noindex?: string; fonts?: boolean; react?: boolean; members?: boolean; share?: boolean }[];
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
    external: ['/images/*'],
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

/**
 * A file of a package that the Vite build has already put under `/assets/` for React's screens (pdf.js's worker, ONNX
 * Runtime's WebAssembly): the same bytes are asked for from there, not kept a second time.
 */
function emitted(assets: string, source: string): string {
  const extension = extname(source);
  const stem = `${basename(source, extension)}-`;
  const bytes = readFileSync(source);
  const found = readdirSync(assets).find(
    (file) => file.startsWith(stem) && file.endsWith(extension) && readFileSync(join(assets, file)).equals(bytes),
  );
  if (!found) throw new Error(`the Vite build has no copy of ${source}`);
  return `/assets/${found}`;
}

/**
 * The game's `chunk`, split where it imports on demand, into `files`, each part with its Brotli form. The imports mean
 * what they mean in the Vite build (vite.config.ts): `?url` is where a file is, and Basic Pitch runs on the parts of
 * TensorFlow.js that `lib/rmhmusic/audio/tfjs.ts` names. Returns the address of its first file.
 */
export async function chunk(id: string, entry: string, assets: string, files: Map<string, Buffer>): Promise<string> {
  const built = await build({
    absWorkingDir: ROOT,
    entryPoints: [join(GAMES, id, entry)],
    tsconfig: join(ROOT, 'tsconfig.json'),
    bundle: true,
    splitting: true,
    format: 'esm',
    platform: 'browser',
    target: 'es2022',
    minify: true,
    write: false,
    metafile: true,
    outdir: join(ROOT, 'chunk'),
    entryNames: `${id}-[name]-[hash]`,
    chunkNames: `${id}-part-[hash]`,
    logLevel: 'error',
    legalComments: 'none',
    // Zod compiles by `new Function` unless told not to, which the page's policy refuses (app/client.tsx says the same).
    // On every file: one that has Zod may be run before the first file's own code.
    banner: { js: 'globalThis.__zod_globalConfig={jitless:true};' },
    define: {
      'process.env.NODE_ENV': '"production"',
      'import.meta.env.DEV': 'false',
      'import.meta.env.PROD': 'true',
      'import.meta.env.SSR': 'false',
    },
    alias: { '@tensorflow/tfjs': join(ROOT, 'lib/rmhmusic/audio/tfjs.ts') },
    plugins: [
      {
        name: 'built-files',
        setup(to) {
          to.onResolve({ filter: /\?url$/ }, async ({ path, resolveDir, kind }) => {
            const found = await to.resolve(path.slice(0, -'?url'.length), { resolveDir, kind });
            return { path: found.path, namespace: 'url' };
          });
          to.onLoad({ filter: /.*/, namespace: 'url' }, ({ path }) => ({
            contents: `export default ${JSON.stringify(emitted(assets, path))};`,
          }));
          to.onLoad({ filter: /onnxruntime-web[\\/]dist[\\/].*\.mjs$/ }, ({ path }) => ({
            contents: readFileSync(path, 'utf8').replace(
              /new URL\("([\w.-]+\.wasm)",\s*import\.meta\.url\)/g,
              (_, name: string) => `new URL("${emitted(assets, join(dirname(path), name))}",import.meta.url)`,
            ),
          }));
        },
      },
    ],
  });
  for (const file of built.outputFiles) {
    const bytes = Buffer.from(file.contents);
    files.set(basename(file.path), bytes);
    files.set(`${basename(file.path)}.br`, brotliCompressSync(bytes));
  }
  const first = Object.entries(built.metafile.outputs).find(([, out]) => out.entryPoint?.endsWith(entry));
  if (!first) throw new Error(`${id}: ${entry} made no script`);
  return FILES + basename(first[0]);
}

/**
 * A page at a shared link (`share` in page.json) has a head for each link. `head` is that of a link that is gone; `live`
 * is that of one that shows, with stand-ins that `rmh-web` fills from what `ask` answers (crates/server/src/share.rs).
 */
function shared(root: HeadInput) {
  const lines = { title: '__TITLE__', lead: '__LEAD__', subtitle: '__REST__', stars: '' };
  const live = sharedResultHead('__TOKEN__', {
    state: 'live',
    mine: false,
    payload: { v: 1, kind: 'song', songId: '', mode: 'wait', version: 'piano', score: 0, stars: 0 },
    lines,
    name: '__NAME__',
    image: null,
    today: false,
  });
  return {
    head: renderHead([root, { meta: sharedResultHead('', null) }]),
    share: { ask: '/api/rmhmusic/r/$token', live: renderHead([root, { meta: live }]) },
  };
}

/** What goes before `/<folder>/…`, as `asset()` of lib/storage/asset.ts puts it in the React build. */
async function assetBase(folder: string): Promise<string> {
  const base = (process.env.VITE_CDN_BASE_URL ?? '').replace(/\/+$/, '');
  if (!base) return '';
  const { sharedDefine } = await import(pathToFileURL(join(ROOT, 'vite.shared.ts')).href);
  const version = (JSON.parse(sharedDefine().__STATIC_ASSET_VERSIONS__) as Record<string, string>)[folder];
  return version ? `${base}/static/${version}` : base;
}

async function page(id: string, files: Map<string, Buffer>, built: string) {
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
  let assets = own.assets
    ? `<meta name="asset-base" content="${(await assetBase(own.assets)).replaceAll('"', '&quot;')}">`
    : '';
  if (own.chunk) assets += `<meta name="play-chunk" content="${await chunk(id, own.chunk, built, files)}">`;
  const listed = feature.kind === 'app' ? appRouteHead(id) : gameRouteHead(id);
  return {
    id,
    path: feature.basePath,
    head: renderHead([root, listed]) + assets,
    members: own.members ?? false,
    pages: (own.pages ?? []).map(({ path, noindex, react, members, share }) => {
      const one = share ? shared(root) : { head: renderHead([root, noindex ? noindexHead(noindex) : listed]) + assets };
      return { path, react, members, ...one };
    }),
    title: matchCatalogRoute(feature.basePath),
    // `shared` has the words of the loading frame, `games-hub` those of a card drop.
    namespaces: [...new Set([...feature.namespaces, 'shared', 'games-hub'])],
    ground: own.ground,
    ink: own.ink,
    preload: (own.fonts ?? []).map((name) => {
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
  // Vite's own files, beside the server it built.
  const built = join(server, '../public/assets');
  for (const id of playGames()) games.push(await page(id, files, built));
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
  console.log(`[web-rs] wrote ${out}: ${games.length} games (${hash}), ${[...files.keys()].filter((f) => extname(f)).length} files`);
  return games.length;
}
