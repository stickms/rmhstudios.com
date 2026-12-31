import type { Domain, World } from "./cases";
import { insert } from "./insert";

const at = ({ ids }: World, name: string) => `${ids.member}-handle-${name}`;
/** A name of each reader's own, the same in every run of one world. */
const own = ({ ids }: World, who: keyof World["ids"]) =>
  `h${who.slice(0, 2)}_${ids.member.slice(0, 8)}`
    .toLowerCase()
    .replace(/[^a-z0-9_]/g, "_");
const tag = (world: World, name: string) =>
  `${name}_${world.ids.member.slice(0, 8)}`
    .toLowerCase()
    .replace(/[^a-z0-9_]/g, "_");
// One moment for the whole run: both servers are given the same rows.
const NOW = Date.now();
const ago = (days: number) =>
  new Date(NOW - days * 86_400_000).toISOString().replace("Z", "");

const change = (
  id: string,
  userId: string,
  oldHandle: string,
  days: number,
) => ({
  id,
  userId,
  oldHandle,
  newHandle: "next",
  createdAt: ago(days),
});

/** Each reader's handle, no cooldown, and a few names that somebody released. */
async function put(world: World, changed: number | null = null) {
  const { db, ids } = world;
  const all = Object.values(ids);
  await db.query(`delete from security_event where "userId" = any($1)`, [all]);
  await db.query(`delete from handle_change where "userId" = any($1)`, [all]);
  for (const who of Object.keys(ids) as (keyof World["ids"])[])
    await db.query(
      `update "user" set handle = $2, "handleChangedAt" = $3 where id = $1`,
      [ids[who], own(world, who), changed === null ? null : ago(changed)],
    );
  await insert(db, "handle_change", [
    change(at(world, "recent"), ids.other, tag(world, "frozen"), 3),
    change(at(world, "old"), ids.other, tag(world, "thawed"), 40),
    change(at(world, "mine"), ids.member, tag(world, "back"), 5),
    change(at(world, "twice-a"), ids.member, tag(world, "back"), 9),
    change(at(world, "second"), ids.member, tag(world, "older"), 12),
    change(at(world, "third"), ids.member, tag(world, "third"), 13),
    change(at(world, "fourth"), ids.member, tag(world, "fourth"), 14),
    change(at(world, "long"), ids.member, tag(world, "gone"), 31),
  ]);
}

const seeded = (world: World) => [
  `/api/handles/history?handle=${own(world, "member").toUpperCase()}`,
  `/api/handles/history?userId=${world.ids.member}`,
  `/api/handles/history?userId=${at(world, "deleted")}`,
  "/api/handles/history?handle=nobody_at_all",
  "/api/handles/history",
  "/api/handles/history?handle=",
  `/api/handles/history?handle=${"a".repeat(31)}`,
  `/api/handles/history?userId=${"a".repeat(65)}`,
];

const handleRows = ({ ids }: World) => [
  {
    text: `select id, handle, "handleChangedAt" is null as never from "user" where id = any($1) order by id`,
    values: [Object.values(ids)],
  },
  {
    text: `select "userId", "oldHandle", "newHandle" from handle_change where "userId" = any($1)
      order by "userId", "oldHandle", "newHandle"`,
    values: [Object.values(ids)],
  },
  { text: `select * from handle_events($1)`, values: [Object.values(ids)] },
];

