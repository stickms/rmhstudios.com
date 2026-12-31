/**
 * Build-time responsive variants for `public/images/**` (OPT-24).
 *
 * ## The problem this solves
 *
 * `components/ui/OptimizedImage.tsx#buildOptimizedUrl` says it out loud:
 * "Local/static paths (e.g. /images/...) — serve as-is, no optimization
 * available". So every card on `/games` downloaded the full-resolution master
 * to paint a thumbnail. Measured 2026-08-09 on a 1280px viewport:
 *
 *   800x1193  shown at 209x117  = 3.8x oversized   house_always_wins.webp
 *   1280x720  shown at 209x117  = 6.1x oversized   nightrail.webp
 *
 * — 2,070 KB of art on `/games`, for images displayed at ~1/14th the pixels.
 *
 * ## Why a script and not `vite-imagetools`
 *
 * OPT-24 proposes `vite-imagetools`, which only works through STATIC IMPORTS
 * (`import art from '...?as=picture'`). OPT-24's own gotcha 3 is why that does
 * not fit here: every consumer references images **by string path** —
 * `lib/catalog/games/*.ts` stores `imagePath: '/images/games/altair.webp'`, and
 * that catalog is deliberately plain data because `tsx` scripts with no Vite
 * read it too (see the note at the top of `lib/catalog/index.ts`). Converting
 * 34 catalog entries to Vite-only static imports would break exactly the
 * property that file exists to protect.
 *
 * So: a plain sharp pass over the directory, keyed by the same string paths the
 * app already uses.
 *
 * ## Output
 *
 *  - `public/images/_variants/<path>-<w>.webp` — the resized files. Generated,
 *    **gitignored** (OPT-24 gotcha 2: generated variants must not be committed).
 *  - `lib/images/variants.gen.ts` — the manifest, **committed**, in the same
 *    spirit as `lib/i18n/resources.<locale>.ts`. `OptimizedImage` emits a
 *    `srcSet` only for paths listed here, so a missing variant can never 404:
 *    if the manifest doesn't know about an image, it is served as-is exactly
 *    like before.
 *
 * Incremental: a variant file that already exists is left alone. Its name carries
 * the content hash of its master, so an existing file IS the encode of exactly
 * those bytes — with THIS script's widths and encoder settings and the installed
 * sharp. That is what lets the Docker build seed `_variants/` from the previous
 * build's output (Dockerfile `variants-seed`) and encode only new or changed
 * masters; the seed's cache key therefore includes this file and
 * scripts/media/pnpm-lock.yaml, so a seed never crosses encoder versions.
 *
 * `--prune` deletes every file under `_variants/` that this run's manifest does
 * not name (a renamed, edited or deleted master's old variants, which a seed
 * carries forward), so the output is the same set of files a cold run writes.
 *
 * Run: `pnpm images:variants` (and automatically as part of `pnpm build`).
 */

