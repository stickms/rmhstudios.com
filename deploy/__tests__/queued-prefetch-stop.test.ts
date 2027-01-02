import { spawn, spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';

/**
 * stop_queued_prefetch in deploy/stages/lock.sh stops the image prefetch a queued release started, when that release will not
 * deploy after all. The prefetch usually finishes long before: bash reaps it during the lock wait, and its PID can
 * belong to another process by then. The function must signal only a prefetch that is still this shell's running job.
 * It is cut out of the real file and run with pkill and kill replaced by loggers.
 */
const fn = (() => {
  const src = readFileSync(resolve('deploy/stages/lock.sh'), 'utf8');
  const m = src.match(/^stop_queued_prefetch\(\) \{\n[\s\S]*?\n\}\n/m);
  if (!m) throw new Error('stop_queued_prefetch not found in deploy/stages/lock.sh');
  return m[0];
})();

const dir = mkdtempSync(join(tmpdir(), 'rmh-queued-prefetch-'));
afterAll(() => rmSync(dir, { recursive: true, force: true }));
// A stand-in for deploy/prefetch-images.sh that is still pulling. Not exec'd, so its cmdline keeps the script name.
const prefetch = join(dir, 'prefetch-images.sh');
writeFileSync(prefetch, '#!/bin/bash\nsleep 30\n:\n', { mode: 0o755 });

function run(setup: string) {
  const script = `set -euo pipefail
${fn}
pkill() { echo "pkill $*"; command pkill "$@"; }
kill() { echo "kill $*"; builtin kill "$@"; }
${setup}
stop_queued_prefetch
echo "cleared=[$QUEUED_PREFETCH_PID]"`;
  const result = spawnSync('/bin/bash', ['-c', script], { encoding: 'utf8', timeout: 10_000 });
  return { status: result.status, out: result.stdout.trim(), err: result.stderr };
}

describe.skipIf(process.platform !== 'linux')('deploy.sh: stopping a queued release prefetch', () => {
  it('does not signal a prefetch that has already finished', () => {
    const r = run('bash -c "exit 0" & QUEUED_PREFETCH_PID=$!\nsleep 0.3');
    expect(r.status, r.err).toBe(0);
    expect(r.out).toBe('cleared=[]');
  });

  it('does not signal a PID that is not a job of this shell (a reused PID)', () => {
    const other = spawn('/bin/sleep', ['30'], { stdio: 'ignore' });
    try {
      const r = run(`QUEUED_PREFETCH_PID=${other.pid}`);
      expect(r.status, r.err).toBe(0);
      expect(r.out).toBe('cleared=[]');
      expect(other.exitCode).toBeNull();
      expect(spawnSync('kill', ['-0', String(other.pid)]).status).toBe(0);
    } finally {
      other.kill();
    }
  });

  it('does not signal a running job of this shell that is not the prefetch', () => {
    const r = run('sleep 30 & QUEUED_PREFETCH_PID=$!; other=$QUEUED_PREFETCH_PID\ntrap \'builtin kill $other 2>/dev/null || true\' EXIT');
    expect(r.status, r.err).toBe(0);
    expect(r.out).toBe('cleared=[]');
  });

  it('stops a prefetch that is still running, with its children', () => {
    const r = run(`bash ${prefetch} & QUEUED_PREFETCH_PID=$!; p=$QUEUED_PREFETCH_PID\nsleep 0.2`);
    expect(r.status, r.err).toBe(0);
    const lines = r.out.split('\n');
    expect(lines[0]).toMatch(/^pkill -TERM -P \d+$/);
    expect(lines[1]).toMatch(/^kill \d+$/);
    expect(lines[2]).toBe('cleared=[]');
  });

  it('does nothing without a prefetch', () => {
    expect(run('QUEUED_PREFETCH_PID=""').out).toBe('cleared=[]');
  });
});
