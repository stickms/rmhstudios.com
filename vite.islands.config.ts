/**
 * The island build (redesign audit B1): every `features/<id>/island.tsx` as its
 * own client entry, built OUTSIDE the site's route graph.
 *
 *   pnpm build:islands      # → dist-islands/ (+ .vite/manifest.json)
 *
 * Why a second Vite build and not another input to the site's client build: the
 * site build is TanStack Start's, and rolldown shares modules between every input
 * of one build. An island importing `components/ui/button` would then import the
 * chunk the site placed it in, which since rolldown 1.2.13 is often the site's
 * ENTRY chunk (check-bundle-budget.ts, 2026-10-08) — the island would load the
 * site. A separate build shares nothing but source code.
 *
 * How it is served: `pnpm build` runs this BEFORE `vite build`, so
 *  - Nitro copies `dist-islands/` into `.output/public/islands/` (the
 *    `publicAssets` entry in vite.config.ts, immutable for a year: every file is
 *    content-hashed), and
 *  - the island document (`lib/islands/document.server.ts`) reads
 *    `dist-islands/.vite/manifest.json` through `import.meta.glob`, so the
 *    manifest is inlined into the server bundle at build time. A route serves
 *    `/islands/assets/<entry>-<hash>.js` with no runtime file lookup.
 * In `vite dev` the document points at the source entry instead and the site's
 * dev server compiles it; this config is not involved.
 */
