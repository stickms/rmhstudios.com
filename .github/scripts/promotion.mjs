/**
 * May this push to main ship the images its pull request already built and tested, instead of building them again?
 * (deploy.yml `changes` job and ci-after-promotion.yml `decide`; the decision is `decidePromotion`, everything else
 * here is I/O.)
 *
 * The evidence, in the order it is produced:
 *  - candidate-image.yml `build` builds the pull request's merge ref with the production build config and, for a
 *    same-repository pull request, pushes web, full and exchange as `<image>:candidate-<tree>`, and hands the three
 *    pushed digests to the next jobs as outputs.
 *  - `test` pulls those digests and runs the production smoke, the exchange check and the integration suite.
 *  - Only when `build` and `test` both succeeded does the final `candidate-image` job post three commit statuses on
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
 * The `tree-<tree>` tags the final job also adds are for people reading the registry; nothing here reads them.
 *
 * What the evidence proves, and who can write it:
 *  - A status counts only if github-actions[bot] posted it, which means a workflow job in this repository whose
 *    GITHUB_TOKEN had `statuses: write`. In pull_request workflows exactly two jobs hold that, and neither runs
 *    dependency code: candidate-image.yml `candidate-image` (no checkout, no repository code) and web-ci.yml
 *    `required-checks` (no checkout; an inline check of the needs). lib/__tests__/ci-promotion.test.ts pins both
 *    and fails if any other pull_request job asks for `statuses: write` or `packages: write`. On main,
 *    deploy.yml `release-completion` posts deploy/production.
 *  - Dependency code (pnpm install, postinstall, the integration suite) runs only in `test`, whose token can read
 *    packages and contents and write nothing. `build`, which can push packages, runs no dependency code on the
 *    runner: its host steps use node builtins and git only, and its registry login lives in a DOCKER_CONFIG under
 *    RUNNER_TEMP that only setup-buildx and the bake read and that is deleted right after. Dockerfile RUN steps run
 *    inside BuildKit containers, which never see the runner's credentials.
 *  - No job that can write packages or statuses restores an Actions cache. Dependency code in any job of a pull
 *    request (web-ci, `test`) can save entries in that pull request's cache scope, and actions/cache extracts a tar
 *    that can write outside its path, so a restore there would run that code with the write token. The image-variant
 *    seed is restored by candidate-image `seed`, which holds no write token, and reaches `build` as an artifact
 *    (download-artifact refuses entries outside its directory); its files only reach the BuildKit context of the
 *    pull request's own image. The test pins this too.
 *  - A dependency compromised in one pull request can therefore neither post a status nor push an image, and so
 *    cannot get another tree promoted.
 *  - Anyone who can write `packages` can move a tag, but not what a digest names, so the tags are not evidence.
 *  - A fork's token is read-only whatever a workflow asks for: a fork pushes nothing, posts nothing and never
 *    promotes.
 *  - Same-repository writers are trusted as they are everywhere in this repository: they can already change the
 *    workflows a pull request runs. So are the third-party actions the write jobs use, each pinned to a commit.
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
 * a fork's run can post nothing. Whether a run exists or is still going only decides whether to wait and how sure a
 * no is; it is never evidence. A failed request during the wait is retried until the deadline.
 *
 * Any doubt, error or missing piece answers `promoted=false`, which is the full path: build, smoke and check on
 * main. This script never fails the job. Each answer also says whether it is `certain`: a no that rests only on
 * evidence that does not change after the push (the event, the pull request, its statuses, the tree) is certain; a
 * no from an error, the registry, the catalogs or the variables is not, because deploy.yml may have read them
 * differently a moment earlier; nor is a no about the candidate statuses once the head commit has a candidate run:
 * the two workflows' waits end at different moments, and a re-run of that run (by hand, after a failure) can post a
 * set one of them sees and the other does not. A promoted tree therefore never skips the suite on main. ci-after-promotion.yml runs the full suite unless the answer is a certain no.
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
    if (!mine.length) return { reason: `no ${context} status` };
    const foreign = mine.find((status) => status.creator?.login !== STATUS_CREATOR);
    if (foreign) return { reason: `${context} was posted by ${foreign.creator?.login || '(unknown)'}, not ${STATUS_CREATOR}` };
    // A stable sort: statuses without an id keep the API's newest-first order.
    const [status] = [...mine].sort((a, b) => (Number.isInteger(b.id) ? b.id : 0) - (Number.isInteger(a.id) ? a.id : 0));
    if (status.state !== 'success') return { reason: `${context} is ${status.state}` };
    const match = CANDIDATE_DESCRIPTION.exec(status.description ?? '');
    if (!match) return { reason: `${context} has a malformed description` };
    if (match[1] !== tree) return { reason: `${context} names tree ${match[1]}, not ${tree}` };
    if (!status.target_url) return { reason: `${context} names no run` };
    runs.add(status.target_url);
    digests[name] = match[2];
  }
  if (runs.size > 1) return { reason: `the newest candidate statuses come from different runs (${[...runs].join(', ')})` };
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
 *   candidateRun?: boolean,
 * }} evidence `images` is what the registry holds at the digests the candidate statuses name. `candidateRun`: the
 * head commit has a candidate-image run from this repository (running or finished), which a re-run can make post.
 * @returns {{ promoted: boolean, certain: boolean, reason: string, pull?: number, digests?: Record<string, string> }}
 * `certain` is false for a no that rests on evidence read from the registry, the catalogs branch or the variables,
 * which may have read differently in deploy.yml's run (see the header).
 */
