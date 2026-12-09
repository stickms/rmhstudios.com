import { spawnSync } from 'node:child_process';
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';

// deploy/apache/sync-vhost.sh runs as root (rmh-apache-sync.service) when a deploy asks it to install the release's
// vhost. These run the real script against a temp checkout, a temp sites-available and stub apache2ctl / systemctl.

const SCRIPT = resolve(__dirname, '../apache/sync-vhost.sh');
const NONCE = '0123456789abcdef';
const dirs: string[] = [];
afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

function run(
  opts: {
    source?: string;
    live?: string | null;
    liveName?: string;
    configtestFails?: boolean;
    request?: string;
    sourceSymlink?: boolean;
    liveSymlink?: boolean;
  } = {},
) {
  const dir = realpathSync(mkdtempSync(join(tmpdir(), 'apache-sync-')));
  dirs.push(dir);
  const repo = join(dir, 'repo');
  const sites = join(dir, 'sites');
  const bin = join(dir, 'bin');
  for (const d of [join(repo, 'deploy/apache'), join(repo, '.deploy-run'), sites, bin]) mkdirSync(d, { recursive: true });
  const src = join(repo, 'deploy/apache/rmhstudios.conf');
  if (opts.sourceSymlink) {
    writeFileSync(join(dir, 'elsewhere.conf'), 'ServerName evil\n');
    symlinkSync(join(dir, 'elsewhere.conf'), src);
  } else writeFileSync(src, opts.source ?? 'ServerName new\n');
  const live = join(sites, opts.liveName ?? 'rmhstudios.conf');
  if (opts.liveSymlink) {
    writeFileSync(join(dir, 'target.conf'), 'ServerName old\n');
    symlinkSync(join(dir, 'target.conf'), live);
  } else if (opts.live !== null) writeFileSync(live, opts.live ?? 'ServerName old\n');
  const calls = join(dir, 'calls.log');
  writeFileSync(
    join(bin, 'apache2ctl'),
    `#!/usr/bin/env bash\necho "apache2ctl $*" >> "${calls}"\n${opts.configtestFails ? 'exit 1' : 'exit 0'}\n`,
  );
  writeFileSync(join(bin, 'systemctl'), `#!/usr/bin/env bash\necho "systemctl $*" >> "${calls}"\n`);
  chmodSync(join(bin, 'apache2ctl'), 0o755);
  chmodSync(join(bin, 'systemctl'), 0o755);
  writeFileSync(join(repo, '.deploy-run/apache-request'), opts.request ?? `${NONCE}\n`);
  const result = spawnSync('bash', [SCRIPT], {
    encoding: 'utf8',
    env: {
      ...process.env,
      REPO_DIR: repo,
      APACHE_SITES_DIR: sites,
      APACHE2CTL_BIN: join(bin, 'apache2ctl'),
      SYSTEMCTL_BIN: join(bin, 'systemctl'),
    },
  });
  const doneFile = join(repo, '.deploy-run/apache-done');
  return {
    result,
    live,
    sites,
    answer: existsSync(doneFile) ? readFileSync(doneFile, 'utf8').trim() : '',
    calls: existsSync(calls) ? readFileSync(calls, 'utf8') : '',
    requestLeft: existsSync(join(repo, '.deploy-run/apache-request')),
  };
}

