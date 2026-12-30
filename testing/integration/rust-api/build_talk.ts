import type { Domain, World } from "./cases";
import { ago, put } from "./put";

const at = ({ ids }: World, name: string) => `${ids.member}-bt-${name}`;
const slug = (world: World, name: string) => at(world, `slug-${name}`);

const BUILDS = ["open", "theirs", "private", "locked"];

/** The member's and somebody else's builds with comments, reports, votes, a like and a grant, as before a write. */
async function restore(world: World) {
  const { db, ids } = world;
  const mine = `${ids.member}-bt-%`;
  await db.query(`delete from user_build where id like $1`, [mine]);
  await db.query(`delete from admin_audit_log where "targetId" like $1`, [
    mine,
  ]);
  const build = (name: string, userId: string, more = {}) => ({
    id: at(world, name),
    slug: slug(world, name),
    userId,
    title: `Talk ${name}`,
    description: "d",
    featured: name !== "locked",
    publishedAt: ago(3, name.length),
    updatedAt: ago(1),
    ...more,
  });
  await put(world, "user_build", [
    build("open", ids.member, { commentCount: 8, likeCount: 1, price: 5 }),
    build("theirs", ids.other, { commentCount: 1 }),
    build("private", ids.other, { visibility: "PRIVATE" }),
    build("locked", ids.other, { commentsLocked: true }),
  ]);
  const comment = (
    name: string,
    userId: string,
    minutes: number,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(world, name),
    buildId: at(world, "open"),
    userId,
    content: `Said "${name}" é`,
    createdAt: ago(0, minutes),
    updatedAt: ago(0, minutes),
    ...more,
  });
  await put(world, "build_comment", [
    comment("c-new", ids.member, 2),
    comment("c-old", ids.member, 40),
    comment("c-other", ids.other, 41),
    comment("c-hidden", ids.other, 42, { hiddenAt: ago(0) }),
    comment("c-gone", ids.other, 43, { deletedAt: ago(0) }),
    comment("c-gone-replied", ids.other, 44, { deletedAt: ago(0) }),
    comment("c-banned", ids.banned, 45),
    comment("c-theirs", ids.member, 3, { buildId: at(world, "theirs") }),
    ...Array.from({ length: 7 }, (_, n) =>
      comment(`r${n}`, n % 2 ? ids.member : ids.other, 30 - n, {
        parentId: at(world, "c-gone-replied"),
      }),
    ),
  ]);
  await put(
    world,
    "build_screenshot",
    ["open", "private"].flatMap((name) =>
      [1, 0].map((position) => ({
        id: at(world, `${name}-shot${position}`),
        buildId: at(world, name),
        url: `/s/${position}.png`,
        width: 800,
        height: 600,
        description: `Shot ${position} é`,
        position,
      })),
    ),
  );
  await put(world, "build_version", [
    {
      id: at(world, "v1"),
      buildId: at(world, "open"),
      version: "1.0",
      createdAt: ago(2),
    },
    {
      id: at(world, "v2"),
      buildId: at(world, "open"),
      version: "1.1",
      createdAt: ago(1),
    },
  ]);
  const issue = (
    name: string,
    reporterId: string,
    days: number,
    more: Record<string, unknown> = {},
  ) => ({
    id: at(world, name),
    buildId: at(world, "open"),
    reporterId,
    title: `Bug ${name}`,
    body: "It broke",
    platform: "phone",
    createdAt: ago(days),
    updatedAt: ago(days),
    ...more,
  });
  await put(world, "build_issue", [
    issue("i-mine", ids.member, 1, { versionId: at(world, "v1"), steps: "1" }),
    issue("i-other", ids.other, 2, { voteCount: 1 }),
    issue("i-fixed", ids.other, 3, {
      status: "fixed",
      fixedInId: at(world, "v2"),
      voteCount: 4,
    }),
    issue("i-dup", ids.member, 4, {
      status: "duplicate",
      duplicateOfId: at(world, "i-other"),
    }),
    issue("i-hidden", ids.other, 5, { hiddenAt: ago(0) }),
    issue("i-closed", ids.member, 6, { status: "closed" }),
  ]);
  await put(world, "build_issue_vote", [
    { issueId: at(world, "i-other"), userId: ids.member },
  ]);
  await put(world, "build_like", [
    { id: at(world, "like"), buildId: at(world, "open"), userId: ids.other },
  ]);
  await put(world, "build_grant", [
    {
      id: at(world, "grant"),
      userId: ids.member,
      buildId: at(world, "open"),
      versionId: at(world, "v1"),
      capabilities: JSON.stringify(["storage"]),
    },
  ]);
}

const write = {
  before: restore,
  rows: (world: World) => {
    const mine = `${world.ids.member}-bt-%`;
    return [
      {
        text: `select id, "commentsLocked", "commentCount", "likeCount", "updatedAt" from user_build where id like $1 order by id`,
        values: [mine],
      },
      {
        text: `select id, content, "editedAt", "deletedAt", "deletedBy", "hiddenAt", "hiddenById", "updatedAt"
               from build_comment where "buildId" like $1 order by id`,
        values: [mine],
      },
      {
        text: `select id, title, body, steps, "versionId", platform, status, "hiddenAt", "voteCount", "statusChangedAt",
               "updatedAt" from build_issue where "buildId" like $1 order by id`,
        values: [mine],
      },
      {
        text: `select "issueId", "userId" from build_issue_vote where "issueId" like $1 order by 1, 2`,
        values: [mine],
      },
      {
        text: `select "buildId", "userId" from build_like where "buildId" like $1 order by 1, 2`,
        values: [mine],
      },
      {
        text: `select "adminId", action, "targetType", "targetId", detail from admin_audit_log where "targetId" like $1 order by "targetId"`,
        values: [mine],
      },
      {
        text: `select "userId", capabilities, "revokedAt" from build_grant where "buildId" like $1 order by 1`,
        values: [mine],
      },
    ];
  },
};

