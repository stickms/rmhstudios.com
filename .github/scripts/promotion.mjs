/**
 * May this push to main ship the images its pull request already built and tested, instead of building them again?
 * (deploy.yml `changes` job; the decision is `decidePromotion`, everything else here is I/O.)
 *
 * The trust model, in the order the evidence is produced:
 *  - candidate-image.yml builds the pull request's merge ref with the production build config and, for a
 *    same-repository pull request, pushes it as `<image>:candidate-<tree>`. A fork's token is read-only, so a fork
 *    can push nothing and post no status: it never promotes.
 *  - Only after the candidate's smoke test AND the integration suite against those exact digests pass does the job
 *    add `<image>:tree-<tree>` for web, full and exchange. A tree tag therefore means "this tree's images passed".
 *  - web-ci's required-checks, after typecheck, lint, the unit tests and the migration gate pass on the same merge
 *    ref, posts the `ci/verified-tree` status with the description `tree <tree>` on the pull request's head commit.
 *  - The ruleset requires both checks with strict, up-to-date branches, so a pull request merges only when its
 *    head contains main; the merge commit, squash or rebase that lands then has exactly the tested merge ref's tree.
 *    A tree is the content of every file, so the same tree is the same input to the image build.
 * The build also reads three inputs that are not in the tree; each is compared here, and any difference rebuilds:
 *  - the production build variables (vars.PROD_*): the web image's `io.rmh.public-config-hash` label must equal
 *    the hash docker-bake.hcl computes from the variables main would build with;
 *  - the translation catalogs (the i18n/catalogs branch, pulled into every build): the `io.rmh.catalogs-commit`
 *    annotation candidate-image writes on web and full must be the branch's current head;
 *  - the month's Chromium refresh, which only selects the newest Alpine package and is not compared.
 * Same-repository writers are trusted here as they are everywhere in this repository: they can already change the
 * workflows a pull request runs.
 *
 * Any doubt, error or missing piece answers `promoted=false`, which is today's full path: build, smoke and check on
 * main. This script never fails the job.
 */
