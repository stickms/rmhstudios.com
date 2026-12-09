import { afterEach, describe, expect, it } from 'vitest';
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { spawn, spawnSync } from 'node:child_process';
import { readState } from '../../../deploy/release-state.mjs';
import { dirs, cleanup, shaA, shaB, shaC, quote, fixture, settled } from './fixture';

// The real deploy.sh on a hermetic host (./fixture.ts). The work after validation, the lock it gives way to, and the
// release journal.
afterEach(cleanup);

describe('production deploy orchestration', () => {
  // The wiki start, the Demucs model and the exchange's health wait run beside the bake, not after it; the prunes
  // and a wiki rebuild run after the release is recorded as a success.
  it('runs the best-effort tail beside the bake and the cleanup after validation', () => {
    const { dir, result, docker, stateDir } = fixture(
      { MOCK_BAKE_UNTIL_TAIL: '1' },
      { beforeRun: (_d, s) => writeFileSync(join(s, '..', 'wiki-built-tree'), `${shaB}\n`) },
    );
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(existsSync(join(dir, 'tail-in-bake')), 'the wiki must have started during the bake').toBe(true);
    expect(result.stdout).toContain('running in the background, niced, beside the bake');
    expect(result.stdout).toContain('Best-effort steps that ran beside the bake:');
    expect(docker.indexOf('up -d --no-build mediawiki')).toBeLessThan(docker.indexOf('image prune -f'));
    const success = result.stdout.indexOf('recorded as a success');
    expect(success).toBeGreaterThan(0);
    expect(success).toBeLessThan(result.stdout.indexOf('Pruning stopped containers'));
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('success');
  }, 25_000);
  // The work after `validated` holds the deploy lock, and the post-deploy guard's rollback (or a newer push) waits for
  // it: so it gives way as soon as one waits, leaving the wiki rebuild and the prunes to the next deploy.
  describe('the work after validation gives way to a deploy waiting for the lock', () => {
    const waiters: ReturnType<typeof spawn>[] = [];
    afterEach(() => {
      for (const w of waiters.splice(0)) w.kill();
    });
    const waiter = () => {
      const w = spawn('sleep', ['30']);
      waiters.push(w);
      return w.pid!;
    };

    it('skips the wiki rebuild and the prunes when a rollback already waits', () => {
      const pid = waiter();
      const { result, docker, stateDir } = fixture({
        MOCK_NEWER_QUEUED: `${pid}\n${shaA}\nrollback\n9999999999\n`,
      });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(readState(stateDir, 'release-candidate')?.phase).toBe('success');
      expect(result.stdout).toContain('Not rebuilding the wiki now (no healthy wiki build is recorded)');
      expect(result.stdout).toContain(
        'Leaving the image prunes and the disk reclaim to the next deploy: a rollback or a newer deploy is waiting',
      );
      expect(docker).not.toContain('build --pull');
      expect(docker).not.toContain('image prune');
      expect(docker).not.toContain('container prune');
    }, 25_000);

    it('stops a wiki build under way when a deploy queues during it', () => {
      const pid = waiter();
      const started = Date.now();
      const { result, docker } = fixture({ MOCK_WIKI_BUILD_WAITER: `${pid}\\n${shaC}\\npush\\n9999999999\\n` });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      // The build would have taken a minute.
      expect(Date.now() - started).toBeLessThan(18_000);
      expect(docker).toContain('build --pull mediawiki');
      expect(result.stdout).toContain('The wiki build was stopped (a rollback or a newer deploy is waiting');
      expect(docker).not.toContain('--profile wiki up -d mediawiki');
      expect(docker).not.toContain('image prune');
    }, 25_000);

    it('still prunes when the queue names a request that is no longer running', () => {
      const { result, docker } = fixture({ MOCK_NEWER_QUEUED: `999999999\n${shaC}\npush\n9999999999\n` });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(docker).toContain('image prune -f');
      expect(docker).toContain('build --pull mediawiki');
    }, 25_000);
  });
  // The success notifications go out the moment the release is recorded as a success, not after the work that
  // follows it (a wiki rebuild, the prunes): a deploy killed during that work has still reported. The card goes from a
  // background job, with a copy of the log up to that moment; the on-call resolves go inline, under the lock, so they
  // can never land after a queued next deploy's own failure alert and clear it.
  it.skipIf(process.platform === 'win32' || spawnSync('flock', ['-V']).error !== undefined)(
    'sends the success notifications before the work after validation, the on-call resolves under the lock',
    async () => {
      const { dir, result } = fixture(
        {
          MOCK_NOTIFY_PROBE: '1',
          MOCK_PRUNE_WAITS_FOR_CARD: '1',
          DISCORD_WEBHOOK_URL: 'https://discord.test/hook',
          DEPLOY_DISCORD_MSG_ID: '123456789',
        },
        {
          realFlock: true,
          beforeRun: (d) =>
            writeFileSync(
              join(d, 'deploy/oncall-send.sh'),
              `#!/bin/bash
if flock -n "$DEPLOY_LOCKFILE" true; then lock=lock-free; else lock=lock-held; fi
if grep -q 'image prune' "$MOCK_ROOT/docker.log"; then when=after-prune; else when=before-prune; fi
echo "$1 $2 $3 $lock $when" >> "$MOCK_ROOT/oncall.log"
`,
            ),
        },
      );
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain('Sending the success card in the background');
      // The prune waited for the card: it went out while the work after validation was still running.
      expect(existsSync(join(dir, 'card-before-prune')), 'the card must go out before the prunes end').toBe(true);
      const probe = await settled(join(dir, 'notify-probe'), (text) => text.includes('log-'));
      expect(probe.trim()).toBe('log-attached');
      const notifyLog = await settled(join(dir, '.deploy/notify.log'));
      expect(notifyLog).toContain('success card for');
      expect(readFileSync(join(dir, 'oncall.log'), 'utf8').trim().split('\n')).toEqual(
        ['D01', 'D02', 'D03', 'D04'].map((id) => `alert resolved ${id} lock-held before-prune`),
      );
    },
    25_000,
  );
  // Every journal write goes through node. Without it the release used to die
  // part-way through with only "node: command not found" in the listener log.
  it.skipIf(process.platform === 'win32')('refuses to start when node is not on PATH', () => {
    const empty = mkdtempSync(join(tmpdir(), 'rmh-deploy-nonode-'));
    dirs.push(empty);
    const result = spawnSync('/bin/bash', [resolve('deploy.sh'), 'production', shaB], {
      env: {
        PATH: empty,
      },
      encoding: 'utf8',
      timeout: 10_000,
    });
    expect(result.status).toBe(1);
    expect(result.stderr).toContain('node is not on PATH');
  });
  // Needs the real flock(1): a detached child that inherits the lock descriptor
  // keeps the lock after the deploy exits, so the next push queued behind it.
  it.skipIf(process.platform === 'win32' || spawnSync('flock', ['-V']).error !== undefined)(
    'releases the deployment lock when it hands off to the post-deploy guard',
    async () => {
      const { dir, result } = fixture(
        {
          POST_DEPLOY_GUARD: '1',
        },
        {
          realFlock: true,
        },
      );
      const pidFile = join(dir, 'guard.pid');
      try {
        expect(result.status, result.stdout + result.stderr).toBe(0);
        // The guard is launched in the background and deploy.sh exits straight
        // away, so on a loaded runner it may not have written its pid yet.
        for (let i = 0; i < 250 && !existsSync(pidFile); i++) await new Promise((done) => setTimeout(done, 20));
        expect(existsSync(pidFile), 'the guard must have been started').toBe(true);
        const next = spawnSync('flock', ['-n', join(dir, 'lock'), 'true']);
        expect(next.status, 'a following deploy must be able to take the lock').toBe(0);
      } finally {
        if (existsSync(pidFile)) {
          try {
            process.kill(Number(readFileSync(pidFile, 'utf8')));
          } catch {
            /* already gone */
          }
        }
      }
    },
    25_000,
  );
  // The journal times each step, so a slow migrate or health stage can be attributed without webhook.log.
  it('journals the time of each step before the result', () => {
    const { result, stateDir } = fixture();
    expect(result.status, result.stdout + result.stderr).toBe(0);
    const steps: { name: string; seconds: number }[] = readState(stateDir, 'release-candidate')?.steps ?? [];
    const names = steps.map((s) => s.name);
    for (const name of ['fetch-code', 'pull-images', 'migration-check', 'pool-sizing', 'services-up', 'health-join'])
      expect(names).toContain(name);
    for (const step of steps) expect(Number.isInteger(step.seconds)).toBe(true);
  }, 25_000);
  // One node start for all of them, just before the result, instead of one read-modify-write (two fsyncs) per step on
  // the path to `validated`.
  it.skipIf(process.platform === 'win32')(
    'journals every step in one write before the result',
    () => {
      const { dir, result, stateDir } = fixture(
        {},
        {
          beforeRun: (d) =>
            writeFileSync(
              join(d, 'bin/node'),
              `#!/bin/bash\nprintf '%s\\n' "$*" >> "$MOCK_ROOT/node.log"\nexec ${quote(process.execPath)} "$@"\n`,
              { mode: 0o755 },
            ),
        },
      );
      expect(result.status, result.stdout + result.stderr).toBe(0);
      const calls = readFileSync(join(dir, 'node.log'), 'utf8').split('\n');
      expect(calls.filter((c) => /release-state\.mjs step /.test(c))).toEqual([]);
      expect(calls.filter((c) => /release-state\.mjs steps /.test(c))).toHaveLength(1);
      const state = readState(stateDir, 'release-candidate');
      const names = (state?.steps ?? []).map((s: { name: string }) => s.name);
      expect(names).toContain('fetch-code');
      expect(names).toContain('health-join');
      // Each step keeps the time it ended, not the time of the write.
      const at = (state?.steps ?? []).map((s: { at: number }) => s.at);
      expect(at).toEqual([...at].sort((a, b) => a - b));
      const validated = state?.events.find((e: { phase: string }) => e.phase === 'validated')?.at;
      for (const t of at) expect(t).toBeLessThanOrEqual(validated);
    },
    25_000,
  );
  it('journals the steps of a release that fails', () => {
    const { result, stateDir } = fixture({ MOCK_MIGRATION_FAIL: '1' });
    expect(result.status).not.toBe(0);
    const state = readState(stateDir, 'release-candidate');
    expect(state?.phase).toBe('fail');
    expect((state?.steps ?? []).map((s: { name: string }) => s.name)).toContain('fetch-code');
  }, 25_000);
  it('assigns a valid release identity to a manual deployment', () => {
    const { result, stateDir } = fixture({
      DEPLOY_RELEASE_ID: '',
    });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(readState(stateDir, 'live')?.id).toMatch(/^release-\d+-\d+$/);
    expect(readState(stateDir, 'last-successful')?.sha).toBe(shaB);
  }, 25_000);
});
