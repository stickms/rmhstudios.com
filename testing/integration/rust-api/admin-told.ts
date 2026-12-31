/** What the desk decides and tells a member: appeals, emoji packs, feedback, keys, communities, puzzle reports. */
import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const id = ({ ids }: World, name: string | number) =>
  `${ids.member}-td-${name}`.slice(-38);
const short = ({ ids }: World) => ids.member.slice(-6).toLowerCase();
const at = (n: number) => new Date(Date.UTC(2026, 0, n)).toISOString();
const today = () =>
  new Intl.DateTimeFormat("en-CA", { timeZone: "America/New_York" }).format(
    new Date(),
  );

const ACTIONS = "^(appeal|emoji-pack|feedback|api_key|community|daily-puzzle)";
const forget = async ({ db, ids }: World) => {
  await db.query(
    'delete from admin_audit_log where "adminId" = $1 and action ~ $2 and "createdAt" > \'2026-06-01\'',
    [ids.admin, ACTIONS],
  );
  await db.query('delete from notification where "userId" = any($1)', [
    Object.values(ids),
  ]);
};
const told = (world: World) => [
  {
    text: `select "userId", "actorId", type, "entityType", "entityId", preview, "previewKey", "previewParams", link
      from notification where "userId" = any($1) order by "userId", "entityType", "entityId", preview`,
    values: [Object.values(world.ids)],
  },
  {
    text: `select action, "targetType", "targetId", detail from admin_audit_log where "adminId" = $1
      and action ~ $2 and "createdAt" > '2026-06-01' order by action, detail`,
    values: [world.ids.admin, ACTIONS],
  },
];

async function appeals(world: World) {
  const { db, ids } = world;
  await db.query("delete from user_strike where id like $1", [
    `%${id(world, "")}%`,
  ]);
  await db.query('delete from user_strike where "userId" = $1', [ids.other]);
  await db.query(
    `update "user" set "bannedUntil" = '2099-01-01', "banReason" = 'Reached 3 strikes' where id = $1`,
    [ids.other],
  );
  await insert(
    db,
    "user_strike",
    ["PENDING", "NONE", "NONE", "UPHELD"].map((appealStatus, n) => ({
      id: id(world, `strike${n}`),
      userId: ids.other,
      adminId: ids.admin,
      reason: `Strike ${n}`,
      appealStatus,
      expiresAt: n === 3 ? at(2) : null,
      createdAt: at(1),
    })),
  );
  await forget(world);
}

/** The other reader is banned only for these cases. */
const unban = (world: World) =>
  world.db.query(
    `update "user" set "bannedUntil" = null, "banReason" = null where id = $1`,
    [world.ids.other],
  );

const appealRows = (world: World) => [
  {
    text: `select id, "appealStatus", "appealNote", "appealAdminId" from user_strike where "userId" = $1 order by id`,
    values: [world.ids.other],
  },
  {
    text: `select "bannedUntil" is null, "banReason" from "user" where id = $1`,
    values: [world.ids.other],
  },
  ...told(world),
];

async function packs(world: World) {
  const { db, ids } = world;
  await db.query("delete from emoji_pack where slug like 'told-%'");
  await insert(
    db,
    "emoji_pack",
    ["PENDING", "APPROVED", "REMOVED"].map((status, n) => ({
      id: id(world, `pack${n}`),
      ownerId: ids.other,
      slug: `told-${n}-${short(world)}`,
      name: `Pack "${n}" é`,
      status,
      itemCount: n === 2 ? 0 : 2,
      createdAt: at(1),
      updatedAt: at(2),
    })),
  );
  await forget(world);
}

const packRows = (world: World) => [
  {
    text: "select slug, status from emoji_pack where slug like 'told-%' order by slug",
  },
  ...told(world),
];

async function feedback(world: World) {
  const { db, ids } = world;
  await db.query("delete from feedback where id like 'told-%'");
  await insert(db, "feedback", [
    {
      id: `told-new-${short(world)}`,
      userId: ids.member,
      category: "bug",
      message: "It broke é",
      context: {
        path: "/a?b=1",
        errors: [
          "from a.b@c.de, GET https://h.io/p?q=1#f key abcdefghijklmnopqrstuvwx",
          "x@y",
        ],
      },
      status: "new",
      createdAt: at(1),
      updatedAt: at(1),
    },
    {
      id: `told-done-${short(world)}`,
      userId: ids.other,
      category: "feature",
      message: "Please",
      status: "closed",
      outcome: "answered",
      reply: "Done",
      repliedAt: at(2),
      replyNotifiedAt: at(2),
      createdAt: at(1),
      updatedAt: at(2),
    },
  ]);
  await forget(world);
}