import { execFileSync } from 'node:child_process';
import { appendFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

export const STATUS_CONTEXT = 'ci/verified-tree';
export const STATUS_CREATOR = 'github-actions[bot]';
export const IMAGE_NAMES = ['web', 'full', 'exchange'];
const DIGEST = /^sha256:[0-9a-f]{64}$/;
const SHA = /^[0-9a-f]{40}$/;

/** The tag candidate-image.yml adds once a tree's images passed. */
export const treeTag = (tree) => `tree-${tree}`;

/**
 * @typedef {{ digest?: string, catalogs?: string, configHash?: string }} ImageEvidence
 * @param {{
 *   eventName: string, ref: string, sha: string, tree: string, repository: string,
 *   pulls: Array<{ number: number, merged_at?: string | null, merge_commit_sha?: string | null,
 *                  base?: { ref?: string }, head?: { sha?: string, repo?: { full_name?: string } | null } }>,
 *   statuses: Array<{ context?: string, state?: string, description?: string | null, creator?: { login?: string } | null }>,
 *   images: Record<string, ImageEvidence | undefined>,
 *   catalogsHead?: string | null,
 *   expectedConfigHash?: string | null,
 * }} evidence
 * @returns {{ promoted: boolean, reason: string, pull?: number, digests?: Record<string, string> }}
 */
export function decidePromotion(evidence) {
  const no = (reason) => ({ promoted: false, reason });
  if (evidence.eventName !== 'push') return no(`a ${evidence.eventName} run builds its own images`);
  if (evidence.ref !== 'refs/heads/main') return no(`${evidence.ref} is not main`);
  if (!SHA.test(evidence.sha) || !SHA.test(evidence.tree)) return no('the commit or its tree is unknown');
  const pulls = evidence.pulls.filter(
    (pr) =>
      pr.merged_at &&
      pr.merge_commit_sha === evidence.sha &&
      pr.base?.ref === 'main' &&
      pr.head?.repo?.full_name === evidence.repository &&
      SHA.test(pr.head?.sha ?? ''),
  );
  if (pulls.length !== 1)
    return no(pulls.length ? 'more than one pull request claims this commit' : 'no same-repository pull request merged as this commit');
  const pull = pulls[0];
  const vouched = evidence.statuses.some(
    (status) =>
      status.context === STATUS_CONTEXT &&
      status.state === 'success' &&
      status.description === `tree ${evidence.tree}` &&
      status.creator?.login === STATUS_CREATOR,
  );
  if (!vouched) return no(`#${pull.number} has no ${STATUS_CONTEXT} success for tree ${evidence.tree}`);
  const digests = {};
  for (const name of IMAGE_NAMES) {
    const digest = evidence.images[name]?.digest;
    if (!digest || !DIGEST.test(digest)) return no(`${name} has no ${treeTag(evidence.tree)} image`);
    digests[name] = digest;
  }
  if (!evidence.catalogsHead || !SHA.test(evidence.catalogsHead)) return no('the i18n/catalogs head is unknown');
  for (const name of ['web', 'full']) {
    const catalogs = evidence.images[name]?.catalogs;
    if (catalogs !== evidence.catalogsHead)
      return no(`${name} was built with catalogs ${catalogs || '(unrecorded)'}, i18n/catalogs is now ${evidence.catalogsHead}`);
  }
  const built = evidence.images.web?.configHash;
  if (!built || !evidence.expectedConfigHash || built !== evidence.expectedConfigHash)
    return no('the production build variables differ from the ones the candidate was built with');
  return { promoted: true, reason: `#${pull.number} tested tree ${evidence.tree}`, pull: pull.number, digests };
}

/* ------------------------------------------------------------------ I/O ------------------------------------------------------------------ */

const MANIFEST_TYPES = [
  'application/vnd.oci.image.index.v1+json',
  'application/vnd.oci.image.manifest.v1+json',
  'application/vnd.docker.distribution.manifest.list.v2+json',
  'application/vnd.docker.distribution.manifest.v2+json',
].join(', ');

async function json(fetchImpl, url, headers) {
  const response = await fetchImpl(url, { headers, signal: AbortSignal.timeout(20_000) });
  if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
  return { body: await response.json(), headers: response.headers };
}

/**
 * The evidence one tree tag carries: its digest, and from the platform manifest the catalogs annotation and the
 * config labels. `image` is `ghcr.io/<owner>/<name>`.
 */
export async function readTreeImage(image, tree, token, fetchImpl = fetch) {
  const [host, ...rest] = image.split('/');
  const name = rest.join('/');
  const auth = await json(fetchImpl, `https://${host}/token?service=${host}&scope=repository:${name}:pull`, {
    Authorization: `Basic ${Buffer.from(`x-access-token:${token}`).toString('base64')}`,
  });
  const bearer = { Authorization: `Bearer ${auth.body.token}` };
  const top = await fetchImpl(`https://${host}/v2/${name}/manifests/${treeTag(tree)}`, {
    headers: { ...bearer, Accept: MANIFEST_TYPES },
    signal: AbortSignal.timeout(20_000),
  });
  if (top.status === 404) return {};
  if (!top.ok) throw new Error(`${image}:${treeTag(tree)}: HTTP ${top.status}`);
  const digest = top.headers.get('docker-content-digest') ?? undefined;
  let manifest = await top.json();
  if (Array.isArray(manifest.manifests)) {
    // An index (bake's default provenance adds an attestation manifest): the image is the arm64 entry.
    const entry = manifest.manifests.find((m) => m.platform?.os === 'linux' && m.platform?.architecture === 'arm64');
    if (!entry) return { digest };
    manifest = (await json(fetchImpl, `https://${host}/v2/${name}/manifests/${entry.digest}`, { ...bearer, Accept: MANIFEST_TYPES })).body;
  }
  const config = manifest.config?.digest
    ? (await json(fetchImpl, `https://${host}/v2/${name}/blobs/${manifest.config.digest}`, bearer)).body
    : {};
  const labels = config.config?.Labels ?? {};
  return {
    digest,
    catalogs: manifest.annotations?.['io.rmh.catalogs-commit'],
    configHash: labels['io.rmh.public-config-hash'],
    staticAssetVersions: labels['io.rmh.static-asset-versions'],
  };
}

/** PUBLIC_BUILD_CONFIG_HASH as docker-bake.hcl computes it from this job's environment (the production variables). */
export function expectedConfigHash(staticAssetVersions, run = execFileSync) {
  const printed = run('docker', ['buildx', 'bake', '-f', 'docker-bake.hcl', '--print', 'web'], {
    encoding: 'utf8',
    env: { ...process.env, STATIC_ASSET_VERSIONS: staticAssetVersions },
    stdio: ['ignore', 'pipe', 'ignore'],
  });
  return JSON.parse(printed).target?.web?.args?.PUBLIC_BUILD_CONFIG_HASH ?? null;
}

async function gatherAndDecide(env) {
  const base = {
    eventName: env.GITHUB_EVENT_NAME ?? '',
    ref: env.GITHUB_REF ?? '',
    sha: env.GITHUB_SHA ?? '',
    repository: env.GITHUB_REPOSITORY ?? '',
    tree: execFileSync('git', ['rev-parse', 'HEAD^{tree}'], { encoding: 'utf8' }).trim(),
  };
  // A manual run, a branch or an unreadable tree is decided without the network.
  if (base.eventName !== 'push' || base.ref !== 'refs/heads/main' || !SHA.test(base.sha) || !SHA.test(base.tree))
    return { tree: base.tree, ...decidePromotion({ ...base, pulls: [], statuses: [], images: {} }) };
  const api = (path) =>
    json(fetch, `https://api.github.com/repos/${base.repository}/${path}`, {
      Authorization: `Bearer ${env.GH_TOKEN}`,
      Accept: 'application/vnd.github+json',
      'X-GitHub-Api-Version': '2022-11-28',
    }).then((r) => r.body);
  const pulls = await api(`commits/${base.sha}/pulls`);
  const head = pulls.find((pr) => pr.merged_at && pr.merge_commit_sha === base.sha)?.head?.sha;
  // A direct push (no pull request) stops here, before any registry request.
  if (!head) return { tree: base.tree, ...decidePromotion({ ...base, pulls, statuses: [], images: {} }) };
  const statuses = await api(`commits/${head}/statuses?per_page=100`);
  const images = {};
  for (const name of IMAGE_NAMES) images[name] = await readTreeImage(env[`IMAGE_${name.toUpperCase()}`], base.tree, env.GH_TOKEN);
  let catalogsHead = null;
  try {
    catalogsHead = (await api('git/ref/heads/i18n/catalogs')).object?.sha ?? null;
  } catch {
    /* unknown: decidePromotion refuses */
  }
  let configHash = null;
  if (images.web?.staticAssetVersions) {
    try {
      configHash = expectedConfigHash(images.web.staticAssetVersions);
    } catch {
      /* unknown: decidePromotion refuses */
    }
  }
  return { tree: base.tree, ...decidePromotion({ ...base, pulls, statuses, images, catalogsHead, expectedConfigHash: configHash }) };
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  const env = process.env;
  let result;
  try {
    result = await gatherAndDecide(env);
  } catch (error) {
    let tree = '';
    try {
      tree = execFileSync('git', ['rev-parse', 'HEAD^{tree}'], { encoding: 'utf8' }).trim();
    } catch {
      /* no tree */
    }
    result = { tree, promoted: false, reason: `could not gather the evidence (${error instanceof Error ? error.message : error})` };
  }
  process.stdout.write(`Promotion: ${result.promoted ? 'yes' : 'no'} (${result.reason})\n`);
  const lines = [`promoted=${result.promoted}`, `tree=${result.tree}`, `reason=${result.reason.replace(/\n/g, ' ')}`];
  for (const name of IMAGE_NAMES) lines.push(`${name}=${result.digests?.[name] ?? ''}`);
  if (env.GITHUB_OUTPUT) appendFileSync(env.GITHUB_OUTPUT, `${lines.join('\n')}\n`);
  if (env.GITHUB_STEP_SUMMARY) appendFileSync(env.GITHUB_STEP_SUMMARY, `Image promotion: **${result.promoted ? 'yes' : 'no'}**, ${result.reason}\n`);
}
