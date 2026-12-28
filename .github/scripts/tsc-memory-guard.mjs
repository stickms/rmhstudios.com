// Runs a command (the CI typecheck) and stops it before it can take the runner down with it.
//
// Why: until 2026-12-07 the site was one TypeScript program of ~12,000 files (now several projects, about 6 GB cold;
// tsconfig.json, scripts/typecheck-projects.ts). When a change invalidates most of the restored .tsbuildinfo (a global declaration such as a `declare module 'react'` augmentation, a database schema change, a cache
// miss), tsc rechecks nearly everything, and on 2026-12-06 that passed 13.6 GB before the kernel killed it on a 15 GB
// box. On GitHub's 16 GB runner the same run pushes the machine into swap until the runner agent stops answering, and
// GitHub then waits ~20 minutes for its heartbeat before ending the job (web-ci run 47702922401: tsc started at 4 min,
// the job ended at 29). This guard watches the machine's MemAvailable and kills the command's process group while the
// runner still has room to report it, so an out-of-memory typecheck is a clear failure in minutes, not a 25-minute hang.
//
// It also prints the command's peak memory, so every CI log records how close the run came to the limit.
//
//   node .github/scripts/tsc-memory-guard.mjs -- node node_modules/typescript/bin/tsc -b .cache/typecheck/tsconfig.json
//
// Headroom is the smaller of the machine's MemAvailable and, under a memory-limited cgroup (v1 or v2, any ancestor), the
// limit minus the cgroup's working set (usage less inactive page cache, which the kernel reclaims before it kills).
// GitHub's runners have no cgroup limit, so there it is MemAvailable; a container such as a cloud agent session has one.
// TSC_GUARD_MIN_AVAILABLE_MB (default 1024): stop the command when the headroom falls below this.
// Off Linux (no /proc/meminfo) the command runs unguarded.
import { spawn } from 'node:child_process';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

export const DEFAULT_MIN_AVAILABLE_MB = 1024;
const POLL_MS = 500;
const MB = 1024 * 1024;

/**
 * Parses /proc/meminfo text into bytes per field (`MemAvailable: 123 kB` → { MemAvailable: 125952 }).
 * @param {string} text
 * @returns {Record<string, number>}
 */
export function parseMeminfo(text) {
  /** @type {Record<string, number>} */
  const out = {};
  for (const line of text.split('\n')) {
    const m = /^(\w+):\s+(\d+)(?:\s+kB)?/.exec(line);
    if (m) out[m[1]] = Number(m[2]) * (line.includes('kB') ? 1024 : 1);
  }
  return out;
}

/** The floor in bytes, from TSC_GUARD_MIN_AVAILABLE_MB or the default. */
export function minAvailableBytes(env = process.env) {
  const mb = Number(env.TSC_GUARD_MIN_AVAILABLE_MB);
  return (Number.isFinite(mb) && mb > 0 ? mb : DEFAULT_MIN_AVAILABLE_MB) * MB;
}

/**
 * The command's environment: the caller's, with the Go runtime's memory limit and collector target that CI uses filled
 * in when unset (GOMEMLIMIT=10GiB, GOGC=50). The native compiler is a Go program; without them a cold `tsc -b`
 * passes 13.5 GB and the kernel kills it on a 16 GB machine, which is what `pnpm typecheck` and the commit gate hit
 * before they ran through this guard. The limit has to sit above what the largest program keeps (about 5 GB on 7.1, 8 GB on 7.0): Go does not
 * fail at the limit, it collects without a pause. At 6GiB that was 73% of the CPU; 10GiB took the same diff from 181 s to
 * 132 s.
 */
export function childEnv(env = process.env) {
  return { ...env, GOMEMLIMIT: env.GOMEMLIMIT || '10GiB', GOGC: env.GOGC || '50' };
}

/** Bytes a cgroup can still take before its limit: limit minus working set (usage less inactive file cache). */
export function cgroupFree({ limit, usage, inactiveFile = 0 }) {
  return limit - Math.max(0, usage - inactiveFile);
}

/** The memory the command can still use: MemAvailable, or a tighter cgroup's free memory. */
export function headroom(meminfo, cgroups) {
  return Math.min(meminfo.MemAvailable ?? Infinity, ...cgroups.map(cgroupFree));
}

/** True when the command is close enough to swapping or an OOM kill that it must stop. */
export function shouldStop(headroomBytes, floorBytes) {
  return headroomBytes < floorBytes;
}

// Limits at or above this mean "unlimited" (cgroup v1 reports 2^63 rounded down to the page size).
const UNLIMITED = 2 ** 60;

/**
 * The memory-limited cgroups this process sits in, innermost first, as files to poll: cgroup v2 (`0::/path`,
 * memory.max / memory.current) and v1 (`N:memory:/path`, memory.limit_in_bytes / memory.usage_in_bytes).
 */
