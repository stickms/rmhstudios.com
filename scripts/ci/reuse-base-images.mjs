/**
 * May this pull request's candidate reuse the images main built for its base commit, instead of building them again?
 * (candidate-image.yml `build`, step `reuse`; it runs there, so it imports node builtins and repository files only.)
 *
 * A change can leave every image byte for byte the same: a deploy/, .github/ or testing/ change, which .dockerignore
 * keeps out of the build context. Building it again cost the whole build job (about five minutes) for images equal
 * to the base commit's. Then the build retags main's images for this tree instead (`<image>:candidate-<tree>`) and
 * hands their digests on as its own: `test` still smoke-tests them and runs the integration suite, and only then does
 * the required check post the ci/candidate-* statuses that promotion (.github/scripts/promotion.mjs) reads, exactly as
 * for built images. Reuse needs every one of these, and anything else, unknown or unreadable builds:
 *
 *  - Every file the pull request changes (git diff base..HEAD, both sides' paths) is outside every build context:
 *    excluded by the root .dockerignore and, under exchange/, by exchange/.dockerignore (docker-bake.hcl's contexts),
 *    by the rules of github.com/moby/patternmatcher, the matcher BuildKit applies (contextExcludes below follows it
 *    and accepts only the pattern syntax it reproduces exactly). None of them is a build definition or a host-side
 *    build input (ALWAYS_BUILD).
 *  - The base commit's images exist as `<image>:<base sha>`, the tags deploy.yml gives every image main builds or
 *    promotes. A tag is a pointer, so what it names is checked, by digest, like promotion checks a candidate:
 *  - every layer uses the compression main builds with (IMAGE_COMPRESSION);
 *  - web and full carry the catalogs commit this run pulled (locales/.catalogs-commit, the i18n/catalogs head), as
 *    the `io.rmh.catalogs-commit` manifest annotation both candidate-image.yml's and deploy.yml's builds write;
 *  - web's io.rmh.static-asset-versions label is this tree's STATIC_ASSET_VERSIONS, and its io.rmh.public-config-hash
 *    is the hash docker-bake.hcl computes from them and this job's production variables;
 *  - web was built with this month's CHROMIUM_REFRESH (docker-bake.hcl's default, the build time's year and month).
 *
 * GIT_SHA reaches only the tags, never the image, so equal inputs are equal images. The answer goes to GITHUB_OUTPUT:
 * reuse=true|false, reason, and with reuse the three digests. This script never fails the job: an error is reuse=false.
 */
