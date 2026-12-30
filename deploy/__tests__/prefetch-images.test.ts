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
/**
 * Waits until `ok()` holds, polling. The tests that run the script in the background wait for what it writes, never for
 * a fixed time: on a loaded machine a child can take seconds to reach its lock.
 */
async function until(what: string, ok: () => boolean, ms = 15_000) {
  for (const t0 = Date.now(); !ok(); await new Promise((r) => setTimeout(r, 20))) {
    if (Date.now() - t0 > ms) throw new Error(`timed out waiting until ${what}`);
  }
}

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
    # MOCK_PULL_GATE: the pull lasts while that file exists (at most 20 s), so a test decides when it ends.
    if [ -n "\${MOCK_PULL_GATE:-}" ]; then
      for _ in $(seq 400); do [ -e "$MOCK_PULL_GATE" ] || break; sleep 0.05; done
    fi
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
  it('pulls each image by digest and tags it so it is not dangling', () => {
    const { run, calls } = setup();
    const r = run([WEB, FULL]);
    expect(r.status, r.stdout + r.stderr).toBe(0);
    const lines = calls().split('\n');
    // Side by side, so in either order.
    expect(lines.filter((l) => l.startsWith('pull ')).sort()).toEqual([`pull -q ${WEB}`, `pull -q ${FULL}`].sort());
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
      // Resolves on 'close', once the child's stdout is drained: 'exit' can come before its last lines.
      const start = (refs: string[], extra: Record<string, string> = {}) => {
        const child = spawn('/bin/bash', [SCRIPT, ...refs], { env: { ...env, ...extra } });
        let out = '';
        child.stdout.on('data', (d) => (out += d));
        const done = new Promise<{ code: number | null; out: string }>((ok) =>
          child.on('close', (code) => ok({ code, out })),
        );
        return { pid: String(child.pid), done };
      };
      const read = (name: string) => (existsSync(join(dir, name)) ? readFileSync(join(dir, name), 'utf8') : '');
      // The first prefetch holds the lock, in a pull that lasts until the gate file is removed.
      const gate = join(dir, 'gate');
      writeFileSync(gate, '');
      const first = start([WEB], { MOCK_PULL_GATE: gate }).done;
      const [a, b, c] = await (async () => {
        try {
          await until('the first prefetch pulls', () => read('calls').includes(`pull -q ${WEB}`));
          const skip = await start([FULL], { PREFETCH_LOCK_WAIT_SECONDS: '0' }).done;
          expect(skip.out).toContain('another prefetch is running; skipping');
          // Two waiters queue in turn: each names itself in the queue file before it waits on the lock.
          const older = start([`ghcr.io/stickms/rmhstudios-app@sha256:${'c'.repeat(64)}`]);
          await until('the older waiter queues', () => read('lock.queue') === `${older.pid}\n`);
          const newer = start([FULL]);
          await until('the newer waiter queues', () => read('lock.queue') === `${newer.pid}\n`);
          rmSync(gate);
          return Promise.all([first, older.done, newer.done]);
        } finally {
          rmSync(gate, { force: true });
        }
      })();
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

/**
 * A fake docker with a small image store, for what a pull request's prefetch removes. `store` holds one
 * `<repository>:<tag> <image id>` line per tag; `inuse` lists image ids a container uses (Docker refuses to remove
 * them, and this script never forces it).
 */
function store() {
  const dir = mkdtempSync(join(tmpdir(), 'rmh-prefetch-store-'));
  dirs.push(dir);
  const bin = join(dir, 'bin');
  mkdirSync(bin);
  writeFileSync(join(dir, 'store'), '');
  writeFileSync(
    join(bin, 'docker'),
    `#!/bin/bash
S="${dir}/store"
echo "$*" >> "${dir}/calls"
idof() { case "$1" in *@sha256:*) echo "sha256:\${1##*@sha256:}" ;; *) awk -v r="$1" '$1 == r { print $2 }' "$S" | head -n1 ;; esac; }
case "$1" in
  info) echo "${dir}" ;;
  pull)
    echo "$$" >> "${dir}/pull-pids"
    # The sleep holds no output: once the script and this pull are gone, nothing keeps the script's stdout open.
    echo "start $3" >> "${dir}/events"; sleep "\${MOCK_PULL_SLEEP:-0}" >/dev/null 2>&1; echo "end $3" >> "${dir}/events"
    echo "$3" >> "${dir}/present" ;;
  image)
    if [ "$3" = -f ]; then
      case "$4" in
        '{{.Id}}') id=$(idof "$5"); [ -n "$id" ] && echo "$id" ;;
        '{{len .RepoTags}}') [[ "$5" == sha256:* ]] || exit 1; awk -v i="$5" '$2 == i' "$S" | wc -l | tr -d ' ' ;;
      esac
    else
      grep -qxF "$3" "${dir}/present" 2>/dev/null
    fi ;;
  tag) grep -qxF "$2" "${dir}/present" 2>/dev/null || exit 1; echo "$3 $(idof "$2")" >> "$S" ;;
  images) awk -v r="$2" 'index($1, r ":") == 1 { print substr($1, length(r) + 2) }' "$S" ;;
  rmi)
    # Whether the deploy lock was held around this removal (the lock file exists only where a test made it).
    L="${dir}/autodeploy-production.lock"
    if [ -e "$L" ]; then if flock -n "$L" true; then echo free >> "${dir}/rmi-lock"; else echo held >> "${dir}/rmi-lock"; fi; fi
    id=$(idof "$2"); [ -n "$id" ] && grep -qxF "$id" "${dir}/inuse" 2>/dev/null && exit 1
    case "$2" in
      sha256:*) grep -q " $2$" "$S" && exit 1; true ;;
      *) grep -q "^$2 " "$S" || exit 1; awk -v r="$2" '$1 != r' "$S" > "$S.n"; mv "$S.n" "$S" ;;
    esac ;;
esac
`,
    { mode: 0o755 },
  );
  writeFileSync(join(bin, 'df'), `#!/bin/bash\nprintf 'Avail\\n%sG\\n' "\${MOCK_FREE_GB:-50}"\n`, { mode: 0o755 });
  const baseEnv = {
    PATH: `${bin}:/usr/bin:/bin`,
    PREFETCH_LOCKFILE: join(dir, 'lock'),
    PREFETCH_DEPLOY_LOCKS: join(dir, 'autodeploy-*.lock'),
    PREFETCH_REPOSITORIES: 'ghcr.io/stickms/rmhstudios-app ghcr.io/stickms/rmhstudios-app-full',
    PREFETCH_YIELD_POLL_SECONDS: '0.2',
  };
  const run = (args: string[], env: Record<string, string> = {}) =>
    spawnSync('/bin/bash', [SCRIPT, ...args], { env: { ...baseEnv, ...env }, encoding: 'utf8', timeout: 20_000 });
  /** Starts the script in the background: its pid, and its exit code and output once it ends and its output drains. */
  const start = (args: string[], env: Record<string, string> = {}, script = SCRIPT) => {
    const child = spawn('/bin/bash', [script, ...args], { env: { ...baseEnv, ...env } });
    let out = '';
    child.stdout.on('data', (d) => (out += d));
    const done = new Promise<{ code: number | null; signal: NodeJS.Signals | null; out: string }>((ok) =>
      child.on('close', (code, signal) => ok({ code, signal, out })),
    );
    return { pid: child.pid!, done };
  };
  const tags = () =>
    readFileSync(join(dir, 'store'), 'utf8')
      .split('\n')
      .filter(Boolean)
      .map((line) => line.split(' ')[0]!)
      .sort();
  const add = (line: string) => writeFileSync(join(dir, 'store'), `${readFileSync(join(dir, 'store'), 'utf8')}${line}\n`);
  const calls = () => (existsSync(join(dir, 'calls')) ? readFileSync(join(dir, 'calls'), 'utf8') : '');
  const events = () => (existsSync(join(dir, 'events')) ? readFileSync(join(dir, 'events'), 'utf8') : '');
  /** The fake docker processes that ran a pull and are still alive. */
  const livePulls = () =>
    (existsSync(join(dir, 'pull-pids')) ? readFileSync(join(dir, 'pull-pids'), 'utf8') : '')
      .split('\n')
      .filter(Boolean)
      .filter((pid) => spawnSync('kill', ['-0', pid]).status === 0);
  return { dir, run, start, tags, add, calls, events, livePulls };
}
const sleep = (ms: number) => new Promise((ok) => setTimeout(ok, ms));
/** Holds `lock` (a deploy's flock) until the returned function is called. */
async function holdLock(lock: string) {
  writeFileSync(lock, '');
  // Its own process group, so the release ends `sleep` too (it inherits the locked descriptor).
  const holder = spawn('flock', [lock, 'sleep', '30'], { detached: true, stdio: 'ignore' });
  await until('the deploy lock is held', () => spawnSync('flock', ['-n', lock, 'true']).status !== 0);
  return () => {
    try {
      process.kill(-holder.pid!, 'SIGKILL');
    } catch {
      /* already gone */
    }
  };
}
const repoOf = (repo: 'app' | 'full') => `ghcr.io/stickms/rmhstudios-${repo === 'app' ? 'app' : 'app-full'}`;
const ref = (repo: 'app' | 'full', c: string) => `${repoOf(repo)}@sha256:${c.repeat(64)}`;
const prTag = (repo: 'app' | 'full', pr: number, epoch: number, c: string) => `${repoOf(repo)}:prefetch-pr${pr}-${epoch}-${c.repeat(12)}`;
const id = (c: string) => `sha256:${c.repeat(64)}`;
const now = () => Math.floor(Date.now() / 1000);

describe.skipIf(process.platform === 'win32' || spawnSync('flock', ['-V']).error !== undefined)('a pull request’s prefetch', () => {
  it('pulls the missing images side by side', () => {
    const { dir, run } = store();
    expect(run([ref('app', '1'), ref('full', '2')], { MOCK_PULL_SLEEP: '1' }).status).toBe(0);
    const events = readFileSync(join(dir, 'events'), 'utf8').trim().split('\n');
    // Both pulls started before either ended.
    expect(events.slice(0, 2).every((e) => e.startsWith('start '))).toBe(true);
  });

  it('tags its own namespace, and its next prefetch replaces the previous set', () => {
    const { run, tags, add } = store();
    const t = now();
    add(`${prTag('app', 41, t - 600, '9')} ${id('9')}`);
    add(`${prTag('full', 41, t - 600, '8')} ${id('8')}`);
    expect(run([ref('app', '1'), ref('full', '2')], { PREFETCH_PR: '41' }).status).toBe(0);
    const left = tags();
    expect(left).toHaveLength(2);
    expect(left).toEqual([
      expect.stringMatching(/rmhstudios-app-full:prefetch-pr41-\d+-222222222222$/),
      expect.stringMatching(/rmhstudios-app:prefetch-pr41-\d+-111111111111$/),
    ]);
  });

  it('removes expired sets and every set beyond the newest three pull requests', () => {
    const { run, tags, add } = store();
    const t = now();
    add(`${prTag('app', 10, t - 9000, '8')} ${id('8')}`); // expired
    add(`${prTag('app', 11, t - 300, '7')} ${id('7')}`); // the fourth newest
    add(`${prTag('app', 12, t - 200, '6')} ${id('6')}`);
    add(`${prTag('full', 12, t - 200, '6')} ${id('5')}`);
    add(`${prTag('app', 13, t - 100, '4')} ${id('4')}`);
    // A merge's prefetch and the release tags are never this script's to remove.
    const merge = `${repoOf('app')}:prefetch-99-${t - 9000}-${'3'.repeat(12)}`;
    add(`${merge} ${id('3')}`);
    add(`${repoOf('app')}:latest ${id('3')}`);
    add(`${repoOf('app')}:rollback ${id('2')}`);
    expect(run([ref('app', '1')], { PREFETCH_PR: '41' }).status).toBe(0);
    const left = tags();
    expect(left.filter((tag) => tag.includes(':prefetch-pr') && !tag.includes('-pr41-'))).toEqual(
      [prTag('app', 12, t - 200, '6'), prTag('full', 12, t - 200, '6'), prTag('app', 13, t - 100, '4')].sort(),
    );
    expect(left.filter((tag) => tag.includes('-pr41-'))).toHaveLength(1);
    expect(left).toEqual(expect.arrayContaining([merge, `${repoOf('app')}:latest`, `${repoOf('app')}:rollback`]));
  });

  it('keeps a different number of sets when asked', () => {
    const { run, tags, add } = store();
    const t = now();
    for (const pr of [1, 2, 3]) add(`${prTag('app', pr, t - 100 + pr, String(pr))} ${id(String(pr))}`);
    expect(run([ref('app', '9')], { PREFETCH_PR: '41', PREFETCH_PR_KEEP: '1' }).status).toBe(0);
    expect(tags().every((tag) => tag.includes('-pr41-'))).toBe(true);
  });

  it('removes an image a removal left untagged, never one a container uses or one with another tag', () => {
    const { dir, run, tags, add, calls } = store();
    const t = now();
    add(`${prTag('app', 20, t - 9000, 'a')} ${id('a')}`); // its only tag: the image goes
    add(`${prTag('app', 21, t - 9000, 'b')} ${id('b')}`); // also :latest: only untagged
    add(`${repoOf('app')}:latest ${id('b')}`);
    add(`${prTag('app', 22, t - 9000, 'c')} ${id('c')}`); // a container uses it: kept
    writeFileSync(join(dir, 'inuse'), `${id('c')}\n`);
    const r = run([ref('app', '1')], { PREFETCH_PR: '41' });
    expect(r.status).toBe(0);
    expect(r.stdout).toContain('Docker refused to remove it');
    expect(tags()).toEqual(expect.arrayContaining([prTag('app', 22, t - 9000, 'c'), `${repoOf('app')}:latest`]));
    expect(tags()).not.toContain(prTag('app', 20, t - 9000, 'a'));
    expect(tags()).not.toContain(prTag('app', 21, t - 9000, 'b'));
    const rmis = calls()
      .split('\n')
      .filter((l) => l.startsWith('rmi '));
    expect(rmis).toContain(`rmi ${id('a')}`);
    expect(rmis).not.toContain(`rmi ${id('b')}`);
    expect(rmis.every((l) => !/\s(-f|--force)\b/.test(l))).toBe(true);
  });

  // A deploy's pull and a speculative one never overlap: neither free-disk check counts the other's layers.
  it('neither pulls nor removes anything while a deploy holds its lock', async () => {
    const { dir, run, tags, add, calls } = store();
    const t = now();
    add(`${prTag('app', 20, t - 9000, 'a')} ${id('a')}`);
    const release = await holdLock(join(dir, 'autodeploy-production.lock'));
    try {
      const r = run([ref('app', '1')], { PREFETCH_PR: '41' });
      expect(r.status).toBe(0);
      expect(r.stdout).toContain('a deploy is running; skipping pull request #41');
      expect(tags()).toEqual([prTag('app', 20, t - 9000, 'a')]);
      expect(calls()).not.toMatch(/^(pull|rmi|tag) /m);
      // A drop leaves it to the expiry too.
      expect(run(['--drop-pr', '20']).stdout).toContain('a deploy is running; leaving');
      expect(tags()).toEqual([prTag('app', 20, t - 9000, 'a')]);
    } finally {
      release();
    }
  });

  it('holds the deploy lock around each removal, so a deploy cannot check its images in between', () => {
    const { dir, run, add } = store();
    const t = now();
    writeFileSync(join(dir, 'autodeploy-production.lock'), '');
    add(`${prTag('app', 20, t - 9000, 'a')} ${id('a')}`);
    add(`${prTag('app', 21, t - 60, 'b')} ${id('b')}`);
    expect(run([ref('app', '1')], { PREFETCH_PR: '41' }).status).toBe(0);
    expect(run(['--drop-pr', '21']).status).toBe(0);
    const seen = readFileSync(join(dir, 'rmi-lock'), 'utf8').trim().split('\n');
    expect(seen.length).toBeGreaterThanOrEqual(2);
    expect(new Set(seen)).toEqual(new Set(['held']));
    // Released once done: a deploy takes it at once.
    expect(spawnSync('flock', ['-n', join(dir, 'autodeploy-production.lock'), 'true']).status).toBe(0);
  });

  it('stops its pulls and exits when a deploy takes its lock mid-pull', async () => {
    const { dir, start, tags, events, livePulls } = store();
    const prefetch = start([ref('app', '1'), ref('full', '2')], { PREFETCH_PR: '41', MOCK_PULL_SLEEP: '20' });
    await until('a pull starts', () => events().includes('start '));
    const release = await holdLock(join(dir, 'autodeploy-production.lock'));
    try {
      const r = await prefetch.done;
      expect(r.code).toBe(0);
      expect(r.out).toContain("a deploy is running; stopped pull request #41's speculative pulls");
      expect(events()).not.toContain('end ');
      expect(livePulls()).toEqual([]);
      expect(tags()).toEqual([]);
      expect(existsSync(join(dir, 'lock.pr-holder'))).toBe(false);
    } finally {
      release();
    }
  }, 20_000);

  it('gives way to a merge’s prefetch that queues behind it', async () => {
    const { start, events, tags } = store();
    const pr = start([ref('app', '1')], { PREFETCH_PR: '41', MOCK_PULL_SLEEP: '20' });
    await until("the pull request's pull starts", () => events().includes('start '));
    const merge = start([ref('full', '2')], { PREFETCH_RUN_ID: '9' });
    const [p, m] = await Promise.all([pr.done, merge.done]);
    expect(p.out).toContain("a merge's prefetch is waiting; stopped pull request #41's speculative pulls");
    expect(m.code).toBe(0);
    expect(m.out).toContain(`pulled ${ref('full', '2')}`);
    expect(events()).not.toContain(`end ${ref('app', '1')}`);
    expect(tags()).toEqual([expect.stringMatching(/rmhstudios-app-full:prefetch-9-\d+-222222222222$/)]);
  }, 20_000);

  it('makes a deploy-side call that would skip wait for a pull request’s prefetch to step aside', async () => {
    const { dir, start, tags, events } = store();
    const pr = start([ref('app', '1')], { PREFETCH_PR: '41', MOCK_PULL_SLEEP: '20' });
    await until("the pull request's pull starts", () => events().includes('start '));
    expect(existsSync(join(dir, 'lock.pr-holder'))).toBe(true);
    const deploySide = start([ref('full', '2')], { PREFETCH_RUN_ID: '9', PREFETCH_LOCK_WAIT_SECONDS: '0' });
    const [p, d] = await Promise.all([pr.done, deploySide.done]);
    expect(d.out).toContain("a pull request's speculative prefetch holds the lock; it gives way to this one");
    expect(d.out).toContain(`pulled ${ref('full', '2')}`);
    expect(p.out).toContain("a merge's prefetch is waiting");
    expect(tags()).toHaveLength(1);
  }, 20_000);

  it('stops the pulls it started when it is stopped (deploy.sh’s stop_queued_prefetch)', async () => {
    const { start, events, livePulls, tags } = store();
    const prefetch = start([ref('app', '1'), ref('full', '2')], { PREFETCH_RUN_ID: '9', MOCK_PULL_SLEEP: '20' });
    await until('both pulls start', () => events().match(/^start /gm)?.length === 2);
    // What stop_queued_prefetch sends: TERM to the script's children, then to the script.
    spawnSync('pkill', ['-TERM', '-P', String(prefetch.pid)]);
    process.kill(prefetch.pid, 'SIGTERM');
    const r = await prefetch.done;
    expect(r.code).not.toBe(0);
    await sleep(200);
    expect(livePulls()).toEqual([]);
    expect(events()).not.toContain('end ');
    expect(tags()).toEqual([]);
  }, 20_000);

  it('stops its pulls on a TERM to the script alone', async () => {
    const { start, livePulls, events } = store();
    const prefetch = start([ref('app', '1')], { PREFETCH_RUN_ID: '9', MOCK_PULL_SLEEP: '20' });
    await until('the pull starts', () => events().includes('start '));
    process.kill(prefetch.pid, 'SIGTERM');
    const r = await prefetch.done;
    expect(r.out).toContain('stopped; its pulls were stopped with it');
    await sleep(200);
    expect(livePulls()).toEqual([]);
  }, 20_000);

  it('stops a pull it has started and not yet noted', async () => {
    const { dir, start, livePulls, events } = store();
    // The script with the moment between the two made longer, as a loaded machine makes it.
    const pull = '"$DOCKER_BIN" pull -q "$ref" > /dev/null 9>&- &\n';
    const text = readFileSync(SCRIPT, 'utf8');
    expect(text.split(pull)).toHaveLength(2);
    const slow = join(dir, 'slow.sh');
    writeFileSync(slow, text.replace(pull, `${pull}/bin/sleep 1\n`));
    const prefetch = start([ref('app', '1')], { MOCK_PULL_SLEEP: '20' }, slow);
    await until('the pull starts', () => events().includes('start '));
    process.kill(prefetch.pid, 'SIGTERM');
    expect((await prefetch.done).code).toBe(143);
    expect(livePulls()).toEqual([]);
  }, 20_000);

  it('removes expired and over-cap sets even when the disk is too short to pull, and keeps its own', () => {
    const { run, tags, add, calls } = store();
    const t = now();
    add(`${prTag('app', 10, t - 9000, '8')} ${id('8')}`); // expired
    add(`${prTag('app', 11, t - 400, '7')} ${id('7')}`); // beyond the newest three with #41
    add(`${prTag('app', 12, t - 300, '6')} ${id('6')}`);
    add(`${prTag('app', 13, t - 200, '5')} ${id('5')}`);
    add(`${prTag('app', 41, t - 100, '4')} ${id('4')}`); // its own older candidate: kept, nothing replaces it
    const r = run([ref('app', '1')], { PREFETCH_PR: '41', MOCK_FREE_GB: '3' });
    expect(r.status).toBe(0);
    expect(r.stdout).toContain('only 3G free');
    expect(calls()).not.toMatch(/^pull /m);
    expect(tags()).toEqual([prTag('app', 12, t - 300, '6'), prTag('app', 13, t - 200, '5'), prTag('app', 41, t - 100, '4')].sort());
  });

  it('drops a closed pull request’s set, and only that one, without pulling', () => {
    const { run, tags, add, calls } = store();
    const t = now();
    add(`${prTag('app', 30, t - 60, 'a')} ${id('a')}`);
    add(`${prTag('full', 30, t - 60, 'b')} ${id('b')}`);
    add(`${prTag('app', 31, t - 60, 'c')} ${id('c')}`);
    expect(run(['--drop-pr', '30']).status).toBe(0);
    expect(tags()).toEqual([prTag('app', 31, t - 60, 'c')]);
    expect(calls()).not.toContain('pull ');
    expect(run(['--drop-pr', '77']).stdout).toContain('has no prefetched images');
    for (const bad of [['--drop-pr'], ['--drop-pr', 'x'], ['--drop-pr', '1', '2']]) expect(run(bad).status, bad.join(' ')).toBe(1);
  });

  it('leaves everything alone on a merge’s prefetch, which never removes anything', () => {
    const { run, tags, add, calls } = store();
    const t = now();
    add(`${prTag('app', 20, t - 9000, 'a')} ${id('a')}`);
    for (const pr of [1, 2, 3, 4]) add(`${prTag('app', pr, t - 60, String(pr))} ${id(String(pr))}`);
    expect(run([ref('app', '9')], { PREFETCH_RUN_ID: '5' }).status).toBe(0);
    expect(calls()).not.toMatch(/^rmi /m);
    expect(tags()).toHaveLength(6);
  });
});
