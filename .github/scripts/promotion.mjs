/**
 * May this push to main ship the images its pull request already built and tested, instead of building them again?
 * (deploy.yml `changes` job and ci-after-promotion.yml `decide`; the decision is `decidePromotion`, everything else
 * here is I/O.)
 *
 * The evidence, in the order it is produced:
 *  - candidate-image.yml `build` builds the pull request's merge ref with the production build config and, for a
 *    same-repository pull request, pushes web, full and exchange as `<image>:candidate-<tree>`, and hands the three
 *    pushed digests to the next jobs as outputs and as an artifact of the run. When every changed file is outside the
 *    build contexts and the base commit's images were built from the same inputs, it hands over those images' digests
 *    instead, copied to `candidate-<tree>` (scripts/ci/reuse-base-images.mjs); everything below treats them alike.
 *  - `test` starts beside `build`, waits for that artifact, pulls those digests and runs the production smoke, the
 *    exchange check and the integration suite, and reports what it tested.
 *  - Only when `build` and `test` both succeeded, and `test` tested exactly the tree and digests `build` reported, does
 *    the final `candidate-image` job post three commit statuses on
 *    the pull request's head commit: ci/candidate-web, ci/candidate-full and ci/candidate-exchange, each with the
 *    description `tree <tree> <digest>` and the run attempt as its target URL. The builds are not reproducible, so a
 *    re-run posts a new set with new digests; the newest status of each context counts, and the three must come
 *    from the same attempt.
 *  - web-ci's required-checks, after typecheck, lint, the unit tests and the migration gate pass on the same merge
 *    ref, posts ci/verified-tree with the description `tree <tree>` on the same head commit.
 *  - The ruleset requires required-checks with strict, up-to-date branches, so a pull request merges only when its
 *    head contains main; the merge commit, squash or rebase that lands then has exactly the tested merge ref's tree.
 *    A tree is the content of every file, so the same tree is the same input to the image build. The tree is also
 *    compared below, so a merge that bypassed the ruleset still promotes only the tree that was tested.
 * Promotion ships the digests named in the three statuses, retagging `<image>@<digest>`. It fetches each digest's
 * manifest and config from GHCR and checks the bytes hash to that digest, so the image shipped is the image tested.
 * The `tree-<tree>` tags a trailing job adds after the check are for people reading the registry; nothing here reads
 * them.
 *
 * What the evidence proves, and who can write it:
 *  - A status counts only if github-actions[bot] posted it, which means a workflow job in this repository whose
 *    GITHUB_TOKEN had `statuses: write`. In pull_request workflows exactly two jobs hold that, and neither runs
 *    dependency code: candidate-image.yml `candidate-image` (no checkout, no repository code) and web-ci.yml
 *    `required-checks` (no checkout; an inline check of the needs). Two more can write packages: candidate-image.yml
 *    `build` (below) and `tree-tags` (no checkout, no repository code). lib/__tests__/ci-promotion.test.ts pins all
 *    four and fails if any other pull_request job asks for `statuses: write` or `packages: write`. On main,
 *    deploy.yml `release-completion` posts deploy/production.
 *  - Dependency code (pnpm install, postinstall, the integration suite) runs only in `test`, whose token can read
 *    packages, contents and the run's actions and write nothing. `build`, which can push packages, runs no dependency
 *    code on the runner: its host steps use node builtins and git only, and its registry login lives in a
 *    DOCKER_CONFIG under RUNNER_TEMP that only the BuildKit builder, the login and the image step read and that is
 *    deleted right after. Dockerfile RUN steps run inside BuildKit containers, which never see the runner's
 *    credentials.
 *    `test` reads the digests to test from a run artifact, which a job running dependency code could also write; the
 *    statuses always name `build`'s outputs, and the required check posts nothing unless `test` reports those very
 *    digests, so a forged artifact can only fail the check.
 *  - No job that can write packages or statuses restores an Actions cache. Dependency code in any job of a pull
 *    request (web-ci, `test`) can save entries in that pull request's cache scope, and actions/cache extracts a tar
 *    that can write outside its path, so a restore there would run that code with the write token. The image-variant
 *    seed is restored by candidate-image `seed`, which holds no write token, and reaches `build` as an artifact
 *    (download-artifact refuses entries outside its directory); its files only reach the BuildKit context of the
 *    pull request's own image. Since `test` runs beside `build`, its dependency code could upload a seed of its own
 *    first; that still reaches only this pull request's image, whose build already runs the same dependencies'
 *    install inside BuildKit, and `test` then tests that image. The test pins this too.
 *  - A dependency compromised in one pull request can therefore neither post a status nor push an image, and so
 *    cannot get another tree promoted.
 *  - Anyone who can write `packages` can move a tag, but not what a digest names, so the tags are not evidence.
 *  - A fork's token is read-only whatever a workflow asks for: a fork pushes nothing, posts nothing and never
 *    promotes. A pull request Dependabot opened takes the same path (candidate-image `build-local`, read-only),
 *    because GitHub does honour `packages: write` for its runs.
 *  - Same-repository writers are trusted as they are everywhere in this repository: they can already change the
 *    workflows a pull request runs. So are the third-party actions the write jobs use, each pinned to a commit. An
 *    action bump reaches a write job only once it is reviewed and merged: Dependabot's pull requests skip every
 *    pull_request job that runs an action with a write token, and .github/dependabot.yml holds new releases back
 *    for a cooldown first. lib/__tests__/ci-promotion.test.ts pins both.
 * The build also reads inputs that are not in the tree; each is compared here, and any difference rebuilds:
 *  - the production build variables (vars.PROD_*): the web image's `io.rmh.public-config-hash` label must equal
 *    the hash docker-bake.hcl computes from the variables main would build with;
 *  - the translation catalogs (the i18n/catalogs branch, pulled into every build): the `io.rmh.catalogs-commit`
 *    annotation candidate-image writes on web and full must be the branch's current head;
 *  - the layer compression (vars.DEPLOY_IMAGE_COMPRESSION, zstd unless set): every layer of each image must use the
 *    compression main would build with, so setting the variable to gzip as a rollback also stops zstd promotions;
 *  - the month's Chromium refresh, which only selects the newest Alpine package and is not compared.
 *
 * The candidate finishes after the required check: web-ci's required-checks posts ci/verified-tree within minutes of
 * the push, while candidate-image's build, smoke and integration take about twice as long, so auto-merge (or a quick
 * click) lands the commit before the candidate statuses exist. Building again from scratch takes as long as the
 * candidate has left to run, so when the head commit's candidate-image run is still queued or running, this waits
 * for it (polling, up to PROMOTION_WAIT_SECONDS: 1200 by default, 0 to never wait, at most MAX_WAIT_SECONDS so the
 * job's 30-minute timeout never ends it) and decides on the statuses it posts. Only runs from this repository count:
 * a fork's run can post nothing. Whether a run is still going only decides whether to wait; it is never evidence. A
 * round whose requests fail is retried until the deadline.
 *
 * Any doubt, error or missing piece answers `promoted=false`, which is the full path: build, smoke and check on
 * main. This script never fails the job. Each answer also says whether it is `certain`: a no that rests only on
 * what cannot change after the push (the event, the ref, the commit and its tree, the pull request merged as it) is
 * certain. Every other no is not, because deploy.yml's `changes` and ci-after-promotion.yml's `decide` read the
 * evidence separately, at moments that can be minutes apart: a status can still be posted after the push (a
 * candidate run finishing or re-run by hand, a required-checks re-run after a bypass merge), and a request, the
 * registry, the catalogs or the variables may answer differently. ci-after-promotion.yml runs the full suite unless
 * the answer is a certain no, so a promoted tree never skips the suite on main; the price is a second suite run
 * after the rare merge that has a pull request and is still not promoted.
 */
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { appendFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

export const STATUS_CONTEXT = 'ci/verified-tree';
export const STATUS_CREATOR = 'github-actions[bot]';
export const IMAGE_NAMES = ['web', 'full', 'exchange'];
/** The statuses candidate-image.yml's final job posts, one per image. */
export const CANDIDATE_CONTEXTS = { web: 'ci/candidate-web', full: 'ci/candidate-full', exchange: 'ci/candidate-exchange' };
export const COMPRESSIONS = ['zstd', 'gzip'];
/** The workflow whose final job posts the candidate statuses, and the run states that mean it may still post them. */
export const CANDIDATE_WORKFLOW = 'candidate-image.yml';
const RUNNING = new Set(['queued', 'in_progress', 'waiting', 'pending', 'requested']);
export const DEFAULT_WAIT_SECONDS = 1200;
/** The longest wait: the decision jobs' 30-minute timeout less five minutes for everything else they do. */
export const MAX_WAIT_SECONDS = 1500;
export const POLL_SECONDS = 20;
const DIGEST = /^sha256:[0-9a-f]{64}$/;
const SHA = /^[0-9a-f]{40}$/;
const CANDIDATE_DESCRIPTION = /^tree ([0-9a-f]{40}) (sha256:[0-9a-f]{64})$/;

/**
 * @typedef {{ id?: number, context?: string, state?: string, description?: string | null, target_url?: string | null,
 *             creator?: { login?: string } | null }} Status
 * The digests the three candidate statuses name for `tree`, or why they cannot be used. Every status for a
 * candidate context must come from STATUS_CREATOR. The newest of each context counts (the highest id; the API lists
 * newest first, which breaks ties): each is posted only after build and test passed for the digest it names, and a
 * re-run builds new digests. The three newest must name the same run attempt (target_url), so the set shipped is one
 * run's tested set and never a mix of two.
 * @param {Status[]} statuses
 * @param {string} tree
 * @returns {{ digests: Record<string, string> } | { reason: string }}
 */
export function candidateDigests(statuses, tree) {
  const digests = {};
  const runs = new Set();
  for (const name of IMAGE_NAMES) {
    const context = CANDIDATE_CONTEXTS[name];
    const mine = statuses.filter((status) => status.context === context);
    if (!mine.length) return { code: 'candidate-missing', reason: `no ${context} status` };
    const foreign = mine.find((status) => status.creator?.login !== STATUS_CREATOR);
    if (foreign) return { code: 'candidate-foreign', reason: `${context} was posted by ${foreign.creator?.login || '(unknown)'}, not ${STATUS_CREATOR}` };
    // A stable sort: statuses without an id keep the API's newest-first order.
    const [status] = [...mine].sort((a, b) => (Number.isInteger(b.id) ? b.id : 0) - (Number.isInteger(a.id) ? a.id : 0));
    if (status.state !== 'success') return { code: 'candidate-state', reason: `${context} is ${status.state}` };
    const match = CANDIDATE_DESCRIPTION.exec(status.description ?? '');
    if (!match) return { code: 'candidate-malformed', reason: `${context} has a malformed description` };
    if (match[1] !== tree) return { code: 'candidate-tree', reason: `${context} names tree ${match[1]}, not ${tree}` };
    if (!status.target_url) return { code: 'candidate-no-run', reason: `${context} names no run` };
    runs.add(status.target_url);
    digests[name] = match[2];
  }
  if (runs.size > 1) return { code: 'candidate-mixed-runs', reason: `the newest candidate statuses come from different runs (${[...runs].join(', ')})` };
  return { digests };
}

/**
 * Whether web-ci's required-checks vouched for `tree` on the head commit (ci/verified-tree).
 * @param {Status[]} statuses
 * @param {string} tree
 */
export function vouchedFor(statuses, tree) {
  return statuses.some(
    (status) =>
      status.context === STATUS_CONTEXT &&
      status.state === 'success' &&
      status.description === `tree ${tree}` &&
      status.creator?.login === STATUS_CREATOR,
  );
}

/**
 * @typedef {{ digest?: string, catalogs?: string, configHash?: string, compression?: string }} ImageEvidence
 * @param {{
 *   eventName: string, ref: string, sha: string, tree: string, repository: string,
 *   pulls: Array<{ number: number, merged_at?: string | null, merge_commit_sha?: string | null,
 *                  base?: { ref?: string }, head?: { sha?: string, repo?: { full_name?: string } | null } }>,
 *   statuses: Status[],
 *   images: Record<string, ImageEvidence | undefined>,
 *   catalogsHead?: string | null,
 *   expectedConfigHash?: string | null,
 *   expectedCompression?: string | null,
 * }} evidence `images` is what the registry holds at the digests the candidate statuses name.
 * @returns {{ promoted: boolean, certain: boolean, code: string, reason: string, pull?: number, digests?: Record<string, string> }}
 * `code` names the rule that decided, stable for counting (the `code` output and the run annotation below, which
 * dora-metrics.mjs tallies): `promoted`, or the first piece of evidence that was missing.
 * `certain` is true only for a no about the event, the ref, the commit or its pull request (see the header).
 * `pull` is the one same-repository pull request merged as this commit, whatever the answer once it is known: the
 * release drops that pull request's pre-merge prefetch from the host after it ships (deploy.yml release-completion),
 * also when main rebuilt its images.
 */
export function decidePromotion(evidence) {
  const no = (code, reason) => ({ promoted: false, certain: true, code, reason });
  if (evidence.eventName !== 'push') return no('event', `a ${evidence.eventName} run builds its own images`);
  if (evidence.ref !== 'refs/heads/main') return no('ref', `${evidence.ref} is not main`);
  if (!SHA.test(evidence.sha) || !SHA.test(evidence.tree)) return no('tree-unknown', 'the commit or its tree is unknown');
  const pulls = evidence.pulls.filter(
    (pr) =>
      pr.merged_at &&
      pr.merge_commit_sha === evidence.sha &&
      pr.base?.ref === 'main' &&
      pr.head?.repo?.full_name === evidence.repository &&
      SHA.test(pr.head?.sha ?? ''),
  );
  if (pulls.length !== 1)
    return no(pulls.length ? 'many-pulls' : 'no-pull', pulls.length ? 'more than one pull request claims this commit' : 'no same-repository pull request merged as this commit');
  const pull = pulls[0];
  const unsure = (code, reason) => ({ promoted: false, certain: false, code, reason, pull: pull.number });
  // From here on a no is uncertain: a status can still be posted after the push (see the header).
  if (!vouchedFor(evidence.statuses, evidence.tree)) return unsure('not-vouched', `#${pull.number} has no ${STATUS_CONTEXT} success for tree ${evidence.tree}`);
  const candidate = candidateDigests(evidence.statuses, evidence.tree);
  if (!('digests' in candidate)) return unsure(candidate.code, `#${pull.number}: ${candidate.reason}`);
  const { digests } = candidate;
  for (const name of IMAGE_NAMES) {
    if (evidence.images[name]?.digest !== digests[name]) return unsure('not-in-registry', `${name} ${digests[name]} is not in the registry`);
  }
  const compression = evidence.expectedCompression;
  if (!compression || !COMPRESSIONS.includes(compression)) return unsure('compression-unknown', `the expected layer compression ${compression || '(unset)'} is not zstd or gzip`);
  for (const name of IMAGE_NAMES) {
    const built = evidence.images[name]?.compression;
    if (built !== compression) return unsure('compression', `${name} has ${built || 'unknown'} layers, main builds ${compression}`);
  }
  if (!evidence.catalogsHead || !SHA.test(evidence.catalogsHead)) return unsure('catalogs-unknown', 'the i18n/catalogs head is unknown');
  for (const name of ['web', 'full']) {
    const catalogs = evidence.images[name]?.catalogs;
    if (catalogs !== evidence.catalogsHead)
      return unsure('catalogs', `${name} was built with catalogs ${catalogs || '(unrecorded)'}, i18n/catalogs is now ${evidence.catalogsHead}`);
  }
  const built = evidence.images.web?.configHash;
  if (!built || !evidence.expectedConfigHash || built !== evidence.expectedConfigHash)
    return unsure('config', 'the production build variables differ from the ones the candidate was built with');
  return { promoted: true, certain: true, code: 'promoted', reason: `#${pull.number} tested tree ${evidence.tree}`, pull: pull.number, digests };
}

/* ------------------------------------------------------------------ I/O ------------------------------------------------------------------ */

const MANIFEST_TYPES = [
  'application/vnd.oci.image.index.v1+json',
  'application/vnd.oci.image.manifest.v1+json',
  'application/vnd.docker.distribution.manifest.list.v2+json',
  'application/vnd.docker.distribution.manifest.v2+json',
].join(', ');
const ZSTD_LAYERS = new Set(['application/vnd.oci.image.layer.v1.tar+zstd']);
const GZIP_LAYERS = new Set(['application/vnd.oci.image.layer.v1.tar+gzip', 'application/vnd.docker.image.rootfs.diff.tar.gzip']);

/** `zstd` or `gzip` when every layer uses it; `mixed` or `unknown` otherwise. */
export function layerCompression(layers) {
  if (!Array.isArray(layers) || layers.length === 0) return 'unknown';
  const kinds = new Set(
    layers.map((layer) => (ZSTD_LAYERS.has(layer?.mediaType) ? 'zstd' : GZIP_LAYERS.has(layer?.mediaType) ? 'gzip' : 'unknown')),
  );
  if (kinds.has('unknown')) return 'unknown';
  return kinds.size === 1 ? [...kinds][0] : 'mixed';
}

/** GET a content-addressed object and check its bytes hash to `digest`. A 404 answers null. */
async function fetchByDigest(fetchImpl, url, digest, headers) {
  const response = await fetchImpl(url, { headers, signal: AbortSignal.timeout(20_000) });
  if (response.status === 404) return null;
  if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
  const bytes = Buffer.from(await response.arrayBuffer());
  const actual = `sha256:${createHash('sha256').update(bytes).digest('hex')}`;
  if (actual !== digest) throw new Error(`${url}: the registry answered ${actual}`);
  return JSON.parse(bytes.toString('utf8'));
}

async function json(fetchImpl, url, headers) {
  const response = await fetchImpl(url, { headers, signal: AbortSignal.timeout(20_000) });
  if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
  return { body: await response.json(), headers: response.headers };
}

/** A pull token for `ghcr.io/<owner>/<name>`, and the host and repository name split out of `image`. */
async function registryAccess(image, token, fetchImpl) {
  const [host, ...rest] = image.split('/');
  const name = rest.join('/');
  const auth = await json(fetchImpl, `https://${host}/token?service=${host}&scope=repository:${name}:pull`, {
    Authorization: `Basic ${Buffer.from(`x-access-token:${token}`).toString('base64')}`,
  });
  return { host, name, bearer: { Authorization: `Bearer ${auth.body.token}` } };
}

/**
 * The digest `<image>:<tag>` names now: the sha256 of the manifest bytes the registry answers, computed here rather
 * than read from a header. A tag the registry does not have answers null. A tag is only a pointer (anyone who can
 * write packages can move it), so a caller treats the answer as a digest to check, never as evidence. Used by
 * scripts/ci/reuse-base-images.mjs, not by the promotion decision.
 */
export async function readTag(image, tag, token, fetchImpl = fetch) {
  if (!/^[A-Za-z0-9_][A-Za-z0-9._-]{0,127}$/.test(tag ?? '')) return null;
  const { host, name, bearer } = await registryAccess(image, token, fetchImpl);
  const response = await fetchImpl(`https://${host}/v2/${name}/manifests/${tag}`, {
    headers: { ...bearer, Accept: MANIFEST_TYPES },
    signal: AbortSignal.timeout(20_000),
  });
  if (response.status === 404) return null;
  if (!response.ok) throw new Error(`${image}:${tag}: HTTP ${response.status}`);
  return `sha256:${createHash('sha256').update(Buffer.from(await response.arrayBuffer())).digest('hex')}`;
}

/**
 * What the registry holds at `<image>@<digest>`: the digest itself once the manifest is fetched and hashes to it, and
 * from the arm64 platform manifest the catalogs annotation, the layers' compression, the config labels and the
 * CHROMIUM_REFRESH month its RUN history records (docker-bake.hcl passes it to the web image only). `image` is
 * `ghcr.io/<owner>/<name>`. A digest the registry does not have answers `{}`.
 */
export async function readImage(image, digest, token, fetchImpl = fetch) {
  if (!DIGEST.test(digest ?? '')) return {};
  const { host, name, bearer } = await registryAccess(image, token, fetchImpl);
  const manifestAt = (d) => fetchByDigest(fetchImpl, `https://${host}/v2/${name}/manifests/${d}`, d, { ...bearer, Accept: MANIFEST_TYPES });
  let manifest = await manifestAt(digest);
  if (!manifest) return {};
  if (Array.isArray(manifest.manifests)) {
    // An index (bake's default provenance adds an attestation manifest): the image is the arm64 entry.
    const entry = manifest.manifests.find((m) => m.platform?.os === 'linux' && m.platform?.architecture === 'arm64');
    if (!entry || !DIGEST.test(entry.digest ?? '')) return { digest, compression: 'unknown' };
    manifest = await manifestAt(entry.digest);
    if (!manifest) return { digest, compression: 'unknown' };
  }
  const configDigest = manifest.config?.digest;
  const config = DIGEST.test(configDigest ?? '')
    ? ((await fetchByDigest(fetchImpl, `https://${host}/v2/${name}/blobs/${configDigest}`, configDigest, bearer)) ?? {})
    : {};
  const labels = config.config?.Labels ?? {};
  return {
    digest,
    catalogs: manifest.annotations?.['io.rmh.catalogs-commit'],
    catalogsContent: manifest.annotations?.['io.rmh.catalogs-content'],
    configHash: labels['io.rmh.public-config-hash'],
    staticAssetVersions: labels['io.rmh.static-asset-versions'],
    chromiumRefresh: chromiumRefresh(config.history),
    compression: layerCompression(manifest.layers),
  };
}

/**
 * The CHROMIUM_REFRESH value an image was built with, from its config history: BuildKit records the build arguments a
 * RUN used in front of the command (`RUN |1 CHROMIUM_REFRESH=2026-12 /bin/sh -c …`). Undefined when no RUN names it
 * (full and exchange take no such argument), or when two RUNs disagree.
 */
export function chromiumRefresh(history) {
  if (!Array.isArray(history)) return undefined;
  const months = new Set();
  for (const entry of history) {
    const match = /^RUN \|\d+ (?:\S+=\S* )*CHROMIUM_REFRESH=(\d{4}-\d{2}) /.exec(entry?.created_by ?? '');
    if (match) months.add(match[1]);
  }
  return months.size === 1 ? [...months][0] : undefined;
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

/**
 * PROMOTION_WAIT_SECONDS as a whole number of seconds: unset or empty is the default, anything else unreadable or
 * negative is 0 (never wait), and nothing is longer than MAX_WAIT_SECONDS.
 */
export function waitSeconds(value) {
  if (value === undefined || value === '') return DEFAULT_WAIT_SECONDS;
  return /^[0-9]+$/.test(value) ? Math.min(Number(value), MAX_WAIT_SECONDS) : 0;
}

/**
 * Reads the evidence for this run and decides. `io` replaces the network, the bake, git and the clock in tests.
 * @param {Record<string, string | undefined>} env
 * @param {{ fetch?: typeof fetch, tree?: () => string, configHash?: (staticAssetVersions: string) => string | null,
 *           now?: () => number, sleep?: (ms: number) => Promise<void>, log?: (line: string) => void }} [io]
 */
export async function gatherAndDecide(env, io = {}) {
  const fetchImpl = io.fetch ?? fetch;
  const configHashOf = io.configHash ?? expectedConfigHash;
  const treeOf = io.tree ?? (() => execFileSync('git', ['rev-parse', 'HEAD^{tree}'], { encoding: 'utf8' }).trim());
  const base = {
    eventName: env.GITHUB_EVENT_NAME ?? '',
    ref: env.GITHUB_REF ?? '',
    sha: env.GITHUB_SHA ?? '',
    repository: env.GITHUB_REPOSITORY ?? '',
    tree: treeOf(),
    expectedCompression: env.IMAGE_COMPRESSION ?? null,
  };
  // A manual run, a branch or an unreadable tree is decided without the network.
  if (base.eventName !== 'push' || base.ref !== 'refs/heads/main' || !SHA.test(base.sha) || !SHA.test(base.tree))
    return { tree: base.tree, ...decidePromotion({ ...base, pulls: [], statuses: [], images: {} }) };
  const api = (path) =>
    json(fetchImpl, `https://api.github.com/repos/${base.repository}/${path}`, {
      Authorization: `Bearer ${env.GH_TOKEN}`,
      Accept: 'application/vnd.github+json',
      'X-GitHub-Api-Version': '2022-11-28',
    }).then((r) => r.body);
  const pulls = await api(`commits/${base.sha}/pulls`);
  const head = pulls.find((pr) => pr.merged_at && pr.merge_commit_sha === base.sha)?.head?.sha;
  // A direct push (no pull request) stops here, before any registry request.
  if (!head || !SHA.test(head)) return { tree: base.tree, ...decidePromotion({ ...base, pulls, statuses: [], images: {} }) };
  // Every status on the head commit, re-runs included (candidateDigests takes the newest set of one run attempt).
  const readStatuses = async () => {
    const all = [];
    for (let page = 1; page <= 10; page++) {
      const batch = await api(`commits/${head}/statuses?per_page=100&page=${page}`);
      all.push(...batch);
      if (batch.length < 100) break;
    }
    return all;
  };
  // Whether one of the head commit's candidate-image runs from this repository (a fork's run posts nothing) is still
  // queued or running. Only ever a reason to wait.
  const candidateRunning = async () => {
    const { workflow_runs: all = [] } = await api(
      `actions/workflows/${CANDIDATE_WORKFLOW}/runs?head_sha=${head}&event=pull_request&per_page=100`,
    );
    return all.some((run) => run.head_repository?.full_name === base.repository && RUNNING.has(run.status));
  };
  let statuses = await readStatuses();
  let candidate = candidateDigests(statuses, base.tree);
  // Waiting is for a tree web-ci vouched for: without ci/verified-tree the answer is a certain no whatever the
  // candidate posts (a merge that bypassed the required checks), so the deploy does not stall for it.
  if (!('digests' in candidate) && vouchedFor(statuses, base.tree)) {
    const now = io.now ?? Date.now;
    const sleep = io.sleep ?? ((ms) => new Promise((done) => setTimeout(done, ms)));
    const log = io.log ?? ((line) => process.stdout.write(`${line}\n`));
    const deadline = now() + waitSeconds(env.PROMOTION_WAIT_SECONDS) * 1000;
    for (;;) {
      // A round counts only when both its reads succeed. Whether the run is going is read before the statuses: a run
      // attempt seen finished posted everything it will post before that read, so the statuses read after it are
      // that attempt's final set.
      let round = null;
      try {
        const running = await candidateRunning();
        round = { running, statuses: await readStatuses() };
      } catch (error) {
        // A failed round does not throw the wait away: it polls again, and at the deadline it is an uncertain no.
        if (now() >= deadline) throw error;
        log(`Promotion: a request failed while waiting (${error instanceof Error ? error.message : error}); retrying`);
      }
      if (round) {
        statuses = round.statuses;
        candidate = candidateDigests(statuses, base.tree);
        if ('digests' in candidate || !round.running) break;
      }
      if (now() >= deadline) {
        log(`Promotion: stopped waiting for ${head}'s candidate run (${candidate.reason})`);
        break;
      }
      log(`Promotion: ${head}'s candidate run is still going (${candidate.reason}); checking again in ${POLL_SECONDS} s`);
      await sleep(Math.min(POLL_SECONDS * 1000, Math.max(0, deadline - now())));
    }
  }
  const images = {};
  if ('digests' in candidate) {
    for (const name of IMAGE_NAMES)
      images[name] = await readImage(env[`IMAGE_${name.toUpperCase()}`], candidate.digests[name], env.GH_TOKEN, fetchImpl);
  }
  let catalogsHead = null;
  try {
    catalogsHead = (await api('git/ref/heads/i18n/catalogs')).object?.sha ?? null;
  } catch {
    /* unknown: decidePromotion refuses */
  }
  let configHash = null;
  if (images.web?.staticAssetVersions) {
    try {
      configHash = configHashOf(images.web.staticAssetVersions);
    } catch {
      /* unknown: decidePromotion refuses */
    }
  }
  const decision = decidePromotion({ ...base, pulls, statuses, images, catalogsHead, expectedConfigHash: configHash });
  // The promoted web image's asset versions (its io.rmh.static-asset-versions label, from the tested tree): deploy.yml
  // checks those namespaces' completion markers on the CDN instead of syncing again.
  return decision.promoted
    ? { tree: base.tree, ...decision, staticAssetVersions: images.web?.staticAssetVersions ?? '' }
    : { tree: base.tree, ...decision };
}

/**
 * gatherAndDecide, never throwing: an error is a no that is not certain (a request deploy.yml's run may have
 * answered). `io` as for gatherAndDecide.
 */
export async function decideSafely(env, io = {}) {
  try {
    return await gatherAndDecide(env, io);
  } catch (error) {
    let tree = '';
    try {
      tree = (io.tree ?? (() => execFileSync('git', ['rev-parse', 'HEAD^{tree}'], { encoding: 'utf8' }).trim()))();
    } catch {
      /* no tree */
    }
    return { tree, promoted: false, certain: false, code: 'error', reason: `could not gather the evidence (${error instanceof Error ? error.message : error})` };
  }
}

/** The step outputs deploy.yml `changes` and ci-after-promotion.yml `decide` read. */
export function outputLines(result) {
  const line = (value) => String(value ?? '').replace(/[\r\n]+/g, ' ');
  const lines = [
    `promoted=${result.promoted}`,
    `certain=${result.certain}`,
    `code=${line(result.code)}`,
    `tree=${result.tree}`,
    `reason=${line(result.reason)}`,
  ];
  for (const name of IMAGE_NAMES) lines.push(`${name}=${result.digests?.[name] ?? ''}`);
  lines.push(`static_asset_versions=${line(result.staticAssetVersions)}`);
  lines.push(`pull_request=${Number.isSafeInteger(result.pull) && result.pull > 0 ? result.pull : ''}`);
  return lines;
}

/** The prefix of the notice reportLines writes; dora-metrics.mjs matches it. */
export const REPORT_PREFIX = 'promotion promoted=';

/**
 * The decision as the run keeps it: a notice annotation on the job, which dora-metrics.mjs reads back through the
 * check-run annotations API to count how often, and why, promotion said no; and a row in the step summary. The
 * annotation's message is `promotion promoted=<bool> certain=<bool> code=<code> reason=<reason>`.
 */
export function reportLines(result) {
  const sure = result.promoted || result.certain ? '' : ' (not certain)';
  const escape = (value) => String(value).replace(/%/g, '%25').replace(/\r/g, '%0D').replace(/\n/g, '%0A');
  const message = `${REPORT_PREFIX}${result.promoted} certain=${result.certain} code=${result.code} reason=${result.reason}`;
  return {
    annotation: `::notice title=Image promotion::${escape(message)}`,
    summary: [
      `Image promotion: **${result.promoted ? 'yes' : 'no'}**${sure}, ${result.reason}`,
      '',
      '| promoted | certain | code |',
      '| --- | --- | --- |',
      `| ${result.promoted} | ${result.certain} | \`${result.code}\` |`,
      '',
    ].join('\n'),
  };
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  const env = process.env;
  const result = await decideSafely(env);
  const sure = result.promoted || result.certain ? '' : ' (not certain)';
  process.stdout.write(`Promotion: ${result.promoted ? 'yes' : 'no'}${sure} (${result.reason})\n`);
  const report = reportLines(result);
  process.stdout.write(`${report.annotation}\n`);
  if (env.GITHUB_OUTPUT) appendFileSync(env.GITHUB_OUTPUT, `${outputLines(result).join('\n')}\n`);
  if (env.GITHUB_STEP_SUMMARY) appendFileSync(env.GITHUB_STEP_SUMMARY, `${report.summary}\n`);
}
