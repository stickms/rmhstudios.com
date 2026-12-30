import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { readState } from '../../../deploy/release-state.mjs';
import { cleanup, fixture, shaB } from './fixture';

// The real deploy.sh on a hermetic host (./fixture.ts). The crossing of hosted worlds (docs/hosted-worlds.md): it starts
// with the fleet once it is set up, and is not restarted under the people who play through it.
afterEach(cleanup);

const ON = { env: 'CROSSING_HOST=localhost\n' };
const ups = (docker: string) => docker.split('\n').filter((line) => line.includes('--profile crossing up'));

describe('production deploy orchestration', () => {
  it('leaves the crossing alone until it has a name', () => {
    const { result, docker } = fixture();
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(docker).not.toContain('--profile crossing');
    expect(docker).not.toContain('rm -f rmhstudios-prod-crossing');
  }, 25_000);
  it('removes one that runs once its name is gone', () => {
    const { result, docker } = fixture({ MOCK_CROSSING: 'new new' });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(docker).toContain('rm -f rmhstudios-prod-crossing');
  }, 25_000);
  it('starts the crossing where none runs, with a key of its own and not the secret of the site', () => {
    const { result, docker, dir } = fixture({ CROSSING_SECRET: '' }, ON);
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(ups(docker)).toHaveLength(1);
    expect(result.stdout).toContain('The crossing is up.');
    // The key web signs with: lib/worlds/__tests__/tickets.test.ts.
    const key = '4ac117960ccb122b5fea61466ffc692c90bb1effc33db811e3ae429bae3200de';
    expect(readFileSync(join(dir, 'crossing-key'), 'utf8').trim()).toBe(key);
  }, 25_000);
  it('takes a key from the env file, and says when the name leads nowhere', () => {
    const { result, dir } = fixture({}, { env: 'CROSSING_HOST=play.invalid\nCROSSING_SECRET=mine\n' });
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(readFileSync(join(dir, 'crossing-key'), 'utf8').trim()).toBe('mine');
    expect(result.stdout).toContain('WARNING: play.invalid has no address yet');
  }, 25_000);
  it('keeps a crossing that has not changed, and so the games on it', () => {
    const { result, docker } = fixture({ MOCK_CROSSING: 'new new' }, ON);
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(ups(docker)).toEqual([]);
    expect(result.stdout).toContain('The crossing has not changed and keeps running.');
  }, 25_000);
  it('starts it anew when its settings or the service changed', () => {
    for (const running of ['old new', 'new old']) {
      const { result, docker } = fixture({ MOCK_CROSSING: running }, ON);
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(ups(docker), running).toHaveLength(1);
    }
  }, 40_000);
  it('keeps a release whose crossing does not answer, and says so', () => {
    const { result, stateDir } = fixture({ MOCK_CROSSING_HEALTH: '1' }, ON);
    expect(result.stdout).toContain('WARNING: the crossing does not answer; the site deploy is unaffected.');
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(readState(stateDir, 'live')?.sha).toBe(shaB);
  }, 40_000);
  it('keeps a release whose crossing will not start, and says so', () => {
    const { result, stateDir } = fixture({ MOCK_CROSSING_UP_FAIL: '1' }, ON);
    expect(result.stdout).toContain('WARNING: the crossing did not start; the site deploy is unaffected.');
    expect(result.stdout).toContain('port is already allocated');
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(readState(stateDir, 'live')?.sha).toBe(shaB);
  }, 25_000);
});
