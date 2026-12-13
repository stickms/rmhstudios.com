import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import YAML from 'yaml';
import { GO_STATUS_CONTEXT, goCredit, readGoCredit } from '../../.github/scripts/go-credit.mjs';

// A push to main skips Bazel only when its pull request's go-test passed on exactly the push's tree (go-credit.mjs);
// web-ci posts that evidence only after go-test succeeded on a same-repository pull request.
const root = resolve(__dirname, '../..');
type Step = { name?: string; id?: string; run?: string; env?: Record<string, string>; if?: string; uses?: string };
type Job = { if?: string; needs?: string | string[]; uses?: string; with?: Record<string, string>; permissions?: Record<string, string>; steps?: Step[]; secrets?: unknown };
const workflow = (file: string) => YAML.parse(readFileSync(resolve(root, file), 'utf8')) as { jobs: Record<string, Job>; on: unknown };

const sha = 'a'.repeat(40);
const tree = 'b'.repeat(40);
const head = 'c'.repeat(40);
const repository = 'stickms/rmhstudios.com';
const pull = { merged_at: '2026-12-13T12:00:00Z', merge_commit_sha: sha, base: { ref: 'main' }, head: { sha: head, repo: { full_name: repository } } };
const vouch = { context: GO_STATUS_CONTEXT, state: 'success', description: `tree ${tree}`, creator: { login: 'github-actions[bot]' } };

describe('goCredit', () => {
  it('credits a push whose one merged pull request carries the Go status for this exact tree', () => {
    expect(goCredit({ sha, tree, repository, pulls: [pull], statuses: [vouch] })).toMatchObject({ credited: true, head });
  });

  it.each([
    ['another tree', { ...vouch, description: `tree ${'d'.repeat(40)}` }],
    ['a failed status', { ...vouch, state: 'failure' }],
    ['another context', { ...vouch, context: 'ci/verified-tree' }],
    ['a status someone else posted', { ...vouch, creator: { login: 'someone' } }],
  ])('runs Bazel for %s', (_, status) => {
    expect(goCredit({ sha, tree, repository, pulls: [pull], statuses: [status] }).credited).toBe(false);
  });

  it.each([
    ['no pull request', []],
    ['an unmerged one', [{ ...pull, merged_at: null }]],
    ['one merged as another commit', [{ ...pull, merge_commit_sha: 'e'.repeat(40) }]],
    ['one merged into another branch', [{ ...pull, base: { ref: 'next' } }]],
    ["a fork's", [{ ...pull, head: { sha: head, repo: { full_name: 'someone/fork' } } }]],
    ['two that claim the commit', [pull, { ...pull, head: { sha: 'f'.repeat(40), repo: { full_name: repository } } }]],
  ])('runs Bazel for %s', (_, pulls) => {
    expect(goCredit({ sha, tree, repository, pulls, statuses: [vouch] }).credited).toBe(false);
  });

  it('runs Bazel when the commit or tree is unknown', () => {
    expect(goCredit({ sha: '', tree, repository, pulls: [pull], statuses: [vouch] }).credited).toBe(false);
    expect(goCredit({ sha, tree: 'HEAD', repository, pulls: [pull], statuses: [vouch] }).credited).toBe(false);
  });
});

describe('readGoCredit', () => {
  const env = { GH_TOKEN: 't', GITHUB_REPOSITORY: repository, GITHUB_SHA: sha };
  const respond = (routes: Record<string, unknown>) => (async (url: string) => {
    const path = String(url).replace(`https://api.github.com/repos/${repository}/`, '');
    const key = Object.keys(routes).find((prefix) => path.startsWith(prefix));
    return key ? { ok: true, status: 200, json: async () => routes[key] } : { ok: false, status: 404, json: async () => ({}) };
  }) as unknown as typeof fetch;

  it("reads the push's pull request and its head commit's statuses", async () => {
    const fetch = respond({ [`commits/${sha}/pulls`]: [pull], [`commits/${head}/statuses`]: [vouch] });
    expect(await readGoCredit(env, { fetch, tree: () => tree })).toMatchObject({ credited: true });
  });

  it('answers no, without throwing, when a request fails', async () => {
    const fetch = respond({ [`commits/${sha}/pulls`]: [pull] });
    const result = await readGoCredit(env, { fetch, tree: () => tree });
    expect(result.credited).toBe(false);
    expect(result.reason).toContain('could not read the evidence');
  });
});

describe('the Go credit in the workflows', () => {
  const web = workflow('.github/workflows/web-ci.yml');
  const go = workflow('.github/workflows/go-test.yml');

  it('runs go-test on pull requests against their base, and vouches only after it passed on a same-repository one', () => {
    const job = web.jobs['go-test']!;
    expect(job.uses).toBe('./.github/workflows/go-test.yml');
    expect(job.if).toBe("github.event_name == 'pull_request'");
    expect(job.with).toEqual({ base: '${{ github.event.pull_request.base.sha }}' });
    const credit = web.jobs['go-credit']!;
    expect(credit.needs).toEqual(['changes', 'go-test']);
    expect(credit.if).toBe(
      "success() && github.event_name == 'pull_request' && github.event.pull_request.head.repo.full_name == github.repository && needs.changes.outputs.tree != ''",
    );
    expect(credit.permissions).toEqual({ statuses: 'write' });
    // It checks out nothing: one gh api call, naming the tree web-ci tested.
    expect(credit.steps).toHaveLength(1);
    expect(credit.steps![0]!.uses).toBeUndefined();
    expect(credit.steps![0]!.run).not.toMatch(/\b(pnpm|npm|npx|node|yarn|git)\b/);
    expect(credit.steps![0]!.run).toContain('-f context=ci/go-verified-tree -f description="tree ${TREE}"');
    expect(credit.steps![0]!.env?.TREE).toBe('${{ needs.changes.outputs.tree }}');
    // Not a required check: required-checks does not wait for it.
    expect(web.jobs['required-checks']!.needs).not.toContain('go-test');
  });

  it('asks go-credit.mjs only on a push, before the diff, and goes on to the diff on any other answer', () => {
    const changed = go.jobs['go-test']!.steps!.find((s) => s.id === 'changed')!;
    expect(changed.env).toEqual({ BEFORE: '${{ inputs.base || github.event.before }}', GH_TOKEN: '${{ github.token }}' });
    expect(changed.run).toContain('if [ "${GITHUB_EVENT_NAME:-}" = push ]; then');
    expect(changed.run).toContain('if [ "$credit" = credited ]; then echo "go=false" >> "$GITHUB_OUTPUT"; exit 0; fi');
    expect(changed.run!.indexOf('go-credit.mjs')).toBeLessThan(changed.run!.indexOf('go-changes.mjs'));
    expect(go.jobs['go-test']!.permissions).toEqual({ contents: 'read', 'pull-requests': 'read', statuses: 'read' });
  });
});
