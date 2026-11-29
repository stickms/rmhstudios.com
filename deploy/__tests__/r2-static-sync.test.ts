import { spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';

const deploy = readFileSync(resolve(import.meta.dirname, '../../deploy.sh'), 'utf8');

function section(start: string, end: string) {
  const from = deploy.indexOf(start);
  const to = deploy.indexOf(end, from);
  if (from < 0 || to < 0) throw new Error(`Missing deployment section: ${start} → ${end}`);
  return deploy.slice(from, to);
}

// The R2 static asset sync (Step 2a), the migration step, and the join of background work.
const launch = section('# ── Step 2a:', '# ── Step 3b:');
const joins = section('# ── Join background best-effort jobs', '# ── Cloudflare cache rules');
const compose = section('dc() {', '# ── Helper: prune');
const dirs: string[] = [];
const quote = (value: string) => `'${value.replaceAll("'", "'\\''")}'`;
const shellPath = (value: string) => value.replaceAll('\\', '/').replace(/^([A-Za-z]):/, (_, drive: string) => '/' + drive.toLowerCase());

afterEach(() => {
  for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
});

interface Invocation {
  args: string[];
  migrated: boolean;
}

function runDeploy(options: { cdn?: boolean; migration?: 'pending' | 'current' | 'fail' } = {}) {
  const dir = mkdtempSync(join(tmpdir(), 'r2-deploy-'));
  dirs.push(dir);
  const repo = join(dir, 'repo with spaces');
  mkdirSync(repo, { recursive: true });
  copyFileSync(join(resolve(import.meta.dirname, '../..'), 'docker-compose.yml'), join(repo, 'docker-compose.yml'));
  const envFile = join(repo, '.env.test');
  writeFileSync(envFile, [
    'DATABASE_URL=postgresql://test:test@base:5432/test',
    ...(options.cdn === false ? [] : ['VITE_CDN_BASE_URL=https://cdn.example.test']),
  ].join('\n') + '\n');
  writeFileSync(join(dir, 'calls'), '');
  writeFileSync(join(dir, 'events'), '');

  // Docker is the external boundary: record the actual argv and model migration
  // completion. Unknown commands fail closed; no daemon or network is reachable.
  const docker = join(dir, 'docker.cjs');
  writeFileSync(docker, `#!${process.execPath}
const fs = require('node:fs');
const path = require('node:path');
const root = process.env.TEST_ROOT;
const file = (name) => path.join(root, name);
const event = (name) => fs.appendFileSync(file('events'), name + '\\n');
const mark = (name) => fs.writeFileSync(file(name), '');
const exists = (name) => fs.existsSync(file(name));
const pause = () => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 5);
const args = process.argv.slice(2);
fs.appendFileSync(file('calls'), JSON.stringify({ args, migrated: exists('migrated') }) + '\\n');
const cmd = args.join(' ');
if (args[0] === 'inspect') { console.log('true'); process.exit(0); }
if (args[0] === 'image' && args[1] === 'inspect') { console.log('{}'); process.exit(0); }
if (args[0] === 'network') {
  process.exit(0);
}
if (cmd.includes('scripts/sync-static-assets-to-r2.mjs')) {
  mark('static-started'); event('static-started'); process.exit(0);
}
if (cmd.includes('migrate status')) {
  if (process.env.TEST_CDN === '1') {
    for (let i = 0; i < 200 && !exists('static-started'); i++) pause();
  }
  event('migration-status');
  if (process.env.TEST_MIGRATION === 'current') { mark('migrated'); process.exit(0); }
  console.log('1 pending migration'); process.exit(1);
}
if (cmd.includes('migrate deploy')) {
  event('migration-started'); pause();
  if (process.env.TEST_MIGRATION === 'fail') { console.log('P3018: migration failed'); process.exit(1); }
  mark('migrated'); event('migration-finished'); process.exit(0);
}
console.error('Unexpected Docker invocation:', args); process.exit(97);
`);
  chmodSync(docker, 0o755);
  const dockerWrapper = join(dir, 'docker-wrapper');
  writeFileSync(dockerWrapper, `#!/bin/bash\nexec ${quote(shellPath(process.execPath))} ${quote(shellPath(docker))} "$@"\n`, { mode: 0o755 });

  const harnessScript = join(dir, 'harness.sh');
  writeFileSync(harnessScript, `
set -euo pipefail
exec 200>>"$TEST_ROOT/lock"
REPO_DIR=${quote(shellPath(repo))}
ENV_FILE=${quote(shellPath(envFile))}
DOCKER_BIN=${quote(shellPath(dockerWrapper))}
PROJECT_NAME=rmhstudios-test
IMAGE_NAME=rmhstudios-test-app
ENVIRONMENT=production
log() { printf '%s\\n' "$1"; }
step_start() { :; }
step_done() { :; }
stage() { :; }
release_event() { :; }
update_deploy_status() { printf 'status: %s %s\\n' "$1" "$2"; }
# The production diagnostic uses GNU grep -P; keep this harness portable on
# macOS by substituting only those diagnostics, leaving real gates untouched.
grep() {
  if [ "\${1:-}" = '-oP' ]; then
    if [ "$#" -gt 2 ]; then cat "$3" > /dev/null; else cat > /dev/null; fi
    case "$2" in *'K[0-9]'*) printf '5432\\n' ;; *) printf 'base:5432\\n' ;; esac
  else
    command grep "$@"
  fi
}
${compose}
${launch}
printf 'foreground-complete\\n' >> "$TEST_ROOT/events"
${joins}
printf 'deploy-complete\\n' >> "$TEST_ROOT/events"
`);
  const result = spawnSync(process.platform === 'win32' ? 'C:/Program Files/Git/bin/bash.exe' : '/bin/bash', [harnessScript], {
    cwd: repo,
    env: {
      ...process.env,
      PATH: '/usr/bin:/bin',
      TEST_ROOT: dir.replaceAll('\\', '/'),
      TEST_CDN: options.cdn === false ? '0' : '1',
      TEST_MIGRATION: options.migration ?? 'pending',
    },
    encoding: 'utf8',
    timeout: 5000,
  });
  if (result.error) throw result.error;
  return {
    status: result.status,
    output: result.stdout + result.stderr,
    calls: readFileSync(join(dir, 'calls'), 'utf8').trim().split('\n').filter(Boolean)
      .map((line) => JSON.parse(line) as Invocation),
    events: readFileSync(join(dir, 'events'), 'utf8').trim().split('\n').filter(Boolean),
  };
}

describe('deployment R2 static asset sync', () => {
  // The sync overlaps the migrations on purpose: it must be underway before the
  // migration finishes, and the deploy must still complete once it has joined.
  it('starts the static asset sync before the migrations finish', () => {
    const result = runDeploy();
    expect(result.status, result.output).toBe(0);
    expect(result.events.indexOf('static-started')).toBeLessThan(result.events.indexOf('migration-finished'));
    expect(result.events).toContain('deploy-complete');
  });

  // A failed migration must abort the deploy, but the sync is already in flight.
  it('aborts on a failed migration after the static sync has started', () => {
    const result = runDeploy({ migration: 'fail' });
    expect(result.status, result.output).toBe(1);
    expect(result.output).toContain('status: fail database migration failed');
    expect(result.events).toContain('static-started');
  });

  it('still syncs when the database schema is already current', () => {
    const result = runDeploy({ migration: 'current' });
    expect(result.status, result.output).toBe(0);
    expect(result.events).toContain('static-started');
    expect(result.events).not.toContain('migration-started');
  });

  it('skips all R2 work when the CDN is not configured', () => {
    const result = runDeploy({ cdn: false });
    expect(result.status, result.output).toBe(0);
    expect(result.events).not.toContain('static-started');
  });

  // The local-media backfills were removed once the media lived in R2. The harness fails any
  // docker call it does not recognise, so a leftover backfill would also fail the runs above.
  it('does not run any local-media backfill', () => {
    const result = runDeploy();
    expect(result.status, result.output).toBe(0);
    for (const { args } of result.calls) {
      expect(args.join(' ')).not.toMatch(/migrate-(avatars|media)-to-r2|docker-compose\.backfill/);
    }
    expect(result.output).not.toMatch(/backfill/i);
  });
});
