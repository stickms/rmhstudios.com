/**
 * Promotion: a push to main ships the images its pull request built and tested (candidate-image.yml) instead of
 * building them again, only when every piece of evidence names the tree that landed (.github/scripts/promotion.mjs).
 * The decision is pure and tested here case by case; the workflow wiring around it is pinned below, because a
 * promotion that skips the checks on main is only sound while the pull-request side keeps producing the evidence
 * in that order.
 */
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import YAML from 'yaml';
import {
  decidePromotion,
  expectedConfigHash,
  readTreeImage,
  STATUS_CONTEXT,
  STATUS_CREATOR,
} from '../../.github/scripts/promotion.mjs';

const read = (file: string) => readFileSync(resolve(import.meta.dirname, '../..', file), 'utf8');
type Step = { name?: string; id?: string; if?: string; run?: string; uses?: string; env?: Record<string, string>; with?: Record<string, unknown> };
type Job = { if?: string; needs?: string | string[]; permissions?: Record<string, string>; steps?: Step[]; with?: Record<string, unknown>; outputs?: Record<string, string>; uses?: string };
const workflow = (file: string) => YAML.parse(read(file)) as { jobs: Record<string, Job> };

const sha = 'a'.repeat(40);
const tree = 'b'.repeat(40);
const head = 'c'.repeat(40);
const catalogs = 'd'.repeat(40);
const digest = (c: string) => `sha256:${c.repeat(64)}`;
const repository = 'owner/repo';

function evidence(overrides: Record<string, unknown> = {}) {
  return {
    eventName: 'push',
    ref: 'refs/heads/main',
    sha,
    tree,
    repository,
    pulls: [
      { number: 7, merged_at: '2026-12-08T00:00:00Z', merge_commit_sha: sha, base: { ref: 'main' }, head: { sha: head, repo: { full_name: repository } } },
    ],
    statuses: [{ context: STATUS_CONTEXT, state: 'success', description: `tree ${tree}`, creator: { login: STATUS_CREATOR } }],
    images: {
      web: { digest: digest('1'), catalogs, configHash: 'hash' },
      full: { digest: digest('2'), catalogs },
      exchange: { digest: digest('3') },
    },
    catalogsHead: catalogs,
    expectedConfigHash: 'hash',
    ...overrides,
  };
}

describe('the promotion decision', () => {
  it('promotes when every piece of evidence names this tree, and hands over the tested digests', () => {
    expect(decidePromotion(evidence())).toEqual({
      promoted: true,
      reason: `#7 tested tree ${tree}`,
      pull: 7,
      digests: { web: digest('1'), full: digest('2'), exchange: digest('3') },
    });
  });

  it.each([
    ['a manual run', { eventName: 'workflow_dispatch' }, 'workflow_dispatch run builds its own images'],
    ['another branch', { ref: 'refs/heads/next' }, 'is not main'],
    ['an unreadable tree', { tree: '' }, 'tree is unknown'],
    ['a direct push', { pulls: [] }, 'no same-repository pull request'],
    [
      'a fork',
      { pulls: [{ ...evidence().pulls[0], head: { sha: head, repo: { full_name: 'someone/fork' } } }] },
      'no same-repository pull request',
    ],
    ['an open pull request that contains the commit', { pulls: [{ ...evidence().pulls[0], merged_at: null }] }, 'no same-repository'],
    ['a pull request merged as another commit', { pulls: [{ ...evidence().pulls[0], merge_commit_sha: 'e'.repeat(40) }] }, 'no same-repository'],
    ['no web-ci status', { statuses: [] }, 'has no ci/verified-tree success'],
    ['a status for another tree', { statuses: [{ ...evidence().statuses[0], description: `tree ${'f'.repeat(40)}` }] }, 'has no ci/verified-tree'],
    ['a failed status', { statuses: [{ ...evidence().statuses[0], state: 'failure' }] }, 'has no ci/verified-tree'],
    ['a status someone else posted', { statuses: [{ ...evidence().statuses[0], creator: { login: 'mallory' } }] }, 'has no ci/verified-tree'],
    ['a missing tree tag', { images: { ...evidence().images, exchange: {} } }, 'exchange has no tree-'],
    ['catalogs that moved since the build', { catalogsHead: 'e'.repeat(40) }, 'web was built with catalogs'],
    ['catalogs that are unknown', { catalogsHead: null }, 'i18n/catalogs head is unknown'],
    ['changed production variables', { expectedConfigHash: 'other' }, 'production build variables differ'],
    ['an unknown config hash', { expectedConfigHash: null }, 'production build variables differ'],
  ])('refuses %s', (_label, overrides, reason) => {
    const decision = decidePromotion(evidence(overrides));
    expect(decision.promoted).toBe(false);
    expect(decision.reason).toContain(reason);
  });

  it('accepts the status among others, whatever their order', () => {
    const statuses = [
      { context: 'deploy/production', state: 'success', description: 'Deployed', creator: { login: STATUS_CREATOR } },
      { context: STATUS_CONTEXT, state: 'success', description: `tree ${'f'.repeat(40)}`, creator: { login: STATUS_CREATOR } },
      ...evidence().statuses,
    ];
    expect(decidePromotion(evidence({ statuses })).promoted).toBe(true);
  });
});

