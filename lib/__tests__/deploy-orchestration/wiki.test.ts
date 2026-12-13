import { afterEach, describe, expect, it } from 'vitest';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { createHmac } from 'node:crypto';
import { readState } from '../../../deploy/release-state.mjs';
import { WIKI_LOGIN_LABEL } from '@/lib/wiki/sso.server';
import { cleanup, shaB, fixture, wikiLines } from './fixture';

// The real deploy.sh on a hermetic host (./fixture.ts). Bringing the wiki up after the site: best-effort, never a
// failed release.
afterEach(cleanup);

describe('production deploy orchestration', () => {
  // The wiki (docs/wiki.md) is built on the host and started after the site is
  // healthy. It is best-effort: nothing about it may fail or roll back a release.
  it('brings the wiki up after the site is healthy, building it on a fresh base image', () => {
    const { result, docker } = fixture();
    expect(result.status, result.stdout + result.stderr).toBe(0);
    const wiki = wikiLines(docker);
    expect(wiki.findIndex((l) => l.includes('build --pull mediawiki'))).toBe(0);
    expect(wiki.some((l) => l.includes('up -d mediawiki'))).toBe(true);
    expect(result.stdout).toContain('Wiki is up');
    // Never part of the main bring-up or the image pulls.
    for (const line of docker.split('\n')) {
      if (line.includes(' up -d ') && !line.includes('--profile wiki')) expect(line).not.toContain('mediawiki');
    }
  }, 25_000);
  // The wiki container gets the two keys derived from BETTER_AUTH_SECRET, never the secret (docker-compose.yml), and
  // they must be the bytes env.php's hash_hmac() and lib/wiki/sso.server.ts derive, or every wiki sign-in breaks.
  it('hands the wiki only its derived keys, byte-identical to the site side', () => {
    const { result, dir } = fixture({ BETTER_AUTH_SECRET: '', WIKI_SECRET_KEY: '', WIKI_LOGIN_KEY: '' });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    const hmac = (label: string) => createHmac('sha256', 'fixture-auth-secret').update(label).digest('hex');
    const lines = readFileSync(join(dir, 'wiki-env'), 'utf8').trim().split('\n');
    expect(lines.length).toBeGreaterThan(0);
    for (const line of lines) {
      expect(line).toBe(`${hmac('rmhstudios wiki secret key v1')}|${hmac(WIKI_LOGIN_LABEL)}`);
    }
  }, 25_000);
  it('leaves the wiki alone when there is no secret to derive its keys from', () => {
    const { result, docker } = fixture(
      { BETTER_AUTH_SECRET: '', WIKI_SECRET_KEY: '', WIKI_LOGIN_KEY: '' },
      {
        beforeRun: (dir: string) =>
          writeFileSync(join(dir, '.env.production'), 'DATABASE_URL=postgresql://fixture:fixture@db:5432/rmh\n'),
      },
    );
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(result.stdout).toContain('The wiki keys could not be derived');
    expect(wikiLines(docker).some((l) => l.includes(' up -d'))).toBe(false);
  }, 25_000);
  it('keeps a release whose wiki will not build, and says so', () => {
    const { result, docker, stateDir } = fixture({
      MOCK_WIKI_FAIL: '1',
    });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(result.stdout).toContain('WARNING: the wiki did not build or start; the site deploy is unaffected.');
    expect(wikiLines(docker).some((l) => l.includes('up -d mediawiki'))).toBe(false);
    expect(readState(stateDir, 'last-successful')?.sha).toBe(shaB);
  }, 25_000);
  it('keeps a release whose wiki does not come up healthy, and says so', () => {
    const { result, stateDir } = fixture({
      MOCK_WIKI_HEALTH: 'unhealthy',
      DEPLOY_WIKI_WAIT_SECONDS: '5',
    });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(result.stdout).toContain("WARNING: the wiki container is 'unhealthy' after 5s");
    expect(readState(stateDir, 'last-successful')?.sha).toBe(shaB);
  }, 25_000);
  it('does not wait out a wiki container that keeps restarting', () => {
    // 120 s of waiting would blow the test's 25 s budget: the step has to give up as soon as it sees the restarts.
    const { result, stateDir } = fixture({
      MOCK_WIKI_HEALTH: 'starting',
      MOCK_WIKI_STATE: 'restarting 3',
      DEPLOY_WIKI_WAIT_SECONDS: '120',
    });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(result.stdout).toContain("WARNING: the wiki container is 'crash-looping (restarting, 3 restarts)' after 0s");
    expect(readState(stateDir, 'last-successful')?.sha).toBe(shaB);
  }, 25_000);
});
