import { spawnSync } from 'node:child_process';
import { chmodSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';

// deploy.sh's curl_retry talks to Discord and GitHub. Run the real function with a fake curl and a no-op sleep.
const deploy = readFileSync(resolve(import.meta.dirname, '../../deploy.sh'), 'utf8');
const from = deploy.indexOf('curl_retry() {');
const to = deploy.indexOf('# Usage: get_commit_info', from);
if (from < 0 || to < 0) throw new Error('curl_retry not found in deploy.sh');
const curlRetry = deploy.slice(from, to);
// set_github_status and the background variant sit between get_commit_info and send_deploy_started.
const statusFrom = deploy.indexOf('set_github_status() {');
const statusTo = deploy.indexOf('send_deploy_started() {', statusFrom);
if (statusFrom < 0 || statusTo < 0) throw new Error('set_github_status not found in deploy.sh');
const githubStatus = deploy.slice(statusFrom, statusTo);

const dirs: string[] = [];
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

/** `codes` is the sequence of HTTP statuses the fake curl returns, one per call; `net` makes it fail like a dead network. */
function run(codes: string[], options: { net?: boolean; retryMax?: number } = {}) {
  const dir = mkdtempSync(join(tmpdir(), 'curl-retry-'));
  dirs.push(dir);
  writeFileSync(join(dir, 'count'), '0');
  writeFileSync(join(dir, 'codes'), codes.join('\n') + '\n');
  writeFileSync(
    join(dir, 'curl'),
    `#!/bin/bash
n=$(( $(cat "${dir}/count") + 1 )); echo "$n" > "${dir}/count"
${options.net ? 'exit 7' : `code=$(sed -n "\${n}p" "${dir}/codes"); code=\${code:-500}; printf '{"retry_after":1}\\n%s' "$code"`}
`,
    { mode: 0o755 },
  );
  chmodSync(join(dir, 'curl'), 0o755);
  const script = `
set -uo pipefail
ENVIRONMENT=production
log() { printf '%s\\n' "$1"; }
sleep() { echo "$1" >> "${dir}/sleeps"; }
${curlRetry}
${options.retryMax ? `CURL_RETRY_MAX=${options.retryMax} ` : ''}curl_retry -X POST https://example.test/endpoint
echo "rc=$?"
`;
  const result = spawnSync('/bin/bash', ['-c', script], {
    env: { ...process.env, PATH: `${dir}:/usr/bin:/bin` },
    encoding: 'utf8',
    timeout: 5000,
  });
  const sleeps = (() => {
    try {
      return readFileSync(join(dir, 'sleeps'), 'utf8').trim().split('\n').filter(Boolean).map(Number);
    } catch {
      return [] as number[];
    }
  })();
  return {
    output: result.stdout + result.stderr,
    stdout: result.stdout,
    stderr: result.stderr,
    sleeps,
    calls: Number(readFileSync(join(dir, 'count'), 'utf8')),
  };
}

describe('curl_retry', () => {
  it('returns on the first success', () => {
    const { output, calls } = run(['200']);
    expect(calls).toBe(1);
    expect(output).toContain('rc=0');
  });

  // The 31 s that a bad GitHub token cost, twice per deploy, in webhook.log.
  it.each(['400', '401', '403', '404', '422'])('does not retry a %s: the request itself is wrong', (code) => {
    const { output, calls } = run([code, '200']);
    expect(calls).toBe(1);
    expect(output).toContain('not retrying');
    expect(output).toContain('rc=1');
  });

  it.each(['500', '502', '503'])('still retries a %s and gives up after four tries', (code) => {
    const { output, calls } = run([code, code, code, code, '200']);
    expect(calls).toBe(4);
    expect(output).toContain('rc=1');
  });

  it('recovers when a transient failure is followed by a success', () => {
    const { output, calls } = run(['503', '200']);
    expect(calls).toBe(2);
    expect(output).toContain('rc=0');
  });

  it('retries a dead network four times', () => {
    const { output, calls } = run([], { net: true });
    expect(calls).toBe(4);
    expect(output).toContain('rc=1');
  });

  // set_github_status runs `curl_retry … > /dev/null`: with its log lines on stdout, every retry and every HTTP
  // status vanished, which is why webhook.log showed 31 s stalls and nothing about them.
  it('logs to stderr so stdout is only the response body', () => {
    const { stdout, stderr } = run(['503', '200']);
    expect(stderr).toContain('HTTP 503 from webhook, retrying');
    expect(stdout).not.toContain('retrying');
    expect(stdout).toContain('{"retry_after":1}');
  });

  it('does not sleep after the final attempt', () => {
    const { sleeps, stderr } = run(['500', '500', '500', '500']);
    expect(sleeps).toEqual([2, 4, 8]);
    expect(stderr).toContain('giving up after 4 attempts');
  });

  it('honours CURL_RETRY_MAX', () => {
    const { calls } = run([], { net: true, retryMax: 2 });
    expect(calls).toBe(2);
  });
});

describe('GitHub commit status', () => {
  /** Runs the real set_github_status / set_github_status_async with a fake curl that records every call. */
  function runStatus(script: string, options: { net?: boolean; holdFirst?: boolean } = {}) {
    const dir = mkdtempSync(join(tmpdir(), 'gh-status-'));
    dirs.push(dir);
    writeFileSync(join(dir, 'calls'), '');
    writeFileSync(
      join(dir, 'curl'),
      `#!/bin/bash
echo "$*" >> "${dir}/calls"
${options.holdFirst ? `[ -s "${dir}/first" ] || { echo x > "${dir}/first"; for _ in $(seq 1 200); do [ -e "${dir}/go" ] && break; /bin/sleep 0.05; done; }` : ''}
${options.net ? 'exit 7' : `printf '{}\n204'`}
`,
      { mode: 0o755 },
    );
    writeFileSync(join(dir, 'git'), '#!/bin/bash\necho 0123456789abcdef0123456789abcdef01234567\n', { mode: 0o755 });
    const full = `
set -uo pipefail
ENVIRONMENT=production
GITHUB_TOKEN=token
GITHUB_REPO=owner/repo
GIT_BIN=${dir}/git
DIR=${dir}
log() { printf '%s\\n' "$1"; }
sleep() { :; }
${curlRetry}
${githubStatus}
${script}
`;
    const result = spawnSync('/bin/bash', ['-c', full], {
      env: { ...process.env, PATH: `${dir}:/usr/bin:/bin` },
      encoding: 'utf8',
      timeout: 10_000,
    });
    return {
      output: result.stdout + result.stderr,
      calls: readFileSync(join(dir, 'calls'), 'utf8').trim().split('\n').filter(Boolean),
    };
  }

  // The 31 s twice per deploy in webhook.log, on a call whose only job is a badge on the commit.
  it('is bounded: two attempts, each with a connect and total timeout', () => {
    const { output, calls } = runStatus('set_github_status pending "Deploy started"', { net: true });
    expect(calls).toHaveLength(2);
    for (const call of calls) expect(call).toMatch(/--connect-timeout 5 --max-time 10 /);
    expect(output).toContain('WARNING: Failed to set GitHub commit status (pending) after retries.');
  });

  it('does not block on the start-of-deploy status, and keeps it ahead of the final one', () => {
    // The fake curl holds the first (pending) call until the script creates `go`. The script only creates it after
    // set_github_status_async has returned, so a blocking implementation would hang until the test times out.
    const { output, calls } = runStatus(
      `set_github_status_async pending "Deploy started"
echo returned
touch "$DIR/go"
set_github_status success "Deploy succeeded"
echo finished`,
      { holdFirst: true },
    );
    expect(output.indexOf('returned')).toBeGreaterThanOrEqual(0);
    expect(output.indexOf('returned')).toBeLessThan(output.indexOf('finished'));
    expect(calls).toHaveLength(2);
    expect(calls[0]).toContain('pending');
    expect(calls[1]).toContain('success');
  });
});
