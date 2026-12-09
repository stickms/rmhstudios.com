import { afterEach, describe, expect, it } from 'vitest';
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { spawn, spawnSync } from 'node:child_process';
import { readState } from '../../../deploy/release-state.mjs';
import { cleanup, shaA, shaB, shaC, posix, bash, prepare, fixture } from './fixture';

// The real deploy.sh on a hermetic host (./fixture.ts). Requests that arrive while another deploy holds the lock.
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

      it('pulls its images by digest while it waits for the lock, then deploys', () => {
        const lock = holdLock(`${waitForQueue}\ncp "$MOCK_ROOT/queue" "$MOCK_ROOT/saw-queue"\nsleep 1`);
        try {
          const { dir, result, stateDir } = fixture(
            { DEPLOY_RELEASE_ID: 'release-777-2', ...digests },
            { realFlock: true, beforeRun: lock.beforeRun },
          );
          expect(result.status, result.stdout + result.stderr).toBe(0);
          expect(result.stdout).toContain('Queuing for redeploy');
          expect(result.stdout).toContain("Pulling this release's images by digest while it waits for the lock");
          expect(result.stdout).toContain('Queued deploy now executing');
          const [at, run, wait, refs] = readFileSync(join(dir, 'prefetch.log'), 'utf8').trim().split('|');
          expect(run).toBe('777');
          expect(wait).toBe('0');
          expect(refs).toBe(
            `ghcr.io/stickms/rmhstudios-app@sha256:${'1'.repeat(64)} ghcr.io/stickms/rmhstudios-app-full@sha256:${'2'.repeat(64)}`,
          );
          const lockAcquired = readState(stateDir, 'release-777-2')?.events.find(
            (e: { phase: string }) => e.phase === 'lock-acquired',
          )?.at;
          expect(Number(at)).toBeLessThan(lockAcquired);
          // The running deploy saw it waiting, and it left its entry in place once it ran.
          const saw = readFileSync(join(dir, 'saw-queue'), 'utf8');
          expect(saw.split('\n')[0]).toMatch(/^\d+$/);
          expect(readFileSync(join(dir, 'queue'), 'utf8')).toBe(saw);
        } finally {
          lock.release();
        }
      }, 25_000);

      // Line 1 the PID, line 2 the requested commit, line 3 the kind, line 4 the epoch second its lock wait runs out,
      // written to a temp file beside it and renamed.
      it('writes the queue file atomically: its PID, the commit it asks for, push or rollback, and its lock deadline', () => {
        const cases: Array<{ env: Record<string, string>; sha: string; kind: string }> = [
          { env: {}, sha: shaB, kind: 'push' },
          { env: { ALLOW_OLDER_DEPLOY: '1' }, sha: shaB, kind: 'rollback' },
          { env: { DEPLOY_EXPECT_LIVE_ID: 'release-previous' }, sha: shaB, kind: 'rollback' },
          { env: {}, sha: '', kind: 'push' },
        ];
        for (const c of cases) {
          const lock = holdLock(`${waitForQueue}\ncp "$MOCK_ROOT/queue" "$MOCK_ROOT/saw-queue"`);
          try {
            const t0 = Math.floor(Date.now() / 1000);
            const { dir, result } = fixture(
              { ...c.env, DEPLOY_LOCK_WAIT_SECONDS: '1234' },
              { realFlock: true, beforeRun: lock.beforeRun, sha: c.sha },
            );
            const t1 = Math.ceil(Date.now() / 1000);
            expect(result.status, result.stdout + result.stderr).toBe(0);
            const [pid, sha, kind, deadline, rest] = readFileSync(join(dir, 'saw-queue'), 'utf8').split('\n');
            expect(pid).toMatch(/^\d+$/);
            expect([sha, kind, rest]).toEqual([c.sha, c.kind, '']);
            expect(Number(deadline)).toBeGreaterThanOrEqual(t0 + 1234);
            expect(Number(deadline)).toBeLessThanOrEqual(t1 + 1234);
            const queue = posix(join(dir, 'queue'));
            expect(readFileSync(join(dir, 'mv.log'), 'utf8')).toBe(
              `-f ${queue}.${pid} ${queue}\n${pid}\n${c.sha}\n${c.kind}\n${deadline}\n`,
            );
          } finally {
            lock.release();
          }
        }
      }, 60_000);

      it('runs the newest waiter; an older one is superseded whichever of them takes the lock first', async () => {
        const lock = holdLock(`while [ ! -f "$MOCK_ROOT/go" ]; do sleep 0.05; done`);
        try {
          const { dir, env, stateDir, command } = prepare({}, { realFlock: true, beforeRun: lock.beforeRun });
          const queued = () =>
            existsSync(join(dir, 'queue')) ? readFileSync(join(dir, 'queue'), 'utf8').split('\n')[0] : '';
          const launch = (id: string, sha: string) => {
            const child = spawn(bash, ['--noprofile', '--norc', '-c', command(sha)], {
              env: { ...env, DEPLOY_RELEASE_ID: id },
              stdio: ['ignore', 'pipe', 'pipe'],
            });
            let out = '';
            child.stdout?.on('data', (d) => (out += d));
            child.stderr?.on('data', (d) => (out += d));
            const done = new Promise<{ status: number | null; out: string }>((ok) =>
              child.on('close', (status) => ok({ status, out })),
            );
            return { pid: String(child.pid), done };
          };
          const until = async (cond: () => boolean) => {
            for (let i = 0; i < 250 && !cond(); i++) await new Promise((ok) => setTimeout(ok, 20));
            expect(cond()).toBe(true);
          };
          const older = launch('release-older', shaB);
          await until(() => queued() === older.pid);
          const newer = launch('release-newer', shaC);
          await until(() => queued() === newer.pid);
          writeFileSync(join(dir, 'go'), '');
          const [o, n] = await Promise.all([older.done, newer.done]);
          expect(n.status, n.out).toBe(0);
          expect(o.status, o.out).toBe(0);
          expect(o.out).toContain('Superseded by a newer deploy request');
          expect(phasesOf(stateDir, 'release-older')).toEqual(['queued', 'superseded']);
          expect(phasesOf(stateDir, 'release-newer')).toContain('success');
          expect(readState(stateDir, 'live')?.sha).toBe(shaC);
          expect(readFileSync(join(dir, 'swaps'), 'utf8').trim().split('\n')).toHaveLength(1);
        } finally {
          lock.release();
        }
      }, 40_000);

      // The newer request has already deployed, and left its entry (PID 4194301 here, gone by now), when the older one
      // gets the lock.
      it('supersedes an older waiter after the newer one has run', () => {
        const lock = holdLock(`${waitForQueue}\nprintf '4194301\\n${shaC}\\npush\\n1\\n' > "$MOCK_ROOT/queue"`);
        try {
          const { result, stateDir, docker } = fixture({}, { realFlock: true, beforeRun: lock.beforeRun });
          expect(result.status, result.stdout + result.stderr).toBe(0);
          expect(result.stdout).toContain('Superseded by a newer deploy request');
          expect(phasesOf(stateDir, 'release-candidate')).toEqual(['queued', 'superseded']);
          expect(docker).toBe('');
        } finally {
          lock.release();
        }
      }, 25_000);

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

      // deploy.sh changes in the pull and re-execs itself. The lock must stay held through the exec: a request blocked
      // on it (started once this deploy held the lock) gets it only after this deploy has swapped and exited.
      it('keeps the lock through a self-restart', async () => {
        const { dir, result, stateDir } = fixture(
          { MOCK_SELF_UPDATE: '1', MOCK_LOCK_WAITER: '1' },
          { realFlock: true },
        );
        expect(result.status, result.stdout + result.stderr).toBe(0);
        expect(result.stdout).toContain('deploy.sh was updated during pull — restarting with the new version.');
        expect(result.stdout).toContain('keeping the deploy lock this process already holds');
        expect(result.stdout).not.toContain('Deploy already in progress');
        expect(existsSync(join(dir, 'queue'))).toBe(false);
        expect(readState(stateDir, 'live')?.sha).toBe(shaB);
        const waiter = join(dir, 'waiter');
        for (let i = 0; i < 150 && !existsSync(waiter); i++) await new Promise((ok) => setTimeout(ok, 20));
        expect(readFileSync(waiter, 'utf8').trim()).toBe('after');
      }, 25_000);
    },
  );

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
