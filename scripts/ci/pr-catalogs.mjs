/**
 * Hands the translations a pull request paid for from one workflow to the next (docs/translations.md):
 *
 *   candidate-image.yml `translate`  translates the pull request's new English and uploads the result as the artifact
 *                                    `pr-catalogs-<number>` (seal);
 *   candidate-image.yml `build`      builds its images with it (apply), so the images that ship already hold the text;
 *   i18n-translate.yml               after the merge takes the translations out of it instead of paying again (merged),
 *                                    commits them to i18n/catalogs, and redeploys only if the live image lacks them
 *                                    (live);
 *   deploy.yml `build`               uses it when the images could not be promoted (fetch, apply --same-catalogs).
 *
 * `build` runs it beside a token that can write packages, so it imports node builtins and this repository's own
 * scripts only, and `apply` copies nothing but JSON catalogs under their expected names: the artifact comes from a job
 * that runs dependency code.
 *
 *   node scripts/ci/pr-catalogs.mjs due --base <commit>          due=true when the strings or their rules changed
 *   node scripts/ci/pr-catalogs.mjs seal --out <dir> --checked <true|false>
 *   node scripts/ci/pr-catalogs.mjs fetch --pull <n> --out <dir>     found=
 *   node scripts/ci/pr-catalogs.mjs merged --out <dir>               dirs=<dir>:<dir> for I18N_REUSE_DIR
 *   node scripts/ci/pr-catalogs.mjs apply --from <dir> [--same-catalogs]  applied=
 *   node scripts/ci/pr-catalogs.mjs content                      prints the hash of the catalogs in locales/
 *   node scripts/ci/pr-catalogs.mjs live                         live=true when the live web image has just those
 *
 * Answers go to GITHUB_OUTPUT. Only `seal` and `content` can fail: without a pull request's translations everything
 * works as it did before them, one deploy later.
 */
import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  appendFileSync,
  cpSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { join, resolve } from 'node:path';
import { parseArgs } from 'node:util';
import { pathToFileURL } from 'node:url';
import { readImage, readTag } from '../../.github/scripts/promotion.mjs';

/** What decides which strings are due and how they read: a change to one of these starts a translation. */
export const INPUTS = [
  'locales/en',
  'lib/i18n/config.ts',
  'lib/i18n/diff.ts',
  'lib/i18n/corrections',
  'scripts/translate-locales.ts',
];
/** How many of the last merged pull requests `merged` asks about: more than merge while one deploy runs. */
const MERGED_PULLS = 20;
const SHA = /^[0-9a-f]{40}$/;
const LOCALE = /^[a-z]{2,3}$/;
const CATALOG = /^(?:\.sources\.)?[A-Za-z0-9_-]+\.json$/;

export const artifactName = (pull) => `pr-catalogs-${pull}`;

/** Whether `git diff` from `base` touches INPUTS. An unreadable base answers `fallback`. */
export function due(base, fallback, cwd = process.cwd()) {
  const { status } = spawnSync('git', ['diff', '--quiet', base, 'HEAD', '--', ...INPUTS], { cwd });
  return status === 0 ? false : status === 1 ? true : fallback;
}

const folders = (root) =>
  existsSync(root)
    ? readdirSync(root, { withFileTypes: true })
        .filter((e) => e.isDirectory())
        .map((e) => e.name)
        .sort()
    : [];

function hashFiles(root, files) {
  const hash = createHash('sha256');
  for (const file of files)
    hash
      .update(`${file}\0`)
      .update(readFileSync(join(root, file)))
      .update('\0');
  return hash.digest('hex');
}

/** The English the translations were made from. */
export function englishHash(locales) {
  return hashFiles(
    locales,
    readdirSync(join(locales, 'en'))
      .sort()
      .map((file) => `en/${file}`),
  );
}

/** What the site is built with: every other language's catalogs, without the records of what each was made from. */
export function contentHash(locales) {
  const files = folders(locales)
    .filter((lng) => lng !== 'en')
    .flatMap((lng) =>
      readdirSync(join(locales, lng))
        .filter((f) => CATALOG.test(f) && !f.startsWith('.'))
        .sort()
        .map((f) => `${lng}/${f}`),
    );
  if (!files.length) throw new Error(`no catalogs in ${locales}`);
  return hashFiles(locales, files);
}

