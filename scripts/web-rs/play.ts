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
import { noindexHead } from '@/lib/seo';
import { jsonLdScript, organizationSchema, websiteSchema } from '@/lib/schema';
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
  /** A page only a member gets (`app/routes/<id>.tsx` redirects anyone else). */
  signedIn?: boolean;
  /** For a page the catalog does not list: its title, which also names it, and its `robots`. */
  title?: string;
  robots?: string;
  /** Catalogs the page reads besides the feature's own. */
  namespaces?: string[];
  /**
   * The addresses under the game's own that it answers too, each with its title, kept out of the index as their React
   * routes are (`noindexHead`). `*` is any one step.
   */
  under?: Record<string, string>;
}

export const playGames = () => readdirSync(GAMES).filter((id) => existsSync(join(GAMES, id, 'page.json')));

/** A sheet that uses Tailwind, compiled from the classes the game's sources name. */
async function tailwind(file: string): Promise<string> {
  // Both come with @tailwindcss/vite, which the site is built with.
  const from = createRequire(createRequire(import.meta.url).resolve('@tailwindcss/vite'));
  const { compile } = (await import(pathToFileURL(from.resolve('@tailwindcss/node')).href)) as {
    compile: (
      css: string,
      options: {
        base: string;
        shouldRewriteUrls: boolean;
        onDependency: () => void;
      },
    ) => Promise<{
      sources: unknown[];
      build: (candidates: string[]) => string;
    }>;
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
    external: ['/images/*', '/textures/*'],
    loader: {
      '.woff2': 'file',
      '.webp': 'file',
      '.svg': 'file',
      '.png': 'file',
    },
    plugins: [
      {
        name: 'game',
        setup(to) {
          to.onResolve({ filter: /^game$/ }, () => ({
            path: own,
            namespace: 'game',
          }));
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

function headOf(id: string, feature: FeatureManifest, own: PageFile): HeadInput {
  if (!own.title) return feature.kind === 'app' ? appRouteHead(id) : gameRouteHead(id);
  return {
    meta: [{ title: own.title }, ...(own.robots ? [{ name: 'robots', content: own.robots }] : [])],
  };
}

async function pages(id: string, files: Map<string, Buffer>) {
  const own = JSON.parse(readFileSync(join(GAMES, id, 'page.json'), 'utf8')) as PageFile;
  const { default: feature } = (await import(pathToFileURL(join(ROOT, 'features', id, 'feature.ts')).href)) as {
    default: FeatureManifest;
  };
  const root: HeadInput = {
    meta: ROOT_META,
    links: [...ROOT_LINKS],
    scripts: [...prepaintHeadScripts({}), jsonLdScript([organizationSchema(), websiteSchema()])],
  };
  const css = await sheet(id, files);
  const cover = join(GAMES, id, 'cover.html');
  const main = {
    id,
    path: feature.basePath,
    head: renderHead([root, headOf(id, feature, own)]),
    title: matchCatalogRoute(feature.basePath),
    // `shared` has the words of the loading frame, `games-hub` those of a card drop.
    namespaces: [...new Set([...feature.namespaces, ...(own.namespaces ?? []), 'shared', 'games-hub'])],
    name: own.title?.split(' | ')[0],
    signedIn: own.signedIn ?? false,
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
  const under = Object.entries(own.under ?? {}).map(([step, title]) => ({
    ...main,
    at: `${feature.basePath}/${step}`,
    head: renderHead([root, noindexHead(title)]),
  }));
  return [main, ...under];
}

/** Writes `play/` beside `web-rs.json`. */
export async function writePlay(server: string): Promise<number> {
  const out = join(server, 'play');
  rmSync(out, { recursive: true, force: true });
  mkdirSync(join(out, 'files'), { recursive: true });
  const files = new Map<string, Buffer>();
  const games = [];
  for (const id of playGames()) games.push(...(await pages(id, files)));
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