describe('reading a tree tag from the registry', () => {
  const index = {
    manifests: [
      { digest: digest('9'), platform: { os: 'linux', architecture: 'arm64' } },
      { digest: digest('8'), platform: { os: 'unknown', architecture: 'unknown' } },
    ],
  };
  const manifest = { config: { digest: digest('7') }, annotations: { 'io.rmh.catalogs-commit': catalogs } };
  const config = { config: { Labels: { 'io.rmh.public-config-hash': 'hash', 'io.rmh.static-asset-versions': '{}' } } };
  const respond = (body: unknown, status = 200, headers: Record<string, string> = {}) =>
    new Response(JSON.stringify(body), { status, headers });

  it('follows an index to the arm64 manifest and reads its annotation and labels', async () => {
    const urls: string[] = [];
    const fake = async (url: string) => {
      urls.push(url);
      if (url.includes('/token?')) return respond({ token: 't' });
      if (url.endsWith(`/manifests/tree-${tree}`)) return respond(index, 200, { 'docker-content-digest': digest('1') });
      if (url.endsWith(`/manifests/${digest('9')}`)) return respond(manifest);
      if (url.endsWith(`/blobs/${digest('7')}`)) return respond(config);
      return respond({}, 500);
    };
    expect(await readTreeImage('ghcr.io/owner/app', tree, 'token', fake as typeof fetch)).toEqual({
      digest: digest('1'),
      catalogs,
      configHash: 'hash',
      staticAssetVersions: '{}',
    });
    expect(urls[0]).toBe('https://ghcr.io/token?service=ghcr.io&scope=repository:owner/app:pull');
  });

  it('answers nothing for a tag that does not exist', async () => {
    const fake = async (url: string) => (url.includes('/token?') ? respond({ token: 't' }) : respond({}, 404));
    expect(await readTreeImage('ghcr.io/owner/app', tree, 'token', fake as typeof fetch)).toEqual({});
  });

  it('reads the expected config hash from the bake file with the image’s own asset versions', () => {
    const calls: unknown[][] = [];
    const run = (...args: unknown[]) => {
      calls.push(args);
      return JSON.stringify({ target: { web: { args: { PUBLIC_BUILD_CONFIG_HASH: 'from-bake' } } } });
    };
    expect(expectedConfigHash('{"music":"x"}', run as never)).toBe('from-bake');
    expect(calls[0]?.[1]).toEqual(['buildx', 'bake', '-f', 'docker-bake.hcl', '--print', 'web']);
    expect((calls[0]?.[2] as { env: Record<string, string> }).env.STATIC_ASSET_VERSIONS).toBe('{"music":"x"}');
  });

  it('answers promoted=false without the network on a manual run, and never fails', () => {
    const result = spawnSync(process.execPath, ['.github/scripts/promotion.mjs'], {
      cwd: resolve(import.meta.dirname, '../..'),
      env: { PATH: process.env.PATH ?? '', GITHUB_EVENT_NAME: 'workflow_dispatch', GITHUB_REF: 'refs/heads/main', GITHUB_SHA: sha },
      encoding: 'utf8',
    });
    expect(result.status).toBe(0);
    expect(result.stdout).toContain('Promotion: no (a workflow_dispatch run builds its own images)');
  });
});

