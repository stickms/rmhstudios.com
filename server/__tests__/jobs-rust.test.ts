/**
 * The switch that hands a queue to the Rust worker (server/jobs/rust-jobs.ts): off by default, by name, and never a name
 * that Rust cannot run.
 */
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it, vi } from "vitest";
import {
  RUST_JOB_NAMES,
  movedToRust,
  withoutMovedJobs,
} from "../jobs/rust-jobs";

const root = join(__dirname, "../..");

describe("jobs moved to Rust", () => {
  it("moves nothing unless named", () => {
    expect(movedToRust(undefined).size).toBe(0);
    expect(movedToRust("").size).toBe(0);
    expect([
      ...movedToRust(" security-log.prune , ,no.such-queue,security-log"),
    ]).toEqual(["security-log.prune"]);
  });

  const groups = readdirSync(join(root, "server/jobs/rust-names")).map((file) =>
    file.replace(/\.ts$/, ""),
  );

  it.each(groups)(
    "lists what rmh-jobs lists for %s, and runs every one of them",
    async (group) => {
      const source = readFileSync(
        join(root, `web-rs/crates/jobs/src/${group}.rs`),
        "utf8",
      );
      const { NAMES } = (await import(`../jobs/rust-names/${group}.ts`)) as {
        NAMES: readonly string[];
      };
      const list = /pub const JOBS: &\[Job\] = &\[([\s\S]*?)\];/.exec(
        source,
      )![1]!;
      expect(
        [...list.matchAll(/\bjob\(\s*"([^"]+)"/g)].map((m) => m[1]),
      ).toEqual(NAMES);
      // One name to an arm, in `run`'s own match.
      const run = /\npub async fn run\([\s\S]*?\n}\n/.exec(source)![0];
      expect([...run.matchAll(/^ {8}"([^"]+)" =>/gm)].map((m) => m[1])).toEqual(
        NAMES,
      );
      for (const name of NAMES) expect(RUST_JOB_NAMES).toContain(name);
    },
  );

  it("lists every group, and no queue twice", () => {
    const rust = readFileSync(
      join(root, "web-rs/crates/jobs/src/lib.rs"),
      "utf8",
    );
    for (const group of groups) expect(rust).toContain(`    ${group}::JOBS,`);
    expect(new Set(RUST_JOB_NAMES).size).toBe(RUST_JOB_NAMES.length);
  });

  it("attaches no worker to a moved queue, and every other call reaches pg-boss", async () => {
    const boss = {
      work: vi.fn(async (_name: string, ..._rest: never[]) => "id"),
      schedule: vi.fn(async (name: string) => name),
    };
    const log = { info: vi.fn() };
    const view = withoutMovedJobs(boss, movedToRust("security-log.prune"), log);
    await view.work("security-log.prune");
    await view.work("outbox.drain");
    await view.schedule("security-log.prune");
    expect(boss.work.mock.calls).toEqual([["outbox.drain"]]);
    expect(boss.schedule).toHaveBeenCalledWith("security-log.prune");
    expect(log.info).toHaveBeenCalledWith({
      event: "jobs.moved_to_rust",
      queue: "security-log.prune",
    });
    expect(withoutMovedJobs(boss, movedToRust(""), log)).toBe(boss);
  });
});
