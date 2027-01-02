import { afterEach, describe, expect, it } from 'vitest';
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { spawn, spawnSync } from 'node:child_process';
import { readState } from '../../../deploy/release-state.mjs';
import { cleanup, shaA, shaB, shaC, posix, fixture } from './fixture';

// The real deploy.sh on a hermetic host (./fixture.ts). Requests that arrive while another deploy holds the lock: the
// queue file, a wedged lock, a self-restart and a fenced alarm rollback.
afterEach(cleanup);

describe('production deploy orchestration', () => {
  // Requests that find the lock held. Every one writes the queue file on arrival (the newest replaces the one before),
  // and once it holds the lock a request the queue file does not name exits superseded. Real flock(1) throughout.
  describe.skipIf(process.platform === 'win32' || spawnSync('flock', ['-V']).error !== undefined)(
    'requests that arrive while another deploy holds the lock',
    () => {
      // A deploy holding the lock while the request under test arrives: `body` runs under the lock (MOCK_ROOT set).
      const holdLock = (body: string) => {
        let holder: ReturnType<typeof spawn> | undefined;
        return {
          beforeRun: (fixtureDir: string) => {
            const script = join(fixtureDir, 'holder.sh');
            writeFileSync(script, `#!/bin/bash\n${body}\n`);
            const lock = join(fixtureDir, 'lock');
            holder = spawn('flock', [lock, 'bash', posix(script)], {
              stdio: 'ignore',
              detached: true,
              env: { ...process.env, MOCK_ROOT: posix(fixtureDir) },
            });
            for (let i = 0; i < 100 && spawnSync('flock', ['-n', lock, 'true']).status === 0; i++)
              spawnSync('sleep', ['0.02']);
          },
          release: () => {
            try {
              if (holder?.pid) process.kill(-holder.pid);
            } catch {
              /* already gone */
            }
          },
        };
      };
      const waitForQueue = 'for _ in $(seq 1 200); do [ -s "$MOCK_ROOT/queue" ] && break; sleep 0.05; done';
      const phasesOf = (stateDir: string, id: string) =>
        readState(stateDir, id)?.events.map((e: { phase: string }) => e.phase);
      const digests: Record<string, string> = {
        RELEASE_EXPECT_WEB_DIGEST: `sha256:${'1'.repeat(64)}`,
        RELEASE_EXPECT_FULL_DIGEST: `sha256:${'2'.repeat(64)}`,
      };

      // A newer request writes the queue file after the queued one has read it and while it deploys. Its entry must
      // survive, or it would exit as superseded once it got the lock, with nothing newer to run.
      it('leaves a newer request that queued while it deploys in the queue file', () => {
        const lock = holdLock(waitForQueue);
        const newer = `4194302\n${shaC}\npush\n9999999999\n`;
        try {
          const { dir, result, stateDir } = fixture(
            { MOCK_NEWER_QUEUED: newer },
            { realFlock: true, beforeRun: lock.beforeRun },
          );
          expect(result.status, result.stdout + result.stderr).toBe(0);
          expect(result.stdout).toContain('Queued deploy now executing');
          expect(phasesOf(stateDir, 'release-candidate')).toContain('success');
          expect(readFileSync(join(dir, 'queue'), 'utf8')).toBe(newer);
        } finally {
          lock.release();
        }
      }, 25_000);

      // Nothing in deploy.sh removes the queue file, so one that is gone was removed by something else, and a newer
      // request it named may have been dropped. Refuse, loudly, rather than run what may be an older commit.
      it('refuses to deploy, as a failure, when the queue file vanished while it waited', () => {
        const lock = holdLock(`${waitForQueue}\nrm -f "$MOCK_ROOT/queue"`);
        try {
          const { result, stateDir, docker } = fixture(digests, { realFlock: true, beforeRun: lock.beforeRun });
          expect(result.status).toBe(1);
          expect(result.stdout).toContain('vanished while this request waited; not deploying');
          expect(result.stdout).not.toContain('Superseded by a newer deploy request');
          expect(phasesOf(stateDir, 'release-candidate')).toEqual(['queued', 'fail']);
          expect(docker).toBe('');
        } finally {
          lock.release();
        }
      }, 25_000);

      it('gives up on a wedged lock without removing a newer request from the queue file', () => {
        // A newer request (PID 4194300 here) replaces this one in the queue file while the lock stays held.
        const lock = holdLock(`${waitForQueue}\nprintf '4194300\\n${shaC}\\npush\\n' > "$MOCK_ROOT/queue"\nsleep 4`);
        try {
          const { dir, result } = fixture(
            { DEPLOY_LOCK_WAIT_SECONDS: '1', ...digests },
            { realFlock: true, beforeRun: lock.beforeRun },
          );
          expect(result.stdout).toContain('Failed to acquire deploy lock within 1s');
          expect(result.status).toBe(1);
          expect(readFileSync(join(dir, 'queue'), 'utf8')).toBe(`4194300\n${shaC}\npush\n`);
          expect(readdirSync(dir).filter((f) => f.startsWith('queue.'))).toEqual([]);
        } finally {
          lock.release();
        }
      }, 25_000);

      // The deploy it waited for moved the checkout: what this process loaded at its start is no longer the release's
      // code, although its own fetch changes nothing.
      it('restarts when the deploy code changed while it waited', () => {
        const lock = holdLock(`${waitForQueue}\necho '# newer' >> "$MOCK_ROOT/deploy/stages/health.sh"`);
        try {
          const { result, stateDir } = fixture({}, { realFlock: true, beforeRun: lock.beforeRun });
          expect(result.status, result.stdout + result.stderr).toBe(0);
          expect(result.stdout).toContain('The deploy code changed (deploy.sh or deploy/stages)');
          expect(phasesOf(stateDir, 'release-candidate')).toContain('success');
        } finally {
          lock.release();
        }
      }, 25_000);

      // deploy.sh changes in the pull and re-execs itself. The lock must stay held through the exec: a request blocked
      // on it (started once this deploy held the lock) gets it only after this deploy has swapped and exited.
      // The same when the release brings another stage file and deploy.sh itself is unchanged.
      it.each(['deploy.sh', 'deploy/stages/health.sh'])('keeps the lock through a self-restart (%s)', async (file) => {
        const { dir, result, stateDir } = fixture(
          { MOCK_SELF_UPDATE: '1', MOCK_SELF_UPDATE_FILE: file, MOCK_LOCK_WAITER: '1' },
          { realFlock: true },
        );
        expect(result.status, result.stdout + result.stderr).toBe(0);
        expect(result.stdout).toContain('The deploy code changed (deploy.sh or deploy/stages)');
        expect(result.stdout).toContain('keeping the deploy lock this process already holds');
        expect(result.stdout).not.toContain('Deploy already in progress');
        expect(existsSync(join(dir, 'queue'))).toBe(false);
        expect(readState(stateDir, 'live')?.sha).toBe(shaB);
        const waiter = join(dir, 'waiter');
        // The shell makes the file first and writes into it a moment later.
        const said = () => (existsSync(waiter) ? readFileSync(waiter, 'utf8').trim() : '');
        for (let i = 0; i < 150 && !said(); i++) await new Promise((ok) => setTimeout(ok, 20));
        expect(said()).toBe('after');
      }, 25_000);
    },
  );

  // A rollback to a release from before deploy/stages existed: its checkout has one script and no stage files.
  const olderCheckout =
    "rm -r deploy/stages; printf '#!/bin/bash\\necho the older script ran: $1 $2\\n' > old.sh; mv old.sh deploy.sh";
  it('hands over to the older script when the release has no deploy/stages', () => {
    const { result } = fixture({ MOCK_RESET_RUN: olderCheckout });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(result.stdout).toContain(`the older script ran: production ${shaB}`);
  });
  // The post-deploy guard's rollback can inherit DEPLOY_SELF_RESTARTED, so it never hands over: every stage was loaded
  // before the checkout moved, and the deploy finishes without the files.
  it('finishes with the code it loaded when it may not restart', () => {
    const { result, stateDir } = fixture({ MOCK_RESET_RUN: olderCheckout, DEPLOY_SELF_RESTARTED: '1' });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(result.stdout).not.toContain('the older script ran');
    expect(readState(stateDir, 'live')?.sha).toBe(shaB);
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('success');
  }, 25_000);

  it('fences a queued alarm rollback after a newer release takes over', () => {
    const { result, docker, stateDir } = fixture({
      DEPLOY_EXPECT_LIVE_ID: 'release-obsolete',
    });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(docker).not.toContain('pull ');
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('superseded');
    expect(readState(stateDir, 'live')?.sha).toBe(shaA);
  }, 25_000);
});
