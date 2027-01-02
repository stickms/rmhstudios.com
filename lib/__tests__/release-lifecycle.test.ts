import { afterEach, describe, expect, it } from 'vitest';
import { mkdtempSync, readFileSync, rmSync, writeFileSync, mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import {
  recordRelease,
  readState,
  promoteRelease,
  restoreRelease,
  recordStep,
  recordSteps,
  recordBakeEnd,
} from '../../deploy/release-state.mjs';
import { staticAssetVersions, parseAssetVersions } from '../../scripts/static-asset-versions.mjs';
import { releaseSummary } from '../../.github/scripts/release-webhook.mjs';
import { classifyFiles } from '../../.github/scripts/classify-change.mjs';
import { createRequire } from 'node:module';

const directories: string[] = [];
function temporary() {
  const dir = mkdtempSync(join(tmpdir(), 'rmh-release-'));
  directories.push(dir);
  return dir;
}
afterEach(() => {
  for (const dir of directories.splice(0)) rmSync(dir, { recursive: true, force: true });
});
const first = 'a'.repeat(40);
const second = 'b'.repeat(40);

describe('durable release fencing', () => {
  it('keeps checkout/candidate progress separate from serving identity', () => {
    const dir = temporary();
    recordRelease(dir, 'release-a', first, 'queued', 1000);
    expect(readState(dir, 'live')).toBeNull();
    recordRelease(dir, 'release-a', first, 'pulled', 2000);
    expect(readState(dir, 'live')).toBeNull();
    promoteRelease(dir, 'release-a', '');
    recordRelease(dir, 'release-b', second, 'fetched', 3000);
    expect(readState(dir, 'live')?.sha).toBe(first);
    expect(readState(dir, 'release-b')?.previous?.sha).toBe(first);
  });
  it('refuses a changed SHA, path traversal and reserved ledger names', () => {
    const dir = temporary();
    recordRelease(dir, 'release-a', first, 'queued');
    expect(() => recordRelease(dir, 'release-a', second, 'pulled')).toThrow('SHA cannot change');
    for (const id of ['../live', 'live', 'release-/../../x'])
      expect(() => recordRelease(dir, id, first, 'queued')).toThrow();
  });
  it('rejects stale promotion and rollback after another release is serving', () => {
    const dir = temporary();
    recordRelease(dir, 'release-a', first, 'queued');
    promoteRelease(dir, 'release-a', '');
    recordRelease(dir, 'release-b', second, 'queued');
    promoteRelease(dir, 'release-b', 'release-a');
    expect(() => restoreRelease(dir, 'release-a')).toThrow('newer release');
    recordRelease(dir, 'release-c', first, 'queued');
    expect(() => promoteRelease(dir, 'release-c', 'release-a')).toThrow('Live release changed');
    restoreRelease(dir, 'release-b');
    expect(readState(dir, 'live')?.id).toBe('release-a');
    expect(JSON.parse(readFileSync(join(dir, 'live.json'), 'utf8')).sha).toBe(first);
  });
  it('captures the rollback target after queued releases acquire the lock', () => {
    const dir = temporary();
    recordRelease(dir, 'release-a', first, 'queued');
    recordRelease(dir, 'release-b', second, 'queued');
    promoteRelease(dir, 'release-a', '');
    recordRelease(dir, 'release-b', second, 'lock-acquired');
    promoteRelease(dir, 'release-b', 'release-a');
    restoreRelease(dir, 'release-b');
    expect(readState(dir, 'live')?.sha).toBe(first);
  });
  it('records the sequences deploy.sh actually writes, including a twice-recorded rollback', () => {
    const dir = temporary();
    const sequences: Record<string, string[]> = {
      // fetch → … → hotswap bake marker → traffic-moved → health → validated → success
      'release-ok': [
        'queued',
        'lock-acquired',
        'fetched',
        'fetch',
        'pull',
        'pulled',
        'migrate',
        'services',
        'assets-published',
        'swap',
        'traffic-moved',
        'bake',
        'health',
        'validated',
        'success',
      ],
      // hotswap's ::deploy-event::rolledback, then update_deploy_status rolledback
      'release-web-rollback': [
        'queued',
        'lock-acquired',
        'fetched',
        'swap',
        'traffic-moved',
        'bake',
        'rolledback',
        'rolledback',
      ],
      // a lost hotswap exit code reports `fail` after the rollback event
      'release-rc-lost': ['queued', 'lock-acquired', 'swap', 'rolledback', 'fail'],
      'release-queued-out': ['queued', 'superseded'],
      'release-stale-rollback': ['queued', 'lock-acquired', 'superseded'],
    };
    for (const [id, phases] of Object.entries(sequences)) {
      for (const phase of phases) recordRelease(dir, id, first, phase);
      expect(readState(dir, id)?.phase).toBe(phases[phases.length - 1]);
      expect(readState(dir, id)?.events.map((e: { phase: string }) => e.phase)).toEqual(phases);
    }
  });
  it('refuses any phase after success, fail or superseded, leaving the outcome CI reads intact', () => {
    const dir = temporary();
    for (const terminal of ['success', 'fail', 'superseded']) {
      const id = `release-${terminal}`;
      recordRelease(dir, id, first, 'queued');
      recordRelease(dir, id, first, terminal);
      // The exit trap's `release_event fail || true`, a reused id's `queued`, a stray stage.
      for (const later of ['fail', 'queued', 'lock-acquired', 'bake', 'success', terminal])
        expect(() => recordRelease(dir, id, first, later)).toThrow('Release already ended');
      const state = readState(dir, id);
      expect(state?.phase).toBe(terminal);
      expect(state?.events).toHaveLength(2);
    }
  });
  it('takes a bake rollback after success as a post-validated terminal phase, and only after success', () => {
    const dir = temporary();
    // The release before: live and last successful.
    recordRelease(dir, 'release-old', first, 'queued');
    promoteRelease(dir, 'release-old', '');
    recordRelease(dir, 'release-old', first, 'success');
    // This one goes live, is validated while its bake runs, then rolls back in the bake.
    recordRelease(dir, 'release-new', second, 'lock-acquired');
    promoteRelease(dir, 'release-new', 'release-old');
    recordRelease(dir, 'release-new', second, 'traffic-moved');
    recordRelease(dir, 'release-new', second, 'validated');
    recordRelease(dir, 'release-new', second, 'success');
    expect(readState(dir, 'last-successful')?.id).toBe('release-new');
    restoreRelease(dir, 'release-new');
    recordRelease(dir, 'release-new', second, 'bake-rolledback');
    expect(readState(dir, 'release-new')?.phase).toBe('bake-rolledback');
    expect(readState(dir, 'live')?.id).toBe('release-old');
    // The guard's rollback target and the migration policy read last-successful: never a release that rolled back.
    expect(readState(dir, 'last-successful')?.id).toBe('release-old');
    // Terminal: nothing after it, not even the other post-validated phase.
    for (const later of ['fail', 'success', 'queued'])
      expect(() => recordRelease(dir, 'release-new', second, later)).toThrow('Release already ended (bake-rolledback)');
    for (const later of ['bake-rolledback', 'bake-rollback-failed'])
      expect(() => recordRelease(dir, 'release-new', second, later)).toThrow('follows only success');
    expect(readState(dir, 'release-new')?.phase).toBe('bake-rolledback');

    // A failed rollback leaves this release live and last successful, and also ends it.
    recordRelease(dir, 'release-stuck', first, 'lock-acquired');
    promoteRelease(dir, 'release-stuck', 'release-old');
    recordRelease(dir, 'release-stuck', first, 'success');
    recordRelease(dir, 'release-stuck', first, 'bake-rollback-failed');
    expect(readState(dir, 'live')?.id).toBe('release-stuck');
    expect(readState(dir, 'last-successful')?.id).toBe('release-stuck');
    expect(() => recordRelease(dir, 'release-stuck', first, 'fail')).toThrow('Release already ended');

    // Never before success: a bake rollback before validation is `rolledback`, which is not terminal.
    recordRelease(dir, 'release-early', first, 'bake');
    expect(() => recordRelease(dir, 'release-early', first, 'bake-rolledback')).toThrow('follows only success');
    expect(() => recordRelease(dir, 'release-fresh', first, 'bake-rollback-failed')).toThrow('follows only success');

    // The first successful release has no earlier one to put back: last-successful goes.
    const empty = temporary();
    recordRelease(empty, 'release-first', first, 'lock-acquired');
    promoteRelease(empty, 'release-first', '');
    recordRelease(empty, 'release-first', first, 'success');
    restoreRelease(empty, 'release-first');
    recordRelease(empty, 'release-first', first, 'bake-rolledback');
    expect(readState(empty, 'last-successful')).toBeNull();
  });
  it('journals a bake that outlives the success, so CI can wait for its end', () => {
    const dir = temporary();
    const withPending = (fn: () => void) => {
      process.env.RELEASE_BAKE_PENDING = '1';
      try {
        fn();
      } finally {
        delete process.env.RELEASE_BAKE_PENDING;
      }
    };
    recordRelease(dir, 'release-a', first, 'validated');
    // Before the success, or for a success whose bake had ended (no RELEASE_BAKE_PENDING), there is nothing to end.
    expect(() => recordBakeEnd(dir, 'release-a', first, 'passed')).toThrow('No bake is running after success');
    withPending(() => recordRelease(dir, 'release-a', first, 'success'));
    expect(readState(dir, 'release-a')?.bake).toBe('running');
    expect(() => recordBakeEnd(dir, 'release-a', first, 'rolled')).toThrow('Invalid bake outcome');
    expect(() => recordBakeEnd(dir, 'release-a', second, 'passed')).toThrow('Release SHA cannot change');
    recordBakeEnd(dir, 'release-a', first, 'cut-short', 5000);
    const state = readState(dir, 'release-a');
    expect(state).toMatchObject({ phase: 'success', bake: 'cut-short', bakeEndedAt: 5000 });
    // Not a phase, and once only: a passed bake cannot be reported again, and nothing can follow it.
    expect(state?.events.map((e: { phase: string }) => e.phase)).toEqual(['validated', 'success']);
    expect(() => recordBakeEnd(dir, 'release-a', first, 'passed')).toThrow('No bake is running after success');

    recordRelease(dir, 'release-b', first, 'validated');
    recordRelease(dir, 'release-b', first, 'success');
    expect(readState(dir, 'release-b')?.bake).toBeUndefined();
    expect(() => recordBakeEnd(dir, 'release-b', first, 'passed')).toThrow('bake none');

    // A rollback in the bake ends it too, as the post-validated phase; the bake can then not be reported passed.
    withPending(() => recordRelease(dir, 'release-c', first, 'success'));
    recordRelease(dir, 'release-c', first, 'bake-rollback-failed', 7000);
    expect(readState(dir, 'release-c')).toMatchObject({ bake: 'rollback-failed', bakeEndedAt: 7000 });
    expect(() => recordBakeEnd(dir, 'release-c', first, 'passed')).toThrow('No bake is running after success');
    withPending(() => recordRelease(dir, 'release-d', first, 'success'));
    recordRelease(dir, 'release-d', first, 'bake-rolledback');
    expect(readState(dir, 'release-d')?.bake).toBe('rolledback');
  });
  it('journals step timings beside the phases, without moving the phase, and not once the release has ended', () => {
    const dir = temporary();
    recordRelease(dir, 'release-a', first, 'queued', 1000);
    recordRelease(dir, 'release-a', first, 'migrate', 2000);
    recordStep(dir, 'release-a', first, 'migration-check', 3, 5000);
    recordStep(dir, 'release-a', first, 'pool-sizing', '1', 6000);
    const state = readState(dir, 'release-a');
    expect(state?.phase).toBe('migrate');
    expect(state?.updatedAt).toBe(2000);
    expect(state?.steps).toEqual([
      { name: 'migration-check', seconds: 3, at: 5000 },
      { name: 'pool-sizing', seconds: 1, at: 6000 },
    ]);
    expect(() => recordStep(dir, 'release-a', first, 'Bad Name', 1)).toThrow('Invalid step name');
    expect(() => recordStep(dir, 'release-a', first, 'x', -1)).toThrow('Invalid step duration');
    expect(() => recordStep(dir, 'release-a', second, 'x', 1)).toThrow('SHA cannot change');
    expect(() => recordStep(dir, 'release-missing', first, 'x', 1)).toThrow('Unknown release');
    recordRelease(dir, 'release-a', first, 'success');
    expect(() => recordStep(dir, 'release-a', first, 'prune', 1)).toThrow('Release already ended');
  });
  it('journals a batch of steps in one write, each with its own time, skipping malformed lines', () => {
    const dir = temporary();
    recordRelease(dir, 'release-a', first, 'queued', 1000);
    recordSteps(dir, 'release-a', first, ['fetch-code 2 3000', 'Bad Name 1 3500', 'pull-images x 3600', 'migration-check 4'], 9000);
    const state = readState(dir, 'release-a');
    expect(state?.phase).toBe('queued');
    expect(state?.steps).toEqual([
      { name: 'fetch-code', seconds: 2, at: 3000 },
      { name: 'migration-check', seconds: 4, at: 9000 },
    ]);
    // A niced background job can append its line after a later step's: the journal keeps them by end time.
    recordSteps(dir, 'release-a', first, ['health-join 1 9800', 'best-effort-tail 6 9500', 'vhost-sync 1 9900']);
    expect(readState(dir, 'release-a')?.steps.map((s: { name: string }) => s.name)).toEqual([
      'fetch-code',
      'migration-check',
      'best-effort-tail',
      'health-join',
      'vhost-sync',
    ]);
    // A time from another process's clock that is later than this write is recorded as this write's time.
    recordSteps(dir, 'release-a', first, ['exchange-health 2 99999'], 10000);
    expect(readState(dir, 'release-a')?.steps.at(-1)).toEqual({ name: 'exchange-health', seconds: 2, at: 10000 });
    expect(() => recordSteps(dir, 'release-a', second, ['x 1 1'])).toThrow('SHA cannot change');
    expect(() => recordSteps(dir, 'release-missing', first, ['x 1 1'])).toThrow('Unknown release');
    recordRelease(dir, 'release-a', first, 'fail');
    expect(() => recordSteps(dir, 'release-a', first, ['prune 1 1'])).toThrow('Release already ended');
  });
  it('reads the memory lines of the step file, and keeps the last ones', () => {
    const dir = temporary();
    recordRelease(dir, 'release-a', first, 'queued');
    recordSteps(dir, 'release-a', first, ['memory web 2304 900 800 -', 'pull-images 3 3000'], 9000);
    expect(readState(dir, 'release-a')?.memory, 'no host line').toBeUndefined();
    recordSteps(dir, 'release-a', first, ['memory host 7900 2100 4096 12', 'memory web 2304 900 800 -', 'memory x|y 1 2 3 4'], 9000);
    const state = readState(dir, 'release-a');
    expect(state?.memory).toEqual({
      totalMb: 7900,
      availableMb: 2100,
      swapTotalMb: 4096,
      swapUsedMb: 12,
      containers: [{ name: 'web', limitMb: 2304, usedMb: 900, anonMb: 800, peakMb: null }],
    });
    expect(state?.steps.map((s: { name: string }) => s.name)).toEqual(['pull-images']);
    expect(releaseSummary('release-a', state)).toContain('| web | 2304 | 900 | 800 |  |');
  });
  it('still refuses a changed SHA before reporting an ended release', () => {
    const dir = temporary();
    recordRelease(dir, 'release-a', first, 'success');
    expect(() => recordRelease(dir, 'release-a', second, 'queued')).toThrow('SHA cannot change');
  });
  it('records unknown serving identity when first adoption rolls back an older container', () => {
    const dir = temporary();
    recordRelease(dir, 'release-first', first, 'queued');
    promoteRelease(dir, 'release-first', '');
    restoreRelease(dir, 'release-first');
    expect(readState(dir, 'live')?.sha).toBeNull();
  });
});

describe('static asset publication identity', () => {
  it('keeps the isolated image encoder on the same sharp version as the application', () => {
    const media = JSON.parse(readFileSync('scripts/media/package.json', 'utf8'));
    const require = createRequire(import.meta.url);
    expect(media.dependencies.sharp).toBe(require('sharp').versions.sharp);
  });
  it('changes versions for changed bytes, renamed paths and removed files', () => {
    const dir = temporary();
    mkdirSync(join(dir, 'models'));
    const file = join(dir, 'models', 'scene.glb');
    writeFileSync(file, 'first');
    const original = staticAssetVersions(dir);
    expect(staticAssetVersions(dir)).toEqual(original);
    writeFileSync(file, 'other');
    expect(staticAssetVersions(dir)).not.toEqual(original);
    rmSync(file);
    writeFileSync(join(dir, 'models', 'renamed.glb'), 'first');
    expect(staticAssetVersions(dir)).not.toEqual(original);
    expect(parseAssetVersions(JSON.stringify(original))).toEqual(original);
  });
  it('rejects invalid publication namespaces instead of emitting unsafe CDN paths', () => {
    for (const value of ['null', '[]', '{"../private":"abc"}', '{"models":"../../x"}'])
      expect(() => parseAssetVersions(value)).toThrow();
  });
});

describe('release change classification', () => {
  it('takes the full path for unknown, empty and runtime inputs', () => {
    for (const files of [
      [],
      ['unknown.config'],
      ['lib/storage/asset.ts'],
      ['Dockerfile'],
      ['docs/a.md', 'vite.config.ts'],
      ['docs/book/build/package.json'],
    ]) {
      expect(classifyFiles(files).frontend).toBe(true);
    }
  });
  it('still tests test-only changes and validates Go/deployment images', () => {
    expect(classifyFiles(['lib/__tests__/privacy.test.ts'])).toEqual({
      checks: true,
      frontend: false,
      candidate: false,
      deps: false,
      rust: false,
      suites: 'product',
    });
    expect(classifyFiles(['deploy.sh'])).toEqual({
      checks: true,
      frontend: false,
      candidate: true,
      deps: false,
      rust: false,
      suites: '',
    });
    expect(classifyFiles(['go-services/cmd/status/main.go'])).toEqual({
      checks: true,
      frontend: false,
      candidate: true,
      deps: false,
      rust: false,
      suites: '',
    });
    expect(classifyFiles(['docs/architecture.md'])).toEqual({
      checks: false,
      frontend: false,
      candidate: false,
      deps: false,
      rust: false,
      suites: '',
    });
    // A document a gate reads as data is tested like a test file: checks run, nothing is built.
    expect(classifyFiles(['docs/design-sources.md'])).toEqual({
      checks: true,
      frontend: false,
      candidate: false,
      deps: false,
      rust: false,
      suites: '',
    });
  });
  it('runs Rust checks for Rust and workflow changes, not proven non-Rust changes', () => {
    expect(classifyFiles(['web-rs/crates/ui/src/lib.rs']).rust).toBe(true);
    expect(classifyFiles(['scripts/web-rs/machine.sh']).rust).toBe(true);
    expect(classifyFiles(['.github/workflows/ci-checks.yml']).rust).toBe(true);
    expect(classifyFiles(['components/explore/explore-index.css']).rust).toBe(true);
    expect(classifyFiles(['components/feed/PageLayout.tsx']).rust).toBe(false);
    expect(classifyFiles(['server/socket-server/config.ts']).rust).toBe(true);
    expect(classifyFiles(['unknown.config']).rust).toBe(true);
  });
  it('runs the dependency audit only when an install input changed, and when the diff is unknown', () => {
    for (const files of [
      ['pnpm-lock.yaml'],
      ['package.json'],
      ['rmhcode/package.json'],
      ['docs/book/build/package.json'],
      ['pnpm-workspace.yaml'],
      ['.npmrc'],
      ['patches/some-dep.patch'],
      ['lib/a.ts', 'pnpm-lock.yaml'],
      [],
    ]) {
      expect(classifyFiles(files).deps).toBe(true);
    }
    for (const files of [['lib/a.ts'], ['docs/architecture.md'], ['.github/workflows/ci-checks.yml']]) {
      expect(classifyFiles(files).deps).toBe(false);
    }
  });
});
