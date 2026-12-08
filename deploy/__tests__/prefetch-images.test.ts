import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';

/**
 * deploy/prefetch-images.sh pulls a release's images by digest before its deploy runs. What matters is what it must
 * NOT do: pull anything but a digest, clean up to make room, touch a container or a release tag, or leave a pulled
 * image untagged (dangling, so the deploy's `image prune -f` would delete it). A fake docker records every call.
 */
const SCRIPT = resolve('deploy/prefetch-images.sh');
const WEB = `ghcr.io/stickms/rmhstudios-app@sha256:${'a'.repeat(64)}`;
const FULL = `ghcr.io/stickms/rmhstudios-app-full@sha256:${'b'.repeat(64)}`;
const dirs: string[] = [];
afterEach(() => {
  for (const d of dirs.splice(0)) rmSync(d, { recursive: true, force: true });
});

function setup() {
  const dir = mkdtempSync(join(tmpdir(), 'rmh-prefetch-'));
  dirs.push(dir);
  const bin = join(dir, 'bin');
  mkdirSync(bin);
  // present: refs already on disk (one per line); tags: `docker images <repo> --format {{.Tag}}` answers.
  writeFileSync(
    join(bin, 'docker'),
    `#!/bin/bash
echo "$*" >> "${dir}/calls"
case "$1" in
  info) echo "${dir}" ;;
  image) [ "$2" = inspect ] && grep -qxF "$3" "${dir}/present" 2>/dev/null ;;
  pull)
    [ "\${MOCK_PULL_SLEEP:-0}" = 0 ] || sleep "$MOCK_PULL_SLEEP"
    [ "\${MOCK_PULL_FAIL:-0}" = 1 ] && exit 1
    echo "$3" >> "${dir}/present" ;;
  tag) grep -qxF "$2" "${dir}/present" 2>/dev/null ;;
  images) cat "${dir}/tags" 2>/dev/null; true ;;
esac
`,
    { mode: 0o755 },
  );
  writeFileSync(
    join(bin, 'df'),
    `#!/bin/bash\ncase "$*" in *--output=avail*) printf 'Avail\\n%sG\\n' "\${MOCK_FREE_GB:-50}" ;; esac\n`,
    { mode: 0o755 },
  );
  const run = (refs: string[], env: Record<string, string> = {}) =>
    spawnSync('/bin/bash', [SCRIPT, ...refs], {
      env: {
        PATH: `${bin}:/usr/bin:/bin`,
        PREFETCH_LOCKFILE: join(dir, 'lock'),
        PREFETCH_RUN_ID: '123',
        ...env,
      },
      encoding: 'utf8',
      timeout: 20_000,
    });
  const calls = () => (existsSync(join(dir, 'calls')) ? readFileSync(join(dir, 'calls'), 'utf8') : '');
  return { dir, bin, run, calls };
}

