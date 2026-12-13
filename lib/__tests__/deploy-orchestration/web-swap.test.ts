import { afterEach, describe, expect, it } from 'vitest';
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { readState } from '../../../deploy/release-state.mjs';
import { dirs, cleanup, shaA, shaB, quote, fixture, settled } from './fixture';

// The real deploy.sh on a hermetic host (./fixture.ts). The web swap, prepared early and validated at the smoke gate,
// and the lock across exec.
afterEach(cleanup);

describe('production deploy orchestration', () => {
  // HOST-2: the hotswap runs in two halves (prepare in the background after the pool sizing, flip at step 4b), and the
  // release is validated at the smoke gate while the bake runs on under the lock.
  describe('the web swap: prepared early, validated at the smoke gate', () => {
    const oncallLog = (d: string) => {
      writeFileSync(join(d, 'deploy/oncall-send.sh'), '#!/bin/bash\necho "$1 $2 $3" >> "$MOCK_ROOT/oncall.log"\n');
    };
    const lines = (dir: string, name: string) =>
      existsSync(join(dir, name)) ? readFileSync(join(dir, name), 'utf8').trim().split('\n').filter(Boolean) : [];
    // The success notifications write .deploy/notify.log: the bake below lasts until then.
    const untilValidated = { MOCK_GATE: '1', MOCK_BAKE_UNTIL: '.deploy/notify.log' };

    it('prepares the new web in the background after the pool sizing, then flips the prepared container', () => {
      const { dir, result } = fixture();
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(lines(dir, 'prepares')).toHaveLength(1);
      expect(lines(dir, 'flips')).toEqual(['flip']);
      expect(lines(dir, 'discards')).toEqual([]);
      expect(result.stdout).toContain('Prepared rmhstudios-prod-web-green on 7015 (mock).');
      // After the pool sizing (the fitted pools) and before the other services start.
      const prepared = result.stdout.indexOf('Preparing the new web container in the background');
      expect(prepared).toBeGreaterThan(result.stdout.indexOf('Fitting DB pools'));
      expect(prepared).toBeLessThan(result.stdout.indexOf('Starting containers (all services except web)'));
    }, 25_000);

    it('DEPLOY_WEB_PREPARE_EARLY=0 prepares and flips in one go at the swap, as before', () => {
      const { dir, result } = fixture({ DEPLOY_WEB_PREPARE_EARLY: '0' });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(lines(dir, 'prepares')).toEqual([]);
      expect(lines(dir, 'flips')).toEqual(['all']);
    }, 25_000);

    it('fails the release as a failed hotswap, with no traffic moved, when the prepare fails', () => {
      const { dir, result, stateDir } = fixture({ MOCK_PREPARE_EXIT: '1' });
      expect(result.status).toBe(1);
      expect(result.stdout).toContain('the new web container did not get ready');
      expect(existsSync(join(dir, 'swaps')), 'no flip after a failed prepare').toBe(false);
      expect(lines(dir, 'flips')).toEqual([]);
      expect(readState(stateDir, 'release-candidate')?.phase).toBe('fail');
      expect(readState(stateDir, 'live')?.sha).toBe(shaA);
    }, 25_000);

    it('waits for a prepare stopped in the middle of a command to end before it discards', () => {
      const { dir, result } = fixture({ MOCK_PREPARE_INFLIGHT: '1', MOCK_UP_FAIL: '1' });
      expect(result.status).not.toBe(0);
      expect(lines(dir, 'discards')).toEqual(['discard']);
      // The prepare handled the TERM (after its command returned, as a \`compose run\` would), and had ended before the
      // discard began: the discard never races a prepare that could still create the container. Checked from inside
      // the discard rather than by comparing two processes' clock readings.
      expect(existsSync(join(dir, 'prepare-stopped')), result.stdout).toBe(true);
      expect(readFileSync(join(dir, 'discard-saw'), 'utf8').trim(), result.stdout).toBe('ended');
    }, 25_000);

    it('reports a flip whose revert Apache did not confirm as a failed rollback, paging D01', () => {
      const { dir, result, stateDir } = fixture({ MOCK_FLIP_UNPROVEN: '1' }, { beforeRun: oncallLog });
      expect(result.status, result.stdout + result.stderr).toBe(1);
      expect(result.stdout).toContain('the web flip did not land, and Apache did not confirm the revert');
      expect(result.stdout).not.toContain('failed its smoke test / bake');
      expect(lines(dir, 'oncall.log')).toContain('alert firing D01');
      expect(readState(stateDir, 'release-candidate')?.phase).toBe('fail');
    }, 25_000);

    it('removes the prepared container when the deploy ends before its flip', () => {
      const { dir, result, stateDir } = fixture({ MOCK_PREPARE_HOLD: '1', MOCK_UP_FAIL: '1' });
      expect(result.status).not.toBe(0);
      expect(lines(dir, 'flips')).toEqual([]);
      expect(lines(dir, 'discards')).toEqual(['discard']);
      expect(result.stdout).toContain('Discarding the prepared web container');
      expect(readState(stateDir, 'live')?.sha).toBe(shaA);
    }, 25_000);

    it('records the release validated and successful at the smoke gate, before the bake ends', () => {
      const { dir, result, stateDir } = fixture(untilValidated);
      expect(result.status, result.stdout + result.stderr).toBe(0);
      const atBakeEnd = JSON.parse(readFileSync(join(dir, 'journal-at-bake-end'), 'utf8'));
      expect(atBakeEnd.phase).toBe('success');
      expect(atBakeEnd.events.map((e: { phase: string }) => e.phase)).toContain('validated');
      expect(result.stdout).toContain('Smoke gate passed; the bake goes on while the health checks finish');
      // The work after validation (the prunes) waits for the bake: the stopped old container is its rollback target.
      expect(result.stdout.indexOf('Bake passed after validation.')).toBeGreaterThan(-1);
      expect(result.stdout.indexOf('Bake passed after validation.')).toBeLessThan(
        result.stdout.indexOf('=== Deployment complete'),
      );
      expect(readState(stateDir, 'last-successful')?.sha).toBe(shaB);
      // CI waits for the bake that outlived the success: running then, passed now.
      expect(atBakeEnd.bake).toBe('running');
      expect(readState(stateDir, 'release-candidate')?.bake).toBe('passed');
    }, 25_000);

    it('DEPLOY_ASYNC_BAKE=0 ends the bake before the release is validated, as before', () => {
      const { dir, result, stateDir } = fixture({ MOCK_GATE: '1', DEPLOY_ASYNC_BAKE: '0' });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      const atBakeEnd = JSON.parse(readFileSync(join(dir, 'journal-at-bake-end'), 'utf8'));
      expect(atBakeEnd.phase).not.toBe('success');
      expect(atBakeEnd.events.map((e: { phase: string }) => e.phase)).not.toContain('validated');
      expect(result.stdout).not.toContain('Bake passed after validation.');
      expect(readState(stateDir, 'release-candidate')?.phase).toBe('success');
    }, 25_000);

    it('reports a bake rollback after validated as bake-rolledback, pages D02 and fails the deploy', async () => {
      const { dir, result, stateDir } = fixture(
        {
          ...untilValidated,
          MOCK_SWAP_EXIT: '3',
          DISCORD_WEBHOOK_URL: 'https://discord.test/hook',
          DEPLOY_DISCORD_MSG_ID: '123456789',
        },
        { beforeRun: oncallLog },
      );
      expect(result.status, result.stdout + result.stderr).toBe(1);
      expect(result.stdout).toContain('failed its bake after the release was validated — AUTO-ROLLED BACK');
      const candidate = readState(stateDir, 'release-candidate');
      expect(candidate?.phase).toBe('bake-rolledback');
      const phases: string[] = candidate?.events.map((e: { phase: string }) => e.phase) ?? [];
      expect(phases.indexOf('success')).toBeLessThan(phases.indexOf('bake-rolledback'));
      expect(phases.filter((p) => p === 'bake-rolledback')).toHaveLength(1);
      // Traffic and the last good release are the previous ones again.
      expect(readState(stateDir, 'live')?.sha).toBe(shaA);
      expect(readState(stateDir, 'last-successful')?.sha).not.toBe(shaB);
      const oncall = lines(dir, 'oncall.log');
      expect(oncall).toContain('alert firing D02');
      expect(oncall.indexOf('alert resolved D02')).toBeLessThan(oncall.indexOf('alert firing D02'));
      // Nothing after validation ran.
      expect(result.stdout).not.toContain('=== Deployment complete');
      // The rolled-back card goes out after the success card, so it is the one left standing.
      const discord = await settled(join(dir, 'discord.log'), (text) => /rolled back/i.test(text));
      expect(discord.trim().split('\n').at(-1)).toMatch(/rolled back/i);
    }, 25_000);

    it('reports a web rollback that ended during the health stage before validation, never as a success', () => {
      // The bake rolls back (and the hotswap ends) while deploy.sh is still joining its health checks, which pass.
      const { dir, result, stateDir } = fixture(
        { MOCK_GATE: '1', MOCK_BAKE_UNTIL_HEALTH: '1', MOCK_SWAP_EXIT: '3' },
        { beforeRun: oncallLog },
      );
      expect(result.status, result.stdout + result.stderr).toBe(1);
      expect(result.stdout).toContain('The web bake ended before the release could be validated (exit 3).');
      expect(result.stdout).toContain('AUTO-ROLLED BACK to the previous container');
      const candidate = readState(stateDir, 'release-candidate');
      expect(candidate?.phase).toBe('rolledback');
      const phases: string[] = candidate?.events.map((e: { phase: string }) => e.phase) ?? [];
      expect(phases).not.toContain('validated');
      expect(phases).not.toContain('success');
      expect(readState(stateDir, 'last-successful')?.sha).toBe(shaA);
      expect(readState(stateDir, 'live')?.sha).toBe(shaA);
      // Paged as a rollback, with no success resolves before it.
      expect(lines(dir, 'oncall.log')).toEqual(['alert firing D02']);
      expect(existsSync(join(dir, '.deploy/notify.log')), 'no success card').toBe(false);
    }, 25_000);

    it('waits for a rollback under way before validating, and reports it as a rollback', () => {
      // rollback-started is in the spool; the rollback ends only once the health stage is over.
      const { dir, result, stateDir } = fixture(
        { MOCK_GATE: '1', MOCK_ROLLBACK_STARTED: '1', MOCK_BAKE_UNTIL_HEALTH: '1', MOCK_SWAP_EXIT: '3' },
        { beforeRun: oncallLog },
      );
      expect(result.status, result.stdout + result.stderr).toBe(1);
      const phases: string[] =
        readState(stateDir, 'release-candidate')?.events.map((e: { phase: string }) => e.phase) ?? [];
      expect(phases).not.toContain('success');
      expect(readState(stateDir, 'release-candidate')?.phase).toBe('rolledback');
      expect(lines(dir, 'oncall.log')).toEqual(['alert firing D02']);
    }, 25_000);

    it('never blocks the hotswap on its unread output while the health checks run', () => {
      // 110 KB, more than a pipe holds, written while deploy.sh reads nothing; the bake then rolls back after success.
      const { dir, result, stateDir } = fixture({ ...untilValidated, MOCK_BIG_LOG: '1', MOCK_SWAP_EXIT: '3' });
      expect(result.status, result.stderr).toBe(1);
      // The write finished before the release was validated: nothing waited for deploy.sh to read it.
      const atWrite = JSON.parse(readFileSync(join(dir, 'journal-at-big-log'), 'utf8'));
      expect(atWrite.phase).not.toBe('success');
      expect(atWrite.events.map((e: { phase: string }) => e.phase)).not.toContain('validated');
      // Every line still reaches the deploy log, and the late rollback is reported.
      expect(result.stdout.split('\n').filter((l) => l === `[hotswap]   new> ${'0'.repeat(1100)}`)).toHaveLength(100);
      expect(readState(stateDir, 'release-candidate')?.phase).toBe('bake-rolledback');
    }, 25_000);

    it('reports a bake that fails after the success even when deploy.sh is stopped during it', () => {
      // TERM once the success has gone out; the bake then ends with a failed rollback (exit 4), seen only by cleanup.
      const { dir, result, stateDir } = fixture(
        { ...untilValidated, MOCK_TERM_DEPLOY: '1', MOCK_SWAP_EXIT: '4' },
        { beforeRun: oncallLog },
      );
      expect(result.status, result.stdout + result.stderr).not.toBe(0);
      expect(result.stdout).toContain('Waiting for the web hotswap to end before exiting');
      const candidate = readState(stateDir, 'release-candidate');
      expect(candidate?.phase).toBe('bake-rollback-failed');
      expect(candidate?.bake).toBe('rollback-failed');
      const oncall = lines(dir, 'oncall.log');
      expect(oncall).toContain('alert firing D01');
      expect(oncall.lastIndexOf('alert resolved D01')).toBeLessThan(oncall.indexOf('alert firing D01'));
      expect(oncall).not.toContain('alert firing D04');
    }, 25_000);

    it('reports a failed rollback after validated as bake-rollback-failed and pages D01', () => {
      const { dir, result, stateDir } = fixture({ ...untilValidated, MOCK_SWAP_EXIT: '4' }, { beforeRun: oncallLog });
      expect(result.status, result.stdout + result.stderr).toBe(1);
      expect(readState(stateDir, 'release-candidate')?.phase).toBe('bake-rollback-failed');
      expect(lines(dir, 'oncall.log')).toContain('alert firing D01');
    }, 25_000);

    it('waits for the bake before deciding on a health failure, and reports its web rollback as before', () => {
      const { dir, result, stateDir } = fixture(
        {
          MOCK_GATE: '1',
          MOCK_SWAP_EXIT: '3',
          MOCK_LATE_FAILURE: '1',
          MOCK_LATE_RESTARTS: '2',
          MOCK_LATE_GROWS: '1',
          HEALTH_RECHECK_SECONDS: '0',
        },
        { beforeRun: oncallLog },
      );
      expect(result.status, result.stdout + result.stderr).toBe(1);
      expect(result.stdout).toContain('Waiting for the web bake to end before deciding');
      expect(result.stdout).toContain('AUTO-ROLLED BACK to the previous container');
      expect(result.stdout).not.toContain('Rolling back non-web services');
      expect(readState(stateDir, 'release-candidate')?.phase).toBe('rolledback');
      expect(lines(dir, 'oncall.log')).toEqual(['alert firing D02']);
    }, 25_000);
  });

  // bash leaves fd 200 open across exec, and the flock belongs to its open file description: what the self-restart
  // relies on to keep the lock.
  it.skipIf(process.platform !== 'linux' || spawnSync('flock', ['-V']).error !== undefined)(
    'keeps a flock on fd 200 across exec in bash',
    () => {
      const dir = mkdtempSync(join(tmpdir(), 'rmh-deploy-fd200-'));
      dirs.push(dir);
      const lock = join(dir, 'lock');
      const r = spawnSync(
        'bash',
        [
          '-c',
          `exec 200>>${quote(lock)}; flock -n 200 || exit 9
exec bash -c '[ /proc/$$/fd/200 -ef ${quote(lock)} ] || exit 3; flock -n 200 || exit 4; flock -n ${quote(lock)} true && exit 5; echo kept'`,
        ],
        { encoding: 'utf8', timeout: 10_000 },
      );
      expect(r.status, r.stderr).toBe(0);
      expect(r.stdout.trim()).toBe('kept');
    },
  );
});
