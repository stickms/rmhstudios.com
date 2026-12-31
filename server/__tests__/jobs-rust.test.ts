/**
 * The switch that hands a queue to the Rust worker (server/jobs/rust-jobs.ts): off by default, by name, and never a name
 * that Rust cannot run.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { RUST_JOB_NAMES, movedToRust, withoutMovedJobs } from '../jobs/rust-jobs';

const root = join(__dirname, '../..');

describe('jobs moved to Rust', () => {
  it('moves nothing unless named', () => {
    expect(movedToRust(undefined).size).toBe(0);
    expect(movedToRust('').size).toBe(0);
    expect([...movedToRust(' security-log.prune , ,outbox.drain,security-log')]).toEqual(['security-log.prune']);
  });

  it('lists what rmh-jobs lists, and runs every one of them', () => {
    const lib = readFileSync(join(root, 'web-rs/crates/jobs/src/lib.rs'), 'utf8');
    expect([...lib.matchAll(/^ {4}job\("([^"]+)", \d+\),$/gm)].map((m) => m[1])).toEqual(RUST_JOB_NAMES);
    expect([...lib.matchAll(/^ {8}"([^"]+)" => tasks::/gm)].map((m) => m[1])).toEqual(RUST_JOB_NAMES);
  });

  it('attaches no worker to a moved queue, and every other call reaches pg-boss', async () => {
    const boss = {
      work: vi.fn(async (_name: string, ..._rest: never[]) => 'id'),
      schedule: vi.fn(async (name: string) => name),
    };
    const log = { info: vi.fn() };
    const view = withoutMovedJobs(boss, movedToRust('security-log.prune'), log);
    await view.work('security-log.prune');
    await view.work('outbox.drain');
    await view.schedule('security-log.prune');
    expect(boss.work.mock.calls).toEqual([['outbox.drain']]);
    expect(boss.schedule).toHaveBeenCalledWith('security-log.prune');
    expect(log.info).toHaveBeenCalledWith({ event: 'jobs.moved_to_rust', queue: 'security-log.prune' });
    expect(withoutMovedJobs(boss, movedToRust(''), log)).toBe(boss);
  });
});