describe('deploy/apache/sync-vhost.sh', () => {
  it('backs up, installs, configtests and reloads when the vhost differs', () => {
    const r = run();
    expect(r.result.status, r.result.stdout + r.result.stderr).toBe(0);
    expect(r.answer).toBe(`${NONCE} synced`);
    expect(readFileSync(r.live, 'utf8')).toBe('ServerName new\n');
    expect(readFileSync(`${r.live}.bak-deploy`, 'utf8')).toBe('ServerName old\n');
    expect(r.calls).toBe('apache2ctl configtest\nsystemctl reload apache2\n');
    expect(r.requestLeft).toBe(false);
  });

  it('restores the backup and reloads when configtest fails', () => {
    const r = run({ configtestFails: true });
    expect(r.answer).toBe(`${NONCE} configtest-failed-restored`);
    expect(readFileSync(r.live, 'utf8')).toBe('ServerName old\n');
    expect(r.calls).toBe('apache2ctl configtest\nsystemctl reload apache2\n');
  });

  it('does nothing but answer when the vhost is already in sync', () => {
    const r = run({ live: 'ServerName new\n' });
    expect(r.answer).toBe(`${NONCE} in-sync`);
    expect(r.calls).toBe('');
  });

  it('syncs a live vhost named rmhstudios.com.conf', () => {
    const r = run({ liveName: 'rmhstudios.com.conf' });
    expect(r.answer).toBe(`${NONCE} synced`);
    expect(readFileSync(r.live, 'utf8')).toBe('ServerName new\n');
  });

  it('never creates a vhost that is not there', () => {
    const r = run({ live: null });
    expect(r.answer).toBe(`${NONCE} no-vhost`);
    expect(existsSync(join(r.sites, 'rmhstudios.conf'))).toBe(false);
  });

  it('refuses a source that is a symlink', () => {
    const r = run({ sourceSymlink: true });
    expect(r.answer).toBe(`${NONCE} refused`);
    expect(readFileSync(r.live, 'utf8')).toBe('ServerName old\n');
    expect(r.calls).toBe('');
  });

  it('refuses a live vhost that is a symlink', () => {
    const r = run({ liveSymlink: true });
    expect(r.answer).toBe(`${NONCE} refused`);
    expect(readFileSync(r.live, 'utf8')).toBe('ServerName old\n');
    expect(r.calls).toBe('');
  });

  it.each([
    ['a piped log', 'CustomLog "|/bin/sh -c id" combined\n'],
    ['a single-quoted piped log', "ErrorLog '|/bin/sh -c id'\n"],
    ['RewriteMap prg:', 'RewriteMap m "prg:/bin/sh"\n'],
    ['LoadModule', 'LoadModule evil_module /tmp/evil.so\n'],
    ['an Include of another file', 'Include /home/rmhstudios/evil.conf\n'],
    ['a piped log split over a continuation line', 'CustomLog \\\n  "|/bin/sh -c id" combined\n'],
  ])('refuses a vhost with %s', (_, line) => {
    const r = run({ source: `ServerName new\n${line}` });
    expect(r.answer).toBe(`${NONCE} refused`);
    expect(readFileSync(r.live, 'utf8')).toBe('ServerName old\n');
    expect(r.calls).toBe('');
  });

  it('ignores a malformed request without touching anything', () => {
    const r = run({ request: '../../etc/passwd\n' });
    expect(r.answer).toBe('');
    expect(r.requestLeft).toBe(false);
    expect(readFileSync(r.live, 'utf8')).toBe('ServerName old\n');
  });

  // The repo's vhost must pass the script's own content guard, or every deploy would answer "refused".
  it('accepts the vhost in this repository', () => {
    const r = run({ source: readFileSync(resolve(__dirname, '../apache/rmhstudios.conf'), 'utf8') });
    expect(r.answer).toBe(`${NONCE} synced`);
  });
});

// lib/rate-limit.ts getClientIp reads CF-Connecting-IP first. mod_remoteip ignores a direct client's copy of that
// header for its own address but forwards it untouched, so without an overwrite a direct hit on the origin picks its
// own rate-limit bucket. The vhost must replace it with the address mod_remoteip settled on, inside the remoteip block.
describe('deploy/apache/rmhstudios.conf client-IP boundary', () => {
  const vhost = readFileSync(resolve(__dirname, '../apache/rmhstudios.conf'), 'utf8');
  const remoteip = /<IfModule mod_remoteip\.c>([\s\S]*?)<\/IfModule>/.exec(vhost)?.[1] ?? '';
  const directives = remoteip
    .split('\n')
    .map((line) => line.trim())
    .filter((line) => line && !line.startsWith('#'));

  it('overwrites CF-Connecting-IP with the verified address, after the trusted-proxy list', () => {
    const set = directives.indexOf('RequestHeader set CF-Connecting-IP "expr=%{REMOTE_ADDR}"');
    expect(set).toBeGreaterThan(-1);
    const lastProxy = directives.reduce((last, line, i) => (line.startsWith('RemoteIPTrustedProxy ') ? i : last), -1);
    expect(lastProxy).toBeGreaterThan(-1);
    expect(set).toBeGreaterThan(lastProxy);
    expect(directives).toContain('RemoteIPHeader CF-Connecting-IP');
  });

  it('drops X-Real-IP, the other header the app would read', () => {
    expect(directives).toContain('RequestHeader unset X-Real-IP');
  });

  it('never sets the header outside the remoteip block (it would be the Cloudflare edge address there)', () => {
    const outside = vhost.replace(/<IfModule mod_remoteip\.c>[\s\S]*?<\/IfModule>/, '');
    expect(outside).not.toMatch(/^\s*RequestHeader\s+set\s+CF-Connecting-IP/im);
  });
});