const builds = (world: World, tail: string) =>
  [...BUILDS, "none"].map(
    (name) => `/api/user-builds/${at(world, name)}${tail}`,
  );

const comments = (world: World, tail = "") =>
  ["c-new", "c-old", "c-other", "c-gone", "c-theirs", "none"].map(
    (name) =>
      `/api/user-builds/${at(world, "open")}/comments/${at(world, name)}${tail}`,
  );

const issues = (world: World, tail = "") => [
  ...["i-mine", "i-other", "i-fixed", "i-hidden", "i-closed", "none"].map(
    (name) =>
      `/api/builds/${at(world, "open")}/issues/${at(world, name)}${tail}`,
  ),
  `/api/builds/${slug(world, "open")}/issues/${at(world, "i-mine")}${tail}`,
  `/api/builds/${at(world, "private")}/issues/${at(world, "i-mine")}${tail}`,
];

export const buildTalk: Domain = {
  name: "build_talk",
  async seed(world) {
    await restore(world);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/user-builds/featured",
      paths: [
        "/api/user-builds/featured",
        "/api/user-builds/featured?limit=1",
        "/api/user-builds/featured?limit=100",
        "/api/user-builds/featured?limit=x",
      ],
    },
    {
      endpoint: "POST /api/user-builds/$id/like",
      ...write,
      paths: (world) => builds(world, "/like"),
    },
    {
      endpoint: "GET /api/user-builds/$id/comments",
      paths: (world) => [
        ...builds(world, "/comments"),
        `/api/user-builds/${at(world, "open")}/comments?limit=2`,
        `/api/user-builds/${at(world, "open")}/comments?cursor=2020-01-01T00:00:00.000Z`,
        `/api/user-builds/${at(world, "open")}/comments?cursor=`,
      ],
    },
    {
      endpoint: "PUT /api/user-builds/$id/comments-lock",
      ...write,
      paths: (world) => builds(world, "/comments-lock"),
      bodies: [{ locked: true }, { locked: false }, { locked: 1 }, {}],
    },
    {
      endpoint: "PATCH /api/user-builds/$id/comments/$commentId",
      ...write,
      paths: (world) => comments(world),
      bodies: [
        { content: " new é " },
        { content: " " },
        { content: "x".repeat(2001) },
        {},
      ],
    },
    {
      endpoint: "DELETE /api/user-builds/$id/comments/$commentId",
      ...write,
      paths: (world) => comments(world),
    },
    {
      endpoint: "POST /api/user-builds/$id/comments/$commentId/hide",
      ...write,
      paths: (world) => comments(world, "/hide"),
      bodies: [{ hidden: true }, { hidden: false }, {}],
    },
    {
      endpoint: "GET /api/user-builds/$id/screenshots",
      paths: (world) => [
        ...builds(world, "/screenshots"),
        `/api/user-builds/${slug(world, "open")}/screenshots`,
      ],
    },
    {
      endpoint: "GET /api/builds/$id/issues",
      paths: (world) => {
        const open = `/api/builds/${at(world, "open")}/issues`;
        return [
          open,
          `/api/builds/${slug(world, "open")}/issues`,
          `/api/builds/${at(world, "private")}/issues`,
          "/api/builds/none/issues",
          `${open}?status=fixed`,
          `${open}?status=all&sort=popular&limit=2`,
          `${open}?limit=2`,
          `${open}?cursor=2020-01-01T00:00:00.000Z~x`,
          `${open}?sort=popular&cursor=1~2999-01-01T00:00:00.000Z~x`,
          `${open}?cursor=nothing`,
          `${open}?cursor=a%20b`,
          `${open}?status=no`,
          `${open}?limit=31`,
        ];
      },
    },
    {
      endpoint: "PATCH /api/builds/$id/issues/$issueId",
      ...write,
      paths: (world) => issues(world),
      bodies: (world) => [
        { title: " New " },
        { steps: " ", platform: "tablet" },
        { body: "B", versionId: at(world, "v2") },
        { versionId: "none" },
        {},
        { other: 1 },
        { platform: "watch" },
      ],
    },
    {
      endpoint: "POST /api/builds/$id/issues/$issueId/close",
      ...write,
      paths: (world) => issues(world, "/close"),
    },
    {
      endpoint: "POST /api/builds/$id/issues/$issueId/hide",
      ...write,
      paths: (world) => issues(world, "/hide"),
      bodies: [{ hidden: true }, { hidden: false }, {}],
    },
    {
      endpoint: "PUT /api/builds/$id/issues/$issueId/vote",
      ...write,
      paths: (world) => issues(world, "/vote"),
      bodies: [{ voted: true }, { voted: false }, { voted: "yes" }],
    },
    {
      endpoint: "DELETE /api/builds/consent",
      ...write,
      paths: ["/api/builds/consent"],
      bodies: (world) => [
        { versionId: at(world, "v1") },
        { versionId: "none" },
        { versionId: "" },
        {},
      ],
    },
  ],
};
