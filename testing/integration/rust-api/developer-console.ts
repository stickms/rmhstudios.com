/** A member's own keys and webhooks, as the developer console has them. */
import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const iso = (day: number, second = 0) =>
  `2026-12-${String(day).padStart(2, "0")}T12:00:${String(second).padStart(2, "0")}.000`;
const at = ({ ids }: World, name: string) => `${ids.member}-con-${name}`;

/** The keys and webhooks as they are before each request. */
async function put(world: World) {
  const { db, ids } = world;
  const own = [ids.member, ids.other, ids.admin, ids.banned];
  await db.query(
    `delete from developer_api_key where "userId" = any($1) and (name like 'made%' or id like '%-con-%')`,
    [own],
  );
  await db.query(`delete from webhook_endpoint where "userId" = any($1)`, [
    own,
  ]);
  const key = (name: string, userId: string, more = {}) => ({
    id: at(world, name),
    userId,
    name: `made ${name} é`,
    prefix: "rmh_live_abcde",
    hashedKey: at(world, `hash-${name}`),
    lastFour: "wxyz",
    scopes: ["read:profile"],
    createdAt: iso(1),
    ...more,
  });
  await insert(db, "developer_api_key", [
    key("open", ids.other, {
      allowedCidrs: ["203.0.113.0/24"],
      rateLimitPerMinute: 5,
    }),
    key("gone", ids.other, { revokedAt: iso(2), createdAt: iso(2) }),
    key("held", ids.other, {
      suspendedAt: iso(2),
      suspendReason: "why",
      testMode: true,
      createdAt: iso(3),
    }),
    key("theirs", ids.member),
  ]);
  const day = (ago: number) =>
    new Date(Date.now() - ago * 86_400_000).toISOString().slice(0, 10);
  await insert(
    db,
    "api_usage_daily",
    [0, 2, 95].map((ago) => ({
      id: at(world, `use${ago}`),
      keyId: at(world, "open"),
      day: day(ago).replaceAll("-", ""),
      requests: ago + 1,
      units: ago + 2,
      clientErrors: 1,
      serverErrors: 0,
      updatedAt: iso(1),
    })),
  );
  await insert(
    db,
    "api_key_refusal_daily",
    [0, 1, 7].map((ago) => ({
      keyId: at(world, "open"),
      day: day(ago),
      count: ago + 1,
      lastPrefix: ago ? "203.0.113.x" : null,
    })),
  );
  const hook = (name: string, userId: string, more = {}) => ({
    id: at(world, name),
    userId,
    url: `https://example.test/${name}`,
    secret: `whsec_${name}`,
    events: ["post.created", "*"],
    createdAt: iso(name === "h2" ? 2 : 1),
    updatedAt: iso(1),
    ...more,
  });
  await insert(db, "webhook_endpoint", [
    hook("h1", ids.other, {
      description: "d",
      previousSecret: "p",
      previousSecretExpiresAt: "2099-01-01T00:00:00",
    }),
    hook("h2", ids.other, {
      enabled: false,
      failureCount: 9,
      adminDisabledAt: iso(3),
      adminDisabledReason: "r",
      previousSecretExpiresAt: iso(1),
    }),
    hook("h3", ids.member, { enabled: false }),
  ]);
  const sent = (n: number, endpoint: string, more = {}) => ({
    id: `dlv${ids.member.slice(0, 8)}${endpoint}n${n}`,
    endpointId: at(world, endpoint),
    event: n % 2 ? "post.created" : "ping",
    payload: { b: 1.5, aa: [null, "é"] },
    status: ["DELIVERED", "FAILED", "PENDING"][n % 3],
    attempts: n,
    createdAt: iso(1, n % 50),
    nextAttemptAt: iso(1),
    error: n % 3 === 1 ? `failed ${n}` : null,
    deliveredAt: n % 3 === 0 ? iso(2) : null,
    ...more,
  });
  await insert(db, "webhook_delivery", [
    ...Array.from({ length: 28 }, (_, n) => sent(n, "h1")),
    ...[1, 4].map((n) => sent(n, "h2")),
    sent(1, "h3"),
  ]);
}

const keyPaths = (end: string) => (world: World) =>
  ["open", "gone", "held", "theirs", "none"].map(
    (name) => `/api/developer/keys/${at(world, name)}${end}`,
  );
const hookPaths = (end: string) => (world: World) =>
  ["h1", "h2", "h3", "none"].map(
    (name) => `/api/developer/webhooks/${at(world, name)}${end}`,
  );

const keyRows = ({ ids }: World) => [
  {
    text: `select name, scopes, "testMode", "allowedCidrs", "rateLimitPerMinute", "revokedAt" is null as live,
      "expiresAt" is null as forever, round(extract(epoch from "expiresAt" - now()) / 3600) as hours,
      length("hashedKey") as hashed, left(prefix, 9) as prefix, length("lastFour") as last
      from developer_api_key where "userId" = any($1) and name like 'made%' order by name, "createdAt"`,
    values: [[ids.member, ids.other, ids.admin]],
  },
];

