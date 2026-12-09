#!/usr/bin/env node
/**
 * The image's static layer (verbatim public/ files plus Nitro's .gz of them), built from public/ alone, and the check
 * that it equals what the Vite/Nitro build produced.
 *
 * Why: the static layer (~310 MB of art, fonts and their precompressed copies) used to be cut out of `.output` after
 * every Vite build (scripts/docker/split-static-output.mjs). Its bytes rarely change, so its digest rarely did, but
 * BuildKit still had to tar and compress the fresh copy on every build to find that out. Built in its own stage
 * (Dockerfile `public-static`), from public/ and the image variants only, it is a cache hit whenever those did not
 * change, and the runner's copy of it stays a registry reference.
 *
 * The risk is that this stage and Nitro disagree about the layer, for example after a Nitro upgrade that compresses
 * other types or sizes. Two guards:
 *   - `stage` compresses with Nitro's OWN `compressPublicAssets` (imported from the installed nitro), with the options
 *     vite.config.ts gives it, so the rules cannot drift by copy. A Nitro upgrade that moves the function fails this
 *     stage loudly.
 *   - `verify` runs in the image's check stage: the static set the real build split out of `.output/public` must
 *     equal this layer, file for file and byte for byte (sha256), or the image build fails. So the layer that ships
 *     is always exactly the one the old split would have shipped.
 *
 * Usage:
 *   node static-layer.mjs stage <dir> <sums file>    in place: drop what the image prunes, gzip as Nitro does, write sums
 *   node static-layer.mjs sums <dir>                 print the sums of a tree
 *   node static-layer.mjs verify <sums file> <dir>   exit 1 unless <dir> has exactly these files with these bytes
 */
import { createHash } from 'node:crypto';
import { readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { join, relative, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

/** Top-level public/ directories the image does not ship (Apache serves them from the host; Dockerfile vite-builder). */
export const PRUNED = ['models', 'music', 'sprites'];

/** vite.config.ts `nitro({ compressPublicAssets })`. Change both together; `verify` fails the image build if not. */
export const NITRO_COMPRESSION = { gzip: true, brotli: false };

/** Every regular file under `dir`, relative, sorted. Symlinks and other special files are left out, as in the split. */
function listFiles(dir, base = dir, out = []) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) listFiles(full, base, out);
    else if (entry.isFile()) out.push(relative(base, full));
  }
  return out.sort();
}

/** `<sha256>  <path>` per file, sorted by path (sha256sum's format). */
export function sums(dir) {
  return listFiles(dir)
    .map((rel) => `${createHash('sha256').update(readFileSync(join(dir, rel))).digest('hex')}  ${rel}`)
    .join('\n')
    .concat('\n');
}

/** Differences between two sums texts, as readable lines (empty when equal). */
export function compareSums(expectedText, actualText) {
  const parse = (text) =>
    new Map(
      text
        .split('\n')
        .filter(Boolean)
        .map((line) => {
          const at = line.indexOf('  ');
          return [line.slice(at + 2), line.slice(0, at)];
        }),
    );
  const expected = parse(expectedText);
  const actual = parse(actualText);
  const problems = [];
  for (const [path, hash] of expected) {
    if (!actual.has(path)) problems.push(`only in the static layer: ${path}`);
    else if (actual.get(path) !== hash) problems.push(`different bytes: ${path}`);
  }
  for (const path of actual.keys()) if (!expected.has(path)) problems.push(`only in the build's static set: ${path}`);
  return problems;
}

/**
 * Nitro's compressPublicAssets, from the installed package. It reads only `options.output.publicDir` and
 * `options.compressPublicAssets`. `nitroBuildModule` is the path of the module that exports it.
 */
export async function nitroCompress(dir, nitroBuildModule) {
  const mod = await import(pathToFileURL(nitroBuildModule).href);
  if (typeof mod.compressPublicAssets !== 'function')
    throw new Error(`${nitroBuildModule} no longer exports compressPublicAssets (Nitro upgrade?): update static-layer.mjs`);
  await mod.compressPublicAssets({ options: { output: { publicDir: resolve(dir) }, compressPublicAssets: NITRO_COMPRESSION } });
}

export async function stage(dir, sumsFile, nitroBuildModule) {
  for (const name of PRUNED) rmSync(join(dir, name), { recursive: true, force: true });
  await nitroCompress(dir, nitroBuildModule);
  writeFileSync(sumsFile, sums(dir));
}

const invokedDirectly = process.argv[1] !== undefined && import.meta.url === pathToFileURL(resolve(process.argv[1])).href;
if (invokedDirectly) {
  const [command, a, b] = process.argv.slice(2);
  if (command === 'stage' && a && b) {
    await stage(a, b, resolve(process.env.NITRO_BUILD_MODULE ?? 'node_modules/nitro/dist/_build/common.mjs'));
    // eslint-disable-next-line no-console -- a build-step CLI: the log line is its report.
    console.log(`[static-layer] staged ${listFiles(a).length} files in ${a}`);
  } else if (command === 'sums' && a) {
    process.stdout.write(sums(a));
  } else if (command === 'verify' && a && b) {
    const problems = compareSums(readFileSync(a, 'utf8'), sums(b));
    if (problems.length > 0) {
      for (const p of problems.slice(0, 40)) console.error(`[static-layer] ${p}`);
      if (problems.length > 40) console.error(`[static-layer] ... and ${problems.length - 40} more`);
      console.error(
        "[static-layer] FAIL: the public-static stage no longer matches the build's verbatim public/ files. " +
          'Check that Nitro still compresses as scripts/docker/static-layer.mjs NITRO_COMPRESSION says (vite.config.ts), ' +
          'and that the build does not rewrite a public/ file.',
      );
      process.exit(1);
    }
    // eslint-disable-next-line no-console -- a build-step CLI: the log line is its report.
    console.log(`[static-layer] the static layer equals the build's static set (${b})`);
  } else {
    console.error('usage: static-layer.mjs stage <dir> <sums file> | sums <dir> | verify <sums file> <dir>');
    process.exit(2);
  }
}
