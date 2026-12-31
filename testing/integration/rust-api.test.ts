/**
 * An endpoint that has moved to Rust (web-rs/crates/api, docs/rust-api.md) answers what Node's answers.
 *
 * The server passes a request to Rust or to the Node workers behind it, which still have every endpoint and listen on a
 * port of their own (server/web-cluster.mjs). Each case is sent to both, on one database, by nobody, a member, somebody
 * else, an admin and a banned member. The status, the headers that mean something and the body must be the same, byte
 * for byte, and after a write the rows too. Every endpoint is also asked with what no case has to say: cookies that are
 * forged, old or of a session that has ended, requests another site had a browser send, bodies that are no JSON or too
 * long, and more requests than its limit allows.
 *
 * `RUST_API=<part of an endpoint's name>` runs only those.
 */
import { createHmac } from "node:crypto";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import Redis from "ioredis";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { BASE_URL, Client, closeDb, db, signUp } from "./lib/client";
import { domains } from "./rust-api/all";
import type { Case, ReaderName, World } from "./rust-api/cases";

const NODE_URL = (() => {
  if (process.env.RUST_API_NODE) return process.env.RUST_API_NODE;
  const url = new URL(BASE_URL);
  url.port = String(Number(url.port || 80) + 10_000);
  return url.origin;
})();

const FOLDER = join(
  import.meta.dirname,
  "../../web-rs/crates/api/src/endpoints",
);
const sources = readdirSync(FOLDER, {
  recursive: true,
  encoding: "utf8",
}).filter((name) => name.endsWith(".rs"));
/** `endpoint(Method::GET, "/api/viewer", …)` in the Rust source. */
const ENDPOINTS = sources.flatMap((name) =>
  [
    ...readFileSync(join(FOLDER, name), "utf8").matchAll(
      /\bendpoint(?:::<[^(]*>)?\(\s*Method::(\w+),\s*"([^"]+)"/g,
    ),
  ].map(([, method, path]) => `${method} ${path}`),
)
  // A stream never ends, so rust-api-streams.test.ts compares those.
  .filter((name) => !name.endsWith("/stream"));
const only = process.env.RUST_API;
const cases = domains
  .flatMap((domain) => domain.cases)
  .filter((one) => !only || one.endpoint.includes(only));

const READERS: ReaderName[] = ["nobody", "member", "other", "admin", "banned"];
/** The headers a client or a cache acts on. The rest are the server's own, or differ with every request. */
const HEADERS = [
  "accept-ranges",
  "access-control-allow-credentials",
  "access-control-allow-origin",
  "cache-control",
  "content-disposition",
  "content-language",
  "content-security-policy",
  "content-type",
  "etag",
  "idempotency-replayed",
  "last-modified",
  "location",
  "referrer-policy",
  "reporting-endpoints",
  "retry-after",
  "set-cookie",
  "vary",
  "x-content-type-options",
  "x-permitted-cross-domain-policies",
  "x-ratelimit-limit",
  "x-ratelimit-remaining",
];

interface Ask {
  method: string;
  path: string;
  cookie?: string;
  body?: string;
  headers?: Record<string, string>;
}

const redis = process.env.REDIS_URL ? new Redis(process.env.REDIS_URL) : null;
/** Empties the memory both servers keep values in (`lib/cached.server.ts`). Redis itself keeps them, unless `all`. */
async function forget(all = false) {
  if (!redis) return;
  if (all) {
    const keys = (await redis.keys("*")).filter(
      (key) => !/^(rl|perf):/.test(key),
    );
    if (keys.length) await redis.del(keys);
  }
  // Every key begins with nothing.
  await redis.publish(
    "cache:invalidate",
    JSON.stringify({ type: "prefix", prefix: "", origin: "test" }),
  );
  await new Promise((done) => setTimeout(done, 12));
}
const cookies = {} as Record<ReaderName, string>;
const world = { ids: {}, seeded: {} } as World;
let addresses = 0;
/** An address nobody has used: every limit begins at nothing. 198.18.0.0/15 is for tests like this. */
const newAddress = () =>
  `198.18.${((addresses += 1) >> 8) & 255}.${addresses & 255}`;
