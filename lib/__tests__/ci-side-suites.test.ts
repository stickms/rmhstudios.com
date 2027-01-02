import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import YAML from 'yaml';
import { classifyFiles } from '../../.github/scripts/classify-change.mjs';
import { decide, relevantPaths } from '../../.github/scripts/nightly-changes.mjs';

const root = resolve(import.meta.dirname, '../..');
const read = (file: string) => readFileSync(resolve(root, file), 'utf8');
const suites = (...files: string[]) => classifyFiles(files).suites;

/**
 * The unit suites outside the main one (product, toolbox, tf2) run inside ci-checks.yml's `test` shards, and
 * classify-change.mjs says which of them a change can reach. A suite nobody names is a suite that never runs.
 */
describe('the suites a pull request runs beside the main one', () => {
  it('are those whose inputs changed', () => {
    expect(suites('docs/testing.md', 'web-rs/crates/ui/src/lib.rs', 'go-services/a.go')).toBe('');
    expect(suites('components/feed/PageLayout.tsx')).toBe('product');
    expect(suites('lib/toolbox/units.ts')).toBe('product toolbox');
    expect(suites('lib/tf2-game/world/map-collision.ts')).toBe('product tf2');
    expect(suites('scripts/tf2-game/models.py')).toBe('tf2');
    expect(suites('public/tf2-hud/base/resource/ui/teammenu.res')).toBe('tf2');
  });

  it('are all of them for an install, the shards themselves, or an unknown diff', () => {
    for (const file of ['package.json', 'pnpm-lock.yaml', '.github/workflows/ci-checks.yml', '.github/scripts/classify-change.mjs'])
      expect(suites(file), file).toBe('product toolbox tf2');
    expect(suites()).toBe('product toolbox tf2');
  });

  it('count every file of the engine project and the core project it imports as the TF2 suite’s', () => {
    for (const config of ['tsconfig.engine.json', 'tsconfig.core.json']) {
      const { include } = JSON.parse(read(config).replace(/^\s*\/\/.*$/gm, '')) as { include: string[] };
      expect(include.length).toBeGreaterThan(5);
      for (const pattern of include)
        expect(suites(pattern.replace('**/*', 'some/module.ts')), `${config}: ${pattern}`).toContain('tf2');
      expect(suites(config)).toContain('tf2');
    }
  });

  it('each have a step in the test shards, and web-ci names them', () => {
    const ci = YAML.parse(read('.github/workflows/ci-checks.yml'));
    const steps = ci.jobs.test.steps as { if?: string; run?: string }[];
    const shards = ci.jobs.test.strategy.matrix.shard as number[];
    for (const suite of suites().split(' ')) {
      const step = steps.find((s) => s.run === `pnpm test:${suite}`);
      expect(step?.if, suite).toContain(`contains(inputs.suites, '${suite}')`);
      const shard = Number(/matrix\.shard == (\d+)/.exec(step!.if!)![1]);
      expect(shards, suite).toContain(shard);
    }
    const web = YAML.parse(read('.github/workflows/web-ci.yml'));
    expect(web.jobs.changes.outputs.suites).toBe('${{ steps.classify.outputs.suites }}');
    expect(web.jobs.checks.with.suites).toBe('${{ needs.changes.outputs.suites }}');
  });
});

describe('a night with nothing new to test', () => {
  const base = 'a'.repeat(40);
  const night = { sunday: false, paths: ['features/balatro/**'], base, changed: () => [] as string[] };

  it('is skipped, but never on a Sunday or in doubt', () => {
    expect(decide(night).run).toBe(false);
    expect(decide({ ...night, changed: () => ['features/balatro/engine/a.ts'] }).run).toBe(true);
    expect(decide({ ...night, sunday: true }).run).toBe(true);
    expect(decide({ ...night, base: '' }).run).toBe(true);
    expect(decide({ ...night, paths: [] }).run).toBe(true);
  });

  it('is judged by the paths a pull request is', () => {
    const file = read('.github/workflows/balatro-mp-tests.yml');
    const wf = YAML.parse(file);
    expect(relevantPaths(file)).toEqual(wf.on.pull_request.paths);
    expect(relevantPaths(file)).toContain('features/balatro/engine/**');
    // Every job but the gate asks it, and runs unless the answer was a plain no.
    for (const [id, job] of Object.entries(wf.jobs as Record<string, { needs?: string | string[]; if?: string }>)) {
      if (id === 'gate') continue;
      expect([job.needs].flat(), id).toContain('gate');
      expect(job.if, id).toContain("needs.gate.outputs.run != 'false'");
    }
  });
});