const feedbackRows = (world: World) => [
  {
    text: `select id, status, outcome, "adminNote", reply, "handledById", "replyNotifiedAt" is null
      from feedback where id like 'told-%' order by id`,
  },
  ...told(world),
];

async function keys(world: World) {
  const { db, ids } = world;
  await db.query("delete from developer_api_key where id like 'told-%'");
  await insert(
    db,
    "developer_api_key",
    ["plain", "held", "revoked"].map((name, n) => ({
      id: `told-${name}-${short(world)}`,
      userId: ids.other,
      name: `Key ${name}`,
      prefix: "rmh_",
      lastFour: n ? "abcd" : null,
      hashedKey: `told-${short(world)}-${n}`,
      scopes: ["read"],
      allowedCidrs: [],
      createdAt: at(1),
      suspendedAt: n === 1 ? at(2) : null,
      suspendReason: n === 1 ? "a reason" : null,
      revokedAt: n === 2 ? at(2) : null,
    })),
  );
  await forget(world);
}

const keyRows = (world: World) => [
  {
    text: `select id, "suspendedAt" is null, "suspendReason", "adminRateLimitPerMinute" from developer_api_key
      where id like 'told-%' order by id`,
  },
  ...told(world),
];

async function communities(world: World) {
  const { db, ids } = world;
  await db.query("delete from community where slug like 'told-%'");
  await db.query(
    `update "user" set "bannedUntil" = '2099-01-01', "banReason" = 'x' where id = $1`,
    [ids.banned],
  );
  await insert(
    db,
    "community",
    (
      [
        ["gone", ids.banned, null],
        ["here", ids.member, null],
        ["out", ids.member, at(2)],
      ] as const
    ).map(([name, createdById, delistedAt]) => ({
      id: id(world, name),
      slug: `told-${name}-${short(world)}`,
      name: `Told ${name} é`,
      createdById,
      delistedAt,
      createdAt: at(1),
    })),
  );
  await insert(
    db,
    "community_member",
    ["gone", "here"].flatMap((name) =>
      (
        [
          [name === "gone" ? ids.banned : ids.member, "ADMIN"],
          [ids.other, "MOD"],
          [ids.admin, "MEMBER"],
        ] as const
      ).map(([userId, role], n) => ({
        id: id(world, `${name}-m${n}`),
        communityId: id(world, name),
        userId,
        role,
        joinedAt: at(1),
      })),
    ),
  );
  await forget(world);
}

const communityRows = (world: World) => [
  {
    text: `select slug, "createdById", "delistedReason", "delistedById" from community where slug like 'told-%' order by slug`,
  },
  {
    text: `select m."communityId", m."userId", m.role from community_member m join community c on c.id = m."communityId"
      where c.slug like 'told-%' order by 1, 2`,
  },
  {
    text: `select a."communityId", a."actorId", a.action, a."targetUserId", a.detail from community_mod_action a
      join community c on c.id = a."communityId" where c.slug like 'told-%' order by 1, 3`,
  },
  ...told(world),
];

async function reports(world: World) {
  const { db, ids } = world;
  await db.query("delete from daily_puzzle_report where id like $1", [
    `%-td-%`,
  ]);
  await db.query(
    `delete from daily_puzzle_report where "gameMode" = 'outcast' and "dateKey" = $1`,
    [today()],
  );
  await insert(
    db,
    "daily_puzzle_report",
    [ids.member, ids.other].map((userId, n) => ({
      id: id(world, `rep${n}`),
      userId,
      gameMode: "outcast",
      dateKey: today(),
      kind: "unclear",
      createdAt: at(1 + n),
      updatedAt: at(1 + n),
    })),
  );
  await forget(world);
}

const reportRows = (world: World) => [
  {
    text: `select id, "reviewOutcome", "reviewNote", "reviewedAt" is null from daily_puzzle_report
      where "gameMode" = 'outcast' and "dateKey" = $1 order by id`,
    values: [today()],
  },
  ...told(world),
];