const jar = (client: Client) =>
  Object.entries(client.cookies)
    .map(([name, value]) => `${name}=${value}`)
    .join("; ");

async function send(
  base: string,
  { method, path, cookie, body, headers }: Ask,
  address = newAddress(),
) {
  const res = await fetch(base + path, {
    method,
    redirect: "manual",
    // An upload's bytes (rust-api/forms.ts).
    body: body?.startsWith("latin1:")
      ? Buffer.from(body.slice(7), "latin1")
      : body,
    headers: {
      "x-forwarded-for": address,
      ...(cookie ? { cookie } : {}),
      ...(body === undefined ? {} : { "content-type": "application/json" }),
      ...headers,
    },
  });
  const bytes = Buffer.from(await res.arrayBuffer());
  const isRust = (res.headers.get("server-timing") ?? "").startsWith("rust");
  const kept = Object.fromEntries(
    HEADERS.map((name) => [name, res.headers.get(name)]).filter(
      ([, value]) => value,
    ),
  );
  return {
    isRust,
    status: res.status,
    headers: kept as Record<string, string>,
    body: bytes.toString("utf8"),
  };
}
type Sent = Awaited<ReturnType<typeof send>>;

/** When the rows of all domains were there. What is older is the same in every answer. */
let begun = Infinity;
/** Whether a moment came during the tests, and is of one request alone. */
const isNew = (at: number) => at >= begun && at < Date.now() + 30_000;
/** What differs between two calls to the same server: ids just made, and the moment. */
function settled(text: string, unstable: string[] = []): string {
  for (const name of unstable)
    text = text.replace(
      new RegExp(`"${name}":("(?:[^"\\\\]|\\\\.)*"|[^,}\\]]+)`, "g"),
      `"${name}":"…"`,
    );
  // A calendar file's own stamp is the moment it was written.
  text = text.replace(/DTSTAMP:\d{8}T\d{6}Z/g, "DTSTAMP:<now>");
  return text.replace(/\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}Z/g, (time) =>
    isNew(Date.parse(time)) ? "<now>" : time,
  );
}
/** A row's own id, if it was made during this test. */
const newIds = (text: string) =>
  text
    .replace(/\bc[0-9a-z]{24}\b/g, (id) =>
      isNew(parseInt(id.slice(1, 9), 36)) ? "<new id>" : id,
    )
    .replace(
      /\b[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}\b/g,
      (id) =>
        isNew(parseInt(id.replace("-", "").slice(0, 12), 16)) ? "<new id>" : id,
    );

/**
 * The text with these lists, and what somebody wears, in order, and every other byte as it was. Node asks for them in no
 * order, so the database gives them as it likes: that depends on its plan, and changes with every write to a row.
 */
function inOrder(text: string, lists: string[] = []): string {
  const visit = (value: unknown): void => {
    if (!value || typeof value !== "object") return;
    for (const [name, inside] of Object.entries(value)) {
      if (inside && (lists.includes(name) || name === "cosmetics")) {
        const [before, after] = Array.isArray(inside)
          ? [
              inside,
              inside.toSorted((a, b) =>
                JSON.stringify(a) < JSON.stringify(b) ? -1 : 1,
              ),
            ]
          : [inside, Object.fromEntries(Object.entries(inside).toSorted())];
        text = text.replaceAll(
          `"${name}":${JSON.stringify(before)}`,
          () => `"${name}":${JSON.stringify(after)}`,
        );
      }
      visit(inside);
    }
  };
  if (text.startsWith("{") && (lists.length || text.includes('"cosmetics"')))
    visit(JSON.parse(text));
  return text;
}

const seen = ({ status, headers, body }: Sent, one?: Case) => {
  const { "retry-after": wait, ...rest } = headers;
  const said = inOrder(settled(newIds(body), one?.unstable), one?.anyOrder);
  // The body's tag is as unstable as the body.
  if (rest.etag && (said !== body || (one?.unstable && !body)))
    rest.etag = "<of its body>";
  return {
    status,
    headers: { ...rest, ...(wait ? { "retry-after": "<wait>" } : {}) },
    body: said,
  };
};

