import { afterEach, describe, expect, it } from 'vitest';
import { readState } from '../../../deploy/release-state.mjs';
import { cleanup, fixture, shaB } from './fixture';

// The real deploy.sh on a hermetic host (./fixture.ts). The crossing of hosted worlds (docs/hosted-worlds.md): it starts
// with the fleet once it is set up, and is not restarted under the people who play through it.
afterEach(cleanup);

const ON = { env: 'CROSSING_SECRET=s3cret\nCROSSING_HOST=play.example.com\n' };
const ups = (docker: string) => docker.split('\n').filter((line) => line.includes('--profile crossing up'));

describe('production deploy orchestration', () => {
  it('leaves the crossing alone until it has a secret and a name', () => {
    for (const env of [undefined, 'CROSSING_SECRET=s3cret\n']) {
      const { result, docker } = fixture({}, env ? { env } : {});
      expect(result.status, result.stdout + result.stderr).toBe(0);
      expect(docker).not.toContain('--profile crossing');
    }
  }, 40_000);
  it('starts the crossing where none runs', () => {
    const { result, docker } = fixture({}, ON);
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(ups(docker)).toHaveLength(1);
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
  it('keeps a release whose crossing will not start, and says so', () => {
    const { result, stateDir } = fixture({ MOCK_CROSSING_UP_FAIL: '1' }, ON);
    expect(result.stdout).toContain('WARNING: the crossing did not start; the site deploy is unaffected.');
    expect(result.stdout).toContain('port is already allocated');
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(readState(stateDir, 'live')?.sha).toBe(shaB);
  }, 25_000);
});
