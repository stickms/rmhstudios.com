import type { Case, Domain, World } from "./cases";
import { budget, money, notices, purses } from "./coins";

const BASE = Date.now();
const day = (n: number, ms = 0) => new Date(BASE + n * 86_400_000 + ms);
const gift = ({ ids }: World, name: string) => `${ids.member}-sg-${name}`;
/** Somebody who is blocked by the member, and somebody who blocks them. */
const stranger = ({ ids }: World, name: string) => `${ids.member}-sg-${name}`;

/** Gifts in every state, coins, nothing delivered to anybody, no retry keys. */
export async function plant(world: World, held: (keyof World["ids"])[] = []) {
  const { db, ids } = world;
  const { member, other, admin } = ids;
  const users = Object.values(ids);
  for (const name of ["blocked", "blocker", "owner"])
    await db.query(
      `insert into "user" (id, name, email, handle, "updatedAt") values ($1, $2, $1 || '@example.test', $3, now()) on conflict do nothing`,
      [stranger(world, name), name, `sg${name}${member.slice(-12)}`],
    );
  await db.query(
    `insert into user_block (id, "blockerId", "blockedId") values ($1, $2, $3), ($4, $5, $2) on conflict do nothing`,
    [
      gift(world, "block1"),
      member,
      stranger(world, "blocked"),
      gift(world, "block2"),
      stranger(world, "blocker"),
    ],
  );
  await db.query(
    `insert into user_inventory (id, "userId", "itemId", kind) values ($1, $2, 'color.sunset', 'NAME_COLOR') on conflict do nothing`,
    [gift(world, "owned"), stranger(world, "owner")],
  );
  await db.query(
    `delete from scheduled_gift where "senderId" = any($1) or "recipientId" = any($1) or id like $2`,
    [users, `${member}-sg-%`],
  );
  await db.query(
    `delete from coin_transaction where "entityType" = 'sgift' and ("senderId" = any($1) or "recipientId" = any($1))`,
    [users],
  );
  await db.query('delete from site_idempotency_key where "userId" = any($1)', [users]);
  await db.query(
    `delete from admin_audit_log where action = 'account.recovery.completed' and "targetId" = any($1)`,
    [users],
  );
  for (const who of held)
    await db.query(
      `insert into admin_audit_log (id, "adminId", action, "targetType", "targetId", "createdAt") values ($1, $2, 'account.recovery.completed', 'user', $4, $3)`,
      [gift(world, `held-${who}`), ids[who], day(-1), ids[who]],
    );
  await purses(world, [
    ["member", "1000"],
    ["other", "99"],
    ["admin", "1000"],
    ["banned", "1000"],
  ]);
  const row = (
    name: string,
    senderId: string,
    recipientId: string | null,
    status: string,
    n: number,
    more: { delivered?: Date; unwrapped?: Date; item?: string; message?: string } = {},
  ) =>
    db.query(
      `insert into scheduled_gift (id, "senderId", "recipientId", "itemId", price, message, "deliverAt", status, "createdAt", "deliveredAt", "unwrappedAt")
       values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)`,
      [
        gift(world, name),
        senderId,
        recipientId,
        more.item ?? "color.ocean",
        100 + n,
        more.message ?? null,
        day(n),
        status,
        day(-20, n),
        more.delivered ?? null,
        more.unwrapped ?? null,
      ],
    );
  await row("waiting", member, admin, "SCHEDULED", 2, { message: "soon" });
  await row("sent", member, other, "DELIVERED", 3, { delivered: day(-3) });
  await row("lost", member, null, "REFUNDED", 4, { item: "gone.item" });
  await row("closed", member, admin, "CANCELLED", 5);
  await row("new", other, member, "DELIVERED", 6, { delivered: day(-2), message: "a \"secret\" 🎁" });
  await row("open", admin, member, "DELIVERED", 7, { delivered: day(-1), unwrapped: day(-1, 5), message: "seen" });
  await row("coming", other, member, "SCHEDULED", 8);
  await row("nodate", other, member, "DELIVERED", 9);
}