const rowsOf = async (one: Case) =>
  Promise.all(
    (one.rows?.(world) ?? []).map(async (query) =>
      settled(newIds(JSON.stringify((await db().query(query)).rows))),
    ),
  );

/** Sends `ask` to both, each from the same start, and compares. */
async function same(one: Case, ask: Ask, note = "") {
  const results = [];
  for (const base of [NODE_URL, BASE_URL]) {
    await one.before?.(world);
    // Each makes its own answer: one that came out of the other's memory says nothing of this one's query.
    if (isRead(one)) await forget(true);
    // A member's own limit counts across both.
    if (ask.cookie && redis)
      for (const key of await redis.keys("rl:*:u:*")) await redis.del(key);
    const answers = await Promise.all(
      Array.from({ length: one.together ? 2 : 1 }, () => send(base, ask)),
    );
    // Whichever of two came first, the pair says the same.
    answers.sort((a, b) =>
      JSON.stringify(seen(a, one)) < JSON.stringify(seen(b, one)) ? -1 : 1,
    );
    results.push({ answers, rows: await rowsOf(one) });
  }
  const [node, rust] = results as [(typeof results)[0], (typeof results)[0]];
  const name = `${ask.method} ${ask.path} ${note} ${ask.body?.slice(0, 200) ?? ""}`;
  for (const [i, answer] of node.answers.entries()) {
    const other = rust.answers[i]!;
    expect(answer.isRust, `${name}: ${NODE_URL} is Node`).toBe(false);
    expect(other.isRust, `${name}: Rust did not answer`).toBe(true);
    expect(seen(other, one), name).toEqual(seen(answer, one));
  }
  expect(rust.rows, `the rows after ${name}`).toEqual(node.rows);
  return node.answers[0]!;
}

const methodOf = (one: Case) => one.endpoint.split(" ")[0]!;
const pathsOf = (one: Case) =>
  typeof one.paths === "function" ? one.paths(world) : one.paths;
const bodiesOf = (one: Case) =>
  (typeof one.bodies === "function"
    ? one.bodies(world)
    : (one.bodies ?? [undefined])
  ).map((body) =>
    typeof body === "string" || body === undefined
      ? body
      : JSON.stringify(body),
  );
const isRead = (one: Case) => methodOf(one) === "GET";

const secret = process.env.BETTER_AUTH_SECRET;
const sign = (token: string) =>
  encodeURIComponent(
    `${token}.${createHmac("sha256", secret!).update(token).digest("base64")}`,
  );
const withoutCopy = (cookie: string) =>
  cookie
    .split("; ")
    .filter((pair) => !pair.includes("session_data"))
    .join("; ");

beforeAll(async () => {
  if (!has) return;
  world.db = db();
  for (const key of (await redis?.keys("rl:*:198.18.*")) ?? [])
    await redis!.del(key);
  for (const name of ["member", "other", "admin", "banned"] as const) {
    const { client, id } = await signUp(`rust-${name}`);
    world.ids[name] = id;
    cookies[name] = jar(client);
  }
  cookies.nobody = "";
  await db().query('update "user" set "isAdmin" = true where id = $1', [
    world.ids.admin,
  ]);
  await db().query(
    `update "user" set "bannedUntil" = now() + interval '1 day' where id = $1`,
    [world.ids.banned],
  );
  // Their copies in the cookie are from before that.
  for (const name of ["admin", "banned"] as const)
    cookies[name] = withoutCopy(cookies[name]);
  for (const domain of domains)
    Object.assign(world.seeded, await domain.seed?.(world));
  await forget(true);
  begun = Date.now();
}, 60_000);

afterAll(async () => {
  await redis?.quit();
  await closeDb();
});

/**
 * `WEB_RS=0`: this run has no Rust server (server/web-cluster.mjs). Without Redis nothing can empty Node's memory, and
 * what it still knows is not what Rust, which then keeps nothing, finds.
 */
