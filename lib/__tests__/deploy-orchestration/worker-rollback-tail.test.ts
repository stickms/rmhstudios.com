import { afterEach, describe, expect, it } from 'vitest';
import { copyFileSync, existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { readState } from '../../../deploy/release-state.mjs';
import { cleanup, shaB, fixture } from './fixture';

// The real deploy.sh on a hermetic host (./fixture.ts). A worker rollback and the best-effort tail it does not wait out.
afterEach(cleanup);

describe('production deploy orchestration', () => {
  // The best-effort tail must never hold up a rollback: here it waits (up to 10 minutes) for a wiki stuck at
  // 'starting', and the non-web rollback asks it to stop instead of waiting that out.
  it('does not wait out the best-effort tail before rolling the non-web services back', () => {
    const started = Date.now();
    const { result, stateDir } = fixture(
      {
        MOCK_LATE_FAILURE: '1',
        MOCK_LATE_RESTARTS: '2',
        MOCK_LATE_GROWS: '1',
        HEALTH_RECHECK_SECONDS: '1',
        MOCK_WIKI_HEALTH: 'starting',
        DEPLOY_WIKI_WAIT_SECONDS: '600',
      },
      { beforeRun: (_d, s) => writeFileSync(join(s, '..', 'wiki-built-tree'), `${shaB}\n`) },
    );
    expect(result.status, result.error?.message || result.stdout + result.stderr).toBe(1);
    expect(Date.now() - started).toBeLessThan(18_000);
    expect(result.stdout).toContain('Stopping the best-effort steps (rolling the non-web services back)');
    expect(result.stdout).toContain('not waited for: rolling the non-web services back');
    expect(result.stdout.indexOf('Stopping the best-effort steps')).toBeLessThan(
      result.stdout.indexOf('Rolling back non-web services'),
    );
    expect(readState(stateDir, 'release-candidate')?.phase).toBe('rolledback');
  }, 25_000);
  // Nor an early exit, which holds the deploy lock until cleanup ends: a bake that rolled back kills a stalled Demucs
  // model download (it used to be waited for, up to about an hour) and skips the steps after it.
  it.skipIf(process.platform === 'win32')(
    'kills a stalled Demucs download when the deploy exits early, and skips the rest of the tail',
    () => {
      const started = Date.now();
      const { dir, result } = fixture(
        {
          MOCK_BAKE_UNTIL_TAIL: '1',
          MOCK_SWAP_EXIT: '3',
          CURL_BIN: 'stalled-curl',
          DEMUCS_MODEL_DIR: 'models',
          DEMUCS_MODEL_BYTES: '10',
        },
        {
          env: 'RMX_INTERNAL_SECRET=fixture\n',
          beforeRun: (d, s) => {
            writeFileSync(join(s, '..', 'wiki-built-tree'), `${shaB}\n`);
            copyFileSync(resolve('deploy/ensure-demucs-model.sh'), join(d, 'deploy/ensure-demucs-model.sh'));
            // A download that never ends. Its start is recorded, so the hotswap can end the bake only once it runs.
            writeFileSync(
              join(d, 'bin/stalled-curl'),
              `#!/bin/bash\ntouch "$MOCK_ROOT/download-started"\nexec sleep 60\n`,
              {
                mode: 0o755,
              },
            );
            writeFileSync(
              join(d, 'deploy/hotswap-web.sh'),
              readFileSync(join(d, 'deploy/hotswap-web.sh'), 'utf8').replace(
                'echo swap >>',
                'for _ in $(seq 1 500); do [ -f "$MOCK_ROOT/download-started" ] && break; sleep 0.02; done\necho swap >>',
              ),
            );
          },
        },
      );
      expect(result.status, result.stdout + result.stderr).toBe(1);
      expect(Date.now() - started).toBeLessThan(18_000);
      expect(existsSync(join(dir, 'download-started')), 'the download must have started').toBe(true);
      expect(result.stdout).toContain('Stopping the best-effort steps (the deploy is exiting (exit 1))');
      expect(result.stdout).toContain('Stopping the Demucs model check: the deploy is exiting');
      expect(result.stdout).toContain('the Demucs model download failed');
      expect(result.stdout).toContain('Skipped the exchange check: the deploy is exiting');
      expect(readdirSync(join(dir, 'models')).filter((f) => f.endsWith('.part'))).toEqual([]);
    },
    25_000,
  );
});
