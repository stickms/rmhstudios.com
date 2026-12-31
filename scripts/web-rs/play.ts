/**
 * What the Rust web server needs to draw the page of a game in Rust (`web-rs/crates/server/src/play.rs`), taken from
 * where React's page has it: the head, the catalog's entry and the words. The game's own sheet is made here too. Written
 * by `scripts/web-rs/bridge.ts` into `.output/server/play/`:
 *
 *   play.json                    each game's page
 *   words/<language>/<ns>.json   read when somebody asks for a game in that language
 *   files/<name>-<hash>.<ext>    what the sheets name: the faces
 *   files/<name>-<hash>.js(.br)  a game's own scripts (`chunk` and `shim` in its page.json), and the Discord SDK's
 */
import { createHash } from "node:crypto";
import {
  cpSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { createRequire } from "node:module";
import { basename, dirname, extname, join } from "node:path";
import { pathToFileURL } from "node:url";
import { brotliCompressSync } from "node:zlib";
import { build } from "esbuild";
import { games } from "@/lib/catalog";
import type { FeatureManifest } from "@/lib/core/feature";
import { matchCatalogRoute } from "@/lib/games/route-match";
import { LOCALES } from "@/lib/i18n/config";
import { renderHead, type HeadInput } from "@/lib/islands/head";
import { prepaintHeadScripts } from "@/lib/prepaint/config";
import { sharedResultHead } from "@/lib/rmhmusic/social/share-head";
import { ROOT_LINKS, ROOT_META } from "@/lib/root-head";
import {
  breadcrumbSchema,
  jsonLdScript,
  organizationSchema,
  websiteSchema,
} from "@/lib/schema";
import { buildCanonical, buildMeta, noindexHead } from "@/lib/seo";
import { appRouteHead, gameRouteHead } from "@/lib/seo-catalog";
import { PROTOCOL_VERSION } from "@/lib/shared/realtime/protocol";
import { sharedDefine } from "../../vite.shared";

const ROOT = join(import.meta.dirname, "../..");
const GAMES = join(ROOT, "web-rs/games");
/** Where `rmh-web` serves `files/`. */
const FILES = "/assets/rs/play/";

/** `web-rs/games/<id>/page.json`: what of a page no other file says. */
interface PageFile {
  /** The page's colours until its sheet draws, and the loading frame's. */
  ground: string;
  ink: string;
  /** The faces the first screen is set in, by file name: asked for with the page. One of `public/` by its address. */
  fonts?: string[];
  /** For an app that is not under `features/` yet, or one of several pages of a feature: what its `feature.ts` would say. */
  app?: {
    path: string;
    namespaces: string[];
    /** Where its way out leads, if not to /games (rust-games.mjs). */ back?: string;
  };
  /** Catalogs the page reads besides the feature's own. */
  namespaces?: string[];
  /** The catalog entry whose head the layout route gives the page, when that is not the crate's own id. */
  listed?: string;
  /** The page's own head, for one the catalog does not list. */
  head?: Head;
  /** Only members are drawn it; anybody else gets React's, which sends them to sign in. */
  members?: boolean;
  /** Except at an address that carries a share link under this name (`/studio?share=`). */
  unless?: string;
  /** React draws the page when its address has this `name=value` (a tab that has not moved). */
  reactQuery?: string;
  /** A hub of the game's own: the variable its React client reads (`VITE_RMHTUBE_SOCKET_URL`). Unset, it is the origin. */
  hub?: string;
  /**
   * A script of the game's for libraries it has in JavaScript (`js/<name>.ts`), loaded when a screen first asks. The page
   * says where it is: a `meta name="play-chunk"`.
   */
  chunk?: string;
  /** The same, but it runs before the game (the players of others, which the game drives through it). */
  shim?: string;
  /** Every address below stands inside the listed route, whose head it adds to (a layout route in React). */
  layout?: boolean;
  /** The addresses drawn, for one with several (`$x` stands for a segment); all others are React's. */
  pages?: (Head & {
    path: string;
    /** It stands outside the listed route's `layout`. */
    alone?: boolean;
    /** Left to React, though a `$` address after it would take it. */
    react?: boolean;
    /** Whether this address alone is for members, when it differs from the game's. */
    members?: boolean;
    /** The public page of an RMH Music result, headed by its link. */
    share?: boolean;
    /** It is on the site's hub, though the game has its own. */
    siteHub?: boolean;
    /**
     * A page of the Discord Activity (`kit::discord`, whose doc comment is the guide): the SDK's script ahead of the game,
     * a head with nothing from another origin, and the Activity's dark ground.
     */
    discord?: boolean;
    /** A title and a description and nothing else, as the Discord routes have. */
    plain?: { title: string; description: string };
    /** Why it is React's for now. `WEB_RS_WAITING=1` draws it, to work on it. */
    waits?: string;
  })[];
}

/** What an address says in the head. Without any it has the catalog's. */
interface Head {
  /** The title of a page kept out of the index, as its React route says it in `noindexHead`. */
  noindex?: string;
  description?: string;
  /** What the route gives `buildMeta`. `robots` is for one that has a share picture and stays out of the index. */
  head?: {
    title: string;
    description: string;
    imageAlt?: string;
    path?: string;
    robots?: string;
    viewport?: string;
    canonical?: boolean;
  };
  /** Only these, for a page the catalog does not list and nobody should find. */
  bare?: { title: string; robots: string };
  /** The pages above it. */
  crumbs?: { name: string; path: string }[];
}

/** The head of one address, where it is not the catalog's. */
function pageHead(
  { noindex, description, head, bare, crumbs }: Head,
  path: string,
): HeadInput | null {
  if (bare)
    return {
      meta: [{ title: bare.title }, { name: "robots", content: bare.robots }],
    };
  if (noindex) return noindexHead(noindex, description);
  if (!head) return null;
  const { robots, viewport, canonical = !robots, ...said } = head;
  return {
    meta: [
      ...buildMeta({ path, ...said }),
      ...(robots ? [{ name: "robots", content: robots }] : []),
      ...(viewport ? [{ name: "viewport", content: viewport }] : []),
    ],
    links: canonical ? [buildCanonical(path)] : [],
    scripts: crumbs ? [jsonLdScript([breadcrumbSchema(crumbs)])] : [],
  };
}

/**
 * Where this build's heavy files are served from, as React's `asset()` has it (`lib/storage/asset.ts`): the CDN's origin
 * and each folder's hash, from the constants the Vite build defines. None without a CDN, where a path stays itself.
 * A game reads it with `Start::asset` (web-rs/games/kit/src/asset.rs).
 */
export function assetSource(): {
  base: string;
  versions: Record<string, string>;
} | null {
  if (!process.env.VITE_CDN_BASE_URL) return null;
  const define = sharedDefine();
  const base = (JSON.parse(define.__CDN_BASE__!) as string).replace(/\/+$/, "");
  return base
    ? {
        base,
        versions: JSON.parse(define.__STATIC_ASSET_VERSIONS__!) as Record<
          string,
          string
        >,
      }
    : null;
}

export const playGames = () =>
  readdirSync(GAMES).filter((id) => existsSync(join(GAMES, id, "page.json")));

/** A sheet that uses Tailwind, compiled from the classes the game's sources name. */
async function tailwind(file: string): Promise<string> {
  // Both come with @tailwindcss/vite, which the site is built with.
  const from = createRequire(
    createRequire(import.meta.url).resolve("@tailwindcss/vite"),
  );
  const { compile } = (await import(
    pathToFileURL(from.resolve("@tailwindcss/node")).href
  )) as {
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
  const { Scanner } = from("@tailwindcss/oxide") as {
    Scanner: new (options: { sources: unknown[] }) => { scan: () => string[] };
  };
  const compiler = await compile(readFileSync(file, "utf8"), {
    base: dirname(file),
    // It draws the imported sheets into one, and the faces they name stay where they are.
    shouldRewriteUrls: true,
    onDependency: () => {},
  });
  // `app/globals.css` keeps the site's own sheets out of the games' folder, and a game that imports it is in there.
  const sources = (
    compiler.sources as { pattern: string; negated: boolean }[]
  ).filter(
    (source) => !(source.negated && source.pattern.endsWith("web-rs/games")),
  );
  return compiler.build(new Scanner({ sources }).scan());
}

/** The game's sheet after the kit's, small, with the files it names beside it. */
export async function sheet(
  id: string,
  files: Map<string, Buffer>,
): Promise<string> {
  const own = join(GAMES, id, "game.css");
  const text = readFileSync(own, "utf8");
  const css = /@import ['"](?:tailwindcss|[./]*app\/globals\.css)/.test(text)
    ? await tailwind(own)
    : text;
  const built = await build({
    stdin: {
      // In a layer: a game's own rules, and Tailwind's utilities, go before the kit's whatever their selectors.
      contents: `@import ${JSON.stringify(join(GAMES, "kit/base.css"))} layer(kit);\n@import "game";`,
      loader: "css",
      resolveDir: GAMES,
    },
    bundle: true,
    minify: true,
    write: false,
    outdir: "/",
    logLevel: "error",
    legalComments: "none",
    assetNames: "[name]-[hash]",
    publicPath: FILES,
    external: ["/images/*", "/textures/*", "/fonts/*", "/tf2-hud/*"],
    loader: {
      ".woff2": "file",
      ".webp": "file",
      ".svg": "file",
      ".png": "file",
    },
    plugins: [
      {
        name: "game",
        setup(to) {
          to.onResolve({ filter: /^game$/ }, () => ({
            path: own,
            namespace: "game",
          }));
          to.onLoad({ filter: /.*/, namespace: "game" }, () => ({
            contents: css,
            loader: "css",
            resolveDir: dirname(own),
          }));
        },
      },
    ],
  });
  let out = "";
  for (const file of built.outputFiles) {
    if (file.path.endsWith(".css")) out = file.text;
    else files.set(basename(file.path), Buffer.from(file.contents));
  }
  return out.trim().replaceAll("</style", "<\\/style");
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
    (file) =>
      file.startsWith(stem) &&
      file.endsWith(extension) &&
      readFileSync(join(assets, file)).equals(bytes),
  );
  if (!found) throw new Error(`the Vite build has no copy of ${source}`);
  return `/assets/${found}`;
}

/**
 * The game's `chunk` or `shim`, split where it imports on demand, into `files`, each part with its Brotli form. The imports mean
 * what they mean in the Vite build (vite.config.ts): `?url` is where a file is, and Basic Pitch runs on the parts of
 * TensorFlow.js that `lib/rmhmusic/audio/tfjs.ts` names. Returns the address of its first file.
 */
export async function script(
  id: string,
  entry: string,
  assets: string,
  files: Map<string, Buffer>,
): Promise<string> {
  // The elements `react-player` plays others' videos with are its own dependencies.
  const players = dirname(
    realpathSync(join(ROOT, "node_modules/react-player")),
  );
  const built = await build({
    absWorkingDir: ROOT,
    entryPoints: [join(GAMES, id, entry)],
    tsconfig: join(ROOT, "tsconfig.json"),
    bundle: true,
    splitting: true,
    format: "esm",
    platform: "browser",
    nodePaths: [players],
    target: "es2022",
    minify: true,
    write: false,
    metafile: true,
    outdir: join(ROOT, "chunk"),
    entryNames: `${id}-[name]-[hash]`,
    chunkNames: `${id}-part-[hash]`,
    logLevel: "error",
    legalComments: "none",
    // Zod compiles by `new Function` unless told not to, which the page's policy refuses (app/client.tsx says the same).
    // On every file: one that has Zod may be run before the first file's own code.
    banner: { js: "globalThis.__zod_globalConfig={jitless:true};" },
    define: {
      "process.env.NODE_ENV": '"production"',
      "import.meta.env.DEV": "false",
      "import.meta.env.PROD": "true",
      "import.meta.env.SSR": "false",
    },
    alias: { "@tensorflow/tfjs": join(ROOT, "lib/rmhmusic/audio/tfjs.ts") },
    plugins: [
      {
        name: "built-files",
        setup(to) {
          to.onResolve(
            { filter: /\?url$/ },
            async ({ path, resolveDir, kind }) => {
              const found = await to.resolve(path.slice(0, -"?url".length), {
                resolveDir,
                kind,
              });
              return { path: found.path, namespace: "url" };
            },
          );
          to.onLoad({ filter: /.*/, namespace: "url" }, ({ path }) => ({
            contents: `export default ${JSON.stringify(emitted(assets, path))};`,
          }));
          to.onLoad(
            { filter: /onnxruntime-web[\\/]dist[\\/].*\.mjs$/ },
            ({ path }) => ({
              contents: readFileSync(path, "utf8").replace(
                /new URL\("([\w.-]+\.wasm)",\s*import\.meta\.url\)/g,
                (_, name: string) =>
                  `new URL("${emitted(assets, join(dirname(path), name))}",import.meta.url)`,
              ),
            }),
          );
        },
      },
    ],
  });
  for (const file of built.outputFiles) {
    const bytes = Buffer.from(file.contents);
    files.set(basename(file.path), bytes);
    files.set(`${basename(file.path)}.br`, brotliCompressSync(bytes));
  }
  const first = Object.entries(built.metafile.outputs).find(
    ([, out]) => out.entryPoint === join("web-rs/games", id, entry),
  );
  if (!first) throw new Error(`${id}: ${entry} made no script`);
  return FILES + basename(first[0]);
}

/**
 * What a Discord page's script reads: the Activity's client id and the hubs' hosts, which `patchUrlMappings` sends
 * through Discord's proxy (`lib/discord-sdk.ts`). All public: the React build has the same in its JavaScript.
 */
function discordMeta(): string {
  const mappings = [
    ["/socket/", process.env.VITE_SOCKET_URL],
    ["/rmhbox-ws/", process.env.VITE_RMHBOX_SOCKET_URL],
  ].flatMap(([prefix, url]) =>
    url && URL.canParse(url) ? [{ prefix, target: new URL(url).host }] : [],
  );
  const said = {
    clientId: process.env.VITE_DISCORD_ACTIVITY_CLIENT_ID ?? "",
    mappings,
  };
  const content = JSON.stringify(said)
    .replaceAll("&", "&amp;")
    .replaceAll('"', "&quot;")
    .replaceAll("<", "&lt;");
  return `<meta name="play-discord" content="${content}">`;
}

/**
 * A page at a shared link (`share` in page.json) has a head for each link. `head` is that of a link that is gone; `live`
 * is that of one that shows, with stand-ins that `rmh-web` fills from what `ask` answers (crates/server/src/share.rs).
 */
function shared(root: HeadInput) {
  const lines = {
    title: "__TITLE__",
    lead: "__LEAD__",
    subtitle: "__REST__",
    stars: "",
  };
  const live = sharedResultHead("__TOKEN__", {
    state: "live",
    mine: false,
    payload: {
      v: 1,
      kind: "song",
      songId: "",
      mode: "wait",
      version: "piano",
      score: 0,
      stars: 0,
    },
    lines,
    name: "__NAME__",
    image: null,
    today: false,
  });
  return {
    head: renderHead([root, { meta: sharedResultHead("", null) }]),
    share: {
      ask: "/api/rmhmusic/r/$token",
      live: renderHead([root, { meta: live }]),
    },
  };
}

export async function page(
  id: string,
  files: Map<string, Buffer>,
  built: string,
) {
  const own = JSON.parse(
    readFileSync(join(GAMES, id, "page.json"), "utf8"),
  ) as PageFile;
  const feature = own.app
    ? {
        basePath: own.app.path,
        namespaces: own.app.namespaces,
        kind: "app" as const,
      }
    : (
        (await import(
          pathToFileURL(join(ROOT, "features", id, "feature.ts")).href
        )) as { default: FeatureManifest }
      ).default;
  const root: HeadInput = {
    meta: ROOT_META,
    links: [...ROOT_LINKS],
    scripts: [
      ...prepaintHeadScripts({}),
      jsonLdScript([organizationSchema(), websiteSchema()]),
    ],
  };
  const pages = (own.pages ?? []).filter(
    (page) => !page.waits || process.env.WEB_RS_WAITING === "1",
  );
  // All of it is React's for now.
  if (own.pages && !pages.length) return null;
  const css = await sheet(id, files);
  const cover = join(GAMES, id, "cover.html");
  const assets = own.chunk
    ? `<meta name="play-chunk" content="${await script(id, own.chunk, built, files)}">`
    : "";
  const entry = own.listed ?? id;
  const main =
    pageHead(own, feature.basePath) ??
    (games.some((game) => game.id === entry)
      ? gameRouteHead(entry)
      : appRouteHead(entry));
  const discord = pages.some((page) => page.discord)
    ? `${discordMeta()}<script type="module" src="${await script(id, "../kit/js/discord.ts", built, files)}"></script>`
    : "";
  const headOf = (page: NonNullable<PageFile["pages"]>[number]) => {
    if (page.discord) {
      // `__root.tsx`'s minimal head for `/discord/*`.
      const bare: HeadInput = {
        meta: ROOT_META,
        scripts: prepaintHeadScripts({ discord: true }),
      };
      const { title, description } = page.plain!;
      return (
        renderHead([
          bare,
          { meta: [{ title }, { name: "description", content: description }] },
        ]) + discord
      );
    }
    const said = pageHead(page, page.path);
    return (
      renderHead(
        said
          ? [root, ...(own.layout && !page.alone ? [main] : []), said]
          : [root, main],
      ) + assets
    );
  };
  return {
    id,
    path: feature.basePath,
    head: renderHead([root, main]) + assets,
    members: own.members ?? false,
    unless: own.unless,
    react_query: own.reactQuery,
    hub: own.hub
      ? { url: process.env[own.hub] ?? "", protocol: PROTOCOL_VERSION }
      : undefined,
    before: own.shim ? [await script(id, own.shim, built, files)] : [],
    pages: pages.map((page) => ({
      path: page.path,
      react: page.react,
      members: page.members,
      site_hub: page.siteHub,
      look: page.discord ? { ground: "#1a1a2e", ink: "#b5bac1" } : undefined,
      title: matchCatalogRoute(page.path),
      ...(page.share ? shared(root) : { head: headOf(page) }),
    })),
    title: matchCatalogRoute(feature.basePath),
    // `shared` has the words of the loading frame, `games-hub` those of a card drop.
    namespaces: [
      ...new Set([
        ...feature.namespaces,
        ...(own.namespaces ?? []),
        "shared",
        "games-hub",
      ]),
    ],
    assets: assetSource(),
    ground: own.ground,
    ink: own.ink,
    preload: (own.fonts ?? []).map((name) => {
      if (name.startsWith("/")) return name;
      const file = [...files.keys()].find((built) =>
        built.startsWith(`${name}-`),
      );
      if (!file) throw new Error(`${id}: its sheet has no face called ${name}`);
      return FILES + file;
    }),
    css,
    cover: existsSync(cover) ? readFileSync(cover, "utf8") : "",
  };
}

/** Writes `play/` beside `web-rs.json`. */
export async function writePlay(server: string): Promise<number> {
  const out = join(server, "play");
  rmSync(out, { recursive: true, force: true });
  mkdirSync(join(out, "files"), { recursive: true });
  const files = new Map<string, Buffer>();
  const games = [];
  // Vite's own files, beside the server it built.
  const built = join(server, "../public/assets");
  for (const id of playGames()) {
    const made = await page(id, files, built);
    if (made) games.push(made);
  }
  for (const [name, bytes] of files)
    writeFileSync(join(out, "files", name), bytes);
  for (const locale of LOCALES) {
    if (locale === "en") continue;
    mkdirSync(join(out, "words", locale), { recursive: true });
    for (const namespace of new Set(games.flatMap((game) => game.namespaces))) {
      const file = join(ROOT, "locales", locale, `${namespace}.json`);
      if (existsSync(file))
        cpSync(file, join(out, "words", locale, `${namespace}.json`));
    }
  }
  const text = JSON.stringify(games);
  writeFileSync(join(out, "play.json"), text);
  const hash = createHash("sha256").update(text).digest("hex").slice(0, 8);
  console.log(
    `[web-rs] wrote ${out}: ${games.length} games (${hash}), ${[...files.keys()].filter((f) => extname(f)).length} files`,
  );
  return games.length;
}