const has = process.env.WEB_RS !== "0" && Boolean(process.env.REDIS_URL);
describe.skipIf(!has)("the API in Rust", () => {
  it("has a case here for each of its endpoints", () => {
    const covered = new Set(
      domains.flatMap((domain) => domain.cases).map((one) => one.endpoint),
    );
    expect(ENDPOINTS.filter((name) => !covered.has(name))).toEqual([]);
    expect([...covered].filter((name) => !ENDPOINTS.includes(name))).toEqual(
      [],
    );
  });

  it.runIf(secret)("ends and extends a session as Node does", async () => {
    const name = /[^ ;]*session_token/.exec(cookies.member)![0];
    for (const base of [NODE_URL, BASE_URL])
      for (const [left, forget, then] of [
        ["-1 second", false, "gone"],
        ["1 day", false, "extended"],
        ["6 days 1 hour", false, "as it was"],
        // "Do not remember me": the session ends when it was going to.
        ["1 day", true, "as it was"],
      ] as const) {
        await db().query(
          `insert into session (id, "userId", token, "expiresAt", "updatedAt") values ('rust-turn', $1, 'rust-turn', now() + $2::interval, now())
           on conflict (id) do update set "expiresAt" = excluded."expiresAt"`,
          [world.ids.member, left],
        );
        const cookie = `${name}=${sign("rust-turn")}${forget ? `; ${name.replace("session_token", "dont_remember")}=${sign("true")}` : ""}`;
        const { body } = await send(base, {
          method: "GET",
          path: "/api/viewer",
          cookie,
        });
        expect(JSON.parse(body).user?.id ?? null).toBe(
          then === "gone" ? null : world.ids.member,
        );
        const { rows } = await db().query(
          `select extract(epoch from "expiresAt" - now()) / 86400 as days from session where id = 'rust-turn'`,
        );
        // Rust leaves the row of an ended session to Node, which also takes back what was granted under it.
        if (then === "gone" && base === BASE_URL) continue;
        const days = rows[0] && Math.round(Number(rows[0].days));
        expect(days, `${base}: ${left} left`).toBe(
          {
            gone: undefined,
            extended: 7,
            "as it was": left === "1 day" ? 1 : 6,
          }[then],
        );
      }
  });

  describe.each(cases.map((one) => [one.endpoint, one] as const))(
    "%s",
    (_, one) => {
      it("says the same to every reader", { timeout: 240_000 }, async () => {
        for (const reader of one.readers ?? READERS)
          for (const path of pathsOf(one))
            for (const body of bodiesOf(one))
              for (const headers of [{}, ...(one.headers?.(world) ?? [])])
                await same(
                  one,
                  {
                    method: methodOf(one),
                    path,
                    cookie: cookies[reader],
                    body,
                    headers,
                  },
                  `as ${reader} ${JSON.stringify(headers)}`,
                );
      });

      it.runIf(one.together)(
        "does once what is asked twice at the same moment",
        async () => {
          for (const path of pathsOf(one)) {
            const ask = {
              method: methodOf(one),
              path,
              cookie: cookies.member,
              body: bodiesOf(one)[0],
            };
            const told = [];
            for (const base of [NODE_URL, BASE_URL]) {
              await one.before?.(world);
              if (redis)
                for (const key of await redis.keys("rl:*:u:*"))
                  await redis.del(key);
              const both = await Promise.all([
                send(base, ask),
                send(base, ask),
              ]);
              expect(
                both.map((sent) => sent.isRust),
                path,
              ).toEqual([base === BASE_URL, base === BASE_URL]);
              // Which of the two comes first is chance.
              const said = both.map((sent) => JSON.stringify(seen(sent, one)));
              told.push({ said: said.toSorted(), rows: await rowsOf(one) });
            }
            expect(told[1], `${ask.method} ${path} twice`).toEqual(told[0]);
          }
        },
      );

      it("knows a reader only by a session that is whole and theirs", async () => {
        const [path, body] = [pathsOf(one)[0]!, bodiesOf(one)[0]];
        const [good, others] = [cookies.member, cookies.other];
        const token = /session_token=([^;]+)/.exec(good)![1]!;
        const copy = (cookie: string) =>
          /[^ ;]*session_data=[^;]+/.exec(cookie)![0];
        const wrong: Record<string, string> = {
          "without the copy": withoutCopy(good),
          "with a changed token": good.replace(
            token,
            `${token.slice(0, 3)}x${token.slice(4)}`,
          ),
          "with a changed copy": good.replace(/(session_data=.{40})./, "$1_"),
          "with another member's copy": `${withoutCopy(good)}; ${copy(others)}`,
          "with a copy and no token": copy(good),
          "with a token twice": `${withoutCopy(good)}; ${withoutCopy(others)}`,
          "with an unsigned token": `better-auth.session_token=${decodeURIComponent(token).split(".")[0]}`,
          "with the cookie name only in a value": "x=session_token",
        };
        if (secret) {
          const name = /[^ ;]*session_token/.exec(good)![0];
          wrong["with a session that never was"] =
            `${name}=${sign("nobodys-session")}`;
          await db().query(
            `insert into session (id, "userId", token, "expiresAt", "updatedAt") values
             ('rust-old', $1, 'rust-old', now() - interval '1 second', now()), ('rust-due', $1, 'rust-due', now() + interval '1 day', now())
           on conflict (id) do update set "expiresAt" = excluded."expiresAt"`,
            [world.ids.member],
          );
          wrong["with a session that is over"] = `${name}=${sign("rust-old")}`;
          wrong["with a session that is due for more time"] =
            `${name}=${sign("rust-due")}`;
        }
        for (const [note, cookie] of Object.entries(wrong))
          await same(one, { method: methodOf(one), path, cookie, body }, note);
      });

      if (isRead(one)) {
        it.runIf(redis)(
          "reads what Node has kept in Redis, and Node what it has",
          async () => {
            for (const [first, second] of [
              [NODE_URL, BASE_URL],
              [BASE_URL, NODE_URL],
            ] as const)
              for (const path of pathsOf(one).slice(0, 3)) {
                const ask = {
                  method: "GET",
                  path,
                  cookie:
                    cookies[
                      one.readers?.includes("member") === false
                        ? one.readers[0]!
                        : "member"
                    ],
                };
                await one.before?.(world);
                await forget(true);
                let kept = await send(first, ask);
                await forget();
                if (one.fresh) {
                  kept = await send(first, ask);
                  await forget();
                }
                expect(
                  seen(await send(second, ask), one),
                  `${path} from ${second}`,
                ).toEqual(seen(kept, one));
              }
          },
        );

        it.runIf(redis && one.meanwhile)(
          "says the same of a kept answer after a change",
          async () => {
            for (const reader of one.readers ?? READERS)
              for (const path of pathsOf(one)) {
                const ask = { method: "GET", path, cookie: cookies[reader] };
                const told = [];
                for (const base of [NODE_URL, BASE_URL]) {
                  await one.before?.(world);
                  await forget(true);
                  await send(NODE_URL, ask);
                  await one.meanwhile!(world);
                  // Who changes how they are shown has this dropped. Without that, one server may find it and one not.
                  const shown = await redis!.keys("{user-display}:*");
                  if (shown.length) await redis!.del(shown);
                  await forget();
                  told.push(seen(await send(base, ask), one));
                }
                await one.before?.(world);
                expect(told[1], `${path} as ${reader}`).toEqual(told[0]);
              }
          },
        );

        it.runIf(one.nodes)(
          "leaves to Node what only Node can do",
          async () => {
            for (const path of one.nodes!(world))
              for (const method of ["GET", "HEAD"]) {
                const ask = { method, path, cookie: cookies.other };
                const [node, left] = [
                  await send(NODE_URL, ask),
                  await send(BASE_URL, ask),
                ];
                expect(left.isRust, path).toBe(false);
                expect(seen(left, one), path).toEqual(seen(node, one));
              }
          },
        );

        it("says when nothing has changed", async () => {
          for (const cookie of [cookies.nobody, cookies.member]) {
            const ask = { method: "GET", path: pathsOf(one)[0]!, cookie };
            const { headers } = await same(one, ask);
            for (const known of ["*", '"x", W/"y"', headers.etag ?? '"z"'])
              if (!one.unstable)
                await same(
                  one,
                  { ...ask, headers: { "if-none-match": known } },
                  known,
                );
            await same(one, { ...ask, method: "HEAD" });
          }
        });
      } else {
        it("refuses what another site had a browser send, and what is no request", async () => {
          const [path, body] = [pathsOf(one)[0]!, bodiesOf(one)[0]];
          const base = { method: methodOf(one), path, cookie: cookies.member };
          const evil = { origin: "https://evil.example" };
          for (const headers of [
            evil,
            { origin: "null" },
            { ...evil, "sec-fetch-site": "cross-site" },
            {
              origin: "https://blog.rmhstudios.com",
              "sec-fetch-site": "same-site",
            },
            { origin: "https://rmhstudios.com", "sec-fetch-site": "same-site" },
            { "sec-fetch-site": "cross-site" },
            { ...evil, "sec-fetch-site": "same-origin" },
            { ...evil, "x-forwarded-proto": "https" },
          ] as Record<string, string>[])
            await same(
              one,
              { ...base, body, headers },
              JSON.stringify(headers),
            );
          for (const wrong of [
            undefined,
            "",
            "null",
            "[]",
            "{",
            '"x"',
            '{"a":1}',
            "\u{feff}{}",
            `{"x":"${"y".repeat(1_000_001)}"}`,
          ])
            await same(one, { ...base, body: wrong });
          await same(
            one,
            { ...base, body, headers: { "content-type": "text/plain" } },
            "as text",
          );
        });
      }

      it.runIf(one.atOnce)(
        "lets one of two at the same moment through",
        async () => {
          for (const path of pathsOf(one))
            for (const body of bodiesOf(one)) {
              const results = [];
              for (const base of [NODE_URL, BASE_URL]) {
                await one.before?.(world);
                const ask = {
                  method: methodOf(one),
                  path,
                  cookie: cookies.other,
                  body,
                };
                const both = await Promise.all([
                  send(base, ask),
                  send(base, ask),
                ]);
                expect(
                  both.map((sent) => sent.isRust),
                  base,
                ).toEqual([base === BASE_URL, base === BASE_URL]);
                results.push({
                  answers: both
                    .map((sent) => JSON.stringify(seen(sent, one)))
                    .sort(),
                  rows: await rowsOf(one),
                });
              }
              expect(results[1], `${path} ${body ?? ""}`).toEqual(results[0]);
            }
        },
      );

      it("counts a client once for both servers", async () => {
        const ask = {
          method: methodOf(one),
          path: pathsOf(one)[0]!,
          cookie: withoutCopy(cookies.other),
          body: bodiesOf(one)[0],
        };
        const address = newAddress();
        const clear = async () =>
          redis && (await redis.keys("rl:*:u:*")).map((key) => redis.del(key));
        await clear();
        // Node counts one, and Rust must find it counted: what is left to both is one less each time.
        const spent = async () => {
          const counted = new Map<string, number>();
          for (const key of (await redis?.keys("rl:*")) ?? [])
            if (
              key.endsWith(`:${address}`) ||
              key.endsWith(`:u:${world.ids.other}`)
            )
              counted.set(key, Number(await redis!.get(key)));
          return Object.fromEntries(counted);
        };
        await one.before?.(world);
        await send(NODE_URL, ask, address);
        const first = await spent();
        await one.before?.(world);
        await send(BASE_URL, ask, address);
        expect(await spent()).toEqual(
          Object.fromEntries(
            Object.entries(first).map(([key, count]) => [key, count * 2]),
          ),
        );
        // At the end of what is left, both refuse and say the same.
        for (const key of Object.keys(first))
          await redis!.set(key, 1_000_000, "PX", 30_000);
        const [node, rust] = [
          await send(NODE_URL, ask, address),
          await send(BASE_URL, ask, address),
        ];
        expect(seen(rust, one)).toEqual(seen(node, one));
        if (Object.keys(first).length)
          expect(rust.status).toBe(one.softLimit ? 200 : 429);
        // The number itself: what comes last within it is let through and the next is not, by either.
        const keys = Object.keys(first);
        const most = Number(node.headers["x-ratelimit-limit"]);
        if (keys.length === 1 && most)
          for (const base of [NODE_URL, BASE_URL]) {
            await one.before?.(world);
            await redis!.set(keys[0]!, most - 1, "PX", 30_000);
            const [last, over] = [
              await send(base, ask, address),
              await send(base, ask, address),
            ];
            expect([last.status === 429, over.status], base).toEqual([
              false,
              429,
            ]);
          }
        await clear();
      });
    },
  );
});
