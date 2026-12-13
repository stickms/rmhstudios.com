/**
 * The harness the hotswap tests run the real deploy/hotswap-web.sh in (hotswap-bake-preempt, hotswap-rollback,
 * hotswap-flip-header and hotswap-prepare, one file each so the suite runs them side by side): docker, curl and the smoke test
 * stubbed, one-second probe intervals, and a queue file a waiting deploy can be written to. The repository is real:
 * two empty commits with fixed dates, so every harness has the same SHAs, PARENT and CHILD.
 */
import { spawn, spawnSync, type ChildProcess } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

export const dirs: string[] = [];
export const children: ChildProcess[] = [];
/** Each test file runs it after every test (`afterEach(cleanup)`): a module its files share cannot hold the hook. */
export function cleanup() {
  for (const c of children.splice(0)) c.kill();
  for (const d of dirs.splice(0)) rmSync(d, { recursive: true, force: true });
}

// Two empty commits with fixed identities and dates in `dir`: the same SHAs in every repository made this way.
function commits(dir: string) {
  const git = (...args: string[]) => {
    const r = spawnSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@t', '-c', 'commit.gpgsign=false', ...args], {
      cwd: dir,
      encoding: 'utf8',
      env: {
        PATH: '/usr/bin:/bin',
        GIT_AUTHOR_DATE: '2026-01-01T00:00:00Z',
        GIT_COMMITTER_DATE: '2026-01-01T00:00:00Z',
      },
    });
    if (r.status !== 0) throw new Error(`git ${args.join(' ')}: ${r.stderr}`);
    return r.stdout.trim();
  };
  git('init', '-q', '-b', 'main');
  git('commit', '-q', '--allow-empty', '-m', 'parent');
  const parent = git('rev-parse', 'HEAD');
  git('commit', '-q', '--allow-empty', '-m', 'child');
  return { parent, child: git('rev-parse', 'HEAD') };
}
export const { parent: PARENT, child: CHILD } = (() => {
  const d = mkdtempSync(join(tmpdir(), 'rmh-hotswap-shas-'));
  try {
    return commits(d);
  } finally {
    rmSync(d, { recursive: true, force: true });
  }
})();

export const DOCKER_STUB = `#!/bin/bash
case "$*" in
  *'{{.State.Running}} {{.RestartCount}}'*) echo 'true 0' ;;
  *'{{.RestartCount}}'*) echo 0 ;;
  *'{{.State.Running}}'*) echo true ;;
  *'{{.Image}}'*) echo sha256:old ;;
  *'{{.Id}}'*) echo sha256:new ;;
esac
exit 0
`;

export type Stubs = { curl?: string; docker?: string; ss?: string };

export function harness(
  env: Record<string, string>,
  smoke = '#!/bin/bash\nexit "${MOCK_SMOKE_RC:-0}"\n',
  stubs: Stubs = {},
  args: string[] = [],
) {
  const { dir, command, options } = harnessCommand(env, smoke, stubs, args);
  const result = spawnSync(command[0]!, command.slice(1), { ...options, encoding: 'utf8', timeout: 40_000 });
  return { dir, result, out: result.stdout + result.stderr };
}

// The host harness() runs the script on, and how to start it there.
export function harnessCommand(env: Record<string, string>, smoke: string, stubs: Stubs, args: string[]) {
  const dir = mkdtempSync(join(tmpdir(), 'rmh-hotswap-bake-'));
  dirs.push(dir);
  commits(dir);
  mkdirSync(join(dir, 'deploy'));
  mkdirSync(join(dir, 'bin'));
  copyFileSync(resolve('deploy/hotswap-web.sh'), join(dir, 'deploy/hotswap-web.sh'));
  copyFileSync(resolve('deploy/bake-policy.sh'), join(dir, 'deploy/bake-policy.sh'));
  writeFileSync(join(dir, 'deploy/smoke-test.sh'), smoke, { mode: 0o755 });
  writeFileSync(join(dir, 'bin/curl'), stubs.curl ?? '#!/bin/bash\nexit 0\n', { mode: 0o755 });
  // Reload mode `root` runs apachectl itself, so the flip costs no wait for the reload unit.
  writeFileSync(join(dir, 'bin/apachectl'), '#!/bin/bash\nexit 0\n', { mode: 0o755 });
  writeFileSync(join(dir, 'bin/docker'), stubs.docker ?? DOCKER_STUB, { mode: 0o755 });
  // No connections to drain unless a test says otherwise (the host's own ss would count real sockets).
  writeFileSync(join(dir, 'bin/ss'), stubs.ss ?? '#!/bin/bash\nexit 0\n', { mode: 0o755 });
  const command = ['/bin/bash', join(dir, 'deploy/hotswap-web.sh'), ...args];
  const options = {
    env: {
      PATH: `${join(dir, 'bin')}:/usr/bin:/bin`,
      REPO_DIR: dir,
      ACTIVE_CONF: join(dir, 'active.conf'),
      HOTSWAP_RELOADER: 'root',
      DRAIN_SECONDS: '0',
      BAKE_GRACE_SECONDS: '0',
      BAKE_INTERVAL: '1',
      DOCKER_BIN: join(dir, 'bin/docker'),
      ...env,
    },
  };
  return { dir, command, options };
}

// A stand-in for the deploy waiting on the lock: deploy.sh writes its PID, target commit, kind and lock deadline (epoch
// seconds; a full 2700 s wait from now by default) to the queue file.
export function queuedDeploy(sha = CHILD, kind = 'push', lockLeft = 2700) {
  const d = mkdtempSync(join(tmpdir(), 'rmh-hotswap-queue-'));
  dirs.push(d);
  const waiting = spawn('/bin/bash', ['-c', 'exec -a deploy.sh sleep 60'], { stdio: 'ignore' });
  children.push(waiting);
  const queue = join(d, 'queue');
  writeFileSync(queue, `${waiting.pid}\n${sha}\n${kind}\n${Math.floor(Date.now() / 1000) + lockLeft}\n`);
  return { queue, pid: String(waiting.pid) };
}
// This deploy shipped PARENT.
export const shipped: Record<string, string> = { DEPLOY_PID: '1', DEPLOY_HOLDER_SHA: PARENT };

// DOCKER_STUB's answers, after a line of the caller's own (logging, extra cases).
export const dockerStubWith = (head: string) => `#!/bin/bash\n${head}\n${DOCKER_STUB.split('\n').slice(1).join('\n')}`;
export const dockerLog = (dir: string) => (existsSync(join(dir, 'docker.log')) ? readFileSync(join(dir, 'docker.log'), 'utf8') : '');
