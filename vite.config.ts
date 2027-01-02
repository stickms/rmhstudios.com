import { createHash } from 'node:crypto';
import { relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { defineConfig, type Plugin } from 'vite';
import tailwindcss from '@tailwindcss/vite';
import { tanstackStart } from '@tanstack/react-start/plugin/vite';
import react from '@vitejs/plugin-react';
import { transform as compileReact } from 'oxc-transform-react';
import { nitro } from 'nitro/vite';
// `.server` stubbing, the compile-time constants, the quiet logger and the rolldown
// checks are shared with the island build (vite.islands.config.ts, redesign audit B1).
import {
  FRAMER_MOTION_INTERNALS,
  I18N_RUNTIME_ALIASES,
  ISLANDS_BASE_URL,
  ISLANDS_OUT_DIR,
  quietLogger,
  rolldownChecks,
  sharedDefine,
  stubServerFiles,
} from './vite.shared';
import { RUST_ONLY_SHEETS } from './lib/rust-only/sheets';

const REPO_ROOT = fileURLToPath(new URL('./', import.meta.url));

/**
 * React Compiler, scoped (modernization audit, "React Compiler pilot").
 *
 * The compiler memoizes components and hooks automatically. It is applied to the
 * directories listed here and nowhere else, so a change in re-render timing can
 * only show up where it was measured. Grow the list one surface at a time, each
 * with its own before/after (docs/archive/2026/react-compiler-pilot-2026-11-18.md).
 */
const REACT_COMPILER_DIRS = ['components/steam/'];
/**
 * The compiler's Rust port. `react({ compiler: true })` runs the same thing, but it takes over the transform of every
 * file and turns fast refresh off outside the ones it compiles. This compiles only these directories, for the browser,
 * and leaves JSX and refresh to the plugins after it.
 */
function scopedReactCompiler(): Plugin {
  return {
    name: 'rmh:react-compiler',
    enforce: 'pre',
    applyToEnvironment: (environment) => environment.config.consumer === 'client',
    config: () => ({ optimizeDeps: { include: ['react/compiler-runtime'] } }),
    transform: {
      filter: {
        id: {
          include: REACT_COMPILER_DIRS.map((dir) => new RegExp(`/${dir}.*\\.tsx?$`)),
          exclude: [/\.test\.tsx?$/],
        },
      },
      async handler(source, id) {
        const { code, map, errors, fatal } = await compileReact(id, source, {
          jsx: 'preserve',
          reactCompiler: true,
          sourcemap: true,
        });
        if (fatal) this.error(errors.map((error) => error.codeframe ?? error.message).join('\n'));
        return { code, map };
      },
    },
  };
}
const logger = quietLogger();

/**
 * Tailwind runs in the client build only, and the server builds take the two entry sheets' URLs from it.
 *
 * The server code needs nothing from `app/site-tier.css` and `app/app-tier.css` but their hashed URL
 * (`import siteTierCss from '@/app/site-tier.css?url'` in app/routes/__root.tsx and app/router.tsx), yet with
 * `builder.sharedPlugins` Tailwind compiled both sheets again in the ssr and nitro builds: a full scan of the source
 * tree and a full generate per sheet per environment, about 15 s of a 135 s `vite build` (measured locally on 4
 * cores). The client build is the one that emits the sheets, so it is the one that compiles them. Each server
 * build then resolves the `?url` import to the file the client build wrote, so the server references the client's
 * hash by construction. (They used to be computed separately and could disagree; scripts/fix-ssr-css-hash.mjs
 * patched that after the build and now only checks it.)
 *
 * A server build that asks before the client build has written the sheets fails, never guesses: TanStack Start
 * builds the client environment first (start-plugin-core `buildStartViteEnvironments`).
 */
const TIER_SHEETS = ['site-tier', 'app-tier'] as const;
const TIER_SHEET_URL_ID = /[\\/]app[\\/](site-tier|app-tier)\.css\?url$/;
export function tierSheetUrlsFromClient(): Plugin {
  const urls = new Map<string, string>();
  let base = '/';
  return {
    name: 'rmh:tier-sheet-urls-from-client',
    apply: 'build',
    enforce: 'pre',
    configResolved(config) {
      base = config.base;
    },
    generateBundle(_options, bundle) {
      if (this.environment.name !== 'client') return;
      for (const name of TIER_SHEETS) {
        const pattern = new RegExp(`^assets/${name}-[\\w-]+\\.css$`);
        const files = Object.keys(bundle).filter((file) => pattern.test(file));
        if (files.length !== 1) this.error(`expected one ${name} stylesheet in the client build, found ${files.length}`);
        urls.set(name, base + files[0]);
      }
    },
    load(id) {
      if (this.environment.name === 'client') return null;
      const name = TIER_SHEET_URL_ID.exec(id)?.[1];
      if (!name) return null;
      const url = urls.get(name);
      if (!url) this.error(`${name}.css?url was imported in the ${this.environment.name} build before the client build emitted it`);
      return `export default ${JSON.stringify(url)};`;
    },
  };
}

const RUST_ONLY_CHUNK = 'virtual:rmh-rust-only-sheets';
/**
 * The brand sites' pages are drawn in Rust (web-rs/), which links the stylesheets and preloads the faces that their React
 * routes import with `?url`. `scripts/web-rs/bridge.ts` reads from this file which built file each source became. Of a
 * site whose React routes are gone, `lib/rust-only/sheets.ts` names the files; a chunk imports them, and is left out of
 * the build again.
 */
function brandAssetUrls(): Plugin {
  return {
    name: 'rmh:brand-asset-urls',
    apply: 'build',
    buildStart() {
      if (this.environment.name === 'client')
        this.emitFile({ type: 'chunk', id: RUST_ONLY_CHUNK, name: 'rust-only-sheets' });
    },
    resolveId: (id) => (id === RUST_ONLY_CHUNK ? `\0${RUST_ONLY_CHUNK}` : null),
    load(id) {
      if (id !== `\0${RUST_ONLY_CHUNK}`) return null;
      const files = [...RUST_ONLY_FILES];
      // Used, or the files are dropped as unused exports.
      return `${files.map((file, at) => `import f${at} from '/${file}?url';`).join('\n')}
globalThis.rustOnlySheets = [${files.map((_, at) => `f${at}`).join()}];`;
    },
    generateBundle(_options, bundle) {
      if (this.environment.name !== 'client') return;
      const built: Record<string, string> = {};
      for (const file of Object.values(bundle)) {
        // The router's plugin takes every entry for the site's own, of which there is one.
        if (file.type === 'chunk' && file.name === 'rust-only-sheets') delete bundle[file.fileName];
        if (file.type !== 'asset' || !/\.(css|woff2)$/.test(file.fileName)) continue;
        for (const source of file.originalFileNames) built[source] = `/${file.fileName}`;
      }
      for (const file of Object.values(bundle)) {
        const gone = file.type === 'chunk' && file.imports.find((name) => name.includes('rust-only-sheets'));
        if (gone) this.error(`${file.fileName} imports ${gone}, which is left out of the build`);
      }
      this.emitFile({ type: 'asset', fileName: 'brand-assets.json', source: JSON.stringify(built) });
    },
  };
}

/**
 * `tailwindcss()`, applied to the client environment only in a build (see tierSheetUrlsFromClient). The dev server
 * keeps it everywhere: its SSR styles are collected through the server module graph.
 */
function tailwindClientOnly(): Plugin[] {
  return tailwindcss().map((plugin) => ({
    ...plugin,
    applyToEnvironment: (environment) =>
      environment.config.command === 'serve' || environment.name === 'client',
  }));
}

// eslint-disable-next-line @typescript-eslint/no-explicit-any
function onwarn(warning: any, warn: any) {
  // file-type (transitive dep of music-metadata) uses eval('require')('stream') — safe, Node-only fallback
  if (warning.code === 'EVAL' && warning.id?.includes('file-type')) return;
  warn(warning);
}

// Packages externalized from BOTH Nitro's production server bundle (traceDeps)
// and Vite's dev SSR bundling (ssr.external).
const heavyExternals = [
  // 3D / canvas — large, client-only
  'three',
  '@react-three/fiber',
  '@react-three/drei',
  '@react-three/rapier',
  // UI libs
  'canvas-confetti',
  'react-player',
  'react-easy-crop',
  // Audio (native/WASM — can't bundle)
  'tone',
  '@audio/decode',
  'wasm-audio-decoders',
  '@wasm-audio-decoders/common',
  '@wasm-audio-decoders/ogg-vorbis',
  '@eshaz/web-worker',
];

// Additional packages for Vite SSR dev bundling only. These have complex
// re-exports that break Rolldown's externalization in Nitro's production build,
// but work fine with Vite's dev SSR resolver.
const ssrOnlyExternals = [
  'framer-motion',
  'lucide-react',
  'zod',
  // Native binary — used server-side to bundle generated vibe projects.
  'esbuild',
];

// Client chunk shaping (2026-11-14). Rolldown's automatic chunking gives every distinct
// "set of chunks that share this module" its own file. On this app that meant a page
// needed 60 to 180 JS files before it could hydrate, most under 2 KB: 52 on the entry's
// static graph, the rest one lucide icon or one small hook each. Nothing can run until the
// last of them lands, so on a phone the count was the cost, not the bytes. Three groups:
//
//   vendor-react  React core, one shared chunk. It MUST stay its own group: when React had
//                 no chunk of its own, rolldown co-located it inside a route-only vendor
//                 chunk and the entry imported 1.3 MB of three.js on every page to get it.
//   shell         `$initial` is every module the client entry imports statically, which is
//                 exactly the every-page critical path. Rolldown folds the group into the
//                 entry file, so that path is 3 files instead of 52. Nothing route-only can
//                 match the tag, which is the difference from the size floor rejected below.
//   icons         lucide-react. `entriesAware` keeps an icon with the pages that use it;
//                 the merge threshold folds groups under 8 KB into their nearest neighbour,
//                 so a page fetches a few icon files instead of one request per icon. The
//                 cost of a merge is a handful of unused ~300 B icons.
//
// Measured on a plain `vite build`, files and brotli bytes a route needs to hydrate
// (the entry closure plus the route's own preloads):
//
//   /          140 files 318.7 KB  ->  68 files 309.6 KB
//   /explore   180 files 360.6 KB  ->  90 files 347.5 KB
//   /games      60 files 258.2 KB  ->   8 files 239.1 KB
//   /login      76 files 302.6 KB  ->  26 files 290.7 KB
//
// Everything else (three, tone, pixi, framer-motion, …) is still left to automatic
// chunking: each is reached only through a lazy route boundary and loads on its own route.
//
// MEASURED AND REJECTED the same day, do not re-run expecting a different answer:
//   - icons at a 24 KB merge threshold: 62 files on `/`, but 319.4 KB (the unused icons
//     ate the saving). 4 KB: 73 files, 306.5 KB. 8 KB is the knee.
//   - a group for every small first-party module (`maxModuleSize: 2 KB`, entriesAware):
//     a captured module brings its dependencies with it, so `/` went to 485 KB brotli.
//     The remaining small files (contracts, stores, hooks) need route-level imports
//     changed, not a group.
//   - naming the deferred shell overlays (modals, command palette) as one group: no
//     effect, because each is a dynamic-import entry and keeps its own file.
//   - a group fed by a plugin with the static closure of `app/routes/_site.tsx` (and of
//     the deferred overlays), to fold the shell's remaining small files: the closure runs
//     through the route tree and is 2,755 modules. As one chunk `/` went to 405.7 KB
//     brotli and `/login` to 406.8; entries-aware with an 8 KB merge, `/` was 47 files
//     but 342.6 KB and `/explore` 436.7.
const REACT_CORE =
  /node_modules[\\/](?:react|react-dom|scheduler|react-is|use-sync-external-store)[\\/]/;

const RUST_ONLY_FILES = new Set(
  Object.values(RUST_ONLY_SHEETS).flatMap(({ sheets = [], fonts = [] }) => [...sheets, ...fonts]),
);

const clientChunkGroups = [
  // brandAssetUrls' entry, by itself: `$initial` is of every entry, and the shell would take its modules in.
  {
    name: 'rust-only-sheets',
    test: (id: string) =>
      id === `\0${RUST_ONLY_CHUNK}` || RUST_ONLY_FILES.has(id.slice(REPO_ROOT.length).split('?')[0]),
    priority: 40,
  },
  { name: 'vendor-react', test: REACT_CORE, priority: 30 },
  { name: 'shell', tags: ['$initial' as const], priority: 20 },
  {
    name: 'icons',
    test: /node_modules[\\/]lucide-react[\\/]/,
    priority: 10,
    entriesAware: true,
    entriesAwareMergeThreshold: 8 * 1024,
  },
];

// MEASURED AND REJECTED EARLIER: `output.codeSplitting.minSize` (2026-08-11).
//
// Three audits in a row flagged it as "worth measuring, not worth guessing at" —
// the theory being that 90 of the 111 critical-path chunks are under 6 KB, and a
// page making ~380 requests should trade chunk count for per-request overhead.
// Measured at `minSize: 20_000`, against the same build:
//
//   entry chunk        276.0 KB → 450.0 KB   (+63%)
//   critical path      111 chunks → 116      (worse)
//   chunks under 6 KB  90 → 95               (worse)
//   total JS files     1018 → 1023           (unchanged, effectively)
//
// It does not merge small chunks into fewer small chunks; it merges them into the
// ENTRY, which is the one chunk that is fully blocking on every page. And it
// barely moves the count, because most of a page's ~380 requests are per-route
// chunks and their modulepreloads, not members of the shared graph — so the lever
// is aimed at the wrong population. Don't re-run it expecting a different answer;
// the request-count problem needs route-level chunk shaping, not a size floor.
// Full numbers: docs/archive/2026/loading-audit-2026-08-11/06-backlog.md §7.

/** `@spotify/basic-pitch` imports the whole of TensorFlow.js; it runs on the parts this file names. */
const TFJS_FOR_BASIC_PITCH = {
  '@tensorflow/tfjs': fileURLToPath(new URL('./lib/rmhmusic/audio/tfjs.ts', import.meta.url)),
};

export default defineConfig({
  customLogger: logger,
  resolve: {
    tsconfigPaths: true,
    alias: { ...FRAMER_MOTION_INTERNALS, ...I18N_RUNTIME_ALIASES, ...TFJS_FOR_BASIC_PITCH },
  },
  server: {
    port: 7005,
  },
  // `__CDN_BASE__` / `__STATIC_ASSET_VERSIONS__` — see sharedDefine() in vite.shared.ts.
  define: sharedDefine(),
  plugins: [
    stubServerFiles(),
    tierSheetUrlsFromClient(),
    brandAssetUrls(),
    tailwindClientOnly(),
    tanstackStart({
      srcDirectory: 'app',
      // Short server-function ids (low-bandwidth audit, 2026-11-18). Start's default
      // is the full SHA-256 hex of `<absolute path>--<name>`: 64 characters that every
      // chunk calling the function carries, and random hex barely compresses. The
      // entry alone held 113 of them (7.3 KB raw, ~3.6 KB brotli) for every page.
      // Same input made path-relative, so an id no longer depends on the checkout
      // directory, cut to 12 base64url characters (72 bits; the compiler also
      // de-duplicates a collision with a suffix). Ids are opaque: only the
      // `/_serverFn/` prefix is matched anywhere (lib/server-fn-retry.ts). Changing
      // the scheme renames every function once, so tabs open across that deploy
      // need one reload, as after any deploy that renames a function.
      serverFns: {
        generateFunctionId: ({ filename, functionName }) =>
          createHash('sha256')
            .update(`${relative(REPO_ROOT, filename)}--${functionName}`)
            .digest('base64url')
            .slice(0, 12),
      },
      // NOTE: `router: { autoCodeSplitting: true }` was tested (rewrite R3-T5,
      // 2026-07-18) and is a VERIFIED NO-OP here — enabling it produced a
      // byte-identical build (same chunk hashes, same 582 chunks, same 216 KB
      // brotli entry). The reason (found 2026-08-04): TanStack Start's
      // `parseStartConfig` does `configSchema.omit({ autoCodeSplitting: true })`
      // before handing the router config on, so the option is STRIPPED from the
      // accepted schema and Start decides splitting itself. The flag is never
      // read — that is why the build is byte-identical, not because there was
      // nothing to split. Do not re-add it expecting a win.
      //
      // What DOES matter is that `routeTree.gen.ts` imports all 739 route
      // modules statically and Start's splitter only lifts out route
      // COMPONENTS: anything else a route module touches at top level lands in
      // the shared entry that every page loads. See
      // docs/archive/2026/performance-audit-2026-08-04.md.
      //
      // `head` is lifted out with the component (2026-12-28), by a patch to the splitter's table
      // (patches/README.md): the router awaits it after the loader, so it costs no round trip. `loader` is
      // NOT: a loader in the page chunk could only start fetching once that chunk had arrived.
    }),
    react(),
    scopedReactCompiler(),
    nitro({
      // Pre-compress static assets at build time so the origin serves gzip
      // directly (Nitro negotiates via Accept-Encoding). Cloudflare compresses at
      // the edge for most users; gzip pre-compression covers the CF→origin hop and
      // non-Cloudflare paths (preview/direct/dev-preview). Brotli is intentionally
      // OFF: brotli-compressing every hashed chunk added ~15s to the build's
      // "Generated public .output/public" phase (measured), and the edge already
      // serves brotli to real users — so the build-time brotli pass only benefited
      // the rare direct-to-origin request. gzip keeps that path compressed at a
      // fraction of the cost. Images are already compressed and skipped.
      compressPublicAssets: { gzip: true, brotli: false },
      // The island build's output (redesign audit B1, vite.islands.config.ts), which
      // `pnpm build` produces BEFORE this build: copied into .output/public/islands/
      // and served from /islands/ with a year's immutable cache-control (every file
      // in it is content-hashed). Not a fallthrough: a missing island file is a 404,
      // never an SSR render. The Vite manifest beside it is read at build time
      // (lib/islands/document.server.ts) and has no reason to be public.
      publicAssets: [
        {
          dir: ISLANDS_OUT_DIR,
          baseURL: ISLANDS_BASE_URL.replace(/\/$/, ''),
          maxAge: 31_536_000,
          ignore: ['**/.vite/**'],
        },
      ],
      // Cache headers for static files served out of public/. Nitro already marks
      // the content-hashed /assets/** build output immutable (1y), but /images/**
      // (game art, icons, social images — not content-hashed) had no rule, so the
      // origin sent no Cache-Control and Cloudflare fell back to its 4h browser
      // default. Lighthouse flagged that as an inefficient cache lifetime. 30 days
      // (no `immutable`, so a redeploy that changes an image still revalidates)
      // eliminates the repeat downloads without risking long-lived staleness.
      //
      // NO `use-as-dictionary` HERE (OPT-45), and this is the note explaining
      // why so it isn't re-derived — or pasted in from the spec, whose snippet
      // does not survive contact with this build's output.
      //
      // Compression Dictionary Transport would let a returning user download
      // only the delta between `Foo-<oldhash>.js` and `Foo-<newhash>.js`. Three
      // things stop `routeRules` from being the way to ask for it:
      //
      //  1. A route rule is a static path pattern → a static header value, and
      //     Nitro's matcher is SEGMENT-based (the generated routing table
      //     compares `path.split('/')[1] === 'assets'` — there is no
      //     partial-segment pattern like `/assets/vendor-react-*.js`). So the
      //     only expressible scope is all of `/assets/**`, and the only
      //     expressible `match` is one pattern shared by every file under it.
      //  2. Under `/assets/` this build emits ~955 JS chunks and ~995 CSS,
      //     woff2 and .map files. The rule would stamp
      //     `Use-As-Dictionary: match-dest=("script")` onto the fonts and
      //     stylesheets too — registering a woff2 as a dictionary for future
      //     script requests, which is not a weaker version of the win, it is
      //     wrong.
      //  3. ~955 responses advertising the SAME match pattern means ~955 stored
      //     dictionaries of identical specificity; the client then picks the
      //     most recently stored one for any matching request, i.e. deltas
      //     between unrelated chunks. That is precisely the "matches too
      //     broadly → hit rate collapses" failure OPT-45 itself warns about;
      //     the spec's snippet is written for a single-bundle app.
      //
      // A correct policy needs a per-RESPONSE header derived from the
      // filename's stable prefix (`match="/assets/Foo-*.js"` on `Foo-*.js`),
      // which is a Nitro response plugin, not a route rule. And even then the
      // origin cannot deliver the win alone: it serves pre-gzipped static files
      // and has no `dcb`/`dcz` encoder, so the delta encoding has to happen at
      // the CDN, behind an edge feature we are not enabling here. Emitting the
      // header today would cost client storage and buy nothing measurable.
      //
      // If a future rule for `/assets/**` is ever added here anyway: do NOT
      // give it a `cache-control`. Nitro's vite plugin does
      // `routeRules['/assets/**'] ??= {}` and then fills in
      // `public, max-age=31536000, immutable` only when the rule carries no
      // `cache-control` of its own, spreading the rest through — so an added
      // header keeps the immutable default, while a hand-copied one pins the
      // value and stops tracking it.
      routeRules: {
        // The responsive variants under /images/_variants/** ARE content-hashed
        // (scripts/gen-image-variants.ts puts the master's hash in the
        // filename), so they can take the same immutable year the build's
        // /assets/** output gets: changing the art changes the URL, so a cache
        // entry can never go stale. This must come BEFORE the '/images/**'
        // rule — Nitro applies the more specific match, and without it the
        // variants would inherit the 30-day revalidating window below.
        '/images/_variants/**': {
          headers: { 'cache-control': 'public, max-age=31536000, immutable' },
        },
        // The masters keep a revalidating window: they are referenced by plain
        // string path from the catalog, so a redeploy that changes one must be
        // able to take effect.
        '/images/**': { headers: { 'cache-control': 'public, max-age=2592000' } },
        // Game audio (96 MB / 67 files) and sprite sheets (29 MB / 442 files).
        //
        // These had NO Cache-Control, and that made the Cloudflare "CDN static
        // assets" cache rule a silent no-op: its Edge TTL is "use cache-control
        // header if present, **bypass cache if not**", so with no header the edge
        // declined to store the very files the rule exists to cache, and every
        // request for a 96 MB music library went to the origin. A rule that is
        // configured correctly and still does nothing is the worst shape of this
        // bug — the dashboard shows it Active.
        //
        // Same 30-day revalidating window as /images/** and for the same reason:
        // these are referenced by plain string path (lib/storage/asset.ts), not
        // content-hashed, so a redeploy that replaces a track or a sheet has to be
        // able to take effect. Do NOT add `immutable` here without hashing the
        // filenames first.
        '/music/**': { headers: { 'cache-control': 'public, max-age=2592000' } },
        '/sprites/**': { headers: { 'cache-control': 'public, max-age=2592000' } },
      },
      // traceDeps externalizes packages from Nitro's Rolldown server bundle and
      // traces them into .output/node_modules for runtime resolution.
      // NOTE: Vite's ssr.external is ignored by Nitro — this is the only way
      // to externalize from the production server bundle.
      // `reflect-metadata` is externalized (not bundled) so its global-polyfill
      // side effect isn't tree-shaken away — the startup plugin below relies on
      // it. traceDeps also copies it into .output/node_modules for runtime.
      traceDeps: [
        'takumi-js',
        // Its native renderer is a package per platform, required by a name built at runtime, which an import trace
        // misses. The trailing `*` asks for a full-package trace instead.
        '@takumi-rs/core*',
        'esbuild',
        'reflect-metadata',
      ],
      // Startup plugins:
      //  - reflect-metadata: installs the polyfill before any request loads the
      //    auth/passkey chunk (which needs it via tsyringe).
      //  - security-headers: adds baseline security headers to every response as
      //    defense-in-depth (mirrors the edge/Traefik policy for non-proxied paths).
      //  - anon-html-cache: marks anonymous, default-locale HTML on an audited
      //    path allowlist edge-cacheable, and authenticated HTML
      //    `private, no-cache` — NOT `no-store`, which would disqualify every
      //    signed-in page from the back/forward cache. Gated by the matching
      //    Cloudflare cache rule (deploy/apply-cloudflare-cache-rules.sh); a
      //    test keeps the two path lists in sync.
      //  - warmup: per-worker cold-start warmup — opens the database pool and
      //    primes the anon homepage feed + sidebar caches so the first request
      //    after a deploy/restart doesn't pay the full cold cost.
      //  - drain: the mirror image of warmup — flushes the in-memory activity
      //    buffer on SIGTERM. The blue/green hotswap stops the old container on
      //    every deploy, so without it each deploy drops up to 2s of buffered
      //    activity from every worker.
      plugins: [
        fileURLToPath(new URL('./server/nitro/reflect-metadata.ts', import.meta.url)),
        fileURLToPath(new URL('./server/nitro/security-headers.ts', import.meta.url)),
        fileURLToPath(new URL('./server/nitro/anon-html-cache.ts', import.meta.url)),
        fileURLToPath(new URL('./server/nitro/warmup.ts', import.meta.url)),
        fileURLToPath(new URL('./server/nitro/drain.ts', import.meta.url)),
        //  - keepalive: raises Node's 5 s keep-alive timeout above Apache's pooled
        //    upstream connection lifetime (stale-connection 502s).
        fileURLToPath(new URL('./server/nitro/keepalive.ts', import.meta.url)),
        //  - unread-bodies: a request answered before its body was read no longer stalls
        //    the next one on the same connection.
        fileURLToPath(new URL('./server/nitro/unread-bodies.ts', import.meta.url)),
        //  - otel: W3C trace context per request (E1) — adopts the inbound
        //    `traceparent`, binds it to the request's async context, echoes it
        //    back as `Server-Timing` (which is how lib/rum.ts stamps the RUM
        //    beacon), and opens/closes the per-request query budget (E3).
        fileURLToPath(new URL('./server/nitro/otel.ts', import.meta.url)),
        //  - perf: starts the per-worker performance collector (event-loop delay,
        //    GC, CPU, minute buckets) and publishes its snapshot to Redis every
        //    10 s so the admin performance page sees every cluster worker.
        //    otel.ts feeds it requests and errors.
        fileURLToPath(new URL('./server/nitro/perf.ts', import.meta.url)),
        //  - cache-bridge: subscribes the worker to the cross-process cache-invalidation
        //    channel at boot, so a worker that only reads `apiCache` still receives
        //    invalidations (a lazy subscription would never fire there).
        fileURLToPath(new URL('./server/nitro/cache-bridge.ts', import.meta.url)),
      ],
      rollupConfig: {
        checks: rolldownChecks,
        external: heavyExternals.map(
          (pkg) => new RegExp(`^${pkg.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}(/.+)?$`),
        ),
      },
    }),
  ],
  builder: {
    sharedPlugins: true,
  },
  build: {
    target: 'esnext',
    chunkSizeWarningLimit: 4000,
    sourcemap: false,
    reportCompressedSize: false,
    // Never inline a font into a stylesheet. Vite's default 4 KB limit turned
    // one small font subset into a 2.7 KB base64 `data:` URI inside
    // the render-blocking site sheet (~2.2 KB brotli: base64 does not
    // compress), for a face almost no page paints. As a file it is fetched
    // only when its `unicode-range` is needed. B5 / docs/plans/2026-11-09.
    //
    // Here, for EVERY environment, not just the client: the server render links
    // a `*.css?url` sheet by the name the ssr build gives it, which is the hash
    // of the CSS that build compiles. When only the client kept fonts out, any
    // sheet with a font subset under 4 KB compiled differently on the server
    // (the font inlined) and the page linked a file the client never wrote
    // (jetbrains-mono, homes, deeplink, rmhladder: found by
    // scripts/check-ssr-css-hash.mjs, which now checks every linked sheet).
    assetsInlineLimit: (file) => (/\.woff2?$/.test(file) ? false : undefined),
    rolldownOptions: { onwarn, checks: rolldownChecks },
  },
  environments: {
    client: {
      dev: {
        warmup: ['app/router.tsx', 'app/routes/__root.tsx'],
      },
      build: {
        // The browser bundle is lowered to Vite's `baseline-widely-available`
        // floor (Chrome/Edge 111, Firefox 114, Safari 16.4 — also Tailwind v4's
        // own minimum) instead of the root `esnext`, which ships whatever syntax
        // the source uses untouched: one construct newer than a browser's parser
        // is a blank page there, not a degraded one. Measured on the 2,493-file
        // client build: +353 bytes of JS (0.001%), CSS byte-identical, entry and
        // critical path inside their budgets. The server (Node 26) bundles keep
        // `esnext`: one known runtime, so lowering them is pure cost.
        target: 'baseline-widely-available',
        // Maps for the CLIENT only, when the image build asks (CLIENT_SOURCEMAP=hidden, Dockerfile vite-builder):
        // the entry-composition gate reads only client maps, and `--sourcemap hidden` on the command line made the
        // ssr and nitro builds write maps too, about 3 s that nothing read. Unset, the command line decides as before
        // (`pnpm run build:frontend:sourcemap`).
        ...(process.env.CLIENT_SOURCEMAP === 'hidden' ? { sourcemap: 'hidden' as const } : {}),
        rolldownOptions: {
          onwarn,
          checks: rolldownChecks,
          // Strip debug logging from the browser bundle (docs/opti/plan.md 1.4): a console.log or console.debug call
          // whose result is unused is dropped; console.info/warn/error stay. This was `esbuild: { pure: [...] }`,
          // which Vite 8 ignores (it builds with Oxc and Rolldown and logged "esbuild options will be ignored"), so
          // 22 client chunks shipped their console.log calls. Client only, on purpose: the server bundles' console.log
          // lines are the web container's log output.
          treeshake: { manualPureFunctions: ['console.log', 'console.debug'] },
          output: {
            codeSplitting: { groups: clientChunkGroups },
          },
        },
      },
    },
  },
  experimental: {
    hmrPartialAccept: true,
  },
  optimizeDeps: {
    // maplibre-gl v6 resolves its worker at runtime from `import.meta.url` (see
    // lib/maplibre.ts). The dep optimizer rewrites that to a `.vite/deps` path it
    // never emits, so the worker 404s and the map never loads; excluding it makes
    // Vite serve the real ESM, whose worker + shared siblings sit on disk.
    exclude: ['takumi-js', '@takumi-rs/core', 'maplibre-gl'],
    // Vite 8's optimizer otherwise waits for the full static-import crawl to end
    // before committing optimized deps. With 130 eager routes the crawl never
    // settles, so optimized-dep requests (react.js, etc.) are held forever and
    // the page never hydrates. Commit after the first optimize run instead.
    holdUntilCrawlEnd: false,
  },
  ssr: {
    // ssr.external only affects Vite's dev SSR bundling, NOT the Nitro production
    // server build. For production, traceDeps in the nitro() plugin config is used.
    external: [...heavyExternals, ...ssrOnlyExternals, 'takumi-js', '@takumi-rs/core'],
  },
});
