#!/usr/bin/env node
/**
 * Moves the files of Nitro's `.output/public` that are verbatim copies of `public/` into a separate tree (Dockerfile
 * vite-builder: `/static-built`), so they leave the `.output` the image ships.
 *
 * Why: `.output` used to be ONE layer of ~400 MB, and it changes on every commit because the server bundle and the
 * hashed client assets do. So every deploy pushed, and the VPS pulled, the ~350 MB of public/ art, fonts and media
 * that had not changed. Those bytes now ship in their own layer, built from public/ alone in the cached
 * `public-static` stage (scripts/docker/static-layer.mjs), and the runner copies them from there. The tree this
 * script writes does NOT ship: it is what the real build would have shipped, and the `build-gates` stage checks that
 * the public-static layer equals it file for file (`static-layer.mjs verify`), so the definition below is still the
 * one that decides what the static layer holds.
 *
 * A file counts as static when `public/<path>` exists and is byte-identical, which is the definition, not a
 * heuristic: anything the build transforms, renames or generates (hashed assets, islands, a service worker the build
 * rewrites) differs or has no twin, and stays in `.output`. Nitro's precompressed sibling of a static file
 * (`<path>.gz`, `.br`, `.zst`, with no twin of its own in public/) moves with it: it is a pure function of those
 * stable bytes.
 *
 * Usage: node scripts/docker/split-static-output.mjs <public dir> <.output/public dir> <destination dir>
 */
import { readFileSync, readdirSync, mkdirSync, renameSync, rmdirSync, statSync, lstatSync, existsSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const PRECOMPRESSED = ['.gz', '.br', '.zst'];

/** Every regular file under `dir`, as paths relative to it. Symlinks and other special files are left out. */
function listFiles(dir, base = dir, out = []) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) listFiles(full, base, out);
    else if (entry.isFile()) out.push(relative(base, full));
  }
  return out;
}

/** True when `a` and `b` are regular files with the same bytes. */
function sameBytes(a, b) {
  let sa;
  let sb;
  try {
    sa = lstatSync(a);
    sb = lstatSync(b);
  } catch {
    return false;
  }
  if (!sa.isFile() || !sb.isFile() || sa.size !== sb.size) return false;
  return readFileSync(a).equals(readFileSync(b));
}

/** Removes the empty directories below `dir` (not `dir` itself), deepest first. Returns true if `dir` is now empty. */
function removeEmptyDirs(dir) {
  let empty = true;
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name);
    if (entry.isDirectory() && removeEmptyDirs(full)) rmdirSync(full);
    else empty = false;
  }
  return empty;
}

/**
 * Decides which of `outputFiles` (relative to `outputDir`) are static. Pure apart from reading files, and exported
 * for the test.
 */
export function classify(publicDir, outputDir, outputFiles) {
  const present = new Set(outputFiles);
  const isStatic = new Set();
  for (const rel of outputFiles) {
    if (sameBytes(join(publicDir, rel), join(outputDir, rel))) isStatic.add(rel);
  }
  for (const rel of outputFiles) {
    if (isStatic.has(rel)) continue;
    const ext = PRECOMPRESSED.find((e) => rel.endsWith(e));
    if (!ext) continue;
    const original = rel.slice(0, -ext.length);
    if (present.has(original) && isStatic.has(original) && !existsSync(join(publicDir, rel))) isStatic.add(rel);
  }
  return isStatic;
}

export function split(publicDir, outputDir, destDir) {
  const files = listFiles(outputDir).sort();
  const isStatic = classify(publicDir, outputDir, files);
  let movedBytes = 0;
  let keptBytes = 0;
  for (const rel of files) {
    const from = join(outputDir, rel);
    const size = statSync(from).size;
    if (!isStatic.has(rel)) {
      keptBytes += size;
      continue;
    }
    const to = join(destDir, rel);
    mkdirSync(dirname(to), { recursive: true });
    renameSync(from, to);
    movedBytes += size;
  }
  removeEmptyDirs(outputDir);
  return { moved: isStatic.size, kept: files.length - isStatic.size, movedBytes, keptBytes };
}

const invokedDirectly = process.argv[1] !== undefined && import.meta.url === pathToFileURL(resolve(process.argv[1])).href;
if (invokedDirectly) {
  const [publicDir, outputDir, destDir] = process.argv.slice(2);
  if (!publicDir || !outputDir || !destDir) {
    console.error('usage: split-static-output.mjs <public dir> <.output/public dir> <destination dir>');
    process.exit(2);
  }
  const r = split(publicDir, outputDir, destDir);
  const mb = (n) => (n / 1024 / 1024).toFixed(1);
  // eslint-disable-next-line no-console -- a build-step CLI: the log line is its report.
  console.log(
    `[split-static] ${r.moved} verbatim public/ files (${mb(r.movedBytes)} MB) -> ${destDir}; ` +
      `${r.kept} build outputs (${mb(r.keptBytes)} MB) stay in ${outputDir}`,
  );
}