export const handles: Domain = {
  name: "handles",
  async seed(world) {
    const { db, ids } = world;
    // Both servers write these after they have answered. A statement inside a function sees what was written while
    // it waited.
    await db.query(`create or replace function handle_events(who text[]) returns table (j text)
      language plpgsql volatile as $$ begin perform pg_sleep(0.15);
      return query select concat_ws('|', "userId", kind, device, "ipHash", detail::text) from security_event
        where "userId" = any(who) order by 1; end $$`);
    await db.query(`create or replace function handle_notices() returns table (j text)
      language plpgsql volatile as $$ begin perform pg_sleep(0.15);
      return query select concat_ws('|', "userId", type::text, "entityId", preview, "previewKey", link)
        from notification where "entityType" = 'admin-review' order by 1; end $$`);
    await put(world);
    await insert(db, "user", [
      {
        id: at(world, "deleted"),
        name: "Deleted",
        email: `${at(world, "deleted")}@test.invalid`,
        emailVerified: false,
        banReason: "account_deleted",
        handle: tag(world, "dead"),
        createdAt: ago(90),
        updatedAt: ago(1),
      },
    ]);
    await insert(db, "handle_change", [
      change(at(world, "dead"), at(world, "deleted"), tag(world, "was"), 2),
    ]);
    await insert(db, "profile_link", [
      {
        id: at(world, "l1"),
        userId: ids.member,
        url: "https://a.example",
        host: "a.example",
        position: 0,
        verifiedAt: ago(1),
        createdAt: ago(2),
      },
      {
        id: at(world, "l2"),
        userId: ids.member,
        url: "https://b.example",
        host: "b.example",
        position: 1,
        createdAt: ago(2),
      },
      {
        id: at(world, "l3"),
        userId: ids.other,
        url: "https://a.example/me",
        host: "a.example",
        position: 0,
        createdAt: ago(2),
      },
      {
        id: at(world, "l4"),
        userId: ids.other,
        url: "mailto:x",
        host: null,
        position: 1,
        createdAt: ago(2),
      },
    ]);
    const report = (
      name: string,
      entityType: string,
      entityId: string,
      details: string | null,
    ) => ({
      id: at(world, name),
      reporterId: ids.admin,
      reason: "OTHER",
      entityType,
      entityId,
      details,
    });
    await insert(db, "content_report", [
      report(
        "full",
        "impersonation",
        ids.member,
        `[impersonating] @someone (id: ${ids.other})\n\n they "copied" me é \n`,
      ),
      report(
        "banned",
        "impersonation",
        ids.other,
        `[impersonating] (id: ${ids.member})`,
      ),
      report("free", "impersonation", ids.member, "free words"),
      report("none", "impersonation", "nobody", null),
      report("user", "user", ids.member, "x"),
    ]);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/handles/change",
      paths: ["/api/handles/change"],
      before: (world) => put(world),
    },
    {
      endpoint: "GET /api/handles/history",
      paths: seeded,
      before: (world) => put(world),
    },
    {
      endpoint: "GET /api/handles/impersonation",
      before: (world) => put(world),
      paths: (world) => [
        ...["full", "banned", "free", "none", "user", "missing"].map(
          (name) => `/api/handles/impersonation?reportId=${at(world, name)}`,
        ),
        "/api/handles/impersonation",
        `/api/handles/impersonation?reportId=${"a".repeat(65)}`,
      ],
    },
    {
      endpoint: "POST /api/handles/change",
      paths: ["/api/handles/change"],
      before: (world) => put(world),
      // The time left of a released name is counted from the clock.
      unstable: ["retryAfterMs"],
      bodies: (world) => [
        ...["new_one", "frozen", "thawed", "back"].map((name) => ({
          handle: tag(world, name),
        })),
        { handle: ` ${tag(world, "New_Case").toUpperCase()} ` },
        { handle: own(world, "member") },
        { handle: own(world, "other") },
        { handle: "admin" },
        { handle: "ab" },
        { handle: "1abc" },
        { handle: "a".repeat(21) },
        { handle: "has space" },
        { handle: 5 },
        {},
        [],
        "{",
      ],
      rows: handleRows,
    },
    {
      endpoint: "POST /api/handles/change",
      paths: ["/api/handles/change"],
      // Only these two changed lately: the check of the limit asks as `other`, whose own 429 would be taken for it.
      async before(world) {
        await put(world);
        await world.db.query(
          `update "user" set "handleChangedAt" = $2 where id = any($1)`,
          [[world.ids.member, world.ids.admin], ago(3)],
        );
      },
      readers: ["member", "admin"],
      bodies: (world) => [{ handle: tag(world, "new_one") }],
      // The time left is counted from the clock.
      unstable: ["retryAfterMs"],
      rows: handleRows,
    },
    {
      endpoint: "POST /api/handles/impersonation",
      paths: ["/api/handles/impersonation"],
      async before(world) {
        const all = Object.values(world.ids);
        await world.db.query(
          `delete from content_report where "reporterId" = any($1) and id not like $2`,
          [all, `${world.ids.member}-handle-%`],
        );
        await world.db.query(
          `delete from notification where "entityType" = 'admin-review'`,
        );
        await put(world);
      },
      bodies: (world) => [
        {
          accusedUserId: world.ids.other,
          impersonatedHandle: `@${own(world, "member").toUpperCase()}`,
          note: ' they "copied" me 🎈 ',
        },
        {
          accusedUserId: world.ids.other,
          impersonatedUserId: world.ids.member,
        },
        {
          accusedUserId: world.ids.member,
          impersonatedUserId: world.ids.other,
        },
        {
          accusedUserId: world.ids.other,
          impersonatedUserId: world.ids.other,
        },
        { accusedUserId: "nobody", impersonatedUserId: world.ids.member },
        { accusedUserId: world.ids.other, impersonatedHandle: "nobody_here" },
        {
          accusedUserId: world.ids.other,
          impersonatedUserId: world.ids.member,
          impersonatedHandle: "x",
        },
        { accusedUserId: world.ids.other },
        {
          accusedUserId: world.ids.other,
          impersonatedUserId: world.ids.member,
          note: "n".repeat(701),
        },
        { impersonatedHandle: "x" },
        "[]",
      ],
      // A new report's id is made by the server.
      unstable: ["reportId"],
      rows: (world) => [
        {
          text: `select "reporterId", "entityType", "entityId", reason, details, "targetUserId", status
            from content_report where "reporterId" = any($1) order by "reporterId", "entityId", details`,
          values: [Object.values(world.ids)],
        },
        { text: `select * from handle_notices()` },
      ],
    },
  ],
};
