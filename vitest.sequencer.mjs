/**
 * How `pnpm test --shard=N/M` splits the main suite (vitest.config.ts `sequence.sequencer`): by measured duration,
 * not by file count.
 *
 * Vitest's own split sorts the files by a hash of their path and cuts the list into equal counts, so one shard can
 * draw most of the slow files: whole-suite run 48266949541 took 116 s, 224 s and 90 s on its three shards. This one
 * gives the files out longest first, each to the shard with the least time so far, using vitest.timings.json (written
 * by scripts/ci/vitest-timings.mjs from a whole-suite run's logs). A file the timings do not name costs the median.
 *
 * Only the split changes; the order inside a shard is Vitest's own. Every input file lands in exactly one shard
 * whatever the timings say (lib/__tests__/vitest-sequencer.test.ts), so a stale timings file costs balance, never
 * coverage. Each shard job computes the same split from the same list: the timings are committed, and ties break by
 * path.
 *
 * Plain `.mjs`, imported with its extension, which Vite's native config loader needs; and it loads `vitest/node` only
 * when Vitest calls it, because scripts/ci/select-tests.mjs imports vitest.config.ts under plain Node.
 */
import { readFileSync } from 'node:fs';
import path from 'node:path';

/** @typedef {{ overheadMs?: number, files: Record<string, number> }} Timings */

/**
 * The timings file, or null when it is missing or unreadable (then the split is Vitest's own).
 * @param {string} root
 * @returns {Timings | null}
 */
export function readTimings(root) {
  try {
    const parsed = JSON.parse(readFileSync(path.join(root, 'vitest.timings.json'), 'utf8'));
    return parsed && typeof parsed.files === 'object' && parsed.files !== null ? parsed : null;
  } catch {
    return null;
  }
}

/**
 * Splits `files` (repository paths) into `count` lists, longest first onto the least-loaded list. Deterministic
 * whatever the input order, and every file is in exactly one list.
 * @param {readonly string[]} files
 * @param {Timings} timings
 * @param {number} count
 * @returns {string[][]}
 */
export function assignShards(files, timings, count) {
  /** @param {unknown} ms */
  const valid = (ms) => typeof ms === 'number' && Number.isFinite(ms) && ms >= 0;
  const known = Object.values(timings.files)
    .filter(valid)
    .sort((a, b) => a - b);
  const median = known.length ? known[Math.floor(known.length / 2)] : 0;
  const overhead = valid(timings.overheadMs) ? timings.overheadMs : 0;
  /** @param {string} file */
  const cost = (file) => {
    const ms = Object.hasOwn(timings.files, file) ? timings.files[file] : undefined;
    return (valid(ms) ? ms : median) + overhead;
  };
  const shards = Array.from({ length: count }, () => ({ load: 0, files: /** @type {string[]} */ ([]) }));
  const byCost = [...new Set(files)].map((file) => ({ file, cost: cost(file) }));
  byCost.sort((a, b) => b.cost - a.cost || (a.file < b.file ? -1 : a.file > b.file ? 1 : 0));
  for (const { file, cost: ms } of byCost) {
    let least = shards[0];
    // Equal loads go to the shard with fewer files, so files that all cost nothing (an empty timings file with no
    // overhead) still spread out: a shard with no files would make Vitest fail with "No test files found".
    for (const shard of shards)
      if (shard.load < least.load || (shard.load === least.load && shard.files.length < least.files.length))
        least = shard;
    least.files.push(file);
    least.load += ms;
  }
  return shards.map((shard) => shard.files);
}

/** Vitest's sequencer with the split above; sorting, and a run without timings, are Vitest's own (BaseSequencer). */
export default class DurationSequencer {
  /** @param {import('vitest/node').Vitest} ctx */
  constructor(ctx) {
    this.ctx = ctx;
    /** @type {import('vitest/node').BaseSequencer | undefined} */
    this.base = undefined;
  }

  async vitestSequencer() {
    const { BaseSequencer } = await import('vitest/node');
    this.base ??= new BaseSequencer(this.ctx);
    return this.base;
  }

  /** @param {import('vitest/node').TestSpecification[]} files */
  async sort(files) {
    return (await this.vitestSequencer()).sort(files);
  }

  /** @param {import('vitest/node').TestSpecification[]} files */
  async shard(files) {
    const { root, shard } = this.ctx.config;
    const timings = shard ? readTimings(root) : null;
    if (!shard || !timings) return (await this.vitestSequencer()).shard(files);
    /** @param {import('vitest/node').TestSpecification} spec */
    const rel = (spec) => path.relative(root, spec.moduleId).split(path.sep).join('/');
    // A file in two projects is two specifications: they go together.
    /** @type {Map<string, import('vitest/node').TestSpecification[]>} */
    const byFile = new Map();
    for (const spec of files) byFile.set(rel(spec), [...(byFile.get(rel(spec)) ?? []), spec]);
    const mine = assignShards([...byFile.keys()], timings, shard.count)[shard.index - 1] ?? [];
    return mine.flatMap((file) => byFile.get(file) ?? []);
  }
}
