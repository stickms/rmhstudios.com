#!/usr/bin/env node
/**
 * Checks that every stylesheet the server render links is a file the client build wrote.
 *
 * The document is rendered by the server bundle, so the `<link>` to `app/site-tier.css` or `app/app-tier.css` (see
 * lib/style-tier.ts) carries whatever URL the server build gave the `?url` import. If that is not the hash of a file
 * in `.output/public/assets`, every page renders unstyled.
 *
 * This used to PATCH the server bundle: the ssr build compiled the sheets itself and could hash them differently.
 * Since Tailwind runs in the client build only, the server builds take the URL from the client build
 * (`tierSheetUrlsFromClient` in vite.config.ts), so the hashes agree by construction and there is nothing to patch.
 * What is left is the check, and it is strict, because a silent pass is the dangerous failure: it fails when a sheet
 * is missing from the client build, when the server bundle references a sheet nowhere (the reference moved, or the
 * pattern below no longer matches it), and when a reference names any other file.
 *
 * It also checks EVERY other sheet the render links, not just the two entry sheets. Tailwind runs in the client build
 * only, and only the entry sheets take the client's URL; the ~200 other `*.css?url` sheets (components/, app/fonts/,
 * features/) are compiled by each server build on its own and hashed from that. Today none of them holds anything
 * Tailwind transforms (`@apply`, `theme()`, `@reference`, `@utility`, `@variant`, `@import 'tailwindcss'`), so both
 * builds compile the same text and get the same name. If one ever does, the client writes `/assets/foo-<a>.css` and
 * the render links `/assets/foo-<b>.css`, a file that does not exist; dev runs Tailwind everywhere, so only production
 * would show the unstyled page. So every `/assets/<name>.css` the render's chunks reference must be in
 * `.output/public/assets`. (The fix for such a sheet: keep Tailwind syntax out of it, or give it the client's URL as
 * tierSheetUrlsFromClient does for the entry sheets.)
 *
 * Usage (after `vite build`, from the repo root): node scripts/check-ssr-css-hash.mjs [<.output dir>]
 */
import { readdirSync, readFileSync, existsSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

export const ENTRY_SHEETS = ['site-tier', 'app-tier'];

/**
 * A built sheet's URL as the render's chunks spell it: `/assets/<name>-<8-character hash>.css` (Vite's default asset
 * name), not followed by more of a file name. An unhashed `/assets/x.css` (a code comment kept in the bundle) is not
 * a build output, so it is not one.
 */
const ASSET_SHEET_REF = /\/assets\/([\w.-]*?-[\w-]{8}\.css)(?![\w.-])/g;

/** Every `.mjs` file under `dir`, recursively. */
function serverFiles(dir) {
  const out = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) {
      if (entry.name !== 'node_modules') out.push(...serverFiles(full));
    } else if (entry.name.endsWith('.mjs')) out.push(full);
  }
  return out;
}

/**
 * Returns a list of problems (empty when the build is consistent). `outputDir` is Nitro's `.output`.
 * Only the server render's own chunks are read (`server/_ssr`); Nitro's public-asset manifest (index.mjs or
 * worker.mjs) lists every file in .output/public, which proves nothing about what the render links.
 */
export function checkSsrCssHashes(outputDir) {
  const problems = [];
  const assetsDir = join(outputDir, 'public', 'assets');
  const ssrDir = join(outputDir, 'server', '_ssr');
  if (!existsSync(assetsDir)) return [`no ${assetsDir}: run vite build first`];
  if (!existsSync(ssrDir)) return [`no ${ssrDir}: the server render's chunks moved (Nitro/Start upgrade?)`];
  const assets = readdirSync(assetsDir);
  const sources = serverFiles(ssrDir).map((file) => readFileSync(file, 'utf8'));
  for (const name of ENTRY_SHEETS) {
    const clientFiles = assets.filter((f) => new RegExp(`^${name}-[\\w-]+\\.css$`).test(f));
    if (clientFiles.length !== 1) {
      problems.push(`${name}: expected one ${name}-<hash>.css in the client build, found ${clientFiles.length}`);
      continue;
    }
    const want = clientFiles[0];
    const refs = sources.flatMap((src) => src.match(new RegExp(`${name}-[\\w-]+\\.css`, 'g')) ?? []);
    if (refs.length === 0) {
      problems.push(`${name}: the server render references no ${name}-<hash>.css at all`);
      continue;
    }
    const wrong = [...new Set(refs.filter((ref) => ref !== want))];
    if (wrong.length > 0)
      problems.push(`${name}: the server render links ${wrong.join(', ')}, but the client build wrote ${want}`);
  }
  // Every other sheet must exist. (A wrong entry-sheet hash is reported above, by name, so it is not repeated here.)
  const written = new Set(assets);
  const entrySheet = new RegExp(`^(${ENTRY_SHEETS.join('|')})-[\\w-]+\\.css$`);
  const missing = new Set();
  for (const src of sources)
    for (const [, file] of src.matchAll(ASSET_SHEET_REF))
      if (!written.has(file) && !entrySheet.test(file)) missing.add(file);
  for (const file of [...missing].sort())
    problems.push(`${file}: the server render links /assets/${file}, which the client build did not write`);
  return problems;
}

const invokedDirectly = process.argv[1] !== undefined && import.meta.url === pathToFileURL(resolve(process.argv[1])).href;
if (invokedDirectly) {
  const outputDir = process.argv[2] ?? '.output';
  const problems = checkSsrCssHashes(outputDir);
  if (problems.length > 0) {
    for (const p of problems) console.error(`[check-ssr-css-hash] ${p}`);
    console.error(
      '[check-ssr-css-hash] FAIL: pages would link a stylesheet that does not exist. The server builds take the entry ' +
        "sheets' URLs from the client build (tierSheetUrlsFromClient, vite.config.ts); check it still runs. Any other " +
        'sheet named above compiles differently without Tailwind, which the server builds do not run: keep Tailwind ' +
        "syntax out of it, or give it the client's URL as tierSheetUrlsFromClient does for the entry sheets.",
    );
    process.exit(1);
  }
  // eslint-disable-next-line no-console -- a build-step CLI: the log line is its report.
  console.log(
    `[check-ssr-css-hash] the server render links the client's ${ENTRY_SHEETS.join(' and ')} sheets, and every other sheet it links exists`,
  );
}
