import { afterEach, describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { cleanup, harness, dockerStubWith, dockerLog } from './hotswap-harness';

// The real deploy/hotswap-web.sh (./hotswap-harness.ts): the flip proven by Apache's own answer.
afterEach(cleanup);


/**
 * The flip proven by Apache's own answer. deploy/apache/rmhstudios.conf names the upstream port it routes to
 * (X-RMH-Upstream) for a loopback request carrying X-RMH-Probe; curl here plays that Apache, which reloads at once: it
 * names the port ACTIVE_CONF holds (7005, blue, before the first flip). The old container keeps serving until Apache
 * names the new port, and is stopped only after that, beside the smoke gate, once its connections have drained.
 */
describe.skipIf(process.platform !== 'linux')('hotswap flip: proven by the X-RMH-Upstream header', () => {
  // MOCK_UPSTREAM_STUCK: Apache never reloads and keeps naming that port. MOCK_UPSTREAM_STICKY=1: once Apache has named
  // the new port it keeps naming it (a flip back that never lands). MOCK_UPSTREAM_LATE=1: the reload of the flip lands
  // late: Apache names the old port while the include says the new one, and the new one only once the include has been
  // put back (the revert's reload never lands).
  const apache = `#!/bin/bash
probe=0
for a in "$@"; do [ "$a" != 'X-RMH-Probe: 1' ] || probe=1; done
[ "$probe" = 1 ] || exit 0
port=$(grep -oE '[0-9]+' "$ACTIVE_CONF" 2>/dev/null || echo 7005)
[ -z "\${MOCK_UPSTREAM_STUCK:-}" ] || port=$MOCK_UPSTREAM_STUCK
if [ "\${MOCK_UPSTREAM_LATE:-0}" = 1 ]; then
  if [ "$port" = 7015 ]; then touch "$REPO_DIR/flipped"; port=7005
  elif [ -f "$REPO_DIR/flipped" ]; then port=7015; fi
fi
if [ "\${MOCK_UPSTREAM_STICKY:-0}" = 1 ]; then
  [ "$port" != 7015 ] || touch "$REPO_DIR/sticky"
  [ ! -f "$REPO_DIR/sticky" ] || port=7015
fi
printf 'HTTP/1.1 200 OK\\r\\nX-RMH-Upstream: %s\\r\\nContent-Length: 0\\r\\n\\r\\n' "$port"
exit 0
`;
  const docker = dockerStubWith('echo "$*" >> "$REPO_DIR/docker.log"');

  it('refuses to prepare over the spare colour while Apache still routes to it', () => {
    // An earlier flip's revert was never confirmed: ACTIVE_CONF says blue (7005), Apache serves green (7015).
    const r = harness({ BAKE_SECONDS: '0', MOCK_UPSTREAM_STUCK: '7015' }, undefined, { curl: apache, docker });
    expect(r.result.status, r.out).toBe(1);
    expect(r.out).toContain('Apache routes to 7015 (rmhstudios-prod-web-green)');
    expect(dockerLog(r.dir)).not.toContain('rm -f rmhstudios-prod-web-green');
    expect(dockerLog(r.dir)).not.toContain('run -d');
  }, 45_000);

  it('moves traffic on the header, before the old container stops, then stops it as the rollback target', () => {
    const r = harness({ BAKE_SECONDS: '0' }, undefined, { curl: apache, docker });
    expect(r.result.status, r.out).toBe(0);
    expect(r.out).toContain('Apache confirmed routing to green (X-RMH-Upstream: 7015)');
    expect(r.out).not.toContain('Verifying flip: stopping');
    const lines = r.out.split('\n');
    const moved = lines.indexOf('::deploy-event::traffic-moved');
    const stopped = lines.findIndex((l) => l.includes('Stopped rmhstudios-prod-web-blue; kept as the rollback target.'));
    expect(moved).toBeGreaterThan(-1);
    expect(stopped).toBeGreaterThan(moved);
    expect(dockerLog(r.dir)).toContain('stop rmhstudios-prod-web-blue');
    expect(r.out).toMatch(/^::deploy-event::smoke-gate-passed$/m);
  }, 45_000);

  it('puts the include back, never stopping the old container, when Apache does not reload', () => {
    const r = harness({ BAKE_SECONDS: '0', FLIP_RELOAD_TIMEOUT: '1', MOCK_UPSTREAM_STUCK: '7005' }, undefined, {
      curl: apache,
      docker,
    });
    expect(r.result.status, r.out).toBe(1);
    expect(r.out).toContain('Apache still names upstream 7005');
    expect(r.out).not.toContain('traffic-moved');
    expect(dockerLog(r.dir)).not.toContain('stop rmhstudios-prod-web-blue');
    expect(dockerLog(r.dir)).toContain('rm -f rmhstudios-prod-web-green');
    expect(readFileSync(join(r.dir, 'active.conf'), 'utf8')).toContain('WEB_UPSTREAM_PORT 7005');
  }, 45_000);

  it('keeps both containers and pages a human when Apache does not name the old port again after the revert', () => {
    // The reload unit (external mode) lands the flip only after the wait for it gave up, and not the revert.
    const env = { BAKE_SECONDS: '0', FLIP_RELOAD_TIMEOUT: '1', MOCK_UPSTREAM_LATE: '1', HOTSWAP_RELOADER: 'external' };
    const r = harness(env, undefined, { curl: apache, docker });
    expect(r.result.status, r.out).toBe(4);
    expect(r.out).toContain('Apache names upstream 7015, not 7005, after the revert');
    expect(r.out).toMatch(/^::deploy-event::flip-revert-unproven$/m);
    expect(r.out).not.toContain('traffic-moved');
    // Apache may still route to the new container: it is not removed, and the old one never stopped.
    const calls = dockerLog(r.dir);
    expect(calls).toContain('update --restart unless-stopped rmhstudios-prod-web-green');
    expect(calls.slice(calls.indexOf('update --restart'))).not.toContain('rm -f rmhstudios-prod-web-green');
    expect(calls).not.toContain('stop rmhstudios-prod-web-blue');
    expect(readFileSync(join(r.dir, 'active.conf'), 'utf8')).toContain('WEB_UPSTREAM_PORT 7005');
  }, 45_000);

  it('proves the flip by stopping the old container while the vhost does not name its upstream', () => {
    const r = harness({ BAKE_SECONDS: '0' }, undefined, { docker });
    expect(r.result.status, r.out).toBe(0);
    expect(r.out).toContain('Apache does not name its upstream');
    expect(r.out).toContain('Verifying flip: stopping rmhstudios-prod-web-blue');
    // HOTSWAP_HEADER_PROOF=0 keeps the old proof even where the header answers, and does not mention it.
    const off = harness({ BAKE_SECONDS: '0', HOTSWAP_HEADER_PROOF: '0' }, undefined, { curl: apache, docker });
    expect(off.result.status, off.out).toBe(0);
    expect(off.out).toContain('Verifying flip: stopping rmhstudios-prod-web-blue');
    expect(off.out).not.toContain('does not name its upstream');
  }, 45_000);

  it('drains the old container by its connections, not a fixed wait', () => {
    // Two looks see a connection on the old port, then none.
    const ss = `#!/bin/bash
n=$(( $(cat "$REPO_DIR/ss-calls" 2>/dev/null || echo 0) + 1 )); echo "$n" > "$REPO_DIR/ss-calls"
[ "$n" -gt 2 ] || echo 'ESTAB 0 0 127.0.0.1:7005 127.0.0.1:50000'
exit 0
`;
    const t0 = Date.now();
    const r = harness({ BAKE_SECONDS: '0', DRAIN_SECONDS: '20' }, undefined, { curl: apache, docker, ss });
    expect(r.result.status, r.out).toBe(0);
    expect(r.out).toContain('rmhstudios-prod-web-blue drained (no connections on 7005)');
    expect(Date.now() - t0).toBeLessThan(15_000);
  }, 45_000);

  it('probes the path the vhost answers itself, so a slow new container cannot read as a flip that did not land', () => {
    const recording = apache.replace('probe=0', 'printf \'%s\\n\' "${@: -1}" >> "$REPO_DIR/curl-urls"\nprobe=0');
    const r = harness({ BAKE_SECONDS: '0' }, undefined, { curl: recording, docker });
    expect(r.result.status, r.out).toBe(0);
    const urls = readFileSync(join(r.dir, 'curl-urls'), 'utf8');
    expect(urls).toContain('http://127.0.0.1/__rmh-upstream');
    expect(urls).not.toContain('http://127.0.0.1/api/ready');
    // The vhost answers that path itself, before the catch-all proxy, with the header on its own 204.
    const vhost = readFileSync(resolve('deploy/apache/rmhstudios.conf'), 'utf8');
    const excluded = vhost.indexOf('ProxyPass /__rmh-upstream !');
    expect(excluded).toBeGreaterThan(-1);
    expect(vhost).toContain('Redirect 204 /__rmh-upstream');
    expect(excluded).toBeLessThan(vhost.indexOf('ProxyPass / http://localhost:${WEB_UPSTREAM_PORT}/'));
  }, 45_000);

  it('says a rollback has started before it moves traffic back, and prints the new logs only after', () => {
    const logging = dockerStubWith(`echo "$*" >> "$REPO_DIR/docker.log"
case "$1" in logs) echo 'new container crash line'; exit 0 ;; esac`);
    const quick = { BAKE_SECONDS: '0', GATE_BUDGET_SECONDS: '0', FLIP_RELOAD_TIMEOUT: '1' };
    const r = harness(quick, '#!/bin/bash\nexit 1\n', { curl: apache, docker: logging });
    expect(r.result.status, r.out).toBe(3);
    const lines = r.result.stdout.split('\n');
    const started = lines.indexOf('::deploy-event::rollback-started');
    const back = lines.findIndex((l) => l.includes('Rolled back: blue live again on 7005'));
    const logLine = lines.findIndex((l) => l.includes('new> new container crash line'));
    expect(started).toBeGreaterThan(-1);
    expect(back).toBeGreaterThan(started);
    expect(lines.indexOf('::deploy-event::rolledback')).toBeGreaterThan(started);
    expect(logLine, 'the logs come after traffic is back').toBeGreaterThan(back);
  }, 45_000);

  it('proves the flip back by the header too, and leaves the new release live when Apache does not move back', () => {
    const quick = { BAKE_SECONDS: '0', GATE_BUDGET_SECONDS: '0', FLIP_RELOAD_TIMEOUT: '1' };
    const back = harness(quick, '#!/bin/bash\nexit 1\n', { curl: apache, docker });
    expect(back.result.status, back.out).toBe(3);
    expect(back.out).toContain('Rolled back: blue live again on 7005');
    const stuck = harness({ ...quick, MOCK_UPSTREAM_STICKY: '1' }, '#!/bin/bash\nexit 1\n', { curl: apache, docker });
    expect(stuck.result.status, stuck.out).toBe(4);
    expect(stuck.out).toContain('Apache still names upstream 7015, not 7005, after the rollback flip');
    // The new container, which Apache still routes to, is not removed after the old one is started again.
    const calls = dockerLog(stuck.dir);
    expect(calls).toContain('start rmhstudios-prod-web-blue');
    expect(calls.slice(calls.indexOf('start rmhstudios-prod-web-blue'))).not.toContain('rm -f rmhstudios-prod-web-green');
  }, 45_000);
});
