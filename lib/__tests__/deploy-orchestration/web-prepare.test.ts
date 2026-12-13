import { afterEach, describe, expect, it } from 'vitest';
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { readState } from '../../../deploy/release-state.mjs';
import { dirs, cleanup, shaA, quote, fixture } from './fixture';

// The real deploy.sh on a hermetic host (./fixture.ts). The web swap prepared early: prepare, flip and discard, and
// the lock across exec.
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
