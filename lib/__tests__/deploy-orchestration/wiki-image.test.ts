import { afterEach, describe, expect, it } from 'vitest';
import { existsSync, readFileSync, utimesSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { cleanup, shaB, fixture, wikiLines } from './fixture';

// The real deploy.sh on a hermetic host (./fixture.ts). Building, recording and reusing the wiki image.
afterEach(cleanup);

describe('production deploy orchestration', () => {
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
