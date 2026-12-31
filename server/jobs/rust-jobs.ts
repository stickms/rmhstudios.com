/**
 * The queues that may be consumed by the Rust worker (`web-rs/crates/jobs`, docs/rust-jobs.md) instead of here.
 *
 * A queue moves by its name in `JOBS_RUST`, which both sides read: this worker then creates the queue and fires its
 * schedule as before but attaches no handler, and `rmh-jobs` takes its jobs. Unset (the default) nothing moves. `scheduler`
 * there is no queue: it moves the schedules and supervision of every queue (lib/jobs/boss.server.ts). A name
 * that is not in the list stays here whatever the variable says, so no job can be left with nobody to run it by a
 * spelling. `server/__tests__/jobs-rust.test.ts` keeps the list equal to Rust's.
 *
 * The list is one file for each group of queues (`./rust-names/`), as Rust has one module for each.
 *
 * No Node, database or pg-boss imports: unit-tested without a database.
 */

import { NAMES as base } from "./rust-names/base";
import { NAMES as notices } from "./rust-names/notices";
import { NAMES as economy } from "./rust-names/economy";
import { NAMES as delivery } from "./rust-names/delivery";
import { NAMES as content } from "./rust-names/content";
import { NAMES as upkeep } from "./rust-names/upkeep";
import { NAMES as ladder } from "./rust-names/ladder";
import { NAMES as medschools } from "./rust-names/medschools";
import { NAMES as bots } from "./rust-names/bots";

export const RUST_JOB_NAMES: readonly string[] = [
  ...base,
  ...notices,
  ...economy,
  ...delivery,
  ...content,
  ...upkeep,
  ...ladder,
  ...medschools,
  ...bots,
];

/** The queues `JOBS_RUST` moves: names between commas. */
export function movedToRust(
  value: string | undefined = process.env.JOBS_RUST,
): ReadonlySet<string> {
  const asked = (value ?? "").split(",").map((name) => name.trim());
  return new Set(asked.filter((name) => RUST_JOB_NAMES.includes(name)));
}

/** A pg-boss view whose `work()` does nothing for a queue that has moved. Everything else is the real instance. */
export function withoutMovedJobs<
  B extends { work(name: string, ...args: never[]): Promise<unknown> },
>(
  boss: B,
  moved: ReadonlySet<string>,
  log: { info(fields: Record<string, unknown>): void },
): B {
  if (moved.size === 0) return boss;
  return new Proxy(boss, {
    get(target, prop) {
      const value: unknown = Reflect.get(target, prop, target);
      if (typeof value !== "function") return value;
      if (prop !== "work") return value.bind(target);
      return (name: string, ...args: unknown[]) => {
        if (!moved.has(name)) return value.call(target, name, ...args);
        log.info({ event: "jobs.moved_to_rust", queue: name });
        return Promise.resolve("");
      };
    },
  });
}
