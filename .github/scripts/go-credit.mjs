/**
 * Did this push's pull request already pass the Go tests on exactly this tree? go-test.yml asks it on a push to main,
 * before it checks out and runs Bazel; a yes skips them (the job still succeeds, so deploy-gate and release-promoted
 * read the same result).
 *
 * The evidence is web-ci's `go-credit` job: after go-test.yml passed on a same-repository pull request's merge ref, it
 * posts ci/go-verified-tree with the description `tree <tree>` on the pull request's head commit. A Bazel test reads
 * only files, so the same tree is the same test; the ruleset's strict up-to-date checks make the commit that lands
 * carry the tested merge ref's tree, and the tree is compared here anyway, so a merge that bypassed them still runs
 * Bazel unless its own tree was tested. The pull request is found as promotion.mjs finds it: merged as this commit,
 * into main, from this repository. Any doubt (no such pull request, a failed request, no matching status) is a no.
 *
 * Usage: node .github/scripts/go-credit.mjs  (GH_TOKEN, GITHUB_REPOSITORY, GITHUB_SHA). Prints `credited` or `not
 * credited: <reason>`, and always exits 0.
 */
import { execFileSync } from 'node:child_process';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { STATUS_CREATOR } from './promotion.mjs';

export const GO_STATUS_CONTEXT = 'ci/go-verified-tree';
const SHA = /^[0-9a-f]{40}$/;

/**
 * @param {{ sha: string, tree: string, repository: string,
 *   pulls: Array<{ merged_at?: string | null, merge_commit_sha?: string | null, base?: { ref?: string },
 *                  head?: { sha?: string, repo?: { full_name?: string } | null } }>,
 *   statuses?: Array<{ context?: string, state?: string, description?: string, creator?: { login?: string } | null }> }} evidence
 * @returns {{ credited: boolean, reason: string, head?: string }}
 */
export function goCredit({ sha, tree, repository, pulls, statuses = [] }) {
  if (!SHA.test(sha ?? '') || !SHA.test(tree ?? '')) return { credited: false, reason: 'the commit or its tree is unknown' };
  const merged = pulls.filter(
    (pr) =>
      pr.merged_at &&
      pr.merge_commit_sha === sha &&
      pr.base?.ref === 'main' &&
      pr.head?.repo?.full_name === repository &&
      SHA.test(pr.head?.sha ?? ''),
  );
  if (merged.length !== 1) return { credited: false, reason: merged.length ? 'more than one pull request claims this commit' : 'no same-repository pull request merged as this commit' };
  const head = merged[0].head.sha;
  const vouched = statuses.some(
    (status) =>
      status.context === GO_STATUS_CONTEXT &&
      status.state === 'success' &&
      status.description === `tree ${tree}` &&
      status.creator?.login === STATUS_CREATOR,
  );
  return vouched
    ? { credited: true, reason: `the pull request's Go test passed on tree ${tree}`, head }
    : { credited: false, reason: `no ${GO_STATUS_CONTEXT} success for tree ${tree} on ${head}`, head };
}

/** Reads the evidence from the API and decides; never throws. `io.fetch` and `io.tree` are for tests. */
export async function readGoCredit(env, io = {}) {
  try {
    const fetchImpl = io.fetch ?? fetch;
    const tree = (io.tree ?? (() => execFileSync('git', ['rev-parse', 'HEAD^{tree}'], { encoding: 'utf8' }).trim()))();
    const api = async (path) => {
      const response = await fetchImpl(`https://api.github.com/repos/${env.GITHUB_REPOSITORY}/${path}`, {
        headers: { Authorization: `Bearer ${env.GH_TOKEN}`, Accept: 'application/vnd.github+json', 'X-GitHub-Api-Version': '2022-11-28' },
      });
      if (!response.ok) throw new Error(`${path}: HTTP ${response.status}`);
      return response.json();
    };
    const evidence = { sha: env.GITHUB_SHA ?? '', tree, repository: env.GITHUB_REPOSITORY ?? '', pulls: [] };
    if (!SHA.test(evidence.sha)) return goCredit(evidence);
    evidence.pulls = await api(`commits/${evidence.sha}/pulls`);
    const first = goCredit(evidence);
    if (!first.head) return first;
    const statuses = [];
    for (let page = 1; page <= 10; page++) {
      const batch = await api(`commits/${first.head}/statuses?per_page=100&page=${page}`);
      statuses.push(...batch);
      if (batch.length < 100) break;
    }
    return goCredit({ ...evidence, statuses });
  } catch (error) {
    return { credited: false, reason: `could not read the evidence (${error instanceof Error ? error.message : error})` };
  }
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  const result = await readGoCredit(process.env);
  process.stdout.write(result.credited ? 'credited\n' : `not credited: ${result.reason}\n`);
}
