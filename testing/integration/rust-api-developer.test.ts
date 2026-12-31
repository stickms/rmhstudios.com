/**
 * What the developer API's wrapper does besides answering, in both servers (docs/rust-api.md): the usage it counts and
 * writes later, the refusals it records, when a key was last used, the limits it shares and the replays it keeps.
 * Runs like rust-api.test.ts, on the same two servers.
 */
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import Redis from "ioredis";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { BASE_URL, closeDb, db, signUp } from "./lib/client";
import type { World } from "./rust-api/cases";
import { insert } from "./rust-api/insert";
import { forgetSpent, keyOf, seedKeys } from "./rust-api/developer-read";

const ENDPOINTS = join(
  import.meta.dirname,
  "../../web-rs/crates/api/src/endpoints",
);
const NODE_URL = process.env.RUST_API_NODE ?? "";
const world = { ids: {}, seeded: {} } as World;
const redis = process.env.REDIS_URL ? new Redis(process.env.REDIS_URL) : null;
let addresses = 0;
const address = () => `198.19.0.${(addresses += 1) % 250}`;

async function ask(
  base: string,
  path: string,
  key: string,
  more: {
    method?: string;
    headers?: Record<string, string>;
    body?: string;
  } = {},
) {
  const res = await fetch(base + path, {
    method: more.method,
    body: more.body,
    headers: {
      authorization: `Bearer ${key}`,
      "x-forwarded-for": address(),
      ...more.headers,
    },
  });
  const text = await res.text();
  const headers = Object.fromEntries(
    [...res.headers].filter(([name]) =>
      /^(x-ratelimit-(limit|remaining|daily)|retry-after|content-type|cache-control|x-accepted|idempotency|x-rmh|access-control)/.test(
        name,
      ),
    ),
  );
  delete headers["x-ratelimit-daily-reset"];
  delete headers["retry-after"];
  return {
    status: res.status,
    headers,
    body: text.replace(/req_[0-9a-f]{24}/g, "req_…"),
  };
}

const keyId = (name: string) => `${world.ids.member}-key-${name}`;
const usage = async (name: string) =>
  (
    await db().query(
      `select requests, units, "clientErrors", "serverErrors" from api_usage_daily where "keyId" = $1 order by day`,
      [keyId(name)],
    )
  ).rows;
const pause = (ms: number) => new Promise((done) => setTimeout(done, ms));

const has = Boolean(NODE_URL && process.env.REDIS_URL);

beforeAll(async () => {
  if (!has) return;
  world.db = db();
  for (const name of ["member", "other", "admin", "banned"] as const)
    world.ids[name] = (await signUp(`rustdev-${name}`)).id;
  await db().query(
    `update "user" set "bannedUntil" = now() + interval '1 day' where id = $1`,
    [world.ids.banned],
  );
  await seedKeys(world);
  await insert(world.db, "rmheet", [
    {
      id: `${world.ids.member}-post4`,
      userId: world.ids.other,
      content: "p",
      updatedAt: new Date().toISOString(),
    },
  ]);
  await forgetSpent();
}, 60_000);

afterAll(async () => {
  await redis?.quit();
  await closeDb();
});

