/** Moderator notes, the audit log, the deletions queue and community oversight. A member who is no admin is refused. */
import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const id = ({ ids }: World, name: string | number) =>
  `${ids.member}-rec-${name}`;
const day = (n: number) => new Date(Date.UTC(2026, 1, n)).toISOString();
const short = ({ ids }: World) => ids.member.slice(-8).toLowerCase();

const audit = ({ ids }: World) => ({
  text: `select "adminId", action, "targetType", "targetId", detail from admin_audit_log
    where "adminId" = $1 and (action like 'user.note.%' or action like 'community.%')
    order by action, "targetId", detail`,
  values: [ids.admin],
});

/** An hour before the tests, one moment for both servers. */
const RECENT = new Date(Date.now() - 3_600_000).toISOString();

/** The notes a write may change, as they were. */
async function notes(world: World) {
  const { db, ids } = world;
  await db.query('delete from moderator_note where "subjectId" = $1', [
    id(world, "subject"),
  ]);
  await db.query(
    `delete from admin_audit_log where "adminId" = $1 and action like 'user.note.%'`,
    [ids.admin],
  );
  const note = (name: string, more: Record<string, unknown> = {}) => ({
    id: id(world, `w-${name}`),
    subjectId: id(world, "subject"),
    authorId: ids.admin,
    body: `Note ${name} é`,
    createdAt: RECENT,
    updatedAt: day(1),
    ...more,
  });
  await insert(db, "moderator_note", [
    note("mine"),
    note("old", { createdAt: day(1) }),
    note("theirs", { authorId: ids.other }),
    note("edited", {
      editedFrom: Array.from({ length: 20 }, (_, n) => `v${n}`),
    }),
    note("gone", { deletedAt: day(3), deletedById: ids.admin }),
    note("pin1", { pinned: true }),
    note("pin2", { pinned: true }),
    note("pin3", { pinned: true }),
  ]);
}

const noteRows = (world: World) => [
  {
    text: `select "authorId", body, "editedFrom", pinned, "deletedAt" is null as live, "deletedById",
      "reportId", "strikeId" from moderator_note where "subjectId" = $1 order by body, "authorId", pinned`,
    values: [id(world, "subject")],
  },
  audit(world),
];

const noteAt = (world: World, note: string, subject = id(world, "subject")) =>
  `/api/admin/users/${subject}/notes/${id(world, `w-${note}`)}`;

const NAMES = ["mine", "old", "theirs", "edited", "gone", "pin1", "nothing"];

async function communities(world: World) {
  const { db, ids } = world;
  await db.query(
    `update community set "delistedAt" = $2, "delistedReason" = 'spam é', "delistedById" = $3 where id = $1`,
    [id(world, "c0"), day(4), ids.admin],
  );
  await db.query(
    `delete from admin_audit_log where "adminId" = $1 and action like 'community.%'`,
    [ids.admin],
  );
}

const get = (endpoint: string, paths: Case["paths"]): Case => ({
  endpoint,
  paths,
});

