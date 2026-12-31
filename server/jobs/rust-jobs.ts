/**
 * The queues that may be consumed by the Rust worker (`web-rs/crates/jobs`, docs/rust-jobs.md) instead of here.
 *
 * A queue moves by its name in `JOBS_RUST`, which both sides read: this worker then creates the queue and fires its
 * schedule as before but attaches no handler, and `rmh-jobs` takes its jobs. Unset (the default) nothing moves. A name
 * that is not in the list stays here whatever the variable says, so no job can be left with nobody to run it by a
 * spelling. `server/__tests__/jobs-rust.test.ts` keeps the list equal to Rust's.
 *
 * No Node, database or pg-boss imports: unit-tested without a database.
 */

export const RUST_JOB_NAMES: readonly string[] = [
  'achievements.rarity',
  'security-log.prune',
  'moderation.mutes.expire',
  'account.handle-changes.erase',
  'sync.tombstones.prune',
  'messages.edit-prune',
  'rmhtube.chat-prune',
  'slice-it.revision-prune',
  'dream-rift.coop-prune',
  'profile.visit-sweep',
  'chat.expire-messages',
  'ops.data-cleanup',
];

/** The queues `JOBS_RUST` moves: names between commas. */
export function movedToRust(value: string | undefined = process.env.JOBS_RUST): ReadonlySet<string> {
  const asked = (value ?? '').split(',').map((name) => name.trim());
  return new Set(asked.filter((name) => RUST_JOB_NAMES.includes(name)));
}

/** A pg-boss view whose `work()` does nothing for a queue that has moved. Everything else is the real instance. */
export function withoutMovedJobs<B extends { work(name: string, ...args: never[]): Promise<unknown> }>(
  boss: B,
  moved: ReadonlySet<string>,
  log: { info(fields: Record<string, unknown>): void },
): B {
  if (moved.size === 0) return boss;
  return new Proxy(boss, {
    get(target, prop) {
      const value: unknown = Reflect.get(target, prop, target);
      if (typeof value !== 'function') return value;
      if (prop !== 'work') return value.bind(target);
      return (name: string, ...args: unknown[]) => {
        if (!moved.has(name)) return value.call(target, name, ...args);
        log.info({ event: 'jobs.moved_to_rust', queue: name });
        return Promise.resolve('');
      };
    },
  });
}
