/**
 * `/api/v1` behind `withDeveloperApi` (docs/rust-api.md). Every case asks with each of the keys below, so what the
 * wrapper refuses is compared on every route: what it writes besides (usage, refusals, replays, the limits' counts) is in
 * testing/integration/rust-api-developer.test.ts.
 */
import { createHash } from "node:crypto";
import Redis from "ioredis";
import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";
import { seedContent } from "./developer-content";

/** Forgets what keys have spent, so that both servers answer from the same count. */
export async function forgetSpent() {
  if (!process.env.REDIS_URL) return;
  const redis = new Redis(process.env.REDIS_URL);
  const keys = [
    ...(await redis.keys("rl:dev-api:apikey:*")),
    ...(await redis.keys("devapi:daily:*")),
  ];
  if (keys.length) await redis.del(keys);
  await redis.quit();
}

/** The keys of this run. `owner` says whose they are: `other` pays, `member` has a plan, `admin` none. */
export const keyOf = (world: World, name: string, test = false) =>
  `${test ? "rmh_test_" : "rmh_live_"}${world.ids.member}-${name}`;

const hash = (key: string) => createHash("sha256").update(key).digest("hex");

const PLAIN = [
  "full",
  "read",
  "none",
  "revoked",
  "expired",
  "suspended",
  "elsewhere",
  "here",
  "slow",
  "capped",
  "free",
  "banned",
  "erased",
];

export async function seedKeys(world: World) {
  const { member, other, admin, banned } = world.ids;
  const gone = `${member}-erased`;
  await world.db.query(
    `insert into "user" (id, name, email, "banReason", "updatedAt") values ($1, 'Gone', $2, 'account_deleted', now()) on conflict do nothing`,
    [gone, `${gone}@example.test`],
  );
  await insert(
    world.db,
    "Subscription",
    [member, other, banned, gone].map((referenceId, i) => ({
      id: `${member}-sub-${i}`,
      plan: i === 1 ? "pro" : "starter",
      referenceId,
      status: "active",
    })),
  );
  const key = (
    name: string,
    more: Record<string, unknown> = {},
    test = false,
  ) => ({
    id: `${member}-key-${name}${test ? "-test" : ""}`,
    userId: member,
    name,
    prefix: "rmh_live_abcde",
    hashedKey: hash(keyOf(world, name, test)),
    scopes: ["*"],
    testMode: test,
    allowedCidrs: [],
    ...more,
  });
  await insert(world.db, "developer_api_key", [
    key("full"),
    key("read", { scopes: ["read:*"], userId: other }),
    key("none", { scopes: [] }),
    key("revoked", { revokedAt: "2026-01-01T00:00:00" }),
    key("expired", { expiresAt: "2026-01-01T00:00:00" }),
    key("suspended", {
      suspendedAt: "2026-01-01T00:00:00",
      suspendReason: "x",
    }),
    key("elsewhere", { allowedCidrs: ["203.0.113.0/24"] }),
    key("here", { allowedCidrs: ["198.18.0.0/15"] }),
    key("slow", { rateLimitPerMinute: 1 }),
    key("capped", { rateLimitPerMinute: 90, adminRateLimitPerMinute: 3 }),
    key("free", { userId: admin }),
    key("banned", { userId: banned }),
    key("erased", { userId: gone }),
    key("full", {}, true),
    key("none", { scopes: [] }, true),
  ]);
}

/** Each way of presenting a key, and each kind of key. */
export function presented(world: World): Record<string, string>[] {
  const bearer = (key: string) => ({ authorization: `Bearer ${key}` });
  return [
    ...PLAIN.map((name) => bearer(keyOf(world, name))),
    bearer(keyOf(world, "full", true)),
    bearer(keyOf(world, "none", true)),
    bearer("rmh_live_nobody"),
    bearer("nonsense"),
    { authorization: "Bearer " },
    { authorization: `bEaReR  ${keyOf(world, "full")} ` },
    { authorization: keyOf(world, "full") },
    { "x-api-key": keyOf(world, "full") },
    { authorization: "Basic x", "x-api-key": keyOf(world, "full") },
  ];
}

/** A read of `/api/v1`, by nobody's cookie and a member's, with every key. */
export function read(path: string, ...more: string[]): Case {
  return {
    endpoint: `GET ${path}`,
    paths: [path, ...more],
    headers: presented,
    readers: ["nobody", "member"],
    before: forgetSpent,
    unstable: ["request_id"],
  };
}