/** Writes `out`: the catalogs, and a manifest with what they were made from and whether their tests passed. */
export function seal({ locales, out, checked }) {
  mkdirSync(join(out, 'locales'), { recursive: true });
  for (const lng of folders(locales))
    if (lng !== 'en') cpSync(join(locales, lng), join(out, 'locales', lng), { recursive: true });
  const catalogs = readFileSync(join(locales, '.catalogs-commit'), 'utf8').trim();
  writeFileSync(join(out, 'manifest.json'), JSON.stringify({ catalogs, english: englishHash(locales), checked }));
}

/**
 * Puts a sealed set in the place of the catalogs in `locales`, or says why not. Everything is checked before the
 * first file is replaced. With `sameCatalogs` the set must start from the i18n/catalogs commit already there, so it
 * can only add to it.
 * @returns {{ applied: boolean, reason: string }}
 */
export function apply({ locales, from, sameCatalogs = false }) {
  const no = (reason) => ({ applied: false, reason });
  let manifest;
  try {
    manifest = JSON.parse(readFileSync(join(from, 'manifest.json'), 'utf8'));
  } catch {
    return no('there is no readable manifest');
  }
  if (manifest?.checked !== true) return no('the catalog tests did not pass on them');
  if (!SHA.test(manifest.catalogs ?? '')) return no('they name no catalogs commit');
  if (manifest.english !== englishHash(locales)) return no('they were made from other English');
  if (sameCatalogs && manifest.catalogs !== readFileSync(join(locales, '.catalogs-commit'), 'utf8').trim())
    return no('i18n/catalogs has moved since');
  const files = [];
  for (const lng of readdirSync(join(from, 'locales'), { withFileTypes: true })) {
    if (!lng.isDirectory() || !LOCALE.test(lng.name) || lng.name === 'en') return no(`unexpected entry ${lng.name}`);
    for (const file of readdirSync(join(from, 'locales', lng.name), { withFileTypes: true })) {
      const path = join(lng.name, file.name);
      if (!file.isFile() || !CATALOG.test(file.name)) return no(`unexpected file ${path}`);
      const text = readFileSync(join(from, 'locales', path), 'utf8');
      try {
        JSON.parse(text);
      } catch {
        return no(`${path} is not JSON`);
      }
      files.push([path, text]);
    }
  }
  if (!files.length) return no('there are no catalogs in them');
  for (const lng of folders(locales)) if (lng !== 'en') rmSync(join(locales, lng), { recursive: true });
  for (const [path, text] of files) {
    mkdirSync(join(locales, path, '..'), { recursive: true });
    writeFileSync(join(locales, path), text);
  }
  writeFileSync(join(locales, '.catalogs-commit'), `${manifest.catalogs}\n`);
  return { applied: true, reason: `${files.length} files, on catalogs ${manifest.catalogs}` };
}

/**
 * The newest artifact a pull request of this repository left, or null. A fork's run is listed too and may name its
 * artifacts as it likes, so the run's head must be this repository.
 */
export function pickArtifact(artifacts, name) {
  return (
    (artifacts ?? [])
      .filter((a) => a.name === name && !a.expired && Number.isInteger(a.id))
      .filter((a) => a.workflow_run && a.workflow_run.head_repository_id === a.workflow_run.repository_id)
      .sort((a, b) => Date.parse(b.created_at) - Date.parse(a.created_at))[0] ?? null
  );
}

function github(env, fetchImpl) {
  const headers = { Authorization: `Bearer ${env.GH_TOKEN}`, Accept: 'application/vnd.github+json' };
  return async (path) => {
    const url = `${env.GITHUB_API_URL || 'https://api.github.com'}/repos/${env.GITHUB_REPOSITORY}/${path}`;
    const response = await fetchImpl(url, { headers, signal: AbortSignal.timeout(60_000) });
    if (!response.ok) throw new Error(`${path}: HTTP ${response.status}`);
    return response;
  };
}