import { execFileSync } from 'node:child_process';
import { appendFileSync, readFileSync } from 'node:fs';
import { posix, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { expectedConfigHash, IMAGE_NAMES, readImage, readTag } from '../../.github/scripts/promotion.mjs';

const SHA = /^[0-9a-f]{40}$/;
const DIGEST = /^sha256:[0-9a-f]{64}$/;

/**
 * Paths that change an image without being in a build context, or that define the build: always build. The
 * Dockerfiles and ignore files are excluded from their own contexts, docker-bake.hcl and the workflows decide the
 * build, static-asset-versions.mjs and the dockerignored public/music and public/sprites set STATIC_ASSET_VERSIONS (a
 * build argument; also compared below), and i18n-pull.sh fetches the catalogs.
 */
export const ALWAYS_BUILD = [
  /(^|\/)Dockerfile[^/]*$/,
  /(^|\/)[^/]*\.dockerignore$/,
  /^docker-bake\.hcl$/,
  /^\.github\/workflows\/(candidate-image|deploy)\.yml$/,
  /^scripts\/static-asset-versions\.mjs$/,
  /^scripts\/i18n-pull\.sh$/,
  /^public\/(music|models|sprites)(\/|$)/,
];

/** The build contexts of docker-bake.hcl's web, full and exchange targets, deepest first. */
export const CONTEXTS = [
  { dir: 'exchange', ignore: 'exchange/.dockerignore' },
  { dir: '', ignore: '.dockerignore' },
];

class Unsupported extends Error {}

/** filepath.Clean, for slash-separated paths. */
function clean(path) {
  if (path === '') return '.';
  const normalized = posix.normalize(path);
  return normalized.length > 1 && normalized.endsWith('/') ? normalized.slice(0, -1) : normalized;
}

/** github.com/moby/patternmatcher/ignorefile ReadAll: the patterns of an ignore file, in order. */
export function readIgnoreFile(text) {
  const patterns = [];
  const lines = text.replace(/^﻿/, '').split('\n');
  if (lines.at(-1) === '') lines.pop();
  for (let line of lines) {
    line = line.replace(/\r$/, '');
    if (line.startsWith('#')) continue;
    let pattern = line.trim();
    if (pattern === '') continue;
    const invert = pattern[0] === '!';
    if (invert) pattern = pattern.slice(1).trim();
    if (pattern.length > 0) {
      pattern = clean(pattern);
      if (pattern.length > 1 && pattern[0] === '/') pattern = pattern.slice(1);
    }
    patterns.push(invert ? `!${pattern}` : pattern);
  }
  return patterns;
}

/**
 * One pattern as patternmatcher compiles it (Pattern.compile and Pattern.match). Only the syntax reproduced exactly
 * here is accepted: literal names, `*`, `**`, `?` and a leading `!`. Character classes and backslash escapes, and
 * any character outside a plain set, throw Unsupported, which the caller turns into a build.
 */
function compilePattern(raw) {
  let pattern = clean(raw.trim());
  let exclusion = false;
  if (pattern[0] === '!') {
    if (pattern.length === 1) throw new Unsupported('an empty exclusion pattern');
    exclusion = true;
    pattern = pattern.slice(1);
  }
  if (!/^[A-Za-z0-9._\-/*?+@,=~%: ]+$/.test(pattern)) throw new Unsupported(`pattern ${JSON.stringify(raw)}`);
  let regex = '^';
  let type = 'exact';
  const chars = [...pattern];
  for (let i = 0; i < chars.length; i++) {
    const ch = chars[i];
    if (ch === '*') {
      if (chars[i + 1] === '*') {
        const first = i === 0;
        i++;
        if (chars[i + 1] === '/') i++;
        if (i + 1 >= chars.length) {
          if (type === 'exact') type = 'prefix';
          else {
            regex += '.*';
            type = 'regexp';
          }
        } else {
          regex += '(.*/)?';
          type = 'regexp';
        }
        if (first) type = 'suffix';
      } else {
        regex += '[^/]*';
        type = 'regexp';
      }
    } else if (ch === '?') {
      regex += '[^/]';
      type = 'regexp';
    } else if ('.+()|{}$'.includes(ch)) {
      regex += `\\${ch}`;
    } else {
      regex += ch;
    }
  }
  const compiled = type === 'regexp' ? new RegExp(`${regex}$`) : null;
  const match = (path) => {
    switch (type) {
      case 'exact':
        return path === pattern;
      case 'prefix':
        return path.startsWith(pattern.slice(0, -2));
      case 'suffix': {
        const suffix = pattern.slice(2);
        if (path.endsWith(suffix)) return true;
        return suffix[0] === '/' && path === suffix.slice(1);
      }
      default:
        return compiled.test(path);
    }
  };
  return { exclusion, match };
}

/**
 * Whether the ignore patterns exclude `file` (slash-separated, relative to the context) from the context. BuildKit
 * (tonistiigi/fsutil) walks the context and asks MatchesUsingParentResults for each directory down to the file, and
 * answers MatchesOrParentMatches for a direct open; the two can differ, so a file counts as excluded only when both
 * exclude it. (The walk can also skip a whole excluded directory, which only ever excludes more.)
 */
export function contextExcludes(patterns, file) {
  const { byParents, byWalk } = contextExclusion(patterns, file);
  return byParents && byWalk;
}

