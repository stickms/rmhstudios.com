/** Webhooks as a key and as the console register, change and remove them. */
import type { Case, World } from "./cases";
import { insert } from "./insert";
import { forgetSpent, keyOf, presented } from "./developer-read";

const iso = (day: number) =>
  `2026-12-${String(day).padStart(2, "0")}T12:00:00.000`;
const at = ({ ids }: World, name: string) => `${ids.member}-wh-${name}`;

export async function putHooks(world: World) {
  const { db, ids } = world;
  const own = [ids.member, ids.other, ids.admin, ids.banned];
  await db.query(`delete from webhook_endpoint where "userId" = any($1)`, [
    own,
  ]);
  const hook = (name: string, userId: string, more = {}) => ({
    id: at(world, name),
    userId,
    url: `https://example.test/${name}`,
    secret: `whsec_${name}`,
    events: ["*"],
    createdAt: iso(name === "two" ? 2 : 1),
    updatedAt: iso(1),
    ...more,
  });
  await insert(db, "webhook_endpoint", [
    hook("one", ids.member, { description: "d", failureCount: 3 }),
    hook("two", ids.member, {
      enabled: false,
      adminDisabledAt: iso(3),
      adminDisabledReason: "r",
    }),
    hook("theirs", ids.other),
  ]);
  await insert(
    db,
    "webhook_delivery",
    Array.from({ length: 23 }, (_, n) => ({
      id: `whd${ids.member.slice(0, 10)}n${n}`,
      endpointId: at(world, "one"),
      event: "ping",
      payload: {},
      status: n % 2 ? "FAILED" : "DELIVERED",
      createdAt: `2026-12-01T12:00:${String(n).padStart(2, "0")}.000`,
      nextAttemptAt: iso(1),
    })),
  );
}

const paths = (world: World) =>
  ["one", "two", "theirs", "none"].map(
    (name) => `/api/v1/webhooks/${at(world, name)}`,
  );
const rows = ({ ids }: World) => [
  {
    text: `select url, events, description, enabled, "failureCount", left(secret, 6) as secret
      from webhook_endpoint where "userId" = any($1) order by url, description, enabled`,
    values: [[ids.member, ids.other, ids.admin]],
  },
];

const before = async (world: World) => {
  await forgetSpent();
  await putHooks(world);
};
const keyed = {
  headers: keyOf,
  presented,
  readers: ["member" as const],
  before,
  rows,
  unstable: ["request_id", "id", "secret"],
};

const SENT = [
  { url: " https://ok.example/x ", events: ["post.created", "*", "nothing"] },
  { url: "https://ok.example", events: ["*"], description: "new" },
  { url: "http://ok.example", events: ["*"] },
  { url: "https://127.0.0.1/", events: ["*"] },
  { url: "https://2130706433/", events: ["*"] },
  { url: "https://172.20.0.1/", events: ["*"] },
  { url: "https://LOCALHOST/", events: ["*"] },
  { url: "nonsense", events: ["*"] },
  { url: "https://ok.example", events: [] },
  { url: "https://ok.example", events: ["nothing"] },
  { url: "https://ok.example", events: "*" },
  { url: "https://ok.example", events: [1] },
  { url: 1, events: ["*"] },
  { url: "https://ok.example", events: ["*"], description: null },
  { url: "https://ok.example", events: ["*"], description: "x".repeat(201) },
  {},
  null,
];
const CHANGES = [
  { url: "https://new.example" },
  { url: "http://new.example" },
  { events: ["comment.created"] },
  { events: [] },
  { description: "" },
  { description: null },
  { enabled: true },
  { enabled: false },
  { enabled: "yes" },
  {},
  null,
];

export function webhookCases(): Case[] {
  return [
    { endpoint: "GET /api/v1/webhooks", paths: ["/api/v1/webhooks"], ...keyed },
    {
      endpoint: "POST /api/v1/webhooks",
      paths: ["/api/v1/webhooks"],
      bodies: SENT,
      ...keyed,
    },
    { endpoint: "GET /api/v1/webhooks/$id", paths, ...keyed },
    // Every key with a few changes, then one key with every change: all of both is past a test's thirty seconds.
    {
      endpoint: "PATCH /api/v1/webhooks/$id",
      paths,
      bodies: [{ description: "" }, { enabled: false }, null],
      ...keyed,
    },
    {
      endpoint: "PATCH /api/v1/webhooks/$id",
      paths,
      bodies: CHANGES,
      ...keyed,
      headers: (world) => [{ authorization: `Bearer ${keyOf(world, "full")}` }],
    },
    { endpoint: "DELETE /api/v1/webhooks/$id", paths, ...keyed },
    {
      endpoint: "POST /api/developer/webhooks",
      paths: ["/api/developer/webhooks"],
      bodies: SENT,
      before: putHooks,
      rows,
      unstable: ["id", "secret", "createdAt"],
    },
    {
      endpoint: "PATCH /api/developer/webhooks/$id",
      paths: (world) =>
        ["one", "two", "theirs", "none"].map(
          (name) => `/api/developer/webhooks/${at(world, name)}`,
        ),
      bodies: CHANGES,
      before: putHooks,
      rows,
    },
  ];
}
