import { afterEach, describe, expect, it } from 'vitest';
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { children, cleanup, harness, harnessCommand, dockerStubWith, dockerLog } from './hotswap-harness';

// The real deploy/hotswap-web.sh (./hotswap-harness.ts): prepare, flip and discard as separate steps.
afterEach(cleanup);


/**
 * `prepare` starts and warms the new container and touches nothing else; `flip` moves traffic to it, after checking
 * that it is the container it would start now, and prepares again when it is not; `discard` removes what prepare left
 * for this release only.
 */
describe.skipIf(process.platform !== 'linux')('hotswap prepare, flip and discard', () => {
  const envHash = (pools = '|||') => createHash('sha256').update(pools).digest('hex').slice(0, 16);
  // The prepared container, as `flip` inspects it: "<running>|<image>|<release label>|<pool settings hash>".
  const docker = (prepared: string) =>
    dockerStubWith(`echo "$*" >> "$REPO_DIR/docker.log"
case "$*" in
  *io.rmh.prepare-env*) echo '${prepared}'; exit 0 ;;
  *io.rmh.release-id*) echo "\${MOCK_RELEASE_LABEL:-}"; exit 0 ;;
esac`);

  it('prepare starts the new container, labelled, and leaves Apache, the old container and the restart policy alone', () => {
    const r = harness({ DEPLOY_RELEASE_ID: 'release-1' }, undefined, { docker: docker('') }, ['prepare']);
    expect(r.result.status, r.out).toBe(0);
    expect(r.out).toContain('Prepared rmhstudios-prod-web-green on 7015; blue still live on 7005');
    const calls = dockerLog(r.dir);
    expect(calls).toContain('run -d --no-deps --name rmhstudios-prod-web-green --label io.rmh.release-id=release-1');
    expect(calls).toContain(`--label io.rmh.prepare-env=${envHash()}`);
    expect(calls).not.toContain('update --restart');
    expect(calls).not.toContain('stop ');
    expect(existsSync(join(r.dir, 'active.conf'))).toBe(false);
    expect(r.out).not.toContain('::deploy-event::');
  }, 45_000);

  it('flip uses the prepared container when it is the one it would start now', () => {
    const r = harness(
      { BAKE_SECONDS: '0', DEPLOY_RELEASE_ID: 'release-1' },
      undefined,
      { docker: docker(`true|sha256:new|release-1|${envHash()}`) },
      ['flip'],
    );
    expect(r.result.status, r.out).toBe(0);
    expect(r.out).toContain('Flipping to rmhstudios-prod-web-green, prepared earlier on 7015');
    const calls = dockerLog(r.dir);
    expect(calls).not.toContain('run -d');
    expect(calls).toContain('update --restart unless-stopped rmhstudios-prod-web-green');
    expect(readFileSync(join(r.dir, 'active.conf'), 'utf8')).toContain('WEB_UPSTREAM_PORT 7015');
  }, 45_000);

  it('flip prepares again when the pool sizes, the image or the release differ, or the container stopped', () => {
    const cases: Array<[string, string, Record<string, string>]> = [
      [`true|sha256:new|release-1|${envHash()}`, 'the pool sizes changed', { DATABASE_POOL_SIZE: '6' }],
      [`true|sha256:other|release-1|${envHash()}`, 'runs another image', {}],
      [`true|sha256:new|release-0|${envHash()}`, 'was prepared for release-0', {}],
      [`false|sha256:new|release-1|${envHash()}`, 'is not running', {}],
    ];
    for (const [prepared, why, env] of cases) {
      const r = harness(
        { BAKE_SECONDS: '0', DEPLOY_RELEASE_ID: 'release-1', ...env },
        undefined,
        { docker: docker(prepared) },
        ['flip'],
      );
      expect(r.result.status, r.out).toBe(0);
      expect(r.out).toContain('Preparing rmhstudios-prod-web-green again before the flip:');
      expect(r.out).toContain(why);
      expect(dockerLog(r.dir)).toContain('run -d --no-deps --name rmhstudios-prod-web-green');
    }
  }, 60_000);

  it('prepare stopped with TERM during its compose run lets the run finish, then removes the container it started', async () => {
    // `compose run` takes a moment; once it has returned, the container exists and carries this release's label.
    const slowRun = dockerStubWith(`echo "$*" >> "$REPO_DIR/docker.log"
case "$*" in
  *'compose '*' run -d '*) touch "$REPO_DIR/run-started"; sleep 1.5; touch "$REPO_DIR/created"; exit 0 ;;
  *io.rmh.release-id*) [ ! -f "$REPO_DIR/created" ] || echo release-1; exit 0 ;;
esac`);
    const { dir, command, options } = harnessCommand(
      { DEPLOY_RELEASE_ID: 'release-1' },
      '#!/bin/bash\nexit 0\n',
      { docker: slowRun },
      ['prepare'],
    );
    const child = spawn(command[0]!, command.slice(1), { ...options, stdio: ['ignore', 'pipe', 'pipe'] });
    children.push(child);
    let out = '';
    child.stdout!.on('data', (d) => (out += d));
    child.stderr!.on('data', (d) => (out += d));
    // 'close', not 'exit': 'exit' can fire while the script's last lines are still in the pipe, and `out` is read below.
    const ended = new Promise<number | null>((done) => child.on('close', (code) => done(code)));
    for (let i = 0; i < 200 && !existsSync(join(dir, 'run-started')); i++) await new Promise((r) => setTimeout(r, 25));
    expect(existsSync(join(dir, 'run-started')), out).toBe(true);
    child.kill('SIGTERM');
    expect(await ended, out).toBe(143);
    expect(existsSync(join(dir, 'created'))).toBe(true);
    const calls = dockerLog(dir).trim().split('\n');
    expect(calls.at(-1)).toBe('rm -f rmhstudios-prod-web-green');
    expect(calls.findIndex((c) => c.includes(' run -d '))).toBeLessThan(calls.length - 1);
    expect(dockerLog(dir)).not.toMatch(/(rm -f|stop) rmhstudios-prod-web-blue/);
    expect(out).toContain('Stopped before the flip: removed rmhstudios-prod-web-green; blue stays live.');
    expect(out).not.toContain('is healthy');
  }, 45_000);

  it('discard removes only the container prepared for this release', () => {
    const env = { DEPLOY_RELEASE_ID: 'release-1' };
    const own = harness({ ...env, MOCK_RELEASE_LABEL: 'release-1' }, undefined, { docker: docker('') }, ['discard']);
    expect(own.result.status, own.out).toBe(0);
    expect(dockerLog(own.dir)).toContain('rm -f rmhstudios-prod-web-green');
    expect(dockerLog(own.dir)).not.toContain('blue');
    const other = harness({ ...env, MOCK_RELEASE_LABEL: 'release-0' }, undefined, { docker: docker('') }, ['discard']);
    expect(other.result.status, other.out).toBe(0);
    expect(dockerLog(other.dir)).not.toContain('rm -f');
  }, 45_000);
});
