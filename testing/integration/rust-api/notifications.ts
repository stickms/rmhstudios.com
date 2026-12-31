import type { Case, Domain, World } from "./cases";
import { ago, people, put } from "./rows";

const id = ({ ids }: World, name: string | number) => `${ids.member}-n-${name}`;
const KINDS = [
  "LIKE",
  "COMMENT",
  "REPLY",
  "FOLLOW",
  "MENTION",
  "REPOST",
  "SYSTEM",
];

/** Rows of the member and of another that a write may change: put back before each request. */
async function restore(world: World) {
  const { db, ids } = world;
  const at = (name: string | number) => `${ids.member}-w-${name}`;
  await db.query(`delete from notification where id like $1`, [
    `${ids.member}-w-%`,
  ]);
  // "All" marks whatever else there is, which the second server must find as the first did.
  await db.query(
    `update notification set read = true where not read and "userId" = any($1)`,
    [[ids.member, ids.other, ids.banned, ids.admin]],
  );
  await put(
    db,
    "notification",
    [0, 1, 2, 3, 4, 5, 6].map((n) => ({
      id: at(n),
      userId: n === 6 ? ids.other : ids.member,
      actorId: ids.admin,
      type: KINDS[n % 7],
      read: n % 2 === 1,
      createdAt: new Date(Date.UTC(2026, 0, 1, n)),
    })),
  );
}

const WRITTEN = (world: World) => [
  {
    text: `select id, "userId", read, type::text from notification where id like $1 order by id`,
    values: [`${world.ids.member}-w-%`],
  },
];

function writes(): Case[] {
  const at = ({ ids }: World, name: number) => `${ids.member}-w-${name}`;
  const change = (
    endpoint: string,
    paths: Case["paths"],
    bodies?: Case["bodies"],
  ): Case => ({
    endpoint,
    paths,
    bodies,
    before: restore,
    rows: WRITTEN,
  });
  const each = (world: World) =>
    [0, 1, 6, 99].map((n) => `/api/notifications/${at(world, n)}`);
  return [
    change("PATCH /api/notifications/$id", each, [
      { read: true },
      { read: false },
      { read: "yes" },
      {},
      "nonsense",
    ]),
    change("DELETE /api/notifications/$id", each),
    change(
      "POST /api/notifications/dismiss",
      ["/api/notifications/dismiss"],
      (world) => [
        { ids: [at(world, 0), at(world, 1), at(world, 6)] },
        { ids: [at(world, 0), at(world, 0)] },
        { ids: [at(world, 6)] },
        { ids: ["none"] },
        { ids: [] },
        { ids: [""] },
        { ids: ["x".repeat(65)] },
        { ids: Array.from({ length: 101 }, () => "a") },
        { ids: "a" },
        {},
      ],
    ),
    change(
      "POST /api/notifications/read",
      ["/api/notifications/read"],
      (world) => [
        { all: true },
        { all: true, filter: "likes" },
        { all: true, filter: "mentions", ids: [at(world, 0)] },
        { all: false, ids: [at(world, 0), at(world, 2), at(world, 6)] },
        { ids: [at(world, 1), at(world, 0)], read: false },
        { ids: [at(world, 0), at(world, 0)] },
        { ids: [] },
        { ids: Array.from({ length: 201 }, () => "a") },
        { filter: "nothing" },
        { read: "no" },
        {},
        "",
        "nonsense",
        "null",
        "[]",
      ],
    ),
  ];
}

export const notifications: Domain = {
  name: "notifications",
  async seed(world) {
    const { db, ids } = world;
    const { member, other, admin } = ids;
    const at = (name: string | number) => id(world, name);
    await people(db, [
      { id: at("gone"), name: 'Somebody "é"', isVerified: true },
    ]);
    const row = (n: number, more: Record<string, unknown> = {}) => ({
      id: at(n),
      userId: member,
      actorId: [other, admin, at("gone"), null][n % 4],
      type: KINDS[n % 7],
      entityType: n % 5 ? "rmhark" : null,
      entityId: n % 5 ? `post-${n}` : null,
      preview: n % 6 ? `Preview "${n}" 👍 <b>` : null,
      link: n % 3 ? `/post/${n}` : null,
      read: n % 2 === 0,
      // Two at a time are of one moment.
      createdAt: ago(n >> 1, "hour"),
      ...more,
    });
    await put(db, "notification", [
      ...Array.from({ length: 60 }, (_, n) => row(n)),
      row(60, {
        previewKey: "message-request-accepted",
        previewParams: JSON.stringify({ b: 1, a: ["x"], 2: null }),
      }),
      row(61, { userId: other, createdAt: new Date(), read: false }),
      row(62, { userId: other, createdAt: ago(3, "hour"), read: true }),
    ]);
    return {};
  },
  cases: [
    {
      endpoint: "GET /api/notifications",
      paths: (world) => {
        const of = (query: string) => `/api/notifications?${query}`;
        const ids = (...names: (string | number)[]) =>
          names.map((name) => id(world, name)).join();
        return [
          "/api/notifications",
          of("limit=1"),
          of("limit=50"),
          ...[10, 11, 59, 60].map((n) => of(`limit=5&cursor=${id(world, n)}`)),
          // Somebody else's, and none.
          of(`limit=5&cursor=${id(world, 62)}`),
          of("cursor=none"),
          ...["all", "mentions", "follows", "likes", "system"].flatMap(
            (filter) => [
              of(`filter=${filter}&limit=6`),
              of(
                `filter=${filter}&unread=true&limit=6&cursor=${id(world, 21)}`,
              ),
            ],
          ),
          of("unread=true"),
          // Those that were unread when the reader began, and one of somebody else.
          of(`unread=true&limit=9&unreadIds=${ids(0, 2, 2, 62)}`),
          of(
            `unread=true&limit=9&unreadIds=${ids(...Array.from({ length: 100 }, (_, n) => n % 50))}`,
          ),
          of(`unreadIds=${ids(0)}`),
          of(
            `unread=true&unreadIds=${ids(...Array.from({ length: 101 }, () => 1))}`,
          ),
          of("unread=true&unreadIds="),
          of("unread=true&unreadIds=a,"),
          of("unread=true&unreadIds=a%20b"),
          of(`unreadIds=${"x".repeat(65)}`),
          ...[
            "unread=false",
            "unread=",
            "filter=",
            "filter=x",
            "limit=0",
            "limit=51",
            "limit=",
            "limit=x",
            "cursor=",
          ].map(of),
          of(`cursor=${"x".repeat(65)}`),
        ];
      },
    },
    ...writes(),
  ],
};