describe('the evidence is produced in order on the pull request', () => {
  const candidate = workflow('.github/workflows/candidate-image.yml');
  const job = candidate.jobs['candidate-image']!;
  const steps = job.steps ?? [];
  const at = (name: string) => steps.findIndex((step) => step.name === name);

  it('keeps the required check’s job id, and asks for package writes only at job level', () => {
    expect(Object.keys(candidate.jobs)).toEqual(['candidate-image']);
    expect(job.permissions).toEqual({ contents: 'read', packages: 'write' });
    expect((YAML.parse(read('.github/workflows/candidate-image.yml')) as { permissions: unknown }).permissions).toEqual({ contents: 'read' });
  });

  it('builds with the production config the deploy build uses', () => {
    const build = steps[at('Build the production images')]!;
    const deployBuild = workflow('.github/workflows/deploy.yml').jobs.build!.steps!.find((s) => s.id === 'images')!;
    for (const name of Object.keys(deployBuild.env!).filter((key) => /^(VITE_|BETTER_AUTH|COMPOSE|DATABASE_URL|IMAGE_COMPRESSION)/.test(key)))
      expect(build.env?.[name], name).toBe(deployBuild.env![name]);
    expect(build.run).toContain('STATIC_ASSET_VERSIONS=$(node scripts/static-asset-versions.mjs)');
    expect(build.run).toContain('io.rmh.catalogs-commit');
    expect(build.env?.CANDIDATE_TAG).toBe('candidate-${{ steps.classify.outputs.tree }}');
  });

  it('pushes only for a same-repository pull request, and tags the tree only after the smoke and integration runs', () => {
    expect(steps[at('Determine whether an image can change')]!.run).toContain(
      'push=${{ github.event.pull_request.head.repo.full_name == github.repository }}',
    );
    const tag = at('Mark the tested images as this tree\'s');
    expect(tag).toBeGreaterThan(at('Boot the ARM64 Alpine candidate through its production primary'));
    expect(tag).toBeGreaterThan(at('Integration suite against the web image'));
    expect(tag).toBeGreaterThan(at('The exchange image runs (rmx-server refuses to start without its secret)'));
    expect(steps[tag]!.if).toContain("steps.classify.outputs.push == 'true'");
    expect(steps[tag]!.run).toMatch(/imagetools create --prefer-index=false -t "\$\{IMAGE_WEB\}:tree-\$\{TREE\}" "\$\{IMAGE_WEB\}@\$\{WEB\}"/);
    for (const image of ['FULL', 'EXCHANGE']) expect(steps[tag]!.run).toContain(`"\${IMAGE_${image}}:tree-\${TREE}"`);
  });

  it('runs the integration suite against the tested web digest', () => {
    expect(steps[at('Integration suite against the web image')]!.env?.WEB_REF).toContain('steps.images.outputs.web');
    expect(read('scripts/ci/integration-against-image.sh')).toContain('pnpm test:integration');
  });

  it('has web-ci vouch for the same tree, only after the verification and only for this repository', () => {
    const web = workflow('.github/workflows/web-ci.yml');
    expect(web.jobs.changes!.steps!.find((s) => s.id === 'tree')!.run).toContain("git rev-parse 'HEAD^{tree}'");
    const required = web.jobs['required-checks']!;
    expect(required.permissions).toMatchObject({ statuses: 'write' });
    const vouch = required.steps!.find((s) => s.name === 'Vouch for the tested tree')!;
    expect(required.steps!.indexOf(vouch)).toBeGreaterThan(0);
    expect(vouch.if).toContain('success()');
    expect(vouch.if).toContain('github.event.pull_request.head.repo.full_name == github.repository');
    expect(vouch.run).toContain(`context=${STATUS_CONTEXT}`);
    expect(vouch.run).toContain('description="tree ${TREE}"');
    expect(vouch.env?.HEAD_SHA).toBe('${{ github.event.pull_request.head.sha }}');
  });
});