/** contextExcludes' two answers, apart: MatchesOrParentMatches and the walk's MatchesUsingParentResults. */
export function contextExclusion(patterns, file) {
  if (!file || file.includes('\n') || file.startsWith('/') || clean(file) !== file || file === '.') throw new Unsupported(`path ${JSON.stringify(file)}`);
  const compiled = patterns.map(compilePattern);
  // MatchesOrParentMatches
  const parentDirs = posix.dirname(file) === '.' ? [] : posix.dirname(file).split('/');
  let byParents = false;
  for (const pattern of compiled) {
    if (pattern.exclusion !== byParents) continue;
    let match = pattern.match(file);
    if (!match) {
      for (let i = 0; i < parentDirs.length && !match; i++) match = pattern.match(parentDirs.slice(0, i + 1).join('/'));
    }
    if (match) byParents = !pattern.exclusion;
  }
  // MatchesUsingParentResults, directory by directory as the walk calls it.
  const parts = file.split('/');
  let parentMatched = [];
  let byWalk = false;
  for (let depth = 1; depth <= parts.length; depth++) {
    const path = parts.slice(0, depth).join('/');
    const matched = compiled.map(() => false);
    let result = false;
    compiled.forEach((pattern, i) => {
      let match = parentMatched.length ? parentMatched[i] : false;
      if (!match) {
        if (pattern.exclusion !== result) return;
        match = pattern.match(path);
      }
      matched[i] = match;
      if (match) result = !pattern.exclusion;
    });
    parentMatched = matched;
    byWalk = result;
  }
  return { byParents, byWalk };
}

/**
 * Whether none of `files` can reach an image. `ignores` maps each context's ignore file to its patterns.
 * @returns {{ ok: true } | { ok: false, reason: string }}
 */
export function outsideEveryContext(files, ignores) {
  if (!files.length) return { ok: false, reason: 'the change lists no files' };
  try {
    for (const file of files) {
      const rule = ALWAYS_BUILD.find((pattern) => pattern.test(file));
      if (rule) return { ok: false, reason: `${file} defines or feeds the build` };
      for (const context of CONTEXTS) {
        const prefix = context.dir ? `${context.dir}/` : '';
        if (!file.startsWith(prefix)) continue;
        const patterns = ignores[context.ignore];
        if (!patterns) return { ok: false, reason: `${context.ignore} was not read` };
        if (!contextExcludes(patterns, file.slice(prefix.length)))
          return { ok: false, reason: `${file} is in the ${context.dir || 'root'} build context` };
      }
    }
  } catch (error) {
    if (error instanceof Unsupported) return { ok: false, reason: `cannot match ${error.message} exactly` };
    throw error;
  }
  return { ok: true };
}

/**
 * Whether the base commit's images are the images this tree would build. `images` is readImage's answer for each.
 * @returns {{ ok: true } | { ok: false, reason: string }}
 */
export function sameBuildInputs({ images, catalogs, compression, staticAssetVersions, configHash, month }) {
  for (const name of IMAGE_NAMES) {
    if (!DIGEST.test(images[name]?.digest ?? '')) return { ok: false, reason: `the base ${name} image is not in the registry` };
    if (!compression || images[name].compression !== compression)
      return { ok: false, reason: `the base ${name} image has ${images[name].compression || 'unknown'} layers, the build uses ${compression || '(unset)'}` };
  }
  if (!catalogs || !SHA.test(catalogs)) return { ok: false, reason: 'this run pulled no catalogs commit' };
  for (const name of ['web', 'full'])
    if (images[name].catalogs !== catalogs)
      return { ok: false, reason: `the base ${name} image has catalogs ${images[name].catalogs || '(unrecorded)'}, this run pulled ${catalogs}` };
  if (!staticAssetVersions || images.web.staticAssetVersions !== staticAssetVersions)
    return { ok: false, reason: 'the base web image was built with other static asset versions' };
  if (!configHash || images.web.configHash !== configHash)
    return { ok: false, reason: 'the base web image was built with other production build variables' };
  if (!/^\d{4}-\d{2}$/.test(month ?? '') || images.web.chromiumRefresh !== month)
    return { ok: false, reason: `the base web image has Chromium refresh ${images.web.chromiumRefresh || '(unrecorded)'}, this build would use ${month}` };
  return { ok: true };
}

/** docker-bake.hcl's CHROMIUM_REFRESH default: formatdate("YYYY-MM", timestamp()), in UTC. */
export function currentMonth(now = Date.now()) {
  return new Date(now).toISOString().slice(0, 7);
}

