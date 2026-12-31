/**
 * `/api/v1` behind `withDeveloperApi` (docs/rust-api.md). Every case asks with each of the keys below, so what the
 * wrapper refuses is compared on every route: what it writes besides (usage, refusals, replays, the limits' counts) is in
 * testing/integration/rust-api-developer.test.ts.
 */
import { createHash } from "node:crypto";
import Redis from "ioredis";
import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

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
    return {};
  },
  cases: [
    read("/api/v1/games"),
    read("/api/v1/me", "/api/v1/me?limit=1"),
    read("/api/v1/me/notifications/unread-count"),
  ],
};