const rows: Case["rows"] = (world) => [
  {
    text: `select id like $2 as planted, "senderId", "recipientId", "itemId", price, message, "deliverAt", status,
             "deliveredAt", "unwrappedAt" is not null as unwrapped
           from scheduled_gift where "senderId" = any($1) order by "deliverAt", "itemId", "senderId", "recipientId"`,
    values: [Object.values(world.ids), `${world.ids.member}-sg-%`],
  },
  ...money(world, "sgift"),
  ...notices(world),
  {
    text: `select "userId", idempotency, method, "requestHash", "statusCode",
             regexp_replace("responseBody", 'c[0-9a-z]{24}', 'ID') from site_idempotency_key
           where "userId" = any($1) order by 1, 2`,
    values: [Object.values(world.ids)],
  },
];

const sends = (world: World): unknown[] => {
  const to = world.seeded.giftTo;
  const body = {
    recipient: to,
    itemId: "color.sunset",
    deliverAt: day(10).toISOString(),
    message: "  happy <b>day</b> ",
  };
  const handle = (name: string) => `sg${name}${world.ids.member.slice(-12)}`;
  return [
    body,
    { ...body, recipient: ` @${to.toUpperCase()} `, message: "" },
    { ...body, recipient: handle("owner") },
    { ...body, recipient: handle("blocked") },
    { ...body, recipient: handle("blocker") },
    { ...body, recipient: world.seeded.giftSelf },
    { ...body, recipient: "nobody-at-all" },
    { ...body, recipient: "@" },
    { ...body, recipient: "x".repeat(41) },
    { ...body, itemId: "gone.item" },
    { ...body, itemId: "theme.midnight" },
    { ...body, itemId: "badge.star" },
    { ...body, deliverAt: day(0, 60_000).toISOString() },
    { ...body, deliverAt: day(367).toISOString() },
    { ...body, deliverAt: "tomorrow" },
    { ...body, deliverAt: "2027-06-31T00:00:00Z" },
    { ...body, message: "x".repeat(201) },
    { ...body, message: null },
    {},
    "[]",
  ];
};

const send = (
  more: Pick<Case, "bodies" | "headers" | "before">,
): Case => ({
  endpoint: "POST /api/gifts/scheduled",
  paths: ["/api/gifts/scheduled"],
  before: async (world) => {
    await plant(world);
    await budget(world, {});
  },
  rows,
  ...more,
});

const paths = (suffix: string) => (world: World) =>
  ["waiting", "sent", "new", "open", "coming", "closed", "nope"].map(
    (name) => `/api/gifts/scheduled/${gift(world, name)}${suffix}`,
  );

export const gifting: Domain = {
  name: "gifting",
  async seed(world) {
    await plant(world);
    const { rows: found } = await world.db.query(
      'select id, handle from "user" where id = any($1)',
      [[world.ids.member, world.ids.other]],
    );
    const handle = (id: string) =>
      String(found.find((row) => row.id === id)?.handle ?? "none");
    return {
      giftSelf: handle(world.ids.member),
      giftTo: handle(world.ids.other),
    };
  },
  cases: [
    { endpoint: "GET /api/gift-sub", paths: ["/api/gift-sub"] },
    { endpoint: "GET /api/gifts/scheduled", paths: ["/api/gifts/scheduled"] },
    send({ bodies: sends }),
    // The same request with a key that was never used.
    send({
      bodies: (world) => sends(world).slice(0, 3),
      headers: () => [{ "idempotency-key": "gift-key-1" }],
    }),
    // Just after a password reset, and over the month's budget.
    send({
      bodies: (world) => sends(world).slice(0, 1),
      before: async (world) => {
        await plant(world, ["member", "admin"]);
        await budget(world, {});
      },
    }),
    send({
      bodies: (world) => sends(world).slice(0, 1),
      before: async (world) => {
        await plant(world);
        await budget(world, { member: 99, admin: 120 });
      },
    }),
    {
      endpoint: "DELETE /api/gifts/scheduled/$id",
      paths: paths(""),
      before: (world) => plant(world),
      rows,
    },
    {
      endpoint: "POST /api/gifts/scheduled/$id/unwrap",
      paths: paths("/unwrap"),
      before: (world) => plant(world),
      rows,
    },
  ],
};
