import { afterEach, describe, expect, it } from 'vitest';
import { readState } from '../../../deploy/release-state.mjs';
import { cleanup, shaA, shaB, fixture, pulls } from './fixture';

// The real deploy.sh on a hermetic host (./fixture.ts). Pulling the optional exchange image: by digest or commit tag.
afterEach(cleanup);

describe('production deploy orchestration', () => {
  // rmx-server rides along only when the release names its digest, and then only by that digest, never by tag.
  it('pulls the exchange image by its digest, and fails the release when that pull fails', () => {
    const digest = `sha256:${'e'.repeat(64)}`;
    const { result, docker, stateDir } = fixture({
      RELEASE_EXPECT_EXCHANGE_DIGEST: digest,
      MOCK_PULL_NOSPACE: 'always',
    });
    expect(result.status, result.stdout + result.stderr).not.toBe(0);
    expect(pulls(docker)).toHaveLength(6);
    expect(pulls(docker)).toContain(`pull ghcr.io/stickms/rmhstudios-exchange@${digest}`);
    expect(docker).not.toContain('pull ghcr.io/stickms/rmhstudios-exchange:');
    expect(readState(stateDir, 'live')?.sha).toBe(shaA);
  }, 25_000);
  // The exchange is optional until its compose profile is on: its pull must not hold up a site deploy before then.
  it('goes on without the exchange image when its pull fails and the exchange profile is off', () => {
    const digest = `sha256:${'e'.repeat(64)}`;
    const { result, docker } = fixture({
      RELEASE_EXPECT_EXCHANGE_DIGEST: digest,
      MOCK_PULL_FAIL_EXCHANGE: '1',
    });
    expect(result.stdout).toContain('the exchange is off (no RMX_INTERNAL_SECRET), so the deploy goes on without it');
    expect(result.stdout).not.toContain('ERROR: failed to pull ghcr.io/stickms/rmhstudios-exchange');
    expect(result.stdout).toContain('Running database migrations');
    expect(docker).not.toContain(`tag ghcr.io/stickms/rmhstudios-exchange@${digest}`);
    expect(result.status, result.stdout + result.stderr).toBe(0);
  }, 25_000);
  // A host that never received the exchange image (a deploy without a digest) must not be left to a Docker Hub lookup.
  it('pulls the exchange by commit tag when the exchange is on, no digest was approved and the host has no image', () => {
    const { result, docker } = fixture({ MOCK_NO_EXCHANGE_IMAGE: '1' }, { env: 'RMX_INTERNAL_SECRET="s3cret"\n' });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(docker).toContain(`pull ghcr.io/stickms/rmhstudios-exchange:${shaB}`);
    expect(docker).toContain(`tag ghcr.io/stickms/rmhstudios-exchange:${shaB} rmhstudios-prod-exchange:latest`);
  }, 25_000);
  it('does not fail the release when that best-effort commit-tag pull fails', () => {
    const { result } = fixture(
      { MOCK_NO_EXCHANGE_IMAGE: '1', MOCK_PULL_FAIL_EXCHANGE: '1' },
      { env: 'RMX_INTERNAL_SECRET="s3cret"\n' },
    );
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(result.stdout).toContain('best-effort fallback');
    expect(result.stdout).not.toContain('ERROR: failed to pull ghcr.io/stickms/rmhstudios-exchange');
  }, 25_000);
  // 2026-12-04: pulling only when the host had no image kept #2007's host on a stale rmx-server forever.
  it('still pulls the commit tag over an exchange image the host already has when no digest was approved', () => {
    const { result, docker } = fixture({}, { env: 'RMX_INTERNAL_SECRET="s3cret"\n' });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(docker).toContain(`pull ghcr.io/stickms/rmhstudios-exchange:${shaB}`);
    expect(docker).toContain(`tag ghcr.io/stickms/rmhstudios-exchange:${shaB} rmhstudios-prod-exchange:latest`);
    expect(docker).toContain(
      `tag ghcr.io/stickms/rmhstudios-exchange:${shaB} rmhstudios-prod-exchange:${shaB.slice(0, 7)}`,
    );
    expect(result.stdout).toContain('no approved exchange digest');
    expect(result.stdout).toContain('webhook-server.cjs');
  }, 25_000);
  it('keeps the host exchange image when the commit-tag pull fails over an existing image', () => {
    const { result, docker } = fixture({ MOCK_PULL_FAIL_EXCHANGE: '1' }, { env: 'RMX_INTERNAL_SECRET="s3cret"\n' });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(result.stdout).toContain('best-effort fallback');
    expect(docker).not.toContain('tag ghcr.io/stickms/rmhstudios-exchange:');
  }, 25_000);
  it('pulls by the approved digest, not the commit tag, when the release carries one', () => {
    const digest = `sha256:${'e'.repeat(64)}`;
    const { result, docker } = fixture(
      { RELEASE_EXPECT_EXCHANGE_DIGEST: digest },
      { env: 'RMX_INTERNAL_SECRET="s3cret"\n' },
    );
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(docker).toContain(`pull ghcr.io/stickms/rmhstudios-exchange@${digest}`);
    expect(docker).not.toContain('pull ghcr.io/stickms/rmhstudios-exchange:');
    expect(docker).toContain(`tag ghcr.io/stickms/rmhstudios-exchange@${digest} rmhstudios-prod-exchange:latest`);
    expect(result.stdout).not.toContain('no approved exchange digest');
  }, 25_000);
  it('fails the release when the exchange pull fails and the exchange is on', () => {
    const { result, stateDir } = fixture(
      {
        RELEASE_EXPECT_EXCHANGE_DIGEST: `sha256:${'e'.repeat(64)}`,
        MOCK_PULL_FAIL_EXCHANGE: '1',
      },
      { env: 'RMX_INTERNAL_SECRET="s3cret"\n' },
    );
    expect(result.status, result.stdout + result.stderr).not.toBe(0);
    expect(result.stdout).toContain('ERROR: failed to pull ghcr.io/stickms/rmhstudios-exchange');
    expect(result.stdout).not.toContain('Running database migrations');
    expect(readState(stateDir, 'live')?.sha).toBe(shaA);
  }, 25_000);
});
