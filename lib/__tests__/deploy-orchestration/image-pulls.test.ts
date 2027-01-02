import { afterEach, describe, expect, it } from 'vitest';
import { readState } from '../../../deploy/release-state.mjs';
import { cleanup, shaA, fixture, pulls } from './fixture';

// The real deploy.sh on a hermetic host (./fixture.ts). Pulling the release's images: disk room, reclaim and retry.
afterEach(cleanup);

describe('production deploy orchestration', () => {
  // A pull can outgrow the up-front estimate and die mid-transfer. That is fixable
  // by freeing space, so reclaim and retry once instead of failing the release.
  it('reclaims and retries once when a pull runs out of disk', () => {
    const { result, docker, stateDir } = fixture({
      MOCK_PULL_NOSPACE: '1',
    });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(result.stdout).toContain('Pull ran out of disk');
    expect(pulls(docker)).toHaveLength(4);
    expect(docker.indexOf('builder prune -af')).toBeLessThan(docker.lastIndexOf('pull '));
    const names = readState(stateDir, 'release-candidate')?.steps?.map((step: { name: string }) => step.name);
    // Enough room before the pull: no gentle cleanup, and the reclaim is timed inside the pull's own step.
    expect(names).not.toContain('reclaim-gentle');
    expect(names.indexOf('reclaim-hard')).toBe(names.indexOf('pull-images') - 1);
  }, 25_000);
  // Freeing the build cache is cheap and enough here; deleting every unused image
  // would also remove the :rollback image the post-deploy rollback depends on.
  it('stops reclaiming once there is enough room and keeps the rollback images', () => {
    const { result, docker, stateDir } = fixture(
      {
        DEPLOY_PULL_RESERVE_GB: '6',
        DEPLOY_HEADROOM_GB: '2',
      },
      {
        fakeDisk: true,
      },
    );
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(docker).toContain('builder prune -af');
    expect(docker).not.toContain('image prune -af');
    expect(result.stdout).toContain('After reclaim: 50G free');
    // Each is a step of its own, so the journal says what a slow disk check spent its time on. The code is fetched beside
    // them, so its step can end between any two.
    const own = ['host-memory', 'reclaim-gentle', 'reclaim-hard', 'disk-check'];
    const names = readState(stateDir, 'release-candidate')?.steps?.map((step: { name: string }) => step.name);
    expect(names.slice(0, names.indexOf('disk-check') + 1).filter((name: string) => own.includes(name))).toEqual(own);
  }, 25_000);
  it('retries a no-space pull only once', () => {
    const { result, docker, stateDir } = fixture({
      MOCK_PULL_NOSPACE: 'always',
    });
    expect(result.status, result.stdout + result.stderr).not.toBe(0);
    expect(pulls(docker)).toHaveLength(4);
    expect(readState(stateDir, 'live')?.sha).toBe(shaA);
  }, 25_000);
  it('does not reclaim or retry when a pull fails for another reason', () => {
    const { result, docker } = fixture({
      MOCK_PULL_FAIL: '1',
    });
    expect(result.status, result.stdout + result.stderr).not.toBe(0);
    expect(pulls(docker)).toHaveLength(2);
    expect(docker).not.toContain('builder prune -af');
    expect(result.stdout).not.toContain('Pull ran out of disk');
  }, 25_000);
  // 2026-10-25: the disk filled mid-deploy, took Postgres down, and left containers
  // unable to start. The guard must reclaim the (otherwise never-cleaned) BuildKit
  // cache first and, if there is still not enough room, refuse BEFORE pulling.
  it('reclaims the build cache and refuses to pull when it cannot make room', () => {
    const { result, docker } = fixture({
      DEPLOY_PULL_RESERVE_GB: '999999',
    });
    expect(result.status, result.stdout + result.stderr).not.toBe(0);
    expect(docker).toContain('builder prune -af');
    expect(result.stdout).toContain('need ≥');
    expect(docker).not.toContain('pull ');
  }, 25_000);
  it('trims only old build cache, and nothing hard, when there is room', () => {
    const { result, docker } = fixture();
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(docker).toMatch(/builder prune -f --filter until=72h/);
    expect(docker).not.toContain('builder prune -af');
  }, 25_000);
});
