import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import {
  DEFAULT_MIN_AVAILABLE_MB,
  cgroupFree,
  headroom,
  limitedCgroups,
  minAvailableBytes,
  childEnv,
  parseMeminfo,
  shouldStop,
} from '../../.github/scripts/tsc-memory-guard.mjs';

const GB = 1024 ** 3;
const MB = 1024 ** 2;

describe('tsc memory guard', () => {
  it('gives the compiler the CI memory settings unless the caller set its own', () => {
    expect(childEnv({ PATH: '/bin' })).toEqual({ PATH: '/bin', GOMEMLIMIT: '10GiB', GOGC: '50' });
    expect(childEnv({ GOMEMLIMIT: '4GiB', GOGC: '25' })).toMatchObject({ GOMEMLIMIT: '4GiB', GOGC: '25' });
  });

  it('is how the typecheck runs, one project at a time, locally and in CI', () => {
    const pkg = JSON.parse(readFileSync(join(__dirname, '..', '..', 'package.json'), 'utf8'));
    expect(pkg.scripts.typecheck).toContain('pnpm run typecheck:build');
    expect(pkg.scripts['typecheck:build']).toContain(
      'node .github/scripts/tsc-memory-guard.mjs -- node node_modules/typescript/bin/tsc -b .cache/typecheck/tsconfig.json --checkers 2 --builders 1',
    );
    const ci = readFileSync(join(__dirname, '..', '..', '.github/workflows/ci-checks.yml'), 'utf8');
    expect(ci).toMatch(/^ +pnpm run typecheck:build$/m);
  });

  it('reads /proc/meminfo fields in bytes', () => {
    const info = parseMeminfo('MemTotal:       16384000 kB\nMemAvailable:    2097152 kB\nHugePages_Total:       0\n');
    expect(info.MemAvailable).toBe(2 * GB);
    expect(info.MemTotal).toBe(16384000 * 1024);
    expect(info.HugePages_Total).toBe(0);
  });

  it('takes the floor from TSC_GUARD_MIN_AVAILABLE_MB and falls back to the default', () => {
    expect(minAvailableBytes({ TSC_GUARD_MIN_AVAILABLE_MB: '512' })).toBe(512 * MB);
    expect(minAvailableBytes({ TSC_GUARD_MIN_AVAILABLE_MB: 'lots' })).toBe(DEFAULT_MIN_AVAILABLE_MB * MB);
    expect(minAvailableBytes({})).toBe(DEFAULT_MIN_AVAILABLE_MB * MB);
  });

  it('counts a cgroup working set, not the page cache the kernel can reclaim', () => {
    expect(cgroupFree({ limit: 14 * GB, usage: 13 * GB, inactiveFile: 2 * GB })).toBe(3 * GB);
    expect(cgroupFree({ limit: 14 * GB, usage: 1 * GB, inactiveFile: 2 * GB })).toBe(14 * GB);
  });

  it('uses the tighter of MemAvailable and any limited cgroup', () => {
    // The 2026-12-06 reproduction: meminfo still showed 1.8 GB while the container's cgroup was out.
    const meminfo = { MemAvailable: 1.8 * GB };
    expect(headroom(meminfo, [])).toBe(1.8 * GB);
    expect(headroom(meminfo, [{ limit: 13.35 * GB, usage: 13 * GB, inactiveFile: 0 }])).toBeCloseTo(0.35 * GB);
    expect(shouldStop(headroom(meminfo, [{ limit: 13.35 * GB, usage: 13 * GB }]), GB)).toBe(true);
    expect(shouldStop(headroom(meminfo, []), GB)).toBe(false);
  });

  it('finds limited v1 and v2 cgroups up the hierarchy and skips unlimited ones', () => {
    const files: Record<string, string> = {
      '/sys/fs/cgroup/memory/a/b/memory.limit_in_bytes': '14338465792\n',
      '/sys/fs/cgroup/memory/a/memory.limit_in_bytes': '9223372036854771712\n',
      '/sys/fs/cgroup/memory/memory.limit_in_bytes': '9223372036854771712\n',
      '/sys/fs/cgroup/svc/runner/memory.max': 'max\n',
      '/sys/fs/cgroup/svc/memory.max': '8589934592\n',
    };
    const read = (f: string) => {
      if (!(f in files)) throw new Error(`ENOENT ${f}`);
      return files[f];
    };
    expect(limitedCgroups('4:memory:/a/b\n1:cpu:/\n', read)).toEqual([
      {
        dir: '/sys/fs/cgroup/memory/a/b',
        usageFile: 'memory.usage_in_bytes',
        limit: 14338465792,
        inactiveKey: 'total_inactive_file',
      },
    ]);
    expect(limitedCgroups('0::/svc/runner\n', read)).toEqual([
      { dir: '/sys/fs/cgroup/svc', usageFile: 'memory.current', limit: 8 * GB, inactiveKey: 'inactive_file' },
    ]);
    expect(limitedCgroups('0::/\n', read)).toEqual([]);
  });
});