import {
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  rmSync,
  rmdirSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { createHash } from 'node:crypto';
import { availableParallelism } from 'node:os';
import { dirname, extname, join, relative, sep } from 'node:path';
import sharp from 'sharp';

const PUBLIC_IMAGES = join(process.cwd(), 'public', 'images');
const MANIFEST = join(process.cwd(), 'lib', 'images', 'variants.gen.ts');
const ICON_MANIFEST = join(process.cwd(), 'lib', 'images', 'icon-variants.gen.ts');

/**
 * The rungs generated for every master wide enough for them. 160 is for list icons and small art: a 22–48px slot at
 * 3x needs 66–144 device pixels, and with 320 as the bottom rung `/games`' 34 list icons cost ~17 KB each where
 * ~3 KB covers them. 352 is a cover three across a phone: 113 px at 390 px and 3x is 339 device pixels, which 320 just
 * missed, so each cost 480's 40 KB. 480 is the same three on a larger phone, and 640 over-serves it. 1920 and 2560 exist for wide art — the library's hero
 * banners are masters of 3840 px shown across a 1900 px viewport (3800 device px on a retina screen); with the old
 * ceiling of 1280 the browser stretched a 1280 px file two or three times and the pixels showed. A master narrower than
 * a rung never gets that rung (no upscaling), so cards and thumbnails are unaffected.
 */
const WIDTHS = [160, 352, 480, 640, 960, 1280, 1920, 2560] as const;

const SOURCE_EXT = new Set(['.png', '.jpg', '.jpeg', '.webp']);

/**
 * Directories that must keep exactly one size.
 *
 * `og/` and `social/` back Open Graph cards, whose declared `og:image:width` /
 * `og:image:height` are part of the meta contract (`lib/seo.ts` writes them and
 * `docs/open-graph.md` documents them) — a scaled variant would make the
 * declaration a lie. `icons/` has no responsive story.
 *
 * `site-history/` holds ~120 small screenshots (about 32 KB each) for one page. Every manifest row ships in the
 * client entry, because OptimizedImage imports the manifest and the shell imports OptimizedImage: listing them put
 * 11 KB on every page's critical path and over the bundle budget. The page draws them with a plain lazy <img>.
 *
 * `medschools/` holds the school crests: 96x96 WebPs that are already final size (shown at 20-40 px), one per school,
 * drawn by a plain lazy <img>; ~230 manifest rows would only bloat the client entry.
 *
 * `login/` holds the login page's paintings: three sizes of each, already final (written by
 * scripts/gen-login-painting.ts at the widths the page asks for, 320 / 800 / 1600), chosen by a <picture> element on
 * /login only. They are not run through the variant ladder, and their manifest rows would sit in the client entry on
 * every page of the site and put it over the bundle budget.
 * `screens/` holds the store pages' screenshots at the two sizes they are drawn at (scripts/game-art/store-shots.mjs),
 * shown by plain <img>s on `/games/store/{id}` only.
 * `games/icons/` is the exception to `icons`: the catalog's 1024x1024 squircle app icons (about 180 KB each) are drawn
 * at 56-72 px in the home feed's release pools, so they take the variant ladder. Their rows go to a manifest of their
 * own, `lib/images/icon-variants.gen.ts`, which only the server's feed timeline imports: it sends each release the
 * 160w file, so the 39 rows never reach the client entry (lib/__tests__/image-manifest-entry-cost.test.ts).
 */
const INCLUDED = new Set([join('games', 'icons')]);
const EXCLUDED = [
  '_variants',
  'og',
  'social',
  'icons',
  'brand',
  'site-history',
  'medschools',
  'login',
  'rmhladder',
  'screens',
  'worlds',
];

/** A source small enough that a 320w variant would not save anything. */
const MIN_SOURCE_WIDTH = 400;

/**
 * `--check`: verify the committed manifest matches what a fresh run would
 * produce, without writing anything. Wired into the commit gate so adding a
 * game's art without regenerating can't silently ship the full-size master.
 */
const check = process.argv.includes('--check');

/**
 * `--prune`: after encoding, delete every file under `_variants/` that the fresh
 * manifest does not name, and the directories that leaves empty. The Docker
 * image-variants stage runs with it because its `_variants/` starts as a SEED of
 * the previous build's files: without pruning, the variants of a master that was
 * since edited, renamed or deleted would ride along into every later image (and
 * the seed would only ever grow). Not the default, so a local `pnpm images:variants`
 * keeps the files of a branch you switch back to. Ignored with `--check`, which
 * writes nothing.
 */
const prune = process.argv.includes('--prune') && !check;

const VARIANTS_DIR = join(PUBLIC_IMAGES, '_variants');

/** Every file under `dir`, as absolute paths. */
function listFiles(dir: string, out: string[] = []): string[] {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) listFiles(full, out);
    else out.push(full);
  }
  return out;
}

/** Removes the empty directories below `dir` (not `dir` itself), deepest first. Returns true if `dir` is now empty. */
function removeEmptyDirs(dir: string): boolean {
  let empty = true;
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name);
    if (entry.isDirectory() && removeEmptyDirs(full)) rmdirSync(full);
    else empty = false;
  }
  return empty;
}

/** Deletes every file under `_variants/` not in `keep`. Returns how many it deleted. */
function pruneVariants(keep: ReadonlySet<string>): number {
  if (!existsSync(VARIANTS_DIR)) return 0;
  let removed = 0;
  for (const file of listFiles(VARIANTS_DIR)) {
    if (keep.has(file)) continue;
    rmSync(file, { force: true });
    removed++;
  }
  removeEmptyDirs(VARIANTS_DIR);
  return removed;
}

