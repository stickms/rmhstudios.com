/**
 * What the comparison tests of `rmh-jobs` share (`rust-jobs*.test.ts`): each runs the handler a Node worker registers
 * and the Rust job on the same rows, and both must leave the same database.
 *
 * Needs a migrated database that may be copied, a role that may create databases, and the built binary:
 *   RUST_JOBS_DATABASE_URL=postgres://…/rmh_jobs pnpm db:migrate (with it as DATABASE_URL)
 *   (cd web-rs && cargo build -p site-jobs)
 *   RUST_JOBS_DATABASE_URL=… pnpm test scripts/web-rs/__tests__/rust-jobs
 * Without the variable the tests are skipped, and say nothing about the jobs.
 *
 * Each test file works in a copy of that database of its own (`<name>_<group>`), so that they can run beside each
 * other. **Import this before anything that reads `DATABASE_URL`, and import the handlers inside `register`.**
 */
import { execFile } from "node:child_process";
import { join } from "node:path";
import { promisify } from "node:util";
import { Client } from "pg";
import { afterAll, beforeAll, describe, expect, it, vi } from "vitest";

export const binary = join(__dirname, "../../../web-rs/target/debug/rmh-jobs");
export const DAY = 86_400_000;
export const NOW = new Date(Math.floor(Date.now() / 1000) * 1000);
/** A moment `days` and `ms` before NOW, as the columns hold it. */
export const ago = (days: number, ms = 0) =>
  new Date(NOW.getTime() - days * DAY - ms).toISOString().replace("Z", "");

type Handler = (jobs: unknown[]) => Promise<unknown>;

/** A `register*` function of a Node worker: it is given a pg-boss that only remembers the handlers. */
export type Register = (boss: never) => Promise<unknown>;

export interface Comparison {
  name: string;
  /** Set for both sides. */
  env?: Record<string, string>;
  /** What the job was sent with. */
  data?: Record<string, unknown>;
}

export function jobsDatabase(group: string) {
  const given = process.env.RUST_JOBS_DATABASE_URL;
  let url: string | undefined;
  if (given) {
    const address = new URL(given);
    const template = address.pathname.slice(1);
    const copy = `${template}_${group}`;
    address.pathname = `/${copy}`;
    url = address.toString();
    process.env.DATABASE_URL = url;
    beforeAll(async () => {
      const admin = new URL(given);
      admin.pathname = "/postgres";
      const client = new Client({ connectionString: admin.toString() });
      await client.connect();
      await client.query(`drop database if exists "${copy}" with (force)`);
      await client.query(`create database "${copy}" template "${template}"`);
      await client.end();
    }, 120_000);
  }
  const client = new Client({ connectionString: url });
  beforeAll(async () => {
    if (url) await client.connect();
  });
  afterAll(async () => {
    if (url) await client.end();
  });

  /** `rmh-jobs` with this database. */
  const rust = (args: string[], env: Record<string, string> = {}) =>
    promisify(execFile)(binary, args, { env: { DATABASE_URL: url!, ...env } });

  /**
   * One test for each comparison. `tables` are all that the seed fills and the jobs write. `clocked` names, by table,
   * the columns that each side takes from its own clock and that the general rule below would not drop.
   */
  function compare(options: {
    tables: string[];
    seed: () => string[];
    register: () => Promise<Register[]>;
    jobs: Comparison[];
    clocked?: Record<string, string[]>;
  }) {
    const { tables, seed, register, jobs, clocked = {} } = options;

    async function reset(): Promise<void> {
      await client.query(
        `truncate ${tables.map((t) => `"${t}"`).join(",")} restart identity cascade`,
      );
      for (const statement of seed()) await client.query(statement);
    }

    async function snapshot(): Promise<Record<string, string[]>> {
      const out: Record<string, string[]> = {};
      for (const table of tables) {
        const { rows } = await client.query(
          `select to_jsonb(t)::text as r from "${table}" t`,
        );
        out[table] = rows.map((r: { r: string }) => {
          // A moment the seed did not give (a column's default) is that of the insert, which differs between the two
          // seedings. It is just after NOW; what the seed gives is at or before it, or days after.
          const read = JSON.parse(r.r) as Record<string, unknown>;
          for (const [key, value] of Object.entries(read)) {
            if (clocked[table]?.includes(key)) delete read[key];
            if (typeof value !== "string" || !/^\d{4}-\d\d-\d\dT/.test(value))
              continue;
            const since =
              Date.parse(`${value.replace(/(Z|\+00:00)$/, "")}Z`) -
              NOW.getTime();
            if (since > 0 && since < DAY / 2) delete read[key];
          }
          return JSON.stringify(read);
        });
        out[table].sort();
      }
      return out;
    }

    async function handlers(): Promise<Map<string, Handler>> {
      const found = new Map<string, Handler>();
      const boss = {
        createQueue: async () => undefined,
        schedule: async () => undefined,
        send: async () => undefined,
        work: async (name: string, ...args: unknown[]) => {
          found.set(name, args.at(-1) as Handler);
        },
      };
      for (const one of await register()) await one(boss as never);
      return found;
    }

    describe.skipIf(!url || jobs.length === 0)(`${group} jobs in Rust, beside Node`, () => {
      it.each(jobs.map((job) => [job.name, job.env ?? {}, job.data] as const))(
        "%s %o leaves what Node leaves",
        async (name, env, data) => {
          for (const [key, value] of Object.entries(env))
            vi.stubEnv(key, value);
          const handler = (await handlers()).get(name)!;
          await reset();
          const before = await snapshot();

          vi.useFakeTimers({ toFake: ["Date"], now: NOW });
          try {
            await handler(data ? [{ id: "test", name, data }] : []);
          } finally {
            vi.useRealTimers();
            vi.unstubAllEnvs();
          }
          const node = await snapshot();
          expect(node, "the rows give the job something to do").not.toEqual(
            before,
          );

          await reset();
          await rust(
            [
              "run",
              name,
              String(NOW.getTime()),
              ...(data ? [JSON.stringify(data)] : []),
            ],
            env,
          );
          expect(await snapshot()).toEqual(node);
        },
        60_000,
      );
    });

    return { reset, snapshot };
  }

  return { url, client, rust, compare };
}
