/**
 * scripts/docker/parallel.mjs runs independent image-build steps side by side (Dockerfile vite-builder: pre-paint beside
 * the islands; build-gates: the three checks). It replaced `&&` chains, so the one property that matters is that it
 * still fails the RUN whenever any step fails, including a step killed by a signal, and never passes on a partial run.
 */
import { spawnSync } from 'node:child_process';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { runParallel } from '../../scripts/docker/parallel.mjs';

const SCRIPT = join(process.cwd(), 'scripts/docker/parallel.mjs');
const quiet = { write: () => {} };

describe('scripts/docker/parallel.mjs', () => {
  it('runs the commands at the same time and reports each one', async () => {
    const started = Date.now();
    const results = await runParallel(['sleep 1; echo one', 'sleep 1; echo two >&2'], quiet);
    // Serially this is 2 s.
    expect(Date.now() - started).toBeLessThan(1800);
    expect(results.map((r) => [r.ok, r.code, r.output])).toEqual([
      [true, 0, 'one\n'],
      [true, 0, 'two\n'],
    ]);
  });

  it('reports a failing command without stopping the others', async () => {
    const results = await runParallel(['exit 3', 'sleep 0.2; echo done'], quiet);
    expect(results.map((r) => [r.ok, r.code])).toEqual([
      [false, 3],
      [true, 0],
    ]);
    expect(results[1].output).toBe('done\n');
  });

  it('counts a command killed by a signal as failed', async () => {
    const [r] = await runParallel(['kill -TERM $$'], quiet);
    expect(r.ok).toBe(false);
    expect(r.signal).toBe('SIGTERM');
  });

  it("prints each command's output as one block, with its status", async () => {
    const blocks: string[] = [];
    await runParallel(['printf "a\\nb"'], { write: (t: string) => blocks.push(t) });
    expect(blocks).toHaveLength(1);
    expect(blocks[0].startsWith('[parallel] ── printf "a\\nb"\na\nb\n')).toBe(true);
    expect(blocks[0]).toMatch(/\[parallel\] ok \(exit 0, \d+\.\d s\): printf "a\\nb"\n$/);
  });

  it('exits 1 from the command line when any command fails, 0 when all pass, 2 with nothing to run', () => {
    expect(spawnSync('node', [SCRIPT, 'true', 'false']).status).toBe(1);
    expect(spawnSync('node', [SCRIPT, 'true', 'true']).status).toBe(0);
    expect(spawnSync('node', [SCRIPT]).status).toBe(2);
    const failed = spawnSync('node', [SCRIPT, 'echo fine', 'echo broken >&2; exit 4'], { encoding: 'utf8' });
    expect(failed.stdout).toContain('fine');
    expect(failed.stdout).toContain('broken');
    expect(failed.stderr).toContain('[parallel] FAILED: echo broken >&2; exit 4');
  });
});