function walk(dir: string, out: string[] = []): string[] {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (entry.isDirectory()) {
      if (EXCLUDED.includes(entry.name) && !INCLUDED.has(relative(PUBLIC_IMAGES, join(dir, entry.name)))) continue;
      walk(join(dir, entry.name), out);
      continue;
    }
    if (SOURCE_EXT.has(extname(entry.name).toLowerCase())) out.push(join(dir, entry.name));
  }
  return out;
}

/** `/images/games/altair.webp` — the string form the app references. */
function publicPath(absolute: string): string {
  return '/images/' + relative(PUBLIC_IMAGES, absolute).split('\\').join('/');
}

/**
 * `/images/_variants/games/altair-a1b2c3d4-320.webp`
 *
 * The hash is of the SOURCE bytes, so the filename changes if and only if the
 * art changes. That is what lets these be served `immutable` for a year
 * (OPT-46) rather than the 30-day revalidating window `/images/**` gets: a
 * non-hashed name can be replaced under a cache entry, a hashed one cannot.
 * `public/images/**` masters keep their plain names — they are referenced by
 * string path from the catalog and are not safe to make immutable.
 */
function variantPath(
  srcPublicPath: string,
  hash: string,
  width: number,
  format: VariantFormat = 'webp',
): string {
  const withoutPrefix = srcPublicPath.replace(/^\/images\//, '');
  const stem = withoutPrefix.replace(/\.[^.]+$/, '');
  return `/images/_variants/${stem}-${hash}-${width}.${format}`;
}

/**
 * The formats emitted per width, in the order a `<picture>` should offer them
 * (best first — the browser takes the first `type` it understands).
 *
 * AVIF is ~20-30% smaller than WebP at matched quality, and every engine that
 * matters has supported it since 2021 (Chrome 85, Firefox 93, Safari 16). WebP
 * stays as the second source: it is not a fallback for old browsers so much as
 * the cheaper decode, and it is what the plain `srcSet` continues to point at,
 * so nothing regresses for a caller that never learns about `<picture>`.
 *
 * Cost: AVIF encoding is markedly slower than WebP. `effort: 4` (of 9) is the
 * knee of that curve — near-full compression at a fraction of the time — and the
 * hashed filenames mean an unchanged image is never re-encoded, so the slow pass
 * is paid once per image per change, not once per build.
 */
const FORMATS = ['avif', 'webp'] as const;
type VariantFormat = (typeof FORMATS)[number];

/**
 * How many encodes run at once. Each sharp pipeline here is effectively
 * single-threaded, and the loop used to `await` one encode at a time, so a cold
 * run (every Docker build, every CI job: `_variants/` is gitignored and
 * dockerignored) used one core of the runner for minutes. A bounded pool sized to
 * the machine is ~3.2x faster on 4 cores (measured: 32 encodes, 28.2s → 8.9s) and
 * produces byte-identical files, so variant hashes and URLs cannot move.
 * `IMAGE_VARIANTS_CONCURRENCY` overrides it (1 restores the serial loop).
 */
const requestedConcurrency = Number.parseInt(process.env.IMAGE_VARIANTS_CONCURRENCY ?? '', 10);
const CONCURRENCY =
  Number.isFinite(requestedConcurrency) && requestedConcurrency > 0
    ? requestedConcurrency
    : availableParallelism();

/** Runs `tasks` with at most `limit` in flight; rejects on the first failure. */
async function runPool(tasks: Array<() => Promise<void>>, limit: number): Promise<void> {
  let next = 0;
  const worker = async () => {
    while (next < tasks.length) await tasks[next++]();
  };
  await Promise.all(Array.from({ length: Math.min(limit, tasks.length) }, worker));
}

/** Short content hash of a source image. */
function hashOf(absolute: string): string {
  return createHash('sha256').update(readFileSync(absolute)).digest('hex').slice(0, 8);
}

async function main() {
  if (!existsSync(PUBLIC_IMAGES)) {
    console.error(`[images] no ${PUBLIC_IMAGES} — nothing to do`);
    return;
  }

  const sources = walk(PUBLIC_IMAGES).sort();
  const manifest: Record<string, { hash: string; widths: number[] }> = {};
  let written = 0;
  let skipped = 0;
  let savedBytes = 0;
  const encodes: Array<() => Promise<void>> = [];
  const smallestVariants: Array<{ source: string; smallest: string }> = [];
  // Every variant file this run's manifest names, for --prune.
  const keep = new Set<string>();

  for (const absolute of sources) {
    const src = publicPath(absolute);
    let meta: sharp.Metadata;
    try {
      meta = await sharp(absolute).metadata();
    } catch (cause) {
      console.warn(`[images] unreadable, left as-is: ${src} (${String(cause)})`);
      continue;
    }
    const sourceWidth = meta.width ?? 0;
    if (sourceWidth < MIN_SOURCE_WIDTH) continue;

    // Only widths that are actually smaller than the source. Upscaling would
    // add bytes for no pixels.
    const widths = WIDTHS.filter((w) => w < sourceWidth);
    if (!widths.length) continue;

    const hash = hashOf(absolute);
    const produced: number[] = [];

    for (const width of widths) {
      mkdirSync(
        dirname(join(process.cwd(), 'public', variantPath(src, hash, width).replace(/^\//, ''))),
        { recursive: true },
      );

      if (check) {
        // In --check mode nothing is written; a missing variant is reported by
        // the manifest comparison at the end.
        produced.push(width);
        continue;
      }

      // One resize pipeline, re-encoded per format. `sharp(absolute)` is cheap to
      // re-create and keeps each encode independent, so a failure in the newer
      // AVIF path can never corrupt or skip the WebP that callers already rely on.
      // Queued here and run by the pool below, not awaited in place.
      for (const format of FORMATS) {
        const formatOut = join(
          process.cwd(),
          'public',
          variantPath(src, hash, width, format).replace(/^\//, ''),
        );
        keep.add(formatOut);
        // A zero-byte file is not an encode (an interrupted write, or a seed that
        // lost its contents): encode it again rather than ship an empty variant.
        if (existsSync(formatOut) && statSync(formatOut).size > 0) {
          skipped++;
          continue;
        }
        encodes.push(async () => {
          const pipeline = sharp(absolute).resize({ width, withoutEnlargement: true });
          await (
            format === 'avif'
              ? pipeline.avif({ quality: 55, effort: 4 })
              : pipeline.webp({ quality: 80, effort: 4 })
          ).toFile(formatOut);
          written++;
        });
      }

      // `produced` tracks WIDTHS, not files: the manifest's `widths` array is what
      // callers turn into a srcSet, and both formats are emitted for every width.
      produced.push(width);
    }

    if (produced.length) {
      manifest[src] = { hash, widths: produced };
      smallestVariants.push({
        source: absolute,
        smallest: join(
          process.cwd(),
          'public',
          variantPath(src, hash, produced[0]).replace(/^\//, ''),
        ),
      });
    }
  }

  await runPool(encodes, CONCURRENCY);

  const pruned = prune ? pruneVariants(keep) : 0;

  // After the pool, so a variant written by this run is counted too.
  for (const { source, smallest } of smallestVariants) {
    if (existsSync(smallest)) {
      savedBytes += statSync(source).size - statSync(smallest).size;
    }
  }

  const isIcon = (k: string) => [...INCLUDED].some((dir) => k.startsWith(`/images/${dir.split(sep).join('/')}/`));
  const iconEntries = Object.keys(manifest).sort().filter(isIcon);
  const entries = Object.keys(manifest).sort().filter((k) => !isIcon(k));
  // A master gets every rung narrower than itself, so its widths are always the first N of WIDTHS: the manifest stores N.
  // It ships in the client entry and in every island that draws a picture, so each row is as short as it can be.
  const body = entries
    .map((k) => {
      const { hash, widths } = manifest[k];
      if (!widths.every((w, i) => w === WIDTHS[i])) {
        throw new Error(`[images] ${k}: widths ${widths.join(',')} are not the first rungs of WIDTHS`);
      }
      return `  ${JSON.stringify(k)}: r('${hash}', ${widths.length}),`;
    })
    .join('\n');

  const contents = `// GENERATED by scripts/gen-image-variants.ts — do not edit by hand.
// Run \`pnpm images:variants\` (or \`pnpm build\`) to regenerate;
// \`pnpm images:variants:check\` fails when this file is out of date.
//
// Maps a public image path to the content hash of its master and the widths
// generated under /images/_variants/. Every width exists in BOTH avif and webp;
// \`variantUrl(src, width, format)\` picks one. Callers emit a srcSet only for paths
// listed here, so an image with no entry is served exactly as it was before —
// which is why adding art without regenerating this file silently costs the
// optimization rather than breaking the page, and why the commit gate checks it.

export type ImageVariant = { readonly hash: string; readonly widths: readonly number[] };

// A master gets every rung narrower than itself, so a row stores how many rungs it has (the first N of these).
const RUNGS = [${WIDTHS.join(', ')}] as const;
const r = (hash: string, rungs: number): ImageVariant => ({ hash, widths: RUNGS.slice(0, rungs) });

export const IMAGE_VARIANTS: Readonly<Record<string, ImageVariant>> = {
${body}
};

/**
 * The variant URL for a source path and width. Returns null when the image has
 * no generated variants, so callers fall back to the original src.
 */
export function variantUrl(src: string, width: number, format: 'webp' | 'avif' = 'webp'): string | null {
  const entry = IMAGE_VARIANTS[src];
  if (!entry) return null;
  const stem = src.replace(/^\\/images\\//, '').replace(/\\.[^.]+$/, '');
  return \`/images/_variants/\${stem}-\${entry.hash}-\${width}.\${format}\`;
}
`;

  const iconBody = iconEntries
    .map((k) => {
      const { hash, widths } = manifest[k];
      if (!widths.every((w, i) => w === WIDTHS[i])) {
        throw new Error(`[images] ${k}: widths ${widths.join(',')} are not the first rungs of WIDTHS`);
      }
      return `  ${JSON.stringify(k)}: ['${hash}', ${widths.length}],`;
    })
    .join('\n');

  const iconContents = `// GENERATED by scripts/gen-image-variants.ts — do not edit by hand.
// Run \`pnpm images:variants\` (or \`pnpm build\`) to regenerate;
// \`pnpm images:variants:check\` fails when this file is out of date.
//
// The catalog's app icons (public/images/games/icons/), kept out of variants.gen.ts because that manifest ships in the
// client entry. Only server code imports this file: the feed timeline resolves each release's icon to a variant URL.

const RUNGS = [${WIDTHS.join(', ')}] as const;

const ICON_VARIANTS: Readonly<Record<string, readonly [hash: string, rungs: number]>> = {
${iconBody}
};

/** The smallest generated variant at least \`width\` wide (or the largest there is), or the source when it has none. */
export function iconVariantUrl(src: string, width: number): string {
  const entry = ICON_VARIANTS[src];
  if (!entry) return src;
  const [hash, rungs] = entry;
  const widths = RUNGS.slice(0, rungs);
  const pick = widths.find((w) => w >= width) ?? widths.at(-1);
  const stem = src.replace(/^\\/images\\//, '').replace(/\\.[^.]+$/, '');
  return \`/images/_variants/\${stem}-\${hash}-\${pick}.webp\`;
}
`;

  if (check) {
    const currentIcons = existsSync(ICON_MANIFEST) ? readFileSync(ICON_MANIFEST, 'utf8').replaceAll('\r\n', '\n') : '';
    if (currentIcons !== iconContents) {
      console.error('[images] lib/images/icon-variants.gen.ts is out of date.\n         Fix: pnpm images:variants');
      process.exitCode = 1;
      return;
    }
    const current = existsSync(MANIFEST)
      ? readFileSync(MANIFEST, 'utf8').replaceAll('\r\n', '\n')
      : '';
    if (current !== contents) {
      console.error(
        '[images] lib/images/variants.gen.ts is out of date.\n' +
          '         An image under public/images/** was added, changed or removed without\n' +
          '         regenerating the manifest, so it will silently ship at full size.\n' +
          '         Fix: pnpm images:variants',
      );
      process.exitCode = 1;
      return;
    }
    // eslint-disable-next-line no-console
    console.log(`[images] manifest up to date (${entries.length} images)`);
    return;
  }

  mkdirSync(dirname(MANIFEST), { recursive: true });
  writeFileSync(MANIFEST, contents, 'utf8');
  writeFileSync(ICON_MANIFEST, iconContents, 'utf8');

  // Build scripts report to the build log; this is the only output it produces.
  // eslint-disable-next-line no-console
  console.log(
    `[images] ${entries.length} images with variants · ${written} written, ${skipped} up to date` +
      (prune ? `, ${pruned} pruned` : '') +
      ' · ' +
      `smallest variant saves ~${(savedBytes / 1024 / 1024).toFixed(1)} MB vs originals`,
  );
}

await main();
