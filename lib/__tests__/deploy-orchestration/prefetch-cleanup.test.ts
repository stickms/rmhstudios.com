import { afterEach, describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { readState } from '../../../deploy/release-state.mjs';
import { cleanup, shaB, posix, fixture, settled, pulls } from './fixture';

// The real deploy.sh on a hermetic host (./fixture.ts). Prefetched images, the routine disk cleanup, and what the
// hotswap is given.
afterEach(cleanup);

describe('production deploy orchestration', () => {
  describe('prefetched images', () => {
    const own = 'a1b2c3d4e5f6';
    const digest = (hex12: string) => `sha256:${hex12}${'0'.repeat(52)}`;
    const now = Math.floor(Date.now() / 1000);
    const env = {
      DEPLOY_RELEASE_ID: 'release-500-1',
      RELEASE_EXPECT_WEB_DIGEST: digest(own),
      RELEASE_EXPECT_FULL_DIGEST: digest('0f0f0f0f0f0f'),
    };
    const images = {
      'rmhstudios-app': [
        `latest sha256:live`,
        `prefetch-500-${now}-${own} sha256:own`,
        `prefetch-400-${now}-cccccccccccc sha256:older`,
        `prefetch-600-${now}-dddddddddddd sha256:newer`,
        `prefetch-0-${now - 3 * 3600}-eeeeeeeeeeee sha256:expired`,
        // Pull requests' prefetches (candidate-image.yml): the merged one this release ships, another open one, and
        // one whose pull request never merged.
        `prefetch-pr7-${now}-0f0f0f0f0f0f sha256:merged`,
        `prefetch-pr8-${now}-bbbbbbbbbbbb sha256:open`,
        `prefetch-pr9-${now - 3 * 3600}-999999999999 sha256:abandoned`,
        `prefetch-0-${now}-ffffffffffff sha256:fresh`,
      ].join('\n'),
      // A prefetch tag on a local repository is never a rollback image (prune_rollback_images).
      'rmhstudios-prod-app': [
        'latest 2026-12-08',
        'prefetch-1-2-aaaaaaaaaaaa 2026-12-08',
        'abc 2026-12-07',
        'def 2026-12-06',
        'ghi 2026-12-05',
      ].join('\n'),
    };
    const rmis = (docker: string) => docker.split('\n').filter((line) => line.startsWith('rmi '));

    it("drops consumed, superseded and expired prefetch tags, keeps a newer release's, and needs no pull reserve", () => {
      const { result, docker } = fixture(
        { ...env, DEPLOY_PULL_RESERVE_GB: '6', MOCK_ON_DISK: 'all' },
        { images, fakeDisk: false },
      );
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain("This release's images are already on disk (prefetched by digest)");
      // Nothing to pull: both are on disk by their approved digests.
      expect(pulls(docker)).toEqual([]);
      expect(result.stdout).toContain(`ghcr.io/stickms/rmhstudios-app@${digest(own)} is already on disk`);
      expect(docker).toContain(
        `tag ghcr.io/stickms/rmhstudios-app@${digest(own)} ghcr.io/stickms/rmhstudios-app:${shaB}`,
      );
      const removed = rmis(docker).join('\n');
      expect(removed).toContain(`rmi ghcr.io/stickms/rmhstudios-app:prefetch-500-${now}-${own}`);
      expect(removed).toContain(`rmi ghcr.io/stickms/rmhstudios-app:prefetch-400-${now}-cccccccccccc`);
      expect(removed).toContain('-eeeeeeeeeeee');
      expect(removed).not.toContain('-dddddddddddd');
      expect(removed).not.toContain('-ffffffffffff');
      // A pull request's prefetch goes once a release shipped its images, or when it expires; never for a run id.
      expect(removed).toContain(`rmi ghcr.io/stickms/rmhstudios-app:prefetch-pr7-${now}-0f0f0f0f0f0f`);
      expect(removed).toContain('-999999999999');
      expect(removed).not.toContain('prefetch-pr8-');
      // This release's own prefetch tag goes only after its :latest tag points at the image.
      expect(docker.indexOf(`rmi ghcr.io/stickms/rmhstudios-app:prefetch-500-`)).toBeGreaterThan(
        docker.indexOf('rmhstudios-prod-app:latest'),
      );
      // The rollback trim after the release keeps two and counts SHA tags only: `ghi` is the one beyond them, and the
      // prefetch tag is not counted.
      expect(removed).toContain('rmi rmhstudios-prod-app:ghi');
      expect(removed).not.toContain('rmhstudios-prod-app:abc');
      expect(removed).not.toContain('rmhstudios-prod-app:def');
      expect(removed).not.toContain('rmhstudios-prod-app:prefetch');
    }, 25_000);

    it('pulls only the image that is not on disk by its digest', () => {
      const { result, docker } = fixture({ ...env, MOCK_ON_DISK: `ghcr.io/stickms/rmhstudios-app@${digest(own)}` });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(pulls(docker)).toEqual([`pull ghcr.io/stickms/rmhstudios-app-full@${digest('0f0f0f0f0f0f')}`]);
    }, 25_000);
  });

  // The routine cleanup's `rmi` of an old rollback image used to run before every pull, on the disk it extracts onto.
  describe('the routine disk cleanup', () => {
    const before = (docker: string, what: string) => docker.indexOf(what) < docker.indexOf('pull ');
    it('waits until after the release when there is room to pull', () => {
      const { result, docker } = fixture(
        {},
        { images: { 'rmhstudios-prod-app': 'abc 2026-12-07\ndef 2026-12-06\nghi 2026-12-05' } },
      );
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(docker).toContain('container prune -f');
      expect(before(docker, 'container prune -f')).toBe(false);
      expect(before(docker, 'rmi ')).toBe(false);
      expect(before(docker, 'builder prune')).toBe(false);
      expect(docker).toContain('rmi rmhstudios-prod-app:ghi');
      expect(docker).not.toContain('rmi rmhstudios-prod-app:def');
      expect(result.stdout).toContain('Disk healthy (the routine cleanup runs after the release, step 6).');
    }, 25_000);
    it('runs before the pull, ahead of the hard ladder, when the disk is short', () => {
      const { result, docker } = fixture({ DEPLOY_PULL_RESERVE_GB: '6', DEPLOY_HEADROOM_GB: '2' }, { fakeDisk: true });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain('under the 8G the pull needs — running the routine cleanup first.');
      expect(before(docker, 'builder prune -f --filter')).toBe(true);
      expect(docker.indexOf('builder prune -f --filter')).toBeLessThan(docker.indexOf('builder prune -af'));
    }, 25_000);
  });

  it('gives the hotswap the queue file, its PID and the commit it shipped, and records a bake cut short', async () => {
    const { dir, result, stateDir } = fixture({
      MOCK_BAKE_CUT: '1',
      DISCORD_WEBHOOK_URL: 'https://discord.test/hook',
      DEPLOY_DISCORD_MSG_ID: '123456789',
    });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    const [queue, pid, holderSha] = readFileSync(join(dir, 'hotswap-env'), 'utf8').trim().split('|');
    expect(queue).toBe(posix(join(dir, 'queue')));
    expect(pid).toMatch(/^\d+$/);
    // The HEAD it reset to: bake_newer_release_waiting cuts the bake only for a push that descends from it.
    expect(holderSha).toBe(shaB);
    expect(readState(stateDir, 'release-candidate')?.events.map((e: { phase: string }) => e.phase)).toContain(
      'bake-cut-short',
    );
    // The success card goes out from a background job after deploy.sh exits.
    const discord = (await settled(join(dir, 'discord.log'), (text) => text.includes('deploy succeeded')))
      .trim()
      .split('\n');
    // The final card keeps the note on the bake line after the stage moved on.
    expect(discord.at(-1)).toContain(
      'Smoke test + bake (bake cut short at 2m 10s: a newer release is waiting (7/7 probes ok))',
    );
    expect(discord.at(-1)).toContain('deploy succeeded');
  }, 25_000);
});