export const adminRecords: Domain = {
  name: "admin-records",
  async seed(world) {
    const { db, ids } = world;
    const { member, other, admin } = ids;
    const subject = id(world, "subject");
    const user = (name: string, more: Record<string, unknown> = {}) => ({
      id: id(world, name),
      name: `Rec ${name}`,
      email: `${id(world, name)}@example.test`,
      handle: `${name}${short(world)}`.slice(0, 20),
      updatedAt: day(1),
      ...more,
    });
    const ago = (hours: number) =>
      new Date(Date.now() - hours * 3_600_000).toISOString();
    await insert(db, "user", [
      user("subject"),
      user("erased", { banReason: "account_deleted" }),
      user("many"),
      // Waiting, and overdue with and without an attempt.
      user("wait1", { deletionScheduledAt: "2099-01-01T00:00:00Z" }),
      user("wait2", { deletionScheduledAt: ago(2) }),
      user("over1", { deletionScheduledAt: ago(50) }),
      user("over2", { deletionScheduledAt: ago(80), banReason: "other" }),
      user("over3", { deletionScheduledAt: ago(90) }),
      user("tomb", {
        deletionScheduledAt: ago(90),
        banReason: "account_deleted",
      }),
    ]);
    await insert(db, "deletion_hold", [
      {
        userId: id(world, "wait1"),
        billingSyncedAt: day(2),
        subscriptionIds: ["a"],
        keyIds: ["k", "l"],
        createdAt: day(1),
      },
      {
        userId: id(world, "wait2"),
        billingSyncedAt: day(2),
        createdAt: day(1),
      },
      { userId: id(world, "over1"), webhookIds: ["w"], createdAt: day(1) },
    ]);
    const attempt = (
      who: string,
      hours: number,
      more: Record<string, unknown>,
    ) => ({
      userId: id(world, who),
      trigger: "sweep",
      startedAt: ago(hours),
      ...more,
    });
    await db.query(
      'delete from account_erasure_attempt where "userId" like $1',
      [`${member}%`],
    );
    for (const row of [
      attempt("over1", 30, {
        finishedAt: ago(30),
        ok: false,
        errorName: "P2002",
      }),
      attempt("over1", 20, {
        finishedAt: ago(20),
        ok: false,
        errorName: "TypeError",
      }),
      attempt("over2", 0.1, {}),
      attempt("wait2", 40, { finishedAt: ago(40), ok: true }),
      attempt("wait2", 41, { finishedAt: ago(41), ok: true }),
      attempt("wait2", 2000, { finishedAt: ago(2000), ok: true }),
    ])
      await insert(db, "account_erasure_attempt", [
        { id: String(Math.floor(Math.random() * 1e12)), ...row },
      ]);

    await insert(db, "content_report", [
      {
        id: id(world, "report"),
        reporterId: other,
        reason: "HATE",
        entityType: "user",
        entityId: subject,
        targetUserId: subject,
        createdAt: day(2),
      },
    ]);
    await insert(db, "user_strike", [
      {
        id: id(world, "strike"),
        userId: subject,
        adminId: admin,
        reason: "Rude",
        createdAt: day(2),
      },
    ]);
    await insert(db, "moderator_note", [
      ...[
        ["a", { pinned: true }],
        ["b", { reportId: id(world, "report"), authorId: other }],
        ["c", { strikeId: id(world, "strike") }],
        ["d", { deletedAt: day(5), deletedById: other, editedFrom: ["x"] }],
        ["e", { editedFrom: ["before % _"], authorId: null, reportId: "gone" }],
      ].map(([name, more], n) => ({
        id: id(world, `r-${name as string}`),
        subjectId: subject,
        authorId: admin,
        body: `Read ${name as string} 100% "é"`,
        createdAt: day(10 + n),
        updatedAt: day(20),
        ...(more as Record<string, unknown>),
      })),
    ]);
    // More than a page.
    await insert(
      db,
      "moderator_note",
      Array.from({ length: 55 }, (_, n) => ({
        id: id(world, `m-${String(n).padStart(2, "0")}`),
        subjectId: id(world, "many"),
        authorId: admin,
        body: `n${n}`,
        createdAt: day(1 + Math.floor(n / 3)),
        updatedAt: day(1),
      })),
    );

    // The audit log: by this admin and another, two at one moment, a cell that a spreadsheet would run.
    await insert(
      db,
      "admin_audit_log",
      Array.from({ length: 12 }, (_, n) => ({
        id: id(world, `log${String(n).padStart(2, "0")}`),
        adminId: n % 3 ? admin : other,
        action: ["user.ban", "user.unban", "=cmd", "blog.publish", "user_x"][
          n % 5
        ],
        targetType: n % 4 ? "user" : null,
        targetId: n % 2 ? id(world, "t") : null,
        detail: [null, 'with "quotes", and\nbreaks', "@at", "-1", "plain é"][
          n % 5
        ],
        createdAt: new Date(
          Date.UTC(2031, 0, 1 + Math.floor(n / 2)),
        ).toISOString(),
      })),
    );

    // Communities: out of discovery, quiet, busy, growing.
    await insert(
      db,
      "community",
      [0, 1, 2, 3].map((n) => ({
        id: id(world, `c${n}`),
        slug: `rec-${n}-${short(world)}`,
        name: `Rec${short(world)} ${n}%`,
        createdById: member,
        isPrivate: n === 1,
        memberCount: [900000, 900000, 800000, 700000][n],
        createdAt: day(1),
      })),
    );
    await insert(
      db,
      "community_member",
      (
        [
          [member, "ADMIN", 1],
          [other, "MOD", 3],
          [admin, "MOD", 2],
        ] as const
      ).map(([userId, role, when]) => ({
        id: id(world, `cm-${role}-${when}`),
        communityId: id(world, "c0"),
        userId,
        role,
        joinedAt: day(when),
      })),
    );
    await insert(
      db,
      "community_mod_action",
      (
        [
          [member, ago(5), "post.remove"],
          [other, ago(24 * 40), "member.ban"],
          [null, ago(1), "auto"],
        ] as const
      ).map(([actorId, createdAt, action], n) => ({
        id: String(9_000_000_000 + n + Math.floor(Math.random() * 1e11)),
        communityId: id(world, "c0"),
        actorId,
        action,
        reason: n ? null : "why é",
        createdAt,
      })),
    );
    await insert(
      db,
      "rmheet",
      [0, 1].map((n) => ({
        id: id(world, `post${n}`),
        userId: member,
        content: "c",
        communityId: id(world, n ? "c2" : "c0"),
        createdAt: ago(5),
        updatedAt: ago(5),
      })),
    );
    await insert(
      db,
      "content_report",
      [0, 1, 2].map((n) => ({
        id: id(world, `creport${n}`),
        reporterId: other,
        reason: "SPAM",
        entityType: "rmhark",
        entityId: id(world, `post${n === 2 ? 1 : 0}`),
        status: n === 1 ? "REVIEWING" : "PENDING",
        createdAt: day(n + 1),
      })),
    );
    await insert(
      db,
      "community_member_event",
      Array.from({ length: 80 }, (_, n) => ({
        id: String(8_000_000_000 + n + Math.floor(Math.random() * 1e11)),
        communityId: id(world, "c3"),
        userId: member,
        kind: "join",
        createdAt: ago(n < 60 ? 10 : 24 * 10),
      })),
    );
    return {};
  },
  cases: [
    get("GET /api/admin/users/$id/notes", (world) => {
      const at = (who: string, query = "") =>
        `/api/admin/users/${id(world, who)}/notes${query}`;
      return [
        at("subject"),
        at("subject", "?q=100%25"),
        at("subject", "?q=%25+_"),
        at("subject", "?q=READ+B"),
        at("subject", "?q=+++"),
        at("subject", `?q=${"x".repeat(101)}`),
        at("subject", `?cursor=${id(world, "r-c")}`),
        at("subject", `?cursor=${id(world, "r-a")}`),
        at("subject", "?cursor=nothing"),
        at("subject", "?cursor="),
        at("many"),
        at("many", `?cursor=${id(world, "m-10")}`),
        at("many", `?cursor=${id(world, "r-a")}`),
        at("erased"),
        "/api/admin/users/nobody-has-this/notes",
      ];
    }),
    {
      endpoint: "POST /api/admin/users/$id/notes",
      paths: (world) =>
        ["subject", "erased", "nothing"].map(
          (who) => `/api/admin/users/${id(world, who)}/notes`,
        ),
      bodies: (world) => [
        { body: "  Added é 👍 " },
        { body: "with report", reportId: id(world, "report") },
        { body: "with strike", strikeId: id(world, "strike") },
        { body: "wrong report", reportId: id(world, "creport0") },
        { body: "wrong strike", strikeId: "nothing" },
        { body: "   " },
        { body: "x".repeat(2001) },
        { body: "n", reportId: "" },
        { body: "n", reportId: null },
        {},
      ],
      before: notes,
      rows: noteRows,
      // A day after the moment each server made the note at.
      unstable: ["editableUntil"],
    },
    {
      endpoint: "PATCH /api/admin/users/$id/notes/$noteId",
      paths: (world) => [
        ...NAMES.map((name) => noteAt(world, name)),
        noteAt(world, "mine", id(world, "many")),
      ],
      bodies: (world) => [
        { body: " Changed é " },
        { body: "Note mine é" },
        { pinned: true },
        { pinned: false },
        { body: "both", pinned: true },
        { body: "" },
        { pinned: "yes" },
        {},
      ],
      before: notes,
      rows: noteRows,
    },
    {
      endpoint: "DELETE /api/admin/users/$id/notes/$noteId",
      paths: (world) => [
        ...NAMES.map((name) => noteAt(world, name)),
        noteAt(world, "mine", id(world, "many")),
      ],
      before: notes,
      rows: noteRows,
    },
    get("GET /api/admin/audit-log", (world) =>
      [
        "",
        "?limit=3",
        `?limit=3&cursor=${id(world, "log07")}`,
        `?cursor=${id(world, "log00")}`,
        "?cursor=nothing",
        "?limit=0",
        "?limit=1000",
        "?limit=x",
        "?action=user.",
        "?action=user_",
        "?action=+++",
        "?targetType=user&limit=5",
        `?targetId=${id(world, "t")}`,
        "?from=2031-01-02&to=2031-01-03",
        "?from=2031-02-30",
        "?from=2031-13-01&limit=4",
        "?to=2031-1-1&limit=4",
        "?format=csv&from=2031-01-01",
        "?format=csv&action=nothing",
        `?format=csv&cursor=${id(world, "log07")}&from=2031-01-04`,
        "?format=json&limit=2",
      ].map((query) => `/api/admin/audit-log${query}`),
    ),
    get("GET /api/admin/deletions", ["/api/admin/deletions"]),
    get("GET /api/admin/communities", (world) =>
      [
        "",
        "?filter=all",
        "?filter=reports",
        "?filter=quiet",
        "?filter=growing",
        "?filter=delisted",
        "?filter=nothing",
        `?q=+rec${short(world)}+`,
        "?q=%25",
        `?q=rec-2-${short(world)}`,
        `?q=${"x".repeat(61)}`,
        `?cursor=900000:${id(world, "c1")}`,
        `?cursor=800000:${id(world, "c2")}&q=rec${short(world)}`,
        "?cursor=nonsense",
        "?cursor=:x",
        "?cursor=-1:x",
        "?cursor=1.5:x",
        `?cursor=${"x".repeat(101)}`,
      ].map((query) => `/api/admin/communities${query}`),
    ),
    get("GET /api/admin/communities/$slug", (world) => [
      `/api/admin/communities/rec-0-${short(world)}`,
      `/api/admin/communities/rec-3-${short(world)}`,
      "/api/admin/communities/nothing-here",
    ]),
    {
      endpoint: "POST /api/admin/communities/$slug/relist",
      paths: (world) => [
        `/api/admin/communities/rec-0-${short(world)}/relist`,
        `/api/admin/communities/rec-1-${short(world)}/relist`,
        "/api/admin/communities/nothing-here/relist",
      ],
      before: communities,
      rows: (world) => [
        {
          text: `select "delistedAt", "delistedReason", "delistedById" from community where id in ($1, $2) order by id`,
          values: [id(world, "c0"), id(world, "c1")],
        },
        audit(world),
      ],
    },
  ],
};