export const adminTold: Domain = {
  name: "adminTold",
  cases: [
    {
      endpoint: "POST /api/admin/appeals/$id",
      paths: (w) => [
        `/api/admin/appeals/${id(w, "strike0")}`,
        `/api/admin/appeals/${id(w, "strike3")}`,
        "/api/admin/appeals/none",
      ],
      before: appeals,
      bodies: [
        { action: "overturn", note: "  sorry " },
        { action: "overturn" },
        { action: "uphold", note: "" },
        { action: "no" },
        "",
      ],
      rows: appealRows,
    },
    {
      endpoint: "POST /api/admin/emoji-packs/$id",
      paths: (w) => [
        `/api/admin/emoji-packs/${id(w, "pack0")}`,
        `/api/admin/emoji-packs/told-1-${short(w)}`,
        `/api/admin/emoji-packs/${id(w, "pack2")}`,
        "/api/admin/emoji-packs/none",
      ],
      before: packs,
      bodies: [
        { action: "approve" },
        { action: "approve", version: at(2) },
        { action: "approve", version: at(3) },
        { action: "remove", reason: " no " },
        { action: "remove", reason: "" },
        { action: "keep" },
      ],
      rows: packRows,
    },
    {
      endpoint: "PATCH /api/admin/feedback/$id",
      paths: (w) => [
        `/api/admin/feedback/told-new-${short(w)}`,
        `/api/admin/feedback/told-done-${short(w)}`,
        "/api/admin/feedback/none",
        "/api/admin/feedback/a%20b",
      ],
      before: feedback,
      bodies: [
        { status: "in_progress", adminNote: "look é" },
        { status: "closed", outcome: "fixed", reply: " Fixed " },
        { reply: "Done" },
        { adminNote: "" },
        { status: "closed" },
        { status: "new", outcome: "fixed" },
        {},
      ],
      rows: feedbackRows,
      unstable: ["repliedAt", "replyNotifiedAt"],
    },
    {
      endpoint: "PATCH /api/admin/api-keys/$id",
      paths: (w) => [
        `/api/admin/api-keys/told-plain-${short(w)}`,
        `/api/admin/api-keys/told-held-${short(w)}`,
        `/api/admin/api-keys/told-revoked-${short(w)}`,
        "/api/admin/api-keys/none",
      ],
      before: keys,
      bodies: [
        { suspend: { reason: " too many requests é " } },
        { suspend: null },
        { adminRateLimitPerMinute: 5 },
        { suspend: { reason: "Account deletion requested" } },
        { suspend: { reason: "short" } },
        { adminRateLimitPerMinute: 0 },
        {},
      ],
      rows: keyRows,
      unstable: ["suspendedAt"],
    },
    {
      endpoint: "POST /api/admin/communities/$slug/delist",
      paths: (w) => [
        `/api/admin/communities/told-here-${short(w)}/delist`,
        `/api/admin/communities/told-out-${short(w)}/delist`,
        "/api/admin/communities/none/delist",
      ],
      before: communities,
      bodies: [{ reason: " spam é " }, { reason: "spam" }, { reason: "spams" }, {}],
      rows: communityRows,
      unstable: ["delistedAt"],
    },
    {
      endpoint: "PUT /api/admin/communities/$slug/owner",
      paths: (w) => [
        `/api/admin/communities/told-gone-${short(w)}/owner`,
        `/api/admin/communities/told-here-${short(w)}/owner`,
        "/api/admin/communities/none/owner",
      ],
      before: communities,
      bodies: (w) => [
        { userId: w.ids.other },
        { userId: w.ids.admin },
        { userId: w.ids.banned },
        { userId: "nobody" },
        { userId: "" },
      ],
      rows: communityRows,
    },
    {
      endpoint: "POST /api/admin/daily-puzzles/review",
      paths: ["/api/admin/daily-puzzles/review"],
      before: async (world) => {
        await unban(world);
        await reports(world);
      },
      bodies: () => [
        {
          gameMode: "outcast",
          dateKey: today(),
          outcome: "fault",
          note: " yes é ",
        },
        { gameMode: "outcast", dateKey: today(), outcome: "stands" },
        { gameMode: "outcast", dateKey: "2020-01-01", outcome: "stands" },
        { gameMode: "outcast", dateKey: "2026-02-30", outcome: "stands" },
        { gameMode: "other", dateKey: today(), outcome: "stands" },
      ],
      rows: reportRows,
    },
  ],
};
