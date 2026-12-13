import { afterEach, describe, expect, it } from 'vitest';
import { existsSync } from 'node:fs';
import { join } from 'node:path';
import { readState } from '../../../deploy/release-state.mjs';
import { cleanup, shaB, fixture } from './fixture';

// The real deploy.sh on a hermetic host (./fixture.ts). The Apache vhost sync: best-effort, never a failed release.
afterEach(cleanup);

describe('production deploy orchestration', () => {
  // The release's vhost reaches the host through the root rmh-apache-sync.path unit (deploy/apache/README.md).
  // Nothing about it may fail a release.
  describe('Apache vhost sync', () => {
    const request = (dir: string) => existsSync(join(dir, '.deploy-run/apache-request'));
    it('does nothing when the live vhost matches the release', () => {
      const { result, dir } = fixture({}, { apache: 'same' });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain('Apache vhost is in sync with this release');
      expect(request(dir)).toBe(false);
    }, 25_000);
    it('warns loudly, and keeps the release, when the sync unit is not installed', () => {
      const { result, stateDir } = fixture({}, { apache: 'differs' });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain('rmh-apache-sync.path is not installed, so it was NOT synced');
      expect(result.stdout).toContain('sudo systemctl enable --now rmh-apache-sync.path');
      expect(readState(stateDir, 'live')?.sha).toBe(shaB);
    }, 25_000);
    it('asks root to sync and logs the answer', () => {
      const { result } = fixture({}, { apache: 'unit' });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain('Apache vhost synced from this release and Apache reloaded');
    }, 25_000);
    it('keeps the release when root restored the old vhost', () => {
      const { result, stateDir } = fixture({ MOCK_APACHE_RESULT: 'configtest-failed-restored' }, { apache: 'unit' });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain(
        "WARNING: ⚠ the Apache vhost sync did not install this release's vhost: configtest-failed-restored.",
      );
      expect(readState(stateDir, 'live')?.sha).toBe(shaB);
    }, 25_000);
    it('warns when there is no live vhost to sync', () => {
      const { result } = fixture();
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain('WARNING: no live Apache vhost');
    }, 25_000);
  });
});