describe.skipIf(!has)("the developer API's wrapper in Rust", () => {
  it("counts a key's minute in one place for both, exactly", async () => {
    for (const [first, second] of [
      [NODE_URL, BASE_URL],
      [BASE_URL, NODE_URL],
    ] as const) {
      await forgetSpent();
      const one = await ask(first, "/api/v1/me", keyOf(world, "slow"));
      const two = await ask(second, "/api/v1/me", keyOf(world, "slow"));
      expect([one.status, two.status]).toEqual([200, 429]);
      expect(two.headers["x-ratelimit-limit"]).toBe("1");
      expect(two).toEqual(await ask(first, "/api/v1/me", keyOf(world, "slow")));
    }
    // An admin's cap is the lowest of the three.
    await forgetSpent();
    const statuses = [];
    for (const base of [NODE_URL, BASE_URL, NODE_URL, BASE_URL])
      statuses.push(
        (await ask(base, "/api/v1/me", keyOf(world, "capped"))).status,
      );
    expect(statuses).toEqual([200, 200, 200, 429]);
  });

  it("stops at the day's quota, both the same", async () => {
    await forgetSpent();
    const day = new Date().toISOString().slice(0, 10).replace(/-/g, "");
    const set = () =>
      redis!.set(`devapi:daily:${keyId("full")}:${day}`, 19_999, "PX", 60_000);
    const told = [];
    for (const base of [NODE_URL, BASE_URL]) {
      await forgetSpent();
      await set();
      const last = await ask(base, "/api/v1/feed", keyOf(world, "full"));
      expect(last.status, "a cost of 2 is over").toBe(429);
      await set();
      const within = await ask(base, "/api/v1/games", keyOf(world, "full"));
      const over = await ask(base, "/api/v1/games", keyOf(world, "full"));
      expect([within.status, over.status]).toEqual([200, 429]);
      told.push([last, within, over]);
    }
    expect(told[1]).toEqual(told[0]);
  });

  it("writes the same usage, refusals and last use", async () => {
    // What the tests above counted is still on its way to the table.
    await pause(17_000);
    const written = [];
    for (const base of [NODE_URL, BASE_URL]) {
      await forgetSpent();
      await db().query(`delete from api_usage_daily where "keyId" like $1`, [
        `${world.ids.member}-key-%`,
      ]);
      await db().query(
        `delete from api_key_refusal_daily where "keyId" like $1`,
        [`${world.ids.member}-key-%`],
      );
      await db().query(
        `update developer_api_key set "lastUsedAt" = null where id like $1`,
        [`${world.ids.member}-key-%`],
      );
      const asked: [string, string, string?][] = [
        ["full", "/api/v1/me"],
        ["full", "/api/v1/feed"],
        ["full", "/api/v1/news/none"],
        ["none", "/api/v1/me"],
        ["full", "/api/v1/feed?cursor=nonsense"],
        ["revoked", "/api/v1/me"],
        ["elsewhere", "/api/v1/me"],
        ["elsewhere", "/api/v1/me"],
        ["here", "/api/v1/me"],
      ];
      const statuses = [];
      for (const [name, path] of asked)
        statuses.push((await ask(base, path, keyOf(world, name))).status);
      const body = "x".repeat(1_000_001);
      statuses.push(
        (
          await ask(base, `/api/v1/posts/x/bookmark`, keyOf(world, "full"), {
            method: "DELETE",
            body,
          })
        ).status,
      );
      // Both write what they counted within 15 seconds.
      await pause(17_000);
      const keys = await db().query(
        `select id from developer_api_key where "lastUsedAt" is not null and id like $1 order by id`,
        [`${world.ids.member}-key-%`],
      );
      const refusals = await db().query(
        `select "keyId", day, count, "lastPrefix" from api_key_refusal_daily where "keyId" like $1 order by "keyId"`,
        [`${world.ids.member}-key-%`],
      );
      written.push({
        statuses,
        full: await usage("full"),
        none: await usage("none"),
        here: await usage("here"),
        used: keys.rows,
        refusals: refusals.rows,
      });
    }
    expect(written[1]).toEqual(written[0]);
    expect(written[0]!.full[0]!.requests).toBeGreaterThan(3);
    expect(written[0]!.refusals[0]!.count).toBe(2);
  }, 90_000);

  it("replays what either server has done under an Idempotency-Key", async () => {
    const path = `/api/v1/posts/${world.ids.member}-post4/bookmark`;
    for (const [first, second] of [
      [NODE_URL, BASE_URL],
      [BASE_URL, NODE_URL],
    ] as const) {
      await forgetSpent();
      const headers = { "idempotency-key": `k-${first.slice(-5)}` };
      const send = (base: string, to = path, extra = headers) =>
        ask(base, to, keyOf(world, "full"), {
          method: "DELETE",
          headers: extra,
        });
      const done = await send(first);
      expect(done.status).toBe(200);
      const again = await send(second);
      expect(again.headers["idempotency-replayed"]).toBe("true");
      expect(again.body).toBe(done.body);
      // The same key for another request.
      const elsewhere = `/api/v1/posts/x/bookmark`;
      const other = await send(second, elsewhere);
      expect(other.status).toBe(409);
      // What is left of the limits is one less each time.
      const said = ({ status, body }: typeof other) => ({ status, body });
      expect(said(other)).toEqual(said(await send(first, elsewhere)));
      const long = { "idempotency-key": "k".repeat(256) };
      expect(said(await send(second, path, long))).toEqual(
        said(await send(first, path, long)),
      );
    }
    const { rows } = await db().query(
      `select method, path, "statusCode", "responseBody", "requestHash" from api_idempotency_key where "keyId" = $1 order by path, idempotency`,
      [keyId("full")],
    );
    expect(rows).toHaveLength(2);
    expect(rows[0]).toEqual(rows[1]);
    expect(BASE_URL).not.toBe(NODE_URL);
  });

  it("answers a preflight as Node does, on every route of /api/v1 that Rust has", async () => {
    const paths = readdirSync(ENDPOINTS, { encoding: "utf8" })
      .flatMap((file) => [
        ...readFileSync(join(ENDPOINTS, file), "utf8").matchAll(
          /"(\/api\/v1\/[^"?]+)"/g,
        ),
      ])
      .map(([, path]) => path!.replace(/\$\w+/g, "x"));
    expect(paths.length).toBeGreaterThan(30);
    for (const path of new Set(paths)) {
      const told = [];
      for (const base of [NODE_URL, BASE_URL]) {
        const res = await fetch(base + path, {
          method: "OPTIONS",
          headers: {
            origin: "https://elsewhere.example",
            "access-control-request-method": "DELETE",
          },
        });
        told.push({
          rust: (res.headers.get("server-timing") ?? "").startsWith("rust"),
          status: res.status,
          body: await res.text(),
          headers: Object.fromEntries(
            [...res.headers].filter(([name]) =>
              /^(access-control|cache-control|content-type|content-length|content-security-policy$|vary|x-content|x-permitted|referrer|allow)/.test(
                name,
              ),
            ),
          ),
        });
      }
      const [node, rust] = told;
      expect([node!.rust, rust!.rust], path).toEqual([false, true]);
      expect({ ...rust, rust: false }, path).toEqual(node);
    }
  });
});