describe('main ships promoted images through the same gate', () => {
  const deploy = workflow('.github/workflows/deploy.yml');
  const raw = read('.github/workflows/deploy.yml');

  it('decides in the changes job, with read-only permissions', () => {
    const changes = deploy.jobs.changes!;
    expect(changes.permissions).toEqual({ contents: 'read', packages: 'read', 'pull-requests': 'read', statuses: 'read' });
    expect(changes.steps!.find((s) => s.id === 'promotion')!.run).toBe('node .github/scripts/promotion.mjs');
    expect(changes.outputs?.promoted).toBe("${{ steps.promotion.outputs.promoted == 'true' }}");
  });

  it('skips the pull request’s checks on main only when promoted, and still runs the whole suite after', () => {
    expect(deploy.jobs.ci!.with!.checks).toContain("needs.changes.outputs.promoted != 'true'");
    expect(deploy.jobs.integration!.with!.frontend).toContain("needs.changes.outputs.promoted != 'true'");
    const after = deploy.jobs['ci-after-promotion']!;
    expect(after.if).toBe("needs.changes.outputs.promoted == 'true'");
    expect(after.with).toEqual({ checks: true, frontend: false });
    expect(deploy.jobs['deploy-gate']!.needs).not.toContain('ci-after-promotion');
  });

  it('retags the promoted digests instead of building, and reports them as the build’s outputs', () => {
    const build = deploy.jobs.build!;
    const promote = build.steps!.find((s) => s.id === 'promote')!;
    expect(promote.if).toBe("needs.changes.outputs.promoted == 'true'");
    expect(promote.run).toContain('imagetools create --prefer-index=false -t "${IMAGE_WEB}:${GIT_SHA}" -t "${IMAGE_WEB}:latest" "${IMAGE_WEB}@${WEB}"');
    for (const name of ['images', undefined]) {
      const step = build.steps!.find((s) => (name ? s.id === name : s.name === 'Smoke the published production images'))!;
      expect(step.if).toBe("needs.changes.outputs.promoted != 'true'");
    }
    expect(build.outputs?.web_digest).toBe('${{ steps.images.outputs.web || steps.promote.outputs.web }}');
    expect(build.outputs?.exchange_digest).toBe('${{ steps.images.outputs.exchange || steps.promote.outputs.exchange }}');
  });

  it('asks the VPS to prefetch as soon as the images exist, without ever failing the build', () => {
    const steps = deploy.jobs.build!.steps!;
    const prefetch = steps.findIndex((s) => s.run === 'node .github/scripts/release-webhook.mjs prefetch');
    expect(prefetch).toBeGreaterThan(steps.findIndex((s) => s.id === 'images'));
    expect(prefetch).toBeLessThan(steps.findIndex((s) => s.name === 'Smoke the published production images'));
    expect(raw).toMatch(/release-webhook\.mjs prefetch/);
    const step = steps[prefetch] as Step & { 'continue-on-error'?: boolean; 'timeout-minutes'?: number };
    expect(step['continue-on-error']).toBe(true);
    expect(step['timeout-minutes']).toBeLessThanOrEqual(2);
  });
});

/** The deploy gate's decision script, run with the needs' results. */
function gate(env: Record<string, string>) {
  const steps = workflow('.github/workflows/deploy.yml').jobs['deploy-gate']!.steps!;
  const run = steps.find((s) => s.id === 'decide')!.run!;
  const result = spawnSync('/bin/bash', ['-c', run], {
    env: { PATH: '/usr/bin:/bin', GITHUB_OUTPUT: '/dev/null', CHANGES: 'success', CANDIDATE: 'true', PROMOTED: 'false', CI_RESULT: 'success', INTEGRATION: 'success', GO: 'success', BUILD: 'success', ASSETS: 'success', ...env },
    encoding: 'utf8',
  });
  return /Gate state: (\w+)/.exec(result.stdout)?.[1];
}

describe('the deploy gate', () => {
  it.each([
    [{}, 'ship'],
    [{ PROMOTED: 'true' }, 'ship'],
    [{ PROMOTED: 'true', CI_RESULT: 'skipped', INTEGRATION: 'skipped' }, 'ship'],
    [{ CI_RESULT: 'skipped' }, 'fail'],
    [{ INTEGRATION: 'skipped' }, 'fail'],
    [{ PROMOTED: 'true', CI_RESULT: 'failure' }, 'fail'],
    [{ PROMOTED: 'true', BUILD: 'failure' }, 'fail'],
    [{ PROMOTED: 'true', ASSETS: 'failure' }, 'fail'],
    [{ PROMOTED: 'true', GO: 'failure' }, 'fail'],
    [{ CANDIDATE: 'false', BUILD: 'skipped', ASSETS: 'skipped' }, 'skip'],
    [{ CHANGES: 'failure' }, 'fail'],
  ])('%o -> %s', (env, state) => {
    expect(gate(env)).toBe(state);
  });
});