/** Downloads the pull request's newest set into `out`. False when it has none. */
export async function fetchPull({ pull, out }, env, fetchImpl = fetch) {
  if (!/^[0-9]{1,10}$/.test(String(pull))) return false;
  const get = github(env, fetchImpl);
  const name = artifactName(pull);
  const { artifacts } = await (await get(`actions/artifacts?name=${name}&per_page=30`)).json();
  const artifact = pickArtifact(artifacts, name);
  if (!artifact) return false;
  mkdirSync(out, { recursive: true });
  const zip = `${out}.zip`;
  writeFileSync(zip, Buffer.from(await (await get(`actions/artifacts/${artifact.id}/zip`)).arrayBuffer()));
  execFileSync('unzip', ['-q', '-o', zip, '-d', out]);
  rmSync(zip);
  return true;
}

/** The sets of the pull requests merged last, newest first. One that cannot be read is left out. */
export async function fetchMerged({ out }, env, fetchImpl = fetch, log = console.log) {
  const get = github(env, fetchImpl);
  const list = await (
    await get(`pulls?state=closed&base=main&sort=updated&direction=desc&per_page=${MERGED_PULLS}`)
  ).json();
  const merged = list.filter((p) => p.merged_at).sort((a, b) => Date.parse(b.merged_at) - Date.parse(a.merged_at));
  const dirs = [];
  for (const { number } of merged) {
    try {
      const dir = resolve(out, String(number));
      if (await fetchPull({ pull: number, out: dir }, env, fetchImpl)) dirs.push(join(dir, 'locales'));
    } catch (error) {
      log(`[pr-catalogs] #${number}: ${error instanceof Error ? error.message : error}`);
    }
  }
  return dirs;
}

/** Whether the live web image was built with exactly the catalogs in `locales`. */
export async function isLive({ locales }, env, io = { readTag, readImage }) {
  const digest = await io.readTag(env.IMAGE_WEB, 'latest', env.GH_TOKEN);
  const live = digest ? (await io.readImage(env.IMAGE_WEB, digest, env.GH_TOKEN)).catalogsContent : undefined;
  return live !== undefined && live === contentHash(locales);
}

async function main(argv, env) {
  const { positionals, values } = parseArgs({
    args: argv,
    allowPositionals: true,
    options: {
      base: { type: 'string' },
      pull: { type: 'string' },
      out: { type: 'string' },
      from: { type: 'string' },
      checked: { type: 'string' },
      'same-catalogs': { type: 'boolean' },
    },
  });
  const locales = 'locales';
  const answer = (key, value, why = '') => {
    console.log(`[pr-catalogs] ${key}=${value}${why && ` (${why})`}`);
    if (env.GITHUB_OUTPUT) appendFileSync(env.GITHUB_OUTPUT, `${key}=${value}\n`);
  };
  /** An answer that could not be had is a no, with a warning. */
  const attempt = async (key, ask) => {
    try {
      await ask();
    } catch (error) {
      console.log(`::warning::pr-catalogs ${key}: ${error instanceof Error ? error.message : error}`);
      answer(key, key === 'dirs' ? '' : false);
    }
  };
  switch (positionals[0]) {
    case 'due':
      // Unreadable on a pull request: no, the run after the merge translates. On main (no marker yet): yes.
      return answer('due', due(values.base, env.GITHUB_EVENT_NAME !== 'pull_request'));
    case 'seal':
      return seal({ locales, out: values.out, checked: values.checked === 'true' });
    case 'fetch':
      return attempt('found', async () =>
        answer('found', await fetchPull({ pull: values.pull, out: values.out }, env)),
      );
    case 'merged':
      return attempt('dirs', async () => answer('dirs', (await fetchMerged({ out: values.out }, env)).join(':')));
    case 'apply':
      return attempt('applied', async () => {
        const { applied, reason } = apply({ locales, from: values.from, sameCatalogs: values['same-catalogs'] });
        answer('applied', applied, reason);
      });
    case 'content':
      return console.log(contentHash(locales));
    case 'live':
      return attempt('live', async () => answer('live', await isLive({ locales }, env)));
    default:
      throw new Error(`unknown command ${positionals[0]}`);
  }
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url)
  await main(process.argv.slice(2), process.env);