/**
 * Reads the evidence and decides. `io` replaces git, the files, the network, the bake and the clock in tests.
 * @returns {Promise<{ reuse: boolean, reason: string, digests?: Record<string, string> }>}
 */
export async function decideReuse(env, io = {}) {
  const git = io.git ?? ((args) => execFileSync('git', args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }));
  const readFile = io.readFile ?? ((path) => readFileSync(path, 'utf8'));
  const no = (reason) => ({ reuse: false, reason });
  const base = env.BASE_SHA ?? '';
  if (!SHA.test(base)) return no('the base commit is unknown');
  let files;
  try {
    files = git(['-c', 'diff.renames=false', 'diff', '--name-only', '-z', base, 'HEAD']).split('\0').filter(Boolean);
  } catch {
    return no('the change against the base commit could not be listed');
  }
  const ignores = {};
  for (const context of CONTEXTS) {
    try {
      ignores[context.ignore] = readIgnoreFile(readFile(context.ignore));
    } catch {
      return no(`${context.ignore} could not be read`);
    }
  }
  const outside = outsideEveryContext(files, ignores);
  if (!outside.ok) return no(outside.reason);

  const tagOf = io.readTag ?? readTag;
  const imageOf = io.readImage ?? readImage;
  const images = {};
  for (const name of IMAGE_NAMES) {
    const image = env[`IMAGE_${name.toUpperCase()}`];
    if (!image) return no(`IMAGE_${name.toUpperCase()} is not set`);
    const digest = await tagOf(image, base, env.GHCR_TOKEN, io.fetch);
    if (!digest) return no(`${image}:${base} does not exist (main built no images for the base commit)`);
    images[name] = await imageOf(image, digest, env.GHCR_TOKEN, io.fetch);
    if (images[name]?.digest !== digest) return no(`${image}@${digest} could not be read`);
  }
  let catalogs = '';
  try {
    catalogs = readFile(env.CATALOGS_FILE ?? 'locales/.catalogs-commit').trim();
  } catch {
    /* refused below */
  }
  const assets = io.staticAssetVersions ?? (() => execFileSync(process.execPath, ['scripts/static-asset-versions.mjs'], { encoding: 'utf8' }).trim());
  const staticAssetVersions = assets();
  const hashOf = io.configHash ?? expectedConfigHash;
  const configHash = hashOf(staticAssetVersions);
  const same = sameBuildInputs({
    images,
    catalogs,
    compression: env.IMAGE_COMPRESSION,
    staticAssetVersions,
    configHash,
    month: currentMonth(io.now?.()),
  });
  if (!same.ok) return no(same.reason);
  return {
    reuse: true,
    reason: `every change is outside the build contexts, and ${base}'s images were built from the same inputs`,
    digests: Object.fromEntries(IMAGE_NAMES.map((name) => [name, images[name].digest])),
  };
}

/** decideReuse, never throwing: an error builds. */
export async function decideReuseSafely(env, io = {}) {
  try {
    return await decideReuse(env, io);
  } catch (error) {
    return { reuse: false, reason: `could not decide (${error instanceof Error ? error.message : error})` };
  }
}

/** The step outputs candidate-image.yml's `images` step reads. */
export function outputLines(result) {
  const lines = [`reuse=${result.reuse}`, `reason=${result.reason.replace(/[\r\n]+/g, ' ')}`];
  for (const name of IMAGE_NAMES) lines.push(`${name}=${result.reuse ? result.digests[name] : ''}`);
  return lines;
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  const result = await decideReuseSafely(process.env);
  process.stdout.write(`Reuse the base commit's images: ${result.reuse ? 'yes' : 'no'} (${result.reason})\n`);
  if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `${outputLines(result).join('\n')}\n`);
  if (process.env.GITHUB_STEP_SUMMARY)
    appendFileSync(process.env.GITHUB_STEP_SUMMARY, `Reuse the base commit's images: **${result.reuse ? 'yes' : 'no'}**, ${result.reason}\n`);
}