export function limitedCgroups(procSelfCgroup, read = (f) => readFileSync(f, 'utf8')) {
  const found = [];
  for (const line of procSelfCgroup.split('\n')) {
    const [, controllers, path] = line.split(':');
    if (path === undefined) continue;
    const v2 = controllers === '' && line.startsWith('0::');
    const v1 = controllers?.split(',').includes('memory');
    if (!v2 && !v1) continue;
    const root = v2 ? '/sys/fs/cgroup' : '/sys/fs/cgroup/memory';
    const [limitFile, usageFile, inactiveKey] = v2
      ? ['memory.max', 'memory.current', 'inactive_file']
      : ['memory.limit_in_bytes', 'memory.usage_in_bytes', 'total_inactive_file'];
    for (let p = path; ; p = p.slice(0, p.lastIndexOf('/')) || '/') {
      const dir = `${root}${p === '/' ? '' : p}`;
      try {
        const limit = Number(read(`${dir}/${limitFile}`).trim());
        if (Number.isFinite(limit) && limit < UNLIMITED) found.push({ dir, usageFile, limit, inactiveKey });
      } catch {
        // No such file at this level ("max" parses to NaN and is skipped above).
      }
      if (p === '/') break;
    }
  }
  return found;
}

function readCgroup({ dir, usageFile, limit, inactiveKey }) {
  const usage = Number(readFileSync(`${dir}/${usageFile}`, 'utf8').trim());
  let inactiveFile = 0;
  try {
    const m = new RegExp(`^${inactiveKey} (\\d+)$`, 'm').exec(readFileSync(`${dir}/memory.stat`, 'utf8'));
    if (m) inactiveFile = Number(m[1]);
  } catch {
    // No memory.stat: count all usage.
  }
  return { limit, usage, inactiveFile };
}

export const formatGB = (bytes) => `${(bytes / 1024 ** 3).toFixed(1)} GB`;

/** One line to stdout, where GitHub reads `::error::` annotations. */
const say = (line) => process.stdout.write(`${line}\n`);

function readMeminfo() {
  return parseMeminfo(readFileSync('/proc/meminfo', 'utf8'));
}

/** Sum of VmRSS over a process and all its descendants, in bytes (0 once it has exited). */
function treeRss(pid) {
  let total = 0;
  const stack = [pid];
  while (stack.length) {
    const p = stack.pop();
    try {
      const status = readFileSync(`/proc/${p}/status`, 'utf8');
      const m = /^VmRSS:\s+(\d+)\s+kB/m.exec(status);
      if (m) total += Number(m[1]) * 1024;
      for (const tid of readdirSync(`/proc/${p}/task`)) {
        const kids = readFileSync(`/proc/${p}/task/${tid}/children`, 'utf8').trim();
        if (kids) stack.push(...kids.split(/\s+/).map(Number));
      }
    } catch {
      // The process exited between the listing and the read.
    }
  }
  return total;
}

function main(argv) {
  const sep = argv.indexOf('--');
  const cmd = sep === -1 ? argv : argv.slice(sep + 1);
  if (cmd.length === 0) {
    console.error('usage: tsc-memory-guard.mjs -- <command> [args...]');
    process.exit(2);
  }
  const guarded = existsSync('/proc/meminfo');
  const floor = minAvailableBytes();
  let cgroups = [];
  if (guarded) {
    try {
      cgroups = limitedCgroups(readFileSync('/proc/self/cgroup', 'utf8'));
    } catch {
      // No cgroup information: MemAvailable alone.
    }
  }
  const started = Date.now();
  // Its own process group, so the kill reaches the native compiler that the tsc wrapper starts.
  const child = spawn(cmd[0], cmd.slice(1), { stdio: 'inherit', detached: guarded, env: childEnv() });
  let peak = 0;
  let lowest = Infinity;
  let stopped = false;

  const killGroup = (signal) => {
    try {
      process.kill(guarded ? -child.pid : child.pid, signal);
    } catch {
      // Already gone.
    }
  };
  for (const signal of ['SIGINT', 'SIGTERM']) process.on(signal, () => killGroup(signal));

  const timer = guarded
    ? setInterval(() => {
        const free = headroom(readMeminfo(), cgroups.map(readCgroup));
        peak = Math.max(peak, treeRss(child.pid));
        lowest = Math.min(lowest, free);
        if (!stopped && shouldStop(free, floor)) {
          stopped = true;
          killGroup('SIGKILL');
        }
      }, POLL_MS)
    : null;

  child.on('exit', (code, signal) => {
    if (timer) clearInterval(timer);
    const secs = Math.round((Date.now() - started) / 1000);
    if (guarded) {
      say(
        `tsc-memory-guard: ${secs}s, peak ${formatGB(peak)} resident, lowest headroom ` +
          `${lowest === Infinity ? 'n/a' : formatGB(lowest)} (floor ${formatGB(floor)}).`,
      );
    }
    if (stopped) {
      say(
        `::error title=Typecheck ran out of memory::tsc was stopped at ${formatGB(peak)} because the machine had under ` +
          `${formatGB(floor)} free. This change makes TypeScript recheck most of the site project (a global .d.ts or ` +
          `\`declare module\` augmentation, a database schema change, or no restored cache), and that needs more memory ` +
          `than this runner has. Such a run sits at the limit, so a re-run may pass or stop the same way; see ` +
          `.github/scripts/tsc-memory-guard.mjs.`,
      );
      process.exit(1);
    }
    process.exit(code ?? (signal ? 1 : 0));
  });
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) main(process.argv.slice(2));
