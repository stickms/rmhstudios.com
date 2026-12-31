/** A member's own apps, standing and deletion preview. Whose each is comes from the session. */
import type { Case, Domain, World } from "./cases";
import { insert } from "./insert";

const id = ({ ids }: World, name: string | number) =>
  `${ids.member}-acc-${name}`;
const day = (n: number) => new Date(Date.UTC(2026, 0, n)).toISOString();
const ago = (days: number) =>
  new Date(Date.now() - days * 86_400_000).toISOString();

async function client(world: World, clientId: string) {
  await insert(world.db, "oauth_client", [
    { id: id(world, clientId), clientId, redirectUris: [] },
  ]);
}

/** Two members' sign-ins to two apps. */
async function grants(world: World) {
  const { db, ids } = world;
  await client(world, "industrial-messiah");
  await client(world, "case-other-app");
  for (const who of [ids.member, ids.other, ids.banned]) {
    for (const [clientId, n] of [
      ["industrial-messiah", 2],
      ["case-other-app", 3],
    ] as const) {
      const of = `${who}-${clientId}`;
      const row = {
        clientId,
        userId: who,
        scopes: ["openid"],
        createdAt: day(n),
      };
      await insert(db, "oauth_consent", [
        { ...row, id: `${of}-c`, updatedAt: day(n) },
      ]);
      await insert(db, "oauth_refresh_token", [
        { ...row, id: `${of}-r`, token: `${of}-r`, expiresAt: day(28) },
      ]);
      await insert(db, "oauth_access_token", [
        { ...row, id: `${of}-a`, token: `${of}-a`, expiresAt: day(28) },
      ]);
    }
  }
}

const grantRows = ({ ids }: World) =>
  ["oauth_consent", "oauth_refresh_token", "oauth_access_token"].map(
    (table) => ({
      text: `select "userId", "clientId" from ${table} where "userId" = any($1) order by 1, 2`,
      values: [[ids.member, ids.other, ids.banned]],
    }),
  );

async function strikes(world: World) {
  const { db, ids } = world;
  // Unread again, so that each side marks them.
  await db.query(
    'update user_strike set "acknowledgedAt" = null where id like $1',
    [`${ids.member}-acc-%`],
  );
}

export const account: Domain = {
  name: "account",
  async seed(world) {
    const { db, ids } = world;
    const { member, other, admin } = ids;
    const strike = (name: string, more: Record<string, unknown> = {}) => ({
      id: id(world, name),
      userId: member,
      adminId: admin,
      reason: `Strike ${name} "é"`,
      createdAt: ago(40),
      ...more,
    });
    await insert(db, "user_strike", [
      strike("fresh", {
        createdAt: ago(1),
        entityType: "rmhark",
        entityId: "x",
      }),
      strike("expired", { createdAt: ago(2), expiresAt: ago(1) }),
      strike("over", {
        createdAt: ago(3),
        appealStatus: "OVERTURNED",
        appealText: "no",
        appealedAt: ago(2),
        appealNote: "fine",
        decidedAt: ago(1),
      }),
      strike("old"),
      strike("tie", { createdAt: day(1) }),
      strike("tie2", { createdAt: day(1), expiresAt: "2099-01-01T00:00:00Z" }),
      strike("theirs", { userId: other, createdAt: ago(1) }),
    ]);
    const restriction = (
      name: string,
      more: Record<string, unknown> = {},
    ) => ({
      id: id(world, `r-${name}`),
      userId: member,
      adminId: admin,
      feature: "post",
      reason: `Why ${name}`,
      createdAt: day(5),
      ...more,
    });
    await insert(db, "feature_restriction", [
      restriction("lifted", { createdAt: day(9), liftedAt: day(10) }),
      restriction("over", { createdAt: day(8), expiresAt: day(9) }),
      restriction("live", { createdAt: day(7), feature: "comment" }),
      restriction("gone", { createdAt: day(6), feature: "no-such-feature" }),
      restriction("timed", {
        createdAt: day(5),
        expiresAt: "2099-01-01T00:00:00Z",
      }),
    ]);

    await insert(db, "developer_api_key", [
      ...["live", "revoked", "suspended"].map((name) => ({
        id: id(world, `key-${name}`),
        userId: member,
        name,
        prefix: "rmh_case",
        hashedKey: id(world, `hash-${name}`),
        ...(name === "revoked" ? { revokedAt: day(1) } : {}),
        ...(name === "suspended" ? { suspendedAt: day(1) } : {}),
      })),
    ]);
    await insert(
      db,
      "webhook_endpoint",
      [true, true, false].map((enabled, n) => ({
        id: id(world, `hook-${n}`),
        userId: member,
        url: "https://example.test/h",
        secret: "s",
        enabled,
        updatedAt: day(1),
      })),
    );
    await insert(
      db,
      "scheduled_post",
      [
        { scheduledAt: "2099-01-01T00:00:00Z" },
        { scheduledAt: null },
        { scheduledAt: day(1), publishedId: "p" },
      ].map((post, n) => ({
        id: id(world, `post-${n}`),
        userId: member,
        content: "c",
        updatedAt: day(1),
        ...post,
      })),
    );
    await insert(
      db,
      "Subscription",
      (
        [
          ["a", "active", null, "2099-02-01T00:00:00Z"],
          ["b", "trialing", false, "2099-01-01T00:00:00Z"],
          ["c", "past_due", false, null],
          ["d", "active", true, "2099-01-01T00:00:00Z"],
          ["e", "canceled", false, "2099-01-01T00:00:00Z"],
        ] as const
      ).map(([name, status, cancelAtPeriodEnd, periodEnd]) => ({
        id: id(world, `sub-${name}`),
        plan: `plan-${name}`,
        referenceId: other,
        status,
        cancelAtPeriodEnd,
        periodEnd,
      })),
    );
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/account/apps",
      paths: ["/api/account/apps"],
      before: grants,
    },
    {
      endpoint: "DELETE /api/account/apps/$clientId",
      paths: [
        "/api/account/apps/industrial-messiah",
        "/api/account/apps/case-other-app",
        "/api/account/apps/nothing",
      ],
      before: grants,
      rows: grantRows,
    },
    {
      endpoint: "GET /api/account/standing",
      paths: ["/api/account/standing"],
      before: strikes,
      rows: ({ ids }) => [
        {
          text: `select id, "acknowledgedAt" is null as unread from user_strike where id like $1 order by id`,
          values: [`${ids.member}-acc-%`],
        },
      ],
    },
    {
      endpoint: "GET /api/account/delete/preview",
      paths: ["/api/account/delete/preview"],
    },
  ],
};
