import { afterEach, describe, expect, it } from 'vitest';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { readState } from '../../../deploy/release-state.mjs';
import { cleanup, shaB, fixture, exchangeLines, ON } from './fixture';

// The real deploy.sh on a hermetic host (./fixture.ts). Starting and checking the optional exchange: best-effort.
afterEach(cleanup);

describe('production deploy orchestration', () => {
  // RMexcHange (deploy/README.md "Enabling RMexcHange"): with its secret in the env file the engine is started in the
  // services stage with the rest of the fleet, then checked for health after the site is healthy. It is best-effort:
  // nothing about it may fail or roll back a release.
  it('leaves the exchange alone while it has no secret', () => {
    const { result, docker } = fixture();
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(exchangeLines(docker)).toEqual([]);
  }, 25_000);
  it('starts the exchange in the services stage, before the swap, and checks it after', () => {
    const { result, docker, stateDir } = fixture({}, ON);
    expect(result.status, result.stdout + result.stderr).toBe(0);
    const lines = docker.split('\n');
    const siteUp = lines.findIndex((l) => l.includes(' up -d ') && !l.includes('--profile'));
    const exchangeUps = lines.flatMap((l, i) =>
      l.includes('--profile exchange up -d --no-build exchange') ? [i] : [],
    );
    expect(siteUp).toBeGreaterThanOrEqual(0);
    expect(exchangeUps).toHaveLength(2);
    expect(exchangeUps[0]).toBe(siteUp + 1);
    const out = result.stdout;
    expect(out.indexOf('Starting the exchange engine')).toBeGreaterThan(-1);
    expect(out.indexOf('Starting the exchange engine')).toBeLessThan(out.indexOf('Hotswapping web container'));
    expect(out).toContain('Exchange engine is up');
    expect(readState(stateDir, 'live')?.sha).toBe(shaB);
  }, 25_000);
  // 2026-12-04: the deploy of 6fba84308 died during the bake and the exchange, then started only at the tail, was
  // never created.
  it('has created the exchange even when the swap fails', () => {
    const { result, docker } = fixture({ MOCK_SWAP_EXIT: '1' }, ON);
    expect(result.status).not.toBe(0);
    expect(docker).toContain('--profile exchange up -d --no-build exchange');
  }, 25_000);
  it('points the status page at the exchange only while the exchange is on', () => {
    const on = fixture({}, ON);
    expect(readFileSync(join(on.dir, 'status-exchange-url'), 'utf8')).toContain('http://exchange:7020/health');
    const off = fixture();
    expect(existsSync(join(off.dir, 'status-exchange-url'))).toBe(false);
  }, 40_000);
  it('keeps a release whose exchange does not come up healthy, and says so', () => {
    const { result, stateDir } = fixture({ MOCK_EXCHANGE_HEALTH: 'unhealthy', DEPLOY_EXCHANGE_WAIT_SECONDS: '5' }, ON);
    expect(result.stdout).toContain("WARNING: the exchange container is 'unhealthy' after 5s");
    expect(result.stdout).toContain('the site deploy is unaffected');
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(readState(stateDir, 'live')?.sha).toBe(shaB);
  }, 25_000);
  it('does not wait out an exchange that keeps restarting', () => {
    const { result } = fixture(
      { MOCK_EXCHANGE_HEALTH: 'starting', MOCK_EXCHANGE_STATE: 'restarting 3', DEPLOY_EXCHANGE_WAIT_SECONDS: '60' },
      ON,
    );
    expect(result.stdout).toContain(
      "WARNING: the exchange container is 'crash-looping (restarting, 3 restarts)' after 0s",
    );
    expect(result.status, result.stdout + result.stderr).toBe(0);
  }, 25_000);
  it('keeps a release whose exchange will not start, and says so', () => {
    const { result, stateDir } = fixture({ MOCK_EXCHANGE_UP_FAIL: '1' }, ON);
    expect(result.stdout).toContain('WARNING: the exchange did not start in the services stage');
    expect(result.stdout).toContain('WARNING: the exchange did not start; the site deploy is unaffected.');
    expect(result.status, result.stdout + result.stderr).toBe(0);
    expect(readState(stateDir, 'live')?.sha).toBe(shaB);
  }, 25_000);
});
