#!/usr/bin/env node
/**
 * Writes vitest.timings.json, the per-file durations the main suite's shards are balanced by (vitest.sequencer.mjs),
 * from the logs of a whole-suite run's three `test (N/3)` jobs.
 *
 *   gh run view <run id> --log > run.log          # a main, nightly or ci-after-promotion run of ci-checks' test job
 *   node scripts/ci/vitest-timings.mjs run.log [more.log …] [--source "<run id>"]
 *
 * Each file's time is what Vitest's default reporter prints beside it (`✓ shared lib/x.test.ts (3 tests) 812ms`),
 * which counts its tests and hooks but not its import. Every file pays an import as well, so the file also records one
 * `overheadMs` per file, measured from the same logs: each run's summary line gives the share of the time spent in
 * tests and in import and transform. A file the logs do not name (a new one) is costed at the median by the sequencer.
 * A stale file only costs balance: the sequencer puts every file in exactly one shard whatever the numbers say.
 */
import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';

// eslint-disable-next-line no-control-regex -- the logs carry the reporter's colour codes
const ANSI = /\u001b\[[0-9;]*m/g;
const FILE_LINE = /[✓×❯]\s+(?:isolated|shared)\s+(\S+\.test\.(?:ts|tsx|mts))\s+\(\d+ tests?[^)]*\)\s+(\d+)ms\s*$/;
const SUMMARY = /Duration\s+[\d.]+s\s+\(([^)]*)\)/;

/**
 * The files and their times in one or more logs, and the per-file overhead.
 * @param {string[]} texts
 */
export function parseLogs(texts) {
  /** @type {Record<string, number>} */
  const files = {};
  let testMs = 0;
  let overheadShare = 0;
  let runs = 0;
  for (const text of texts) {
    let logTestMs = 0;
    for (const raw of text.split('\n')) {
      const line = raw.replace(ANSI, '');
      const file = FILE_LINE.exec(line);
      if (file) {
        // A file can appear twice when a log holds a re-run; keep the longer.
        const ms = Number(file[2]);
        files[file[1]] = Math.max(files[file[1]] ?? 0, ms);
        logTestMs += ms;
        continue;
      }
      const summary = SUMMARY.exec(line);
      if (summary) {
        const share = (name) => Number(new RegExp(`${name} (\\d+)%`).exec(summary[1])?.[1] ?? 0) / 100;
        if (share('tests') > 0) {
          overheadShare += (share('import') + share('transform')) / share('tests');
          runs++;
        }
      }
    }
    testMs += logTestMs;
  }
  const count = Object.keys(files).length;
  const overheadMs = count && runs ? Math.round(((overheadShare / runs) * testMs) / count) : 0;
  return { files, overheadMs };
}

/**
 * The log files and the `--source` label in the command line; `--source` is optional and may come anywhere.
 * @param {string[]} argv
 */
export function parseArguments(argv) {
  const { values, positionals } = parseArgs({
    args: argv,
    options: { source: { type: 'string', default: '' } },
    allowPositionals: true,
  });
  return { logs: positionals, source: values.source };
}

function main(argv) {
  const { logs, source } = parseArguments(argv);
  if (logs.length === 0) {
    console.error('usage: vitest-timings.mjs <log file> [...] [--source "<run id>"]');
    process.exit(2);
  }
  const { files, overheadMs } = parseLogs(logs.map((file) => readFileSync(file, 'utf8')));
  if (Object.keys(files).length === 0) {
    console.error('vitest-timings: no file durations found in the logs');
    process.exit(1);
  }
  const sorted = Object.fromEntries(Object.entries(files).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)));
  const out = path.resolve(import.meta.dirname, '../../vitest.timings.json');
  writeFileSync(out, `${JSON.stringify({ source, overheadMs, files: sorted }, null, 2)}\n`);
  process.stdout.write(
    `vitest-timings: ${Object.keys(files).length} files, ${overheadMs} ms overhead each -> vitest.timings.json\n`,
  );
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) main(process.argv.slice(2));
