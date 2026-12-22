/**
 * The on-call watchdog's deploy (.github/workflows/oncall-watchdog.yml) holds a Cloudflare Workers token. wrangler
 * and everything under it come from deploy/oncall-watchdog's own pnpm-lock.yaml, installed frozen, so no package is
 * resolved fresh in that job: `npx wrangler@<version>` pinned only wrangler itself and let a malicious patch release
 * of any of its dependencies run beside the token.
 */
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import YAML from 'yaml';

const root = resolve(import.meta.dirname, '../..');
const read = (path: string) => readFileSync(resolve(root, path), 'utf8');

type Step = { name?: string; uses?: string; run?: string; with?: Record<string, unknown>; env?: Record<string, string>; 'working-directory'?: string };
type Job = { steps: Step[]; environment?: string };
const workflow = YAML.parse(read('.github/workflows/oncall-watchdog.yml')) as { jobs: Record<string, Job> };
const INSTALL = 'pnpm install --frozen-lockfile --ignore-workspace';

describe('oncall-watchdog deploy', () => {
  it('never fetches a package outside a lockfile', () => {
    for (const job of Object.values(workflow.jobs))
      for (const step of job.steps) expect(step.run ?? '').not.toMatch(/\b(npx|pnpm dlx|npm exec|yarn dlx)\b/);
  });

  it('installs wrangler from the watchdog lockfile before the token is in any step, and runs that copy', () => {
    const steps = workflow.jobs.deploy!.steps;
    const install = steps.findIndex((s) => s.run === INSTALL);
    const deploy = steps.findIndex((s) => s.env?.CLOUDFLARE_API_TOKEN);
    expect(install).toBeGreaterThanOrEqual(0);
    expect(steps[install]!['working-directory']).toBe('deploy/oncall-watchdog');
    expect(install).toBeLessThan(deploy);
    expect(steps.filter((s) => s.env?.CLOUDFLARE_API_TOKEN)).toHaveLength(1);
    expect(steps[deploy]!['working-directory']).toBe('deploy/oncall-watchdog');
    expect(steps[deploy]!.run).toContain('./node_modules/.bin/wrangler deploy');
    // The job that holds the token restores no cache and leaves no git credentials behind.
    for (const step of steps) expect(step.with?.cache, step.uses).toBeUndefined();
    for (const step of steps.filter((s) => s.uses?.startsWith('actions/checkout@')))
      expect(step.with?.['persist-credentials']).toBe(false);
    // The PR's dry run bundles with the same install.
    expect(workflow.jobs.test!.steps.some((s) => s.run === INSTALL && s['working-directory'] === 'deploy/oncall-watchdog')).toBe(true);
  });

  it('pins wrangler to one exact version, recorded with its integrity hash', () => {
    const pkg = JSON.parse(read('deploy/oncall-watchdog/package.json')) as {
      devDependencies: Record<string, string>;
    };
    const version = pkg.devDependencies.wrangler!;
    expect(version).toMatch(/^\d+\.\d+\.\d+$/);
    const lock = read('deploy/oncall-watchdog/pnpm-lock.yaml');
    expect(lock).toContain(`specifier: ${version}\n        version: ${version}`);
    expect(lock).toMatch(new RegExp(`\\n  wrangler@${version.replaceAll('.', '\\.')}:\\n    resolution: \\{integrity: sha512-`));
    // Only these may run install scripts.
    const settings = YAML.parse(read('deploy/oncall-watchdog/pnpm-workspace.yaml')) as { allowBuilds: Record<string, boolean> };
    expect(Object.keys(settings.allowBuilds).filter((name) => settings.allowBuilds[name])).toEqual(['esbuild', 'workerd']);
  });
});