export const developer: Domain = {
  name: "developer",
  async seed(world) {
    await seedKeys(world);
    return seedContent(world);
  },
  cases: [
    read("/api/v1/games"),
    read("/api/v1/me", "/api/v1/me?limit=1"),
    read("/api/v1/me/notifications/unread-count"),
    read(
      "/api/v1/feed",
      "/api/v1/feed?limit=2",
      "/api/v1/feed?limit=0&cursor=",
      "/api/v1/feed?limit=900",
      "/api/v1/feed?cursor=2001-01-01T00:00:00.000Z",
      "/api/v1/feed?cursor=nonsense",
    ),
    read(
      "/api/v1/posts",
      "/api/v1/posts?limit=2",
      "/api/v1/posts?limit=x&cursor=2030-01-01T00:00:00.000Z",
    ),
    read(
      "/api/v1/me/bookmarks",
      "/api/v1/me/bookmarks?limit=2",
      "/api/v1/me/bookmarks?since=2026-01-01T00:00:00Z",
      "/api/v1/me/bookmarks?since=nonsense",
      `/api/v1/me/bookmarks?since=${"x".repeat(41)}`,
    ),
    {
      endpoint: "DELETE /api/v1/posts/$id/bookmark",
      paths: ({ ids }) => [
        `/api/v1/posts/${ids.member}-post4/bookmark`,
        `/api/v1/posts/${ids.member}-none/bookmark`,
      ],
      headers: presented,
      readers: ["nobody", "member"],
      // A test key answers with an id made up for it.
      unstable: ["request_id", "id"],
      // The save is put back, whoever's key took it away.
      before: async ({ db, ids }) => {
        await forgetSpent();
        await db.query(`delete from sync_tombstone where "userId" = any($1)`, [
          [ids.member, ids.other],
        ]);
        await db.query(
          `insert into saved_item (id, "userId", "entityType", "entityId", "createdAt") values ($1, $2, 'rmhark', $3, '2026-01-05T12:00:04') on conflict do nothing`,
          [`${ids.member}-save4`, ids.member, `${ids.member}-post4`],
        );
      },
      rows: ({ ids }) => [
        {
          text: `select "userId", "entityId" from saved_item where "userId" = $1 order by id`,
          values: [ids.member],
        },
        {
          text: `select "userId", kind, "entityId" from sync_tombstone where "userId" = any($1) order by id`,
          values: [[ids.member, ids.other]],
        },
      ],
    },
    read(
      "/api/v1/me/followers",
      "/api/v1/me/followers?limit=1",
      "/api/v1/me/followers?cursor=2026-02-01T00:00:00.000Z_zzz",
      "/api/v1/me/followers?cursor=2026-02-01T00:00:00.000Z",
      "/api/v1/me/followers?cursor=junk",
    ),
    read("/api/v1/me/following", "/api/v1/me/following?limit=1"),
    ...["", "/followers", "/following", "/posts"].map((end): Case => ({
      ...read(`/api/v1/users/$handle${end}`),
      paths: (world) =>
        [
          world.ids.member,
          world.ids.other,
          ...[
            "friend",
            "private",
            "mutuals",
            "blocker",
            "banned",
            "leaving",
          ].map((n) => `${world.ids.member}-${n}`),
        ]
          .map((id) => `/api/v1/users/h_${id.toLowerCase()}${end}`)
          .concat([
            `/api/v1/users/nobody${end}`,
            `/api/v1/users/@h_${world.ids.other.toLowerCase()}${end}?limit=1`,
          ]),
    })),
    read(
      "/api/v1/news",
      "/api/v1/news?limit=1",
      "/api/v1/news?category=rust-dev",
      "/api/v1/news?cursor=2026-01-02T00:00:00.000Z",
    ),
    {
      ...read("/api/v1/news/$slug"),
      paths: [
        "/api/v1/news/rust-dev-one",
        "/api/v1/news/rust-dev-draft",
        "/api/v1/news/none",
      ],
    },
    read(
      "/api/v1/blog",
      "/api/v1/blog?limit=1",
      "/api/v1/blog?cursor=2026-01-02T00:00:00.000Z",
    ),
    {
      ...read("/api/v1/blog/$slug"),
      paths: [
        "/api/v1/blog/rust-dev-one",
        "/api/v1/blog/rust-dev-draft",
        "/api/v1/blog/rust-dev-later",
        "/api/v1/blog/rust-dev-room",
        "/api/v1/blog/none",
      ],
    },
    {
      ...read(
        "/api/v1/builds",
        "/api/v1/builds?limit=1",
        "/api/v1/builds?category=rust-dev",
        "/api/v1/builds?cursor=2026-01-03T00:00:00.000Z",
      ),
      anyOrder: ["tags"],
    },
    {
      ...read("/api/v1/builds/$slug"),
      paths: [
        "/api/v1/builds/rust-dev-paid",
        "/api/v1/builds/rust-dev-free",
        "/api/v1/builds/rust-dev-hidden",
        "/api/v1/builds/none",
      ],
      anyOrder: ["tags"],
    },
  ],
};
