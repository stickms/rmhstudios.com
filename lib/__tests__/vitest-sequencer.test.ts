/**
 * The main suite's shard split (vitest.sequencer.mjs): by measured duration, and never at the cost of a file. Whatever
 * the timings say (stale, empty, naming files that are gone), every file runs in exactly one shard.
 */
import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { assignShards, readTimings, type Timings } from '../../vitest.sequencer.mjs';
import { parseArguments, parseLogs } from '../../scripts/ci/vitest-timings.mjs';

const root = path.resolve(import.meta.dirname, '../..');
const files = Array.from({ length: 50 }, (_, i) => `lib/__tests__/f${String(i).padStart(2, '0')}.test.ts`);
const load = (shard: string[], timings: Timings) => shard.reduce((sum, file) => sum + (timings.files[file] ?? 0), 0);

describe('the duration sequencer', () => {
  const cases: Array<[string, Timings]> = [
    ['measured', { overheadMs: 300, files: Object.fromEntries(files.map((f, i) => [f, (i * 7919) % 5000])) }],
    ['empty', { files: {} }],
    ['stale: other files, bad numbers', { files: { 'gone.test.ts': 9_000, [files[0]!]: Number.NaN, [files[1]!]: -5 } }],
  ];
  for (const [name, timings] of cases)
    it(`puts every file in exactly one shard, for 1 to 4 shards (${name} timings)`, () => {
      for (let count = 1; count <= 4; count++) {
        const shards = assignShards(files, timings, count);
        expect(shards).toHaveLength(count);
        expect(shards.flat().sort()).toEqual([...files].sort());
        // The same input, the same split: every shard job computes it on its own.
        expect(assignShards([...files].reverse(), timings, count)).toEqual(shards);
        // Vitest fails a shard that has no files, so none is empty while there are files enough to go round.
        for (const shard of shards) expect(shard.length).toBeGreaterThan(0);
      }
    });

  it('spreads files that all cost nothing instead of piling them on the first shard', () => {
    const shards = assignShards(files.slice(0, 9), { files: {} }, 3);
    expect(shards.map((shard) => shard.length)).toEqual([3, 3, 3]);
  });

  it('gives the slowest file a shard to itself before the rest share out', () => {
    const timings: Timings = {
      files: { 'big.test.ts': 100_000, 'a.test.ts': 1_000, 'b.test.ts': 1_000, 'c.test.ts': 1_000 },
    };
    const shards = assignShards(Object.keys(timings.files), timings, 2);
    expect(shards).toEqual([['big.test.ts'], ['a.test.ts', 'b.test.ts', 'c.test.ts']]);
  });

  it('balances the committed timings across three shards within a few percent', () => {
    const timings = readTimings(root)!;
    expect(timings).not.toBeNull();
    const known = Object.keys(timings.files);
    const loads = assignShards(known, timings, 3).map((shard) => load(shard, timings));
    const total = loads.reduce((a, b) => a + b, 0);
    const slowest = Math.max(...Object.values(timings.files));
    // Greedy longest-first lands within one file of the even share.
    expect(Math.max(...loads)).toBeLessThanOrEqual(total / 3 + slowest);
  });

  it('reads the file times and the per-file overhead from a run log', () => {
    const log = [
      '2026-12-09T09:06:57.38Z \u001b[32m✓\u001b[39m  shared  lib/__tests__/a.test.ts (20 tests) 3000ms',
      '2026-12-09T09:06:57.38Z  ✓  isolated  lib/b.test.tsx (1 test) 1000ms',
      '2026-12-09T09:06:57.38Z    ✓ a slow test inside a file 2500ms',
      '2026-12-09T09:07:29.84Z    Duration  10.00s (tests 50%, import 30%, transform 20%, worker 1%)',
    ].join('\n');
    // Overhead: (30% + 20%) / 50% of the 4000 ms of tests, over two files.
    expect(parseLogs([log])).toEqual({
      files: { 'lib/__tests__/a.test.ts': 3000, 'lib/b.test.tsx': 1000 },
      overheadMs: 2000,
    });
  });

  it('reads every log on the command line, with or without --source', () => {
    expect(parseArguments(['one.log'])).toEqual({ logs: ['one.log'], source: '' });
    expect(parseArguments(['one.log', 'two.log'])).toEqual({ logs: ['one.log', 'two.log'], source: '' });
    expect(parseArguments(['one.log', '--source', '48266949541', 'two.log'])).toEqual({
      logs: ['one.log', 'two.log'],
      source: '48266949541',
    });
    expect(parseArguments(['--source=48266949541', 'one.log'])).toEqual({ logs: ['one.log'], source: '48266949541' });
  });

  it('is the sequencer of the main suite', () => {
    expect(readFileSync(path.join(root, 'vitest.config.ts'), 'utf8')).toMatch(/sequencer: DurationSequencer/);
  });
});