import { spawnSync } from 'node:child_process';
import { existsSync, readdirSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { defineConfig, type Plugin } from 'vite';
import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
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

const ROOT = fileURLToPath(new URL('.', import.meta.url));

/**
 * Island entries that are not a feature's: a widget hydrated inside an ordinary page, not an app with a page of its own.
 * `reading` is an article's reading features (components/reading/island.tsx), served by lib/islands/reading-island.server.ts.
 * `idle` is the idle takeover, `planet` the navigation (docs/design/navigation.md) and `ads` the advertisements and `vibe` a
 * post's running vibe, `bookReader` the programs the book reader hosts, for pages drawn by Rust, named to them by scripts/web-rs/bridge.ts, as is `storyTools`, the reading tools of a news article.
 * `ridemap` is the trip map of the RMH Cars apps.
 *
 * Built by a SECOND run of this config (`ISLAND_BUILD=widgets`, started by `buildWidgetsAfterFeatures` below), not together with the feature
 * islands. In one build the bundler hoists whatever the entries share into common chunks, and a new entry that shares
 * React, i18n and the markdown pipeline with a game changed what the game's chunks contained: vega's island grew 2.8 KB
 * brotli (past its budget) without a line of vega changing. A separate run leaves every feature island byte-identical.
 */
export const WIDGET_ISLANDS: Record<string, string> = {
  reading: 'components/reading/island.tsx',
  idle: 'features/mjify/idle/widget.ts',
  planet: 'lib/planet/widget.ts',
  ads: 'lib/ads/widget.entry.ts',
  nebula: 'components/explore/nebula/widget.ts',
  homesplat: 'components/homes/index/plat-widget.ts',
  ridemap: 'lib/rideshare/map-widget.ts',
  vibe: 'components/rmhvibe/feed-widget.ts',
  storyTools: 'components/reading/rust-widget.ts',
  bookAnalysis: 'components/library/analyze.widget.ts',
  // The libraries of the tools Rust draws (components/toolbox/widgets/register.ts). Only those that exist are built.
  'tool-codeformat': 'components/toolbox/widgets/codeformat.ts',
  'tool-sql': 'components/toolbox/widgets/sql.ts',
  'tool-ffmpeg': 'components/toolbox/widgets/ffmpeg.ts',
  'tool-metadata': 'components/toolbox/widgets/metadata.ts',
  'tool-ocr': 'components/toolbox/widgets/ocr.ts',
  'tool-pdf': 'components/toolbox/widgets/pdf.ts',
  bookReader: 'components/library/rust-reader.ts',
};

/** The widget build writes into the same directory, beside the feature islands, with a manifest of its own. */
export const WIDGET_MANIFEST = '.vite/widgets-manifest.json';

const WIDGETS = process.env.ISLAND_BUILD === 'widgets';

/**
 * Runs the widget build (a second run of this config, `ISLAND_BUILD=widgets`) once the feature islands are written, so
 * `vite build -c vite.islands.config.ts`, which is what `pnpm build:islands`, the Dockerfile and CI already run, produces both
 * without a second command to keep in step (and without touching `package.json`, whose changes switch on the dependency
 * audit). A fresh process, because the two runs differ in config (inputs, alias, manifest name) and share no state;
 * `--bypass-lock` because Vite's CLI otherwise refuses a second build while this one is still open (it is the parent's own).
 */
function buildWidgetsAfterFeatures(): Plugin {
  return {
    name: 'rmh-build-widget-islands',
    apply: 'build',
    closeBundle() {
      if (Object.keys(widgetInputs()).length === 0) return;
      const vite = join(dirname(createRequire(import.meta.url).resolve('vite/package.json')), 'bin', 'vite.js');
      const run = spawnSync(process.execPath, [vite, 'build', '-c', fileURLToPath(import.meta.url), '--bypass-lock'], {
        cwd: ROOT,
        stdio: 'inherit',
        env: { ...process.env, ISLAND_BUILD: 'widgets' },
      });
      if (run.status !== 0) throw new Error(`the widget island build failed (exit ${run.status})`);
    },
  };
}

/** `{ <id>: 'features/<id>/island.tsx' }` for every feature that has an island entry. */
export function islandInputs(root = ROOT): Record<string, string> {
  const dir = `${root}/features`;
  const out: Record<string, string> = {};
  for (const id of readdirSync(dir).sort()) {
    const entry = `features/${id}/island.tsx`;
    if (existsSync(`${root}/${entry}`)) out[id] = entry;
  }
  return out;
}

/** `{ <id>: <entry> }` for the widget islands that exist. */
export function widgetInputs(root = ROOT): Record<string, string> {
  return Object.fromEntries(Object.entries(WIDGET_ISLANDS).filter(([, entry]) => existsSync(`${root}/${entry}`)));
}

export default defineConfig({
  customLogger: quietLogger(),
  base: ISLANDS_BASE_URL,
  // public/ is the site's; Nitro already serves it. An island ships only its own build output.
  publicDir: false,
  resolve: {
    tsconfigPaths: true,
    alias: {
      ...FRAMER_MOTION_INTERNALS,
      ...I18N_RUNTIME_ALIASES,
      // No island has a router: shared components' `Link` and `useNavigate` become an anchor and a page load.
      '@tanstack/react-router': fileURLToPath(new URL('./components/island/router-shim.tsx', import.meta.url)),
    },
  },
  define: sharedDefine(),
  plugins: [stubServerFiles(), tailwindcss(), react(), ...(WIDGETS ? [] : [buildWidgetsAfterFeatures()])],
  build: {
    outDir: ISLANDS_OUT_DIR,
    // The widget run adds to what the feature run wrote.
    emptyOutDir: !WIDGETS,
    // The island document resolves each entry's hashed files from this.
    manifest: WIDGETS ? WIDGET_MANIFEST : true,
    // Same browser floor as the site's client build (vite.config.ts `environments.client`).
    target: 'baseline-widely-available',
    sourcemap: false,
    reportCompressedSize: false,
    chunkSizeWarningLimit: 4000,
    // Never inline a font into a stylesheet (the site build's rule, B5).
    assetsInlineLimit: (file) => (/\.woff2?$/.test(file) ? false : undefined),
    rolldownOptions: {
      input: WIDGETS ? widgetInputs() : islandInputs(),
      checks: rolldownChecks,
    },
  },
});