describe.skipIf(process.platform === 'win32')('prefetch-images.sh', () => {
  it('pulls each image by digest, one at a time, and tags it so it is not dangling', () => {
    const { run, calls } = setup();
    const r = run([WEB, FULL]);
    expect(r.status, r.stdout + r.stderr).toBe(0);
    const lines = calls().split('\n');
    expect(lines.filter((l) => l.startsWith('pull '))).toEqual([`pull -q ${WEB}`, `pull -q ${FULL}`]);
    const tags = lines.filter((l) => l.startsWith('tag '));
    expect(tags).toHaveLength(2);
    expect(tags[0]).toMatch(
      new RegExp(`^tag ${WEB.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')} ghcr\\.io/stickms/rmhstudios-app:prefetch-123-\\d+-aaaaaaaaaaaa$`),
    );
    expect(tags[1]).toMatch(/ ghcr\.io\/stickms\/rmhstudios-app-full:prefetch-123-\d+-bbbbbbbbbbbb$/);
  });

  it('never removes, prunes or touches a container or a release tag', () => {
    const { run, calls } = setup();
    run([WEB, FULL], { MOCK_FREE_GB: '1' });
    run([WEB, FULL]);
    for (const line of calls().split('\n').filter(Boolean)) {
      expect(line).toMatch(/^(info|pull|tag|image inspect|images) /);
      expect(line).not.toMatch(/rmi|prune|container|:latest|:rollback/);
    }
  });

  it('skips, and cleans nothing, when the disk is short of what deploy.sh asks before a pull', () => {
    const { run, calls } = setup();
    const r = run([WEB], { MOCK_FREE_GB: '7' }); // 2 G headroom + 6 G reserve
    expect(r.status).toBe(0);
    expect(r.stdout).toContain('only 7G free (need >= 8G');
    expect(calls()).not.toContain('pull ');
    expect(run([WEB], { MOCK_FREE_GB: '7', DEPLOY_PULL_RESERVE_GB: '4' }).status).toBe(0);
    expect(calls()).toContain(`pull -q ${WEB}`);
  });

  it('does not ask the registry for an image already on disk, and tags it once', () => {
    const { dir, run, calls } = setup();
    writeFileSync(join(dir, 'present'), `${WEB}\n`);
    expect(run([WEB], { MOCK_FREE_GB: '0' }).stdout).toContain('already on disk');
    expect(calls()).not.toContain('pull ');
    expect(calls()).toMatch(/^tag .*:prefetch-123-\d+-aaaaaaaaaaaa$/m);
    writeFileSync(join(dir, 'tags'), 'latest\nprefetch-123-1700000000-aaaaaaaaaaaa\n');
    const before = calls().split('\n').filter((l) => l.startsWith('tag ')).length;
    expect(run([WEB]).stdout).toContain('already on disk and tagged for prefetch');
    expect(calls().split('\n').filter((l) => l.startsWith('tag ')).length).toBe(before);
  });

  it('refuses anything but a <repository>@sha256 digest reference', () => {
    const { run, calls } = setup();
    for (const bad of [
      'ghcr.io/stickms/rmhstudios-app:latest',
      `ghcr.io/stickms/rmhstudios-app@sha256:${'A'.repeat(64)}`,
      `--help@sha256:${'a'.repeat(64)}`,
      `ghcr.io/x@sha256:${'a'.repeat(63)}`,
    ]) {
      expect(run([bad]).status, bad).toBe(1);
    }
    expect(run([]).status).toBe(1);
    expect(calls()).toBe('');
  });

  it('reports a failed pull without touching anything else', () => {
    const { run, calls } = setup();
    const r = run([WEB], { MOCK_PULL_FAIL: '1' });
    expect(r.status).toBe(1);
    expect(r.stdout).toContain('the deploy will pull it itself');
    expect(calls()).not.toContain('tag ');
  });

  it.skipIf(spawnSync('flock', ['-V']).error !== undefined)(
    'runs one prefetch at a time: a deploy-side call skips, and of two waiters only the newest pulls',
    async () => {
      const { dir, bin } = setup();
      const env = { PATH: `${bin}:/usr/bin:/bin`, PREFETCH_LOCKFILE: join(dir, 'lock'), PREFETCH_RUN_ID: '1' };
      const start = (refs: string[], extra: Record<string, string> = {}) => {
        const child = spawn('/bin/bash', [SCRIPT, ...refs], { env: { ...env, ...extra } });
        let out = '';
        child.stdout.on('data', (d) => (out += d));
        const done = new Promise<{ code: number | null; out: string }>((ok) =>
          child.on('exit', (code) => ok({ code, out })),
        );
        return done;
      };
      const wait = (ms: number) => new Promise((ok) => setTimeout(ok, ms));
      const first = start([WEB], { MOCK_PULL_SLEEP: '2' });
      await wait(400);
      const skip = await start([FULL], { PREFETCH_LOCK_WAIT_SECONDS: '0' });
      expect(skip.out).toContain('another prefetch is running; skipping');
      const older = start([`ghcr.io/stickms/rmhstudios-app@sha256:${'c'.repeat(64)}`]);
      await wait(300);
      const newer = start([FULL]);
      const [a, b, c] = await Promise.all([first, older, newer]);
      expect(a.out).toContain('pulled');
      expect(b.out).toContain('superseded by a newer prefetch');
      expect(c.out).toContain(`pulled ${FULL}`);
      const pulls = readFileSync(join(dir, 'calls'), 'utf8')
        .split('\n')
        .filter((l) => l.startsWith('pull '));
      expect(pulls).toEqual([`pull -q ${WEB}`, `pull -q ${FULL}`]);
    },
    20_000,
  );
});
