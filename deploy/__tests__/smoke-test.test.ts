import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';

const dirs: string[] = [];
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

// curl is the only external boundary: a stand-in serves each probed path.
function smoke(fakeCurl: string, env: Record<string, string> = {}) {
  const dir = mkdtempSync(join(tmpdir(), 'rmh-smoke-'));
  dirs.push(dir);
  mkdirSync(join(dir, 'bin'));
  writeFileSync(join(dir, 'bin/curl'), `#!/bin/bash\n${fakeCurl}\n`, { mode: 0o755 });
  return spawnSync('/bin/bash', [resolve('deploy/smoke-test.sh')], {
    env: {
      PATH: `${join(dir, 'bin')}:/usr/bin:/bin`,
      BASE_URL: 'http://smoke.test',
      ORIGIN_HOST: '',
      ...env,
    },
    encoding: 'utf8',
    timeout: 10_000,
  });
}

const pages = `
for last; do :; done
case "$last" in
  */blog/rss.xml) printf '<rss>\\0\\n200' ;;
  */sitemap.xml) printf '<sitemapindex>\\n200' ;;
  */api/ready) printf 'ok\\n200' ;;
  *) printf '<html>\\0\\n200' ;;
esac`;

describe.skipIf(process.platform === 'win32')('deploy smoke test', () => {
  // A NUL byte in a probed body made bash print "ignored null byte in input"
  // on every probe attempt, flooding the deploy log during the bake.
  it('tolerates NUL bytes in a response without warning', () => {
    const result = smoke(pages);
    expect(result.stderr).not.toContain('null byte');
    expect(result.status, result.stderr).toBe(0);
    expect(result.stdout).toContain('ok   /');
  });
  // Exit 2 = slow or unreachable (a timeout, no connection, a 502/503/504): deploy/bake-policy.sh waits
  // longer before it rolls back on these than on a response that is plainly wrong (exit 1).
  it('fails a probe whose page is unreachable, as slow (exit 2)', () => {
    const result = smoke('exit 7');
    expect(result.status).toBe(2);
    expect(result.stderr).toContain('FAIL / — HTTP 000');
  });
  it('fails a 503 (a dependency blip) as slow, and a 500 as broken', () => {
    expect(smoke(`printf 'down\\n503'`).status).toBe(2);
    const broken = smoke(`printf 'boom\\n500'`);
    expect(broken.status).toBe(1);
    expect(broken.stderr).toContain('FAIL / — HTTP 500');
  });
  it('lets a broken probe win over a slow one', () => {
    const result = smoke(`
for last; do :; done
case "$last" in
  */sitemap.xml) exit 7 ;;
  */api/ready) printf 'x\\n500' ;;
  */blog/rss.xml) printf '<rss>\\n200' ;;
  *) printf '<html>\\n200' ;;
esac`);
    expect(result.status).toBe(1);
  });
  it('still fails a 200 whose body lacks the expected marker', () => {
    const result = smoke(`printf 'maintenance\\n200'`);
    expect(result.status).toBe(1);
    expect(result.stderr).toContain("body lacks '<html'");
  });
  it('fails when Node answers for the server in Rust, if Rust is meant to', () => {
    const answers = (head: string) =>
      pages.replace('  *) ', `  */api/news/stories) printf 'HTTP/1.1 ${head}\\r\\n\\r\\n{"rust":1}' ;;\n  *) `);
    const said = (head: string, rust = '1') => smoke(answers(head), { SMOKE_RUST: rust });
    expect(said('200 OK\\r\\nServer-Timing: rust, total;dur=1').status).toBe(0);
    const nodes = said('200 OK\\r\\nServer-Timing: total;dur=1');
    expect(nodes.status).toBe(1);
    expect(nodes.stderr).toContain('answered by Node and not by Rust');
    expect(said('500 Oops\\r\\nServer-Timing: rust').status).toBe(1);
    expect(said('503 Down').status).toBe(2);
    expect(said('200 OK', '0').status).toBe(0);
  });
});