export function decidePromotion(evidence) {
  const no = (reason) => ({ promoted: false, certain: true, reason });
  const unsure = (reason) => ({ promoted: false, certain: false, reason });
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
  if (!vouchedFor(evidence.statuses, evidence.tree)) return no(`#${pull.number} has no ${STATUS_CONTEXT} success for tree ${evidence.tree}`);
  const candidate = candidateDigests(evidence.statuses, evidence.tree);
  if (!('digests' in candidate)) {
    // A run still going, or a re-run of a finished one, may post statuses after this answer: not certain.
    if (evidence.candidateRun) return unsure(`#${pull.number}: ${candidate.reason} (the head commit has a candidate run)`);
    return no(`#${pull.number}: ${candidate.reason}`);
  }
  const { digests } = candidate;
  for (const name of IMAGE_NAMES) {
    if (evidence.images[name]?.digest !== digests[name]) return unsure(`${name} ${digests[name]} is not in the registry`);
  }
  const compression = evidence.expectedCompression;
  if (!compression || !COMPRESSIONS.includes(compression)) return unsure(`the expected layer compression ${compression || '(unset)'} is not zstd or gzip`);
  for (const name of IMAGE_NAMES) {
    const built = evidence.images[name]?.compression;
    if (built !== compression) return unsure(`${name} has ${built || 'unknown'} layers, main builds ${compression}`);
  }
  if (!evidence.catalogsHead || !SHA.test(evidence.catalogsHead)) return unsure('the i18n/catalogs head is unknown');
  for (const name of ['web', 'full']) {
    const catalogs = evidence.images[name]?.catalogs;
    if (catalogs !== evidence.catalogsHead)
      return unsure(`${name} was built with catalogs ${catalogs || '(unrecorded)'}, i18n/catalogs is now ${evidence.catalogsHead}`);
  }
  const built = evidence.images.web?.configHash;
  if (!built || !evidence.expectedConfigHash || built !== evidence.expectedConfigHash)
    return unsure('the production build variables differ from the ones the candidate was built with');
  return { promoted: true, certain: true, reason: `#${pull.number} tested tree ${evidence.tree}`, pull: pull.number, digests };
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

/**
 * What the registry holds at `<image>@<digest>`: the digest itself once the manifest is fetched and hashes to it, and
 * from the arm64 platform manifest the catalogs annotation, the layers' compression and the config labels. `image`
 * is `ghcr.io/<owner>/<name>`. A digest the registry does not have answers `{}`.
 */
export async function readImage(image, digest, token, fetchImpl = fetch) {
  if (!DIGEST.test(digest ?? '')) return {};
  const [host, ...rest] = image.split('/');
  const name = rest.join('/');
  const auth = await json(fetchImpl, `https://${host}/token?service=${host}&scope=repository:${name}:pull`, {
    Authorization: `Basic ${Buffer.from(`x-access-token:${token}`).toString('base64')}`,
  });
  const bearer = { Authorization: `Bearer ${auth.body.token}` };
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
    configHash: labels['io.rmh.public-config-hash'],
    staticAssetVersions: labels['io.rmh.static-asset-versions'],
    compression: layerCompression(manifest.layers),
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
  // The head commit's candidate-image runs from this repository (a fork's run posts nothing): whether there is one,
  // and whether one is still queued or running. Only ever a reason to wait, or to be unsure of a no.
  const candidateRuns = async () => {
    const { workflow_runs: all = [] } = await api(
      `actions/workflows/${CANDIDATE_WORKFLOW}/runs?head_sha=${head}&event=pull_request&per_page=100`,
    );
    const runs = all.filter((run) => run.head_repository?.full_name === base.repository);
    return { exists: runs.length > 0, running: runs.some((run) => RUNNING.has(run.status)) };
  };
  let statuses = await readStatuses();
  let candidate = candidateDigests(statuses, base.tree);
  let candidateRun = false;
  // Waiting is for a tree web-ci vouched for: without ci/verified-tree the answer is a certain no whatever the
  // candidate posts (a merge that bypassed the required checks), so the deploy does not stall for it.
  if (!('digests' in candidate) && vouchedFor(statuses, base.tree)) {
    const now = io.now ?? Date.now;
    const sleep = io.sleep ?? ((ms) => new Promise((done) => setTimeout(done, ms)));
    const log = io.log ?? ((line) => process.stdout.write(`${line}\n`));
    const deadline = now() + waitSeconds(env.PROMOTION_WAIT_SECONDS) * 1000;
    for (;;) {
      let running = true;
      try {
        // Whether the run is going is read before the statuses: a run attempt seen finished posted everything it
        // will post before that read, so the statuses read after it are that attempt's final set.
        const runs = await candidateRuns();
        candidateRun ||= runs.exists;
        running = runs.running;
        statuses = await readStatuses();
        candidate = candidateDigests(statuses, base.tree);
      } catch (error) {
        // One failed request does not throw the wait away; at the deadline it is an uncertain no.
        if (now() >= deadline) throw error;
        log(`Promotion: a request failed while waiting (${error instanceof Error ? error.message : error}); retrying`);
      }
      if ('digests' in candidate || !running) break;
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
  return {
    tree: base.tree,
    ...decidePromotion({ ...base, pulls, statuses, images, catalogsHead, expectedConfigHash: configHash, candidateRun }),
  };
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
    return { tree, promoted: false, certain: false, reason: `could not gather the evidence (${error instanceof Error ? error.message : error})` };
  }
}

/** The step outputs deploy.yml `changes` and ci-after-promotion.yml `decide` read. */
export function outputLines(result) {
  const lines = [
    `promoted=${result.promoted}`,
    `certain=${result.certain}`,
    `tree=${result.tree}`,
    `reason=${result.reason.replace(/[\r\n]+/g, ' ')}`,
  ];
  for (const name of IMAGE_NAMES) lines.push(`${name}=${result.digests?.[name] ?? ''}`);
  return lines;
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  const env = process.env;
  const result = await decideSafely(env);
  const sure = result.promoted || result.certain ? '' : ' (not certain)';
  process.stdout.write(`Promotion: ${result.promoted ? 'yes' : 'no'}${sure} (${result.reason})\n`);
  if (env.GITHUB_OUTPUT) appendFileSync(env.GITHUB_OUTPUT, `${outputLines(result).join('\n')}\n`);
  if (env.GITHUB_STEP_SUMMARY)
    appendFileSync(env.GITHUB_STEP_SUMMARY, `Image promotion: **${result.promoted ? 'yes' : 'no'}**${sure}, ${result.reason}\n`);
}
