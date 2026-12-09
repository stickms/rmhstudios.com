import { afterEach, describe, expect, it } from 'vitest';
import { existsSync, readFileSync, utimesSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { createHmac } from 'node:crypto';
import { readState } from '../../../deploy/release-state.mjs';
import { WIKI_LOGIN_LABEL } from '@/lib/wiki/sso.server';
import { cleanup, shaB, fixture, wikiLines } from './fixture';

// The real deploy.sh on a hermetic host (./fixture.ts). The Apache vhost sync and the wiki: best-effort, never a failed
// release.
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
  // The wiki image is rebuilt only when deploy/mediawiki changed since its last healthy build (the tree deploy.sh
  // records beside the journal), once a week, or when asked; otherwise the tail starts the image already on disk.
  describe('the wiki image', () => {
    const marker = (stateDir: string) => join(stateDir, '..', 'wiki-built-tree');
    // The git mock answers the HEAD commit for any revision, so the "tree" of this release is shaB.
    const built = (when?: Date) => ({
      beforeRun: (_dir: string, stateDir: string) => {
        writeFileSync(marker(stateDir), `${shaB}\n`);
        if (when) utimesSync(marker(stateDir), when, when);
      },
    });
    it('records the tree of a healthy build, then only starts the image on disk while the tree is unchanged', () => {
      const first = fixture();
      expect(first.result.status, first.result.stdout + first.result.stderr).toBe(0);
      expect(readFileSync(marker(first.stateDir), 'utf8').trim()).toBe(shaB);
      const { result, docker } = fixture({}, built());
      expect(result.status, result.stdout + result.stderr).toBe(0);
      const wiki = wikiLines(docker);
      expect(wiki.some((l) => l.includes(' build '))).toBe(false);
      expect(wiki.some((l) => l.includes('up -d --no-build mediawiki'))).toBe(true);
      expect(result.stdout).toContain('Starting the wiki from its image');
    }, 25_000);
    it('does not record a build that did not come up healthy', () => {
      const { result, stateDir } = fixture({ MOCK_WIKI_HEALTH: 'unhealthy', DEPLOY_WIKI_WAIT_SECONDS: '5' });
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(existsSync(marker(stateDir))).toBe(false);
    }, 25_000);
    it.each([
      [
        'deploy/mediawiki changed',
        {},
        { beforeRun: (_d: string, s: string) => writeFileSync(marker(s), 'f'.repeat(40)) },
        'deploy/mediawiki changed since the last healthy build',
      ],
      [
        'the last build is a week old',
        {},
        built(new Date(Date.now() - 8 * 86_400_000)),
        'the last build is 8 days old',
      ],
      ['DEPLOY_WIKI_REBUILD=1', { DEPLOY_WIKI_REBUILD: '1' }, built(), 'DEPLOY_WIKI_REBUILD=1'],
    ])(
      'rebuilds it after the release is validated when %s',
      (_name, extra, options, reason) => {
        const { result, docker } = fixture(extra, options);
        expect(result.status, result.stdout + result.stderr).toBe(0);
        const wiki = wikiLines(docker);
        expect(wiki.findIndex((l) => l.includes('build --pull mediawiki'))).toBe(0);
        expect(wiki.some((l) => l.includes('--no-build'))).toBe(false);
        expect(result.stdout).toContain(`Building and starting the wiki (best-effort; ${reason}`);
        expect(result.stdout.indexOf('recorded as a success')).toBeLessThan(
          result.stdout.indexOf('Building and starting the wiki'),
        );
      },
      25_000,
    );
    it('falls back to the build when the image on disk will not start', () => {
      const { result, docker } = fixture({ MOCK_WIKI_START_FAIL: '1' }, built());
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(result.stdout).toContain(
        'The wiki did not start from the image on disk; it is rebuilt after the release is validated.',
      );
      const wiki = wikiLines(docker);
      expect(wiki.findIndex((l) => l.includes('build --pull mediawiki'))).toBeGreaterThan(
        wiki.findIndex((l) => l.includes('--no-build')),
      );
      expect(result.stdout).toContain(
        'Building and starting the wiki (best-effort; the wiki did not start from the image on disk)',
      );
    }, 25_000);
  });
});