const NEW = { name: " made new " };
const WRONG = [
  { name: "" },
  { name: "x".repeat(101) },
  { name: 1 },
  { ...NEW, scopes: "x" },
  { ...NEW, scopes: [1] },
  { ...NEW, expiresInDays: 0 },
  { ...NEW, expiresInDays: 366 },
  { ...NEW, expiresInDays: 1.5 },
  { ...NEW, expiresInDays: "1" },
  { ...NEW, testMode: "yes" },
  { ...NEW, allowedCidrs: "x" },
  { ...NEW, allowedCidrs: [1] },
  { ...NEW, allowedCidrs: ["x".repeat(65)] },
  { ...NEW, allowedCidrs: Array.from({ length: 101 }, () => "1.1.1.1") },
  { ...NEW, allowedCidrs: ["nonsense"] },
  { ...NEW, allowedCidrs: ["1.1.1.1", "0.0.0.0/0"] },
  { ...NEW, allowedCidrs: ["10.0.0.0/7"] },
  { ...NEW, allowedCidrs: ["2001:db8::/15"] },
  { ...NEW, allowedCidrs: Array.from({ length: 21 }, (_, i) => `10.0.0.${i}`) },
  { ...NEW, rateLimitPerMinute: 0 },
  { ...NEW, rateLimitPerMinute: 200_000 },
  { ...NEW, rateLimitPerMinute: 601 },
  { ...NEW, rateLimitPerMinute: 121 },
];

const made = {
  before: put,
  unstable: ["id", "key", "prefix", "lastFour", "expiresAt"],
};

export const developerConsole: Domain = {
  name: "developer-console",
  async seed(world) {
    await put(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/developer/keys",
      paths: ["/api/developer/keys"],
      before: put,
    },
    {
      endpoint: "POST /api/developer/keys",
      paths: ["/api/developer/keys"],
      bodies: [
        NEW,
        {
          name: "made full",
          scopes: ["*", " read:posts ", "read:posts", "nothing", "write:*"],
          expiresInDays: 30,
          testMode: true,
          allowedCidrs: [" 10.1.2.3/8 ", "10.0.0.0/8", "", "::ffff:1.2.3.4"],
          rateLimitPerMinute: 7,
        },
        { name: "made empty", scopes: [], rateLimitPerMinute: null },
        ...WRONG,
        {},
      ],
      ...made,
      rows: keyRows,
    },
    {
      endpoint: "PATCH /api/developer/keys/$id",
      paths: keyPaths(""),
      bodies: [
        { name: " made renamed " },
        { scopes: ["write:posts", "x"], expiresInDays: 3 },
        { expiresInDays: null, rateLimitPerMinute: null, allowedCidrs: [] },
        { allowedCidrs: ["192.0.2.1"], rateLimitPerMinute: 600 },
        { rateLimitPerMinute: 121 },
        { rotate: true },
        { rotate: false },
        ...WRONG,
        {},
      ],
      ...made,
      rows: keyRows,
    },
    {
      endpoint: "DELETE /api/developer/keys/$id",
      paths: keyPaths(""),
      before: put,
      rows: keyRows,
    },
    {
      endpoint: "GET /api/developer/keys/$id/usage",
      paths: (world) =>
        keyPaths("/usage")(world).concat(
          ["", "7", "90", "1000", "-1", "x", "2.9"].map(
            (days) =>
              `/api/developer/keys/${at(world, "open")}/usage?days=${days}`,
          ),
        ),
      before: put,
    },
    {
      endpoint: "GET /api/developer/webhooks",
      paths: ["/api/developer/webhooks"],
      before: put,
    },
    {
      endpoint: "GET /api/developer/webhooks/$id",
      paths: (world) =>
        hookPaths("")(world).concat(
          [
            "status=all",
            "status=failed",
            "status=pending",
            "status=x",
            "event=ping",
            "event=",
            `event=${"x".repeat(65)}`,
            `cursor=${Date.parse(`${iso(1, 10)}Z`)}_zzz`,
            "cursor=x",
          ].map(
            (query) => `/api/developer/webhooks/${at(world, "h1")}?${query}`,
          ),
        ),
      before: put,
    },
    {
      endpoint: "DELETE /api/developer/webhooks/$id",
      paths: hookPaths(""),
      before: put,
      rows: ({ ids }) => [
        {
          text: `select id from webhook_endpoint where "userId" = any($1) order by id`,
          values: [[ids.member, ids.other]],
        },
      ],
    },
    {
      endpoint: "POST /api/developer/webhooks/$id/rotate",
      paths: hookPaths("/rotate"),
      before: put,
      unstable: ["secret", "previousSecretExpiresAt"],
      rows: ({ ids }) => [
        {
          // A secret made here is 38 long and another each time; those of `put` are shorter and stay as they are.
          text: `select id, case when length("previousSecret") = 38 then 'made' else "previousSecret" end as previous, left(secret, 6) as kind, length(secret) as long,
            "previousSecretExpiresAt" > now() + interval '23 hours' as day_long
            from webhook_endpoint where "userId" = any($1) order by id`,
          values: [[ids.member, ids.other]],
        },
      ],
    },
  ],
};
